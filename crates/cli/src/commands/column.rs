//! Команды `column`.

use serde_json::json;
use verstak_core::{ColumnPatch, NewColumn};

use super::Ctx;
use crate::args::ColumnCmd;
use crate::error::{CliError, Res};
use crate::input::confirm;
use crate::output::{TASKS, count};

/// Выполняет `column ...`.
pub fn run(ctx: &mut Ctx<'_>, cmd: ColumnCmd) -> Res<()> {
    match cmd {
        ColumnCmd::Add { name, done, target } => add(ctx, &name, done, target.board.as_deref()),
        ColumnCmd::Rename {
            column,
            name,
            target,
        } => rename(ctx, &column, &name, target.board.as_deref()),
        ColumnCmd::Move {
            column,
            position,
            target,
        } => reposition(ctx, &column, position, target.board.as_deref()),
        ColumnCmd::Done {
            column,
            on,
            off: _,
            target,
        } => set_done(ctx, &column, on, target.board.as_deref()),
        ColumnCmd::Delete {
            column,
            yes,
            target,
        } => delete(ctx, &column, yes, target.board.as_deref()),
    }
}

fn add(ctx: &mut Ctx<'_>, name: &str, done: bool, board: Option<&str>) -> Res<()> {
    let board = ctx.board(board)?;
    let column = ctx.store.create_column(
        board.id,
        &NewColumn {
            name: name.trim().to_string(),
            is_done: done,
        },
    )?;
    if ctx.out.json {
        return ctx.out.json(&column);
    }
    ctx.out.line(format!(
        "Добавлена колонка «{}» в доску «{}».",
        column.name, board.name
    ));
    Ok(())
}

fn rename(ctx: &mut Ctx<'_>, key: &str, name: &str, board: Option<&str>) -> Res<()> {
    let view = ctx.board_view(board)?;
    let found = ctx.column(&view, Some(key))?.column.clone();
    let patch = ColumnPatch {
        name: Some(name.trim().to_string()),
        is_done: None,
    };
    let column = ctx.store.update_column(found.id, &patch)?;
    if ctx.out.json {
        return ctx.out.json(&column);
    }
    ctx.out.line(format!(
        "Колонка «{}» переименована в «{}».",
        found.name, column.name
    ));
    Ok(())
}

fn reposition(ctx: &mut Ctx<'_>, key: &str, position: usize, board: Option<&str>) -> Res<()> {
    let view = ctx.board_view(board)?;
    let found = ctx.column(&view, Some(key))?.column.clone();
    let index = position.min(view.columns.len()) - 1;
    ctx.store.move_column(found.id, index)?;
    if ctx.out.json {
        return ctx.out.json(&ctx.store.board_view(view.board.id)?);
    }
    ctx.out.line(format!(
        "Колонка «{}» теперь на месте {}.",
        found.name,
        index + 1
    ));
    Ok(())
}

fn set_done(ctx: &mut Ctx<'_>, key: &str, on: bool, board: Option<&str>) -> Res<()> {
    let view = ctx.board_view(board)?;
    let found = ctx.column(&view, Some(key))?.column.clone();
    let patch = ColumnPatch {
        name: None,
        is_done: Some(on),
    };
    let column = ctx.store.update_column(found.id, &patch)?;
    if ctx.out.json {
        return ctx.out.json(&column);
    }
    let text = if on {
        "завершающая: её чекбоксы не попадают в «Сегодня»"
    } else {
        "обычная"
    };
    ctx.out
        .line(format!("Колонка «{}» теперь {text}.", column.name));
    Ok(())
}

fn delete(ctx: &mut Ctx<'_>, key: &str, yes: bool, board: Option<&str>) -> Res<()> {
    let view = ctx.board_view(board)?;
    let found = ctx.column(&view, Some(key))?;
    let column = found.column.clone();
    let task_ids: Vec<_> = found.cards.iter().map(|card| card.id).collect();
    if view.columns.len() == 1 {
        return Err(CliError::invalid(
            "Нельзя удалить последнюю колонку доски. Создайте другую или удалите доску целиком.",
        ));
    }
    if !task_ids.is_empty() {
        confirm(
            ctx.env,
            yes,
            &format!(
                "Удалить колонку «{}» вместе с задачами ({})? Это нельзя отменить.",
                column.name,
                count(task_ids.len() as i64, TASKS)
            ),
        )?;
        for id in &task_ids {
            ctx.store.delete_task(*id)?;
        }
    }
    ctx.store.delete_column(column.id)?;
    if ctx.out.json {
        return ctx.out.json(&json!({ "deleted": true, "id": column.id }));
    }
    ctx.out.line(format!("Колонка «{}» удалена.", column.name));
    Ok(())
}
