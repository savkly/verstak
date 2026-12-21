//! Действия из нескольких шагов, общие для окна и терминала.

use chrono::NaiveDateTime;

use crate::checklist::normalize_dues;
use crate::template::{TemplateContext, event_body, render};
use crate::{CalendarEvent, ColumnId, Error, NewTask, Result, Store, Task, TemplateChoice};

/// Создаёт задачу, наполняя её шаблоном; сроки на русском приводятся к формату хранения.
pub fn create_task(
    store: &mut Store,
    column_id: ColumnId,
    title: &str,
    template: TemplateChoice,
    now: NaiveDateTime,
) -> Result<Task> {
    let title = title.trim();
    if title.is_empty() {
        return Err(Error::Invalid(
            "У задачи должно быть название — введите его и повторите.".into(),
        ));
    }
    let board = board_of(store, column_id)?;
    let body = match chosen_template(store, board.0, template)? {
        Some(source) => {
            let context = TemplateContext {
                now,
                board: &board.1,
                title,
                event: None,
            };
            normalize_dues(&render(&source, &context), now.date())
        }
        None => String::new(),
    };
    store.create_task(
        &NewTask {
            column_id,
            title: title.to_string(),
            body,
            event_key: None,
        },
        now,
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
    if let Some(id) = store.event_tasks()?.get(&event.key) {
        return store.task(*id);
    }
    let board = board_of(store, column_id)?;
    let title = match event.title.split_whitespace().collect::<Vec<_>>().join(" ") {
        t if t.is_empty() => "Встреча".to_string(),
        t => t,
    };
    let body = match chosen_template(store, board.0, template)? {
        Some(source) => {
            let context = TemplateContext {
                now,
                board: &board.1,
                title: &title,
                event: Some(event),
            };
            render(&source, &context)
        }
        None if template == TemplateChoice::Empty => String::new(),
        None => event_body(event),
    };
    store.create_task(
        &NewTask {
            column_id,
            title,
            body: normalize_dues(&body, now.date()),
            event_key: Some(event.key.clone()),
        },
        now,
    )
}

/// Доска колонки: идентификатор и название.
fn board_of(store: &Store, column_id: ColumnId) -> Result<(crate::BoardId, String)> {
    for board in store.boards()? {
        let view = store.board_view(board.id)?;
        if view.columns.iter().any(|c| c.column.id == column_id) {
            return Ok((board.id, board.name));
        }
    }
    Err(Error::NotFound(format!("Колонка {column_id} не найдена.")))
}

/// Текст выбранного шаблона; `None` — задача начинается пустой.
fn chosen_template(
    store: &Store,
    board_id: crate::BoardId,
    choice: TemplateChoice,
) -> Result<Option<String>> {
    Ok(match choice {
        TemplateChoice::Empty => None,
        TemplateChoice::Template(id) => Some(store.template(id)?.body),
        TemplateChoice::Default => store
            .templates(board_id)?
            .into_iter()
            .find(|t| t.is_default)
            .map(|t| t.body),
    })
}
