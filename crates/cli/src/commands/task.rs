//! Команды `task`.

use serde::Serialize;
use serde_json::json;
use verstak_core::{ChecklistItem, NewTask, Task, TaskCard, TaskId, TaskPatch, actions, checklist};

use super::Ctx;
use super::board::card_row;
use super::item::item_row;
use crate::args::TaskCmd;
use crate::error::{CliError, Res};
use crate::input::{EditSession, confirm};
use crate::output::{TASKS, count, table};
use crate::text::{checkbox_line, clean_title, parse_due, read_body, read_source};

/// Выполняет `task ...`.
pub fn run(ctx: &mut Ctx<'_>, cmd: TaskCmd) -> Res<()> {
    match cmd {
        TaskCmd::List { column, target } => list(ctx, column.as_deref(), target.board.as_deref()),
        TaskCmd::Show { id } => show(ctx, id),
        TaskCmd::Add {
            title,
            column,
            template,
            no_template,
            body,
            body_file,
            due,
            target,
        } => add(
            ctx,
            AddArgs {
                title,
                column,
                template,
                no_template,
                body,
                body_file,
                due,
                board: target.board,
            },
        ),
        TaskCmd::Edit {
            id,
            title,
            body,
            body_file,
            revision,
        } => edit(ctx, id, title, body, body_file, revision),
        TaskCmd::Append { id, text, revision } => append(ctx, id, &text, revision),
        TaskCmd::Move {
            id,
            column,
            position,
            target,
        } => move_task(ctx, id, &column, position, target.board.as_deref()),
        TaskCmd::Delete { id, yes } => delete(ctx, id, yes),
    }
}

fn list(ctx: &mut Ctx<'_>, column: Option<&str>, board: Option<&str>) -> Res<()> {
    let view = ctx.board_view(board)?;
    let only = column
        .map(|key| ctx.column(&view, Some(key)).map(|c| c.column.id))
        .transpose()?;
    let shown: Vec<_> = view
        .columns
        .iter()
        .filter(|c| only.is_none_or(|id| id == c.column.id))
        .collect();
    if ctx.out.json {
        let cards: Vec<&TaskCard> = shown.iter().flat_map(|c| c.cards.iter()).collect();
        return ctx.out.json(&cards);
    }
    let mut rows = Vec::new();
    for column in &shown {
        for card in &column.cards {
            let mut row = card_row(ctx, card);
            row.insert(1, ctx.out.style.dim(&column.column.name));
            rows.push(row);
        }
    }
    if rows.is_empty() {
        ctx.out
            .line("Задач нет. Добавьте: verstak task add \"Заголовок\"");
        return Ok(());
    }
    ctx.out.lines(table(&rows, 0));
    ctx.out.blank();
    ctx.out
        .line(ctx.out.style.dim(&count(rows.len() as i64, TASKS)));
    Ok(())
}

/// Задача вместе с чекбоксами — ответ `task show --json`.
#[derive(Debug, Serialize)]
struct TaskDetail {
    #[serde(flatten)]
    task: Task,
    items: Vec<ChecklistItem>,
}

fn show(ctx: &mut Ctx<'_>, id: TaskId) -> Res<()> {
    let task = ctx.store.task(id)?;
    let items = ctx.store.items(id)?;
    if ctx.out.json {
        return ctx.out.json(&TaskDetail { task, items });
    }
    let style = ctx.out.style;
    let view = ctx.store.board_view(task.board_id)?;
    let column = view
        .columns
        .iter()
        .find(|c| c.column.id == task.column_id)
        .map_or_else(String::new, |c| c.column.name.clone());
    ctx.out.line(format!(
        "{}  {}",
        style.bold(&format!("#{}", task.id)),
        style.bold(&task.title)
    ));
    ctx.out.line(style.dim(&format!(
        "Доска «{}» · колонка «{column}» · ревизия {} · изменена {}",
        view.board.name,
        task.revision,
        task.updated_at.format("%d.%m.%Y %H:%M")
    )));
    if !task.body.trim().is_empty() {
        ctx.out.blank();
        ctx.out.line(task.body.trim_end());
    }
    if !items.is_empty() {
        ctx.out.blank();
        let rows: Vec<Vec<String>> = items.iter().map(|i| item_row(ctx, i)).collect();
        ctx.out.lines(table(&rows, 2));
    }
    Ok(())
}

