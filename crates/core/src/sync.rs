//! Синхронизация чекбоксов с «Напоминаниями». Правила — таблица в `docs/DESIGN.md`.

use chrono::NaiveDateTime;

use crate::gateway::ReminderGateway;
use crate::{Result, Store, SyncReport};

/// Проводит полную двустороннюю синхронизацию.
///
/// Если её уже выполняет другой процесс, возвращает пустой отчёт. Ошибка на одном напоминании не
/// портит остальные: состояние каждого сохраняется сразу, повторный запуск продолжает работу.
pub fn sync(
    store: &mut Store,
    gateway: &dyn ReminderGateway,
    now: NaiveDateTime,
) -> Result<SyncReport> {
    let _ = gateway;
    todo!("{now} {:?}", store.data_version())
}
