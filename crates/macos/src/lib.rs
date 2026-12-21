//! «Напоминания» и «Календарь» macOS через EventKit. Единственный крейт с `unsafe`.

use chrono::NaiveDateTime;
use verstak_core::gateway::{CalendarGateway, ReminderGateway, ReminderState};
use verstak_core::{Access, CalendarEvent, Result};

/// Доступ к «Напоминаниям» без запроса.
pub fn reminders_access() -> Access {
    Access::NotDetermined
}

/// Доступ к «Календарю» без запроса.
pub fn calendar_access() -> Access {
    Access::NotDetermined
}

/// «Напоминания», список «Верстак». Не передаётся между потоками.
#[derive(Debug)]
pub struct Reminders {}

impl Reminders {
    /// При необходимости запрашивает доступ (блокирует до ответа) и находит или создаёт список.
    /// Нельзя вызывать в главном потоке приложения.
    pub fn connect() -> Result<Self> {
        todo!()
    }
}

impl ReminderGateway for Reminders {
    fn fetch(&self, id: &str) -> Result<Option<ReminderState>> {
        todo!("{id}")
    }
    fn create(&self, state: &ReminderState, notes: &str) -> Result<String> {
        todo!("{state:?} {notes}")
    }
    fn update(&self, id: &str, state: &ReminderState) -> Result<()> {
        todo!("{id} {state:?}")
    }
    fn delete(&self, id: &str) -> Result<()> {
        todo!("{id}")
    }
}

/// «Календарь», только чтение. Не передаётся между потоками.
#[derive(Debug)]
pub struct Calendar {}

impl Calendar {
    /// При необходимости запрашивает доступ (блокирует до ответа).
    /// Нельзя вызывать в главном потоке приложения.
    pub fn connect() -> Result<Self> {
        todo!()
    }
}

impl CalendarGateway for Calendar {
    fn events(&self, from: NaiveDateTime, to: NaiveDateTime) -> Result<Vec<CalendarEvent>> {
        todo!("{from} {to}")
    }
}