struct AddArgs {
    title: String,
    column: Option<String>,
    template: Option<String>,
    no_template: bool,
    body: Option<String>,
    body_file: Option<String>,
    due: Option<String>,
    board: Option<String>,
}

fn add(ctx: &mut Ctx<'_>, args: AddArgs) -> Res<()> {
    let title = clean_title(&args.title)?;
    let due = args
        .due
        .as_deref()
        .map(|text| parse_due(text, ctx.today()))
        .transpose()?;
    let body = read_body(args.body.as_deref(), args.body_file.as_deref())?;
    let view = ctx.board_view(args.board.as_deref())?;
    let column = ctx.column(&view, args.column.as_deref())?.column.clone();
    let choice = ctx.template_choice(view.board.id, args.template.as_deref(), args.no_template)?;
    let due_line = due.as_ref().map(|d| checkbox_line(&title, Some(d)));
    let now = ctx.now;

    let task = match body {
        Some(text) => {
            let mut body = checklist::normalize_dues(&text, ctx.today());
            if let Some(line) = &due_line {
                body = checklist::append_block(&body, line);
            }
            let new = NewTask {
                column_id: column.id,
                title,
                body,
                event_key: None,
            };
            ctx.store.create_task(&new, now)?
        }
        None => {
            let created = actions::create_task(&mut ctx.store, column.id, &title, choice, now)?;
            match &due_line {
                Some(line) => {
                    let patch = TaskPatch {
                        title: None,
                        body: Some(checklist::append_block(&created.body, line)),
                    };
                    ctx.store
                        .update_task(created.id, &patch, Some(created.revision), now)?
                }
                None => created,
            }
        }
    };
    if ctx.out.json {
        return ctx.out.json(&task);
    }
    ctx.out.line(format!(
        "Создана задача #{} «{}» — колонка «{}», доска «{}».",
        task.id, task.title, column.name, view.board.name
    ));
    Ok(())
}

/// Файл для редактора: заголовок, пустая строка, текст.
fn editor_text(task: &Task) -> String {
    format!("{}\n\n{}", task.title, task.body)
}

/// Обратное разбиение: первая строка — заголовок, дальше (после одной пустой) — текст.
fn split_editor_text(text: &str) -> (String, String) {
    let (title, rest) = text.split_once('\n').unwrap_or((text, ""));
    let body = rest.strip_prefix('\n').unwrap_or(rest);
    (title.trim_end_matches('\r').to_string(), body.to_string())
}

fn edit(
    ctx: &mut Ctx<'_>,
    id: TaskId,
    title: Option<String>,
    body: Option<String>,
    body_file: Option<String>,
    revision: Option<i64>,
) -> Res<()> {
    let task = ctx.store.task(id)?;
    let base = revision.unwrap_or(task.revision);
    let today = ctx.today();
    if title.is_none() && body.is_none() && body_file.is_none() {
        let (session, text) = EditSession::run(ctx.env, &editor_text(&task), ".md")?;
        // Любая ошибка после редактора оставляет файл и называет его путь.
        let saved =
            patch_from_editor(&text, today).and_then(|patch| save_edit(ctx, &task, &patch, base));
        return match saved {
            Ok(updated) => {
                session.discard();
                report_edit(ctx, &task, updated)
            }
            Err(error) => Err(session.keep(error)),
        };
    }
    let body = read_body(body.as_deref(), body_file.as_deref())?
        .map(|text| checklist::normalize_dues(&text, today));
    let title = title.as_deref().map(clean_title).transpose()?;
    let patch = TaskPatch { title, body };
    let updated = save_edit(ctx, &task, &patch, base)?;
    report_edit(ctx, &task, updated)
}

fn patch_from_editor(text: &str, today: chrono::NaiveDate) -> Res<TaskPatch> {
    let (new_title, new_body) = split_editor_text(text);
    Ok(TaskPatch {
        title: Some(clean_title(&new_title)?),
        body: Some(checklist::normalize_dues(&new_body, today)),
    })
}

