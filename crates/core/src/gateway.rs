//! Границы с внешним миром. Реализация для macOS — в `verstak-macos`.

use chrono::NaiveDateTime;

use crate::{CalendarEvent, Due, Result};

/// Состояние напоминания — то, что синхронизируется в обе стороны.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReminderState {
    /// Текст без разметки, одной строкой.
    pub title: String,
    /// Срок.
    pub due: Option<Due>,
    /// Выполнено ли.
    pub done: bool,
}

/// «Напоминания». Работает только с напоминаниями, которые создал «Верстак».
pub trait ReminderGateway {
    /// Читает напоминание; `None` — пользователь его удалил.
    fn fetch(&self, id: &str) -> Result<Option<ReminderState>>;
    /// Создаёт напоминание в списке «Верстак» и возвращает его идентификатор.
    fn create(&self, state: &ReminderState, notes: &str) -> Result<String>;
    /// Обновляет напоминание, не трогая заметки и прочие поля.
    fn update(&self, id: &str, state: &ReminderState) -> Result<()>;
    /// Удаляет напоминание. Уже удалённое — не ошибка.
    fn delete(&self, id: &str) -> Result<()>;
}

/// «Календарь», только чтение.
pub trait CalendarGateway {
    /// События, пересекающие промежуток `[from, to)`, по возрастанию начала.
    fn events(&self, from: NaiveDateTime, to: NaiveDateTime) -> Result<Vec<CalendarEvent>>;
}
