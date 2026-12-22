//! Команды, которые ходят в EventKit: встречи и синхронизация с «Напоминаниями».
//!
//! EventKit может ждать ответа пользователя до двух минут, поэтому всё выполняется в блокирующем
//! потоке и не держит общую базу.

use std::sync::Arc;

use chrono::{Days, Local};
use serde::Serialize;
use tauri::State;
use verstak_core::gateway::CalendarGateway;
use verstak_core::{CalendarEvent, Store, SyncReport, TaskId};
use verstak_macos::{Calendar, calendar_access, reminders_access, with_pool};

use crate::error::{CmdResult, CommandError};
use crate::state::AppState;
use crate::syncer::{SETTING_ENABLED, SyncStatus};

/// Встреча и задача, уже созданная из неё (повторяет `EventEntry` из `types.ts`).
#[derive(Debug, Serialize)]
pub(crate) struct EventEntry {
    event: CalendarEvent,
    task_id: Option<TaskId>,
}

/// Выполняет работу в блокирующем потоке.
async fn blocking<T, F>(work: F) -> CmdResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> verstak_core::Result<T> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| CommandError::internal(format!("фоновая задача прервана: {error}")))?
        .map_err(CommandError::from)
}

#[tauri::command]
pub(crate) async fn events(state: State<'_, AppState>, days: u32) -> CmdResult<Vec<EventEntry>> {
    let path = state.db_path.clone();
    blocking(move || {
        let from = Local::now()
            .date_naive()
            .and_hms_opt(0, 0, 0)
            .ok_or_else(|| {
                verstak_core::Error::Invalid("не удалось определить начало дня".into())
            })?;
        let to = from
            .checked_add_days(Days::new(u64::from(days.max(1))))
            .unwrap_or(from);
        let found = with_pool(|| Calendar::connect()?.events(from, to))?;
        // Собственное соединение: общую базу не трогаем, пока EventKit мог ждать пользователя.
        let tasks = Store::open(&path)?.event_tasks()?;
        Ok(found
            .into_iter()
            .map(|event| EventEntry {
                task_id: tasks.get(&event.key).copied(),
                event,
            })
            .collect())
    })
    .await
}

fn status(state: &AppState) -> CmdResult<SyncStatus> {
    let enabled = state
        .with_store(|store| store.setting(SETTING_ENABLED))?
        .is_some_and(|value| value == "1");
    let info = state.sync.info();
    Ok(SyncStatus {
        reminders: reminders_access(),
        calendar: calendar_access(),
        enabled,
        last_sync: info.last_sync,
        last_error: info.last_error,
    })
}

#[tauri::command]
pub(crate) async fn sync_status(state: State<'_, AppState>) -> CmdResult<SyncStatus> {
    status(&state)
}

#[tauri::command]
pub(crate) async fn set_sync_enabled(
    state: State<'_, AppState>,
    enabled: bool,
) -> CmdResult<SyncStatus> {
    if enabled {
        // Ожидание доступа идёт в рабочем потоке синхронизации; мьютекс базы не занят.
        let sync = Arc::clone(&state.sync);
        blocking(move || sync.enable()).await?;
    } else {
        // Выключение не ждёт рабочий поток: настройка пишется сразу.
        state
            .sync
            .disable(|| state.with_store(|store| store.set_setting(SETTING_ENABLED, "0")))?;
    }
    status(&state)
}

#[tauri::command]
pub(crate) async fn sync_now(state: State<'_, AppState>) -> CmdResult<SyncReport> {
    let sync = Arc::clone(&state.sync);
    blocking(move || sync.sync_now()).await
}
