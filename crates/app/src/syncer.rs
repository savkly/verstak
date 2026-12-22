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
    /// Включить: запросить доступ, сохранить настройку и сразу синхронизировать. Число — поколение
    /// выключений на момент запроса: если оно выросло, пока ждали доступ, настройку не включаем.
    Enable(u64, Sender<Result<()>>),
}

/// Дверь к рабочему потоку синхронизации.
pub(crate) struct SyncHandle {
    requests: Sender<Request>,
    info: Arc<Mutex<SyncInfo>>,
    /// Поколение выключений. Мьютекс связывает «проверить поколение и записать `1`» с «увеличить
    /// поколение и записать `0`», чтобы они не перемешались.
    disabled: Arc<Mutex<u64>>,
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
        let disabled = Arc::new(Mutex::new(0));
        let worker_info = Arc::clone(&info);
        let worker_disabled = Arc::clone(&disabled);
        thread::Builder::new()
            .name("reminders-sync".into())
            .spawn(move || run(store, &inbox, &worker_info, &worker_disabled))?;
        Ok(Self {
            requests,
            info,
            disabled,
        })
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

    /// Включает фоновую синхронизацию. Блокирует, как и [`Self::sync_now`].
    pub(crate) fn enable(&self) -> Result<()> {
        let generation = *lock_generation(&self.disabled);
        let (reply, answer) = mpsc::channel();
        self.send(Request::Enable(generation, reply))?;
        answer.recv().map_err(|_| stopped())?
    }

    /// Выключает: `write` записывает настройку `0` сразу, минуя рабочий поток (он может ждать
    /// ответа на запрос доступа), а уже начатое включение после этого ничего не включит.
    pub(crate) fn disable<T>(&self, write: impl FnOnce() -> T) -> T {
        let mut generation = lock_generation(&self.disabled);
        *generation += 1;
        write()
    }

    fn send(&self, request: Request) -> Result<()> {
        self.requests.send(request).map_err(|_| stopped())
    }
}

fn stopped() -> Error {
    Error::External("служба синхронизации остановилась — перезапустите «Верстак»".into())
}

fn lock_generation(generation: &Mutex<u64>) -> std::sync::MutexGuard<'_, u64> {
    generation.lock().unwrap_or_else(PoisonError::into_inner)
}

fn lock(info: &Mutex<SyncInfo>) -> std::sync::MutexGuard<'_, SyncInfo> {
    info.lock().unwrap_or_else(PoisonError::into_inner)
}

fn run(mut store: Store, inbox: &Receiver<Request>, info: &Mutex<SyncInfo>, disabled: &Mutex<u64>) {
    let mut scheduler = Scheduler::new(Instant::now(), store.data_version().ok());
    loop {
        match inbox.recv_timeout(TICK) {
            Ok(Request::Now(reply)) => {
                let result = sync_once(&mut store, info);
                scheduler.ran(Instant::now());
                // Окно могло закрыться, не дождавшись ответа — тогда отвечать некому.
                let _ = reply.send(result);
            }
            Ok(Request::Enable(generation, reply)) => {
                let result = enable(&mut store, info, disabled, generation);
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
    if due && is_enabled(store) && reminders_access() == Access::Granted {
        // Ошибка запоминается в `last_error` внутри `sync_once`; отчёт фону не нужен.
        let _ = sync_once(store, info);
        scheduler.ran(Instant::now());
    }
}

fn enable(
    store: &mut Store,
    info: &Mutex<SyncInfo>,
    disabled: &Mutex<u64>,
    generation: u64,
) -> Result<()> {
    // Проверяем доступ до того, как что-либо сохранить: отказ не включает настройку.
    with_pool(|| Reminders::connect().map(drop))?;
    {
        let current = lock_generation(disabled);
        if *current != generation {
            // Пока ждали доступ, пользователь выключил синхронизацию — его решение главнее.
            return Ok(());
        }
        store.set_setting(SETTING_ENABLED, "1")?;
    }
    // Сбой самой синхронизации виден в `last_error`; включение от него не отменяется.
    let _ = sync_once(store, info);
    Ok(())
}

fn is_enabled(store: &Store) -> bool {
    matches!(store.setting(SETTING_ENABLED), Ok(Some(value)) if value == "1")
}

fn sync_once(store: &mut Store, info: &Mutex<SyncInfo>) -> Result<SyncReport> {
    let now = now_local();
    let result =
        with_pool(|| Reminders::connect().and_then(|gateway| sync::sync(store, &gateway, now)));
    match &result {
        // Синхронизацию ведёт другой процесс: ничего не сделали, `last_sync` не трогаем.
        Ok(report) if report.skipped => {}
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
