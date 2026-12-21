//! Подстановки в шаблонах задач.

use chrono::NaiveDateTime;

use crate::CalendarEvent;

/// Данные для подстановок.
#[derive(Debug, Clone, Copy)]
pub struct TemplateContext<'a> {
    /// Текущее время.
    pub now: NaiveDateTime,
    /// Название доски.
    pub board: &'a str,
    /// Заголовок задачи.
    pub title: &'a str,
    /// Встреча, если задача создаётся из неё.
    pub event: Option<&'a CalendarEvent>,
}

/// Выполняет подстановки: `{{дата}}`, `{{дата+3}}` (через 3 дня), `{{время}}`, `{{доска}}`,
/// `{{название}}`; из встречи — `{{место}}`, `{{участники}}`, `{{ссылка}}`, `{{описание}}`.
///
/// У задачи из встречи `{{дата}}` и `{{время}}` — начало встречи. Регистр и пробелы внутри скобок
/// не важны. Неизвестная подстановка остаётся как есть; отсутствующее поле встречи — пустая строка.
pub fn render(template: &str, context: &TemplateContext<'_>) -> String {
    todo!("{template} {context:?}")
}

/// Содержимое задачи из встречи, если у доски нет шаблона по умолчанию.
pub fn event_body(event: &CalendarEvent) -> String {
    todo!("{event:?}")
}
