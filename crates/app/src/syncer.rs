//! Фоновая и ручная синхронизация с «Напоминаниями».
//!
//! Всё, что ходит в EventKit, выполняется в одном рабочем потоке со своим соединением с базой.
//! Команды окна лишь отправляют ему запросы и ждут ответа, не держа общий `Mutex<Store>`.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use chrono::{Local, NaiveDateTime, Timelike};
use serde::Serialize;
use verstak_core::{Access, Error, Result, Store, SyncReport, sync};
use verstak_macos::{Reminders, reminders_access, with_pool};

use crate::scheduler::Scheduler;

/// Настройка: фоновая синхронизация включена (`1`).
pub(crate) const SETTING_ENABLED: &str = "reminders_sync";
/// Настройка: время последней успешной синхронизации.
pub(crate) const SETTING_LAST_SYNC: &str = "last_sync";
const TIME_FORMAT: &str = "%Y-%m-%dT%H:%M:%S";
const TICK: Duration = Duration::from_secs(1);

/// Что известно о синхронизации.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SyncInfo {
    pub(crate) last_sync: Option<NaiveDateTime>,
    pub(crate) last_error: Option<String>,
}

/// Состояние синхронизации для интерфейса (повторяет `SyncStatus` из `types.ts`).
#[derive(Debug, Serialize)]
pub(crate) struct SyncStatus {
    pub(crate) reminders: Access,
    pub(crate) calendar: Access,
    pub(crate) enabled: bool,
    pub(crate) last_sync: Option<NaiveDateTime>,
    pub(crate) last_error: Option<String>,
}

enum Request {
    /// Синхронизировать сейчас, при необходимости запросив доступ.
    Now(Sender<Result<SyncReport>>),
    /// Включить или выключить; включение запрашивает доступ и сразу синхронизирует.
    SetEnabled(bool, Sender<Result<()>>),
}

/// Дверь к рабочему потоку синхронизации.
pub(crate) struct SyncHandle {
    requests: Sender<Request>,
    info: Arc<Mutex<SyncInfo>>,
}

impl SyncHandle {
    /// Запускает рабочий поток; `store` — его собственное соединение.
    pub(crate) fn spawn(store: Store) -> std::io::Result<Self> {
        let info = Arc::new(Mutex::new(SyncInfo {
            last_sync: store
                .setting(SETTING_LAST_SYNC)
                .ok()
                .flatten()
                .and_then(|text| NaiveDateTime::parse_from_str(&text, TIME_FORMAT).ok()),
            last_error: None,
        }));
        let (requests, inbox) = mpsc::channel();
        let worker_info = Arc::clone(&info);
        thread::Builder::new()
            .name("reminders-sync".into())
            .spawn(move || run(store, &inbox, &worker_info))?;
        Ok(Self { requests, info })
    }

    pub(crate) fn info(&self) -> SyncInfo {
        self.info
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Синхронизирует сейчас. Блокирует до конца (в том числе пока пользователь отвечает на
    /// запрос доступа) — вызывать из `spawn_blocking`.
    pub(crate) fn sync_now(&self) -> Result<SyncReport> {
        let (reply, answer) = mpsc::channel();
        self.send(Request::Now(reply))?;
        answer.recv().map_err(|_| stopped())?
    }

    /// Включает или выключает фоновую синхронизацию. Блокирует, как и [`Self::sync_now`].
    pub(crate) fn set_enabled(&self, enabled: bool) -> Result<()> {
        let (reply, answer) = mpsc::channel();
        self.send(Request::SetEnabled(enabled, reply))?;
        answer.recv().map_err(|_| stopped())?
    }

    fn send(&self, request: Request) -> Result<()> {
        self.requests.send(request).map_err(|_| stopped())
    }
}

fn stopped() -> Error {
    Error::External("служба синхронизации остановилась — перезапустите «Верстак»".into())
}

fn lock(info: &Mutex<SyncInfo>) -> std::sync::MutexGuard<'_, SyncInfo> {
    info.lock().unwrap_or_else(PoisonError::into_inner)
}

fn run(mut store: Store, inbox: &Receiver<Request>, info: &Mutex<SyncInfo>) {
    let mut scheduler = Scheduler::new(Instant::now(), store.data_version().ok());
    loop {
        match inbox.recv_timeout(TICK) {
            Ok(Request::Now(reply)) => {
                let result = sync_once(&mut store, info);
                scheduler.ran(Instant::now());
                // Окно могло закрыться, не дождавшись ответа — тогда отвечать некому.
                let _ = reply.send(result);
            }
            Ok(Request::SetEnabled(enabled, reply)) => {
                let result = set_enabled(&mut store, info, enabled);
                scheduler.ran(Instant::now());
                // См. выше: получателя уже может не быть.
                let _ = reply.send(result);
            }
            Err(RecvTimeoutError::Timeout) => background_tick(&mut store, info, &mut scheduler),
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn background_tick(store: &mut Store, info: &Mutex<SyncInfo>, scheduler: &mut Scheduler) {
    let now = Instant::now();
    let due = scheduler.tick(now, store.data_version().ok());
    // Без явного включения и уже выданного доступа фон молчит и ничего не спрашивает.
    let enabled = matches!(store.setting(SETTING_ENABLED), Ok(Some(value)) if value == "1");
    if due && enabled && reminders_access() == Access::Granted {
        // Ошибка запоминается в `last_error` внутри `sync_once`; отчёт фону не нужен.
        let _ = sync_once(store, info);
        scheduler.ran(Instant::now());
    }
}

fn set_enabled(store: &mut Store, info: &Mutex<SyncInfo>, enabled: bool) -> Result<()> {
    if !enabled {
        return store.set_setting(SETTING_ENABLED, "0");
    }
    // Проверяем доступ до того, как что-либо сохранить: отказ не включает настройку.
    with_pool(|| Reminders::connect().map(drop))?;
    store.set_setting(SETTING_ENABLED, "1")?;
    // Сбой самой синхронизации виден в `last_error`; включение от него не отменяется.
    let _ = sync_once(store, info);
    Ok(())
}

fn sync_once(store: &mut Store, info: &Mutex<SyncInfo>) -> Result<SyncReport> {
    let now = now_local();
    let result =
        with_pool(|| Reminders::connect().and_then(|gateway| sync::sync(store, &gateway, now)));
    match &result {
        Ok(_) => {
            let stamp = now.format(TIME_FORMAT).to_string();
            let saved = store.set_setting(SETTING_LAST_SYNC, &stamp);
            let mut state = lock(info);
            state.last_sync = Some(now);
            state.last_error = saved.err().map(|error| error.to_string());
        }
        Err(error) => lock(info).last_error = Some(error.to_string()),
    }
    result
}

/// Местное «сейчас» без долей секунды, как оно хранится в настройках.
fn now_local() -> NaiveDateTime {
    let now = Local::now().naive_local();
    // `with_nanosecond(0)` не отказывает; при невозможном отказе оставляем значение как есть.
    now.with_nanosecond(0).unwrap_or(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_serializes_like_types_ts() {
        let status = SyncStatus {
            reminders: Access::Granted,
            calendar: Access::NotDetermined,
            enabled: true,
            last_sync: chrono::NaiveDate::from_ymd_opt(2026, 12, 25)
                .and_then(|date| date.and_hms_opt(15, 0, 0)),
            last_error: None,
        };
        let json = serde_json::to_value(&status).expect("json");
        assert_eq!(json["reminders"], "granted");
        assert_eq!(json["calendar"], "not_determined");
        assert_eq!(json["last_sync"], "2026-12-25T15:00:00");
        assert!(json["last_error"].is_null());
    }
}