/// Сохраняет правку; `None` — ничего не изменилось.
fn save_edit(ctx: &mut Ctx<'_>, task: &Task, patch: &TaskPatch, base: i64) -> Res<Option<Task>> {
    if patch.title.as_deref().is_none_or(|t| t == task.title)
        && patch.body.as_deref().is_none_or(|b| b == task.body)
    {
        return Ok(None);
    }
    match ctx.store.update_task(task.id, patch, Some(base), ctx.now) {
        Ok(updated) => Ok(Some(updated)),
        Err(verstak_core::Error::Conflict) => Err(CliError::new(
            "conflict",
            format!(
                "Задача #{id} изменилась, пока вы её правили, — ничего не сохранено. \
                 Откройте задачу заново: verstak task show {id}.",
                id = task.id
            ),
            crate::error::EXIT_CONFLICT,
        )),
        Err(other) => Err(other.into()),
    }
}

fn report_edit(ctx: &mut Ctx<'_>, task: &Task, updated: Option<Task>) -> Res<()> {
    let Some(updated) = updated else {
        return unchanged(ctx, task);
    };
    if ctx.out.json {
        return ctx.out.json(&updated);
    }
    ctx.out.line(format!(
        "Задача #{} сохранена (ревизия {}).",
        updated.id, updated.revision
    ));
    Ok(())
}

fn unchanged(ctx: &mut Ctx<'_>, task: &Task) -> Res<()> {
    if ctx.out.json {
        return ctx.out.json(task);
    }
    ctx.out.line(format!("Задача #{} без изменений.", task.id));
    Ok(())
}

fn append(ctx: &mut Ctx<'_>, id: TaskId, text: &str, revision: Option<i64>) -> Res<()> {
    let text = if text == "-" {
        read_source("-")?
    } else {
        text.to_string()
    };
    if text.trim().is_empty() {
        return Err(CliError::invalid("Нечего дописывать: текст пустой."));
    }
    let task = ctx.store.task(id)?;
    let addition = checklist::normalize_dues(&text, ctx.today());
    let patch = TaskPatch {
        title: None,
        body: Some(checklist::append_block(&task.body, &addition)),
    };
    let updated =
        ctx.store
            .update_task(id, &patch, Some(revision.unwrap_or(task.revision)), ctx.now)?;
    if ctx.out.json {
        return ctx.out.json(&updated);
    }
    ctx.out.line(format!(
        "В задачу #{} дописано (ревизия {}).",
        updated.id, updated.revision
    ));
    Ok(())
}

fn move_task(
    ctx: &mut Ctx<'_>,
    id: TaskId,
    column: &str,
    position: Option<usize>,
    board: Option<&str>,
) -> Res<()> {
    let task = ctx.store.task(id)?;
    // Без --board колонку ищем среди колонок доски самой задачи.
    let view = match board {
        Some(key) => ctx.board_view(Some(key))?,
        None => ctx.store.board_view(task.board_id)?,
    };
    let target = ctx.column(&view, Some(column))?;
    let others = target.cards.iter().filter(|card| card.id != id).count();
    let index = position.map_or(others, |p| (p - 1).min(others));
    let target_column = target.column.clone();
    ctx.store.move_task(id, target_column.id, index)?;
    let moved = ctx.store.task(id)?;
    if ctx.out.json {
        return ctx.out.json(&moved);
    }
    ctx.out.line(format!(
        "Задача #{} перенесена в колонку «{}» (место {}).",
        moved.id,
        target_column.name,
        index + 1
    ));
    Ok(())
}

fn delete(ctx: &mut Ctx<'_>, id: TaskId, yes: bool) -> Res<()> {
    let task = ctx.store.task(id)?;
    if !task.body.trim().is_empty() {
        confirm(
            ctx.env,
            yes,
            &format!(
                "Удалить задачу #{} «{}» с её текстом? Это нельзя отменить.",
                task.id, task.title
            ),
        )?;
    }
    ctx.store.delete_task(id)?;
    if ctx.out.json {
        return ctx.out.json(&json!({ "deleted": true, "id": id }));
    }
    ctx.out
        .line(format!("Задача #{} «{}» удалена.", task.id, task.title));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_text_round_trips() {
        let text = "Заголовок\n\n# Текст\n\n- [ ] пункт\n";
        let (title, body) = split_editor_text(text);
        assert_eq!(title, "Заголовок");
        assert_eq!(body, "# Текст\n\n- [ ] пункт\n");
    }

    #[test]
    fn editor_text_without_body() {
        let (title, body) = split_editor_text("Только заголовок\n\n");
        assert_eq!(title, "Только заголовок");
        assert_eq!(body, "");
        let (title, body) = split_editor_text("Без перевода строки");
        assert_eq!(title, "Без перевода строки");
        assert_eq!(body, "");
    }
}
