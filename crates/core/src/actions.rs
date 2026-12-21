//! Действия из нескольких шагов, общие для окна и терминала.

use chrono::NaiveDateTime;

use crate::{CalendarEvent, ColumnId, Result, Store, Task, TemplateChoice};

/// Создаёт задачу, наполняя её шаблоном; сроки на русском приводятся к формату хранения.
pub fn create_task(
    store: &mut Store,
    column_id: ColumnId,
    title: &str,
    template: TemplateChoice,
    now: NaiveDateTime,
) -> Result<Task> {
    todo!(
        "{column_id} {title} {template:?} {now} {:?}",
        store.data_version()
    )
}

/// Создаёт задачу из встречи. Если задача из этой встречи уже есть, возвращает её.
///
/// `TemplateChoice::Default` без шаблона по умолчанию даёт [`crate::template::event_body`].
pub fn create_task_from_event(
    store: &mut Store,
    column_id: ColumnId,
    event: &CalendarEvent,
    template: TemplateChoice,
    now: NaiveDateTime,
) -> Result<Task> {
    todo!(
        "{column_id} {event:?} {template:?} {now} {:?}",
        store.data_version()
    )
}
