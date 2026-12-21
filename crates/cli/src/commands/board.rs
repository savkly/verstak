//! Команды `board`.

use serde_json::json;
use verstak_core::{NewColumn, TaskCard};

use super::{Ctx, card_count};
use crate::args::BoardCmd;
use crate::error::{CliError, Res};
use crate::input::confirm;
use crate::output::{TASKS, count, due_styled, table, truncate};

/// Выполняет `board ...`.
pub fn run(ctx: &mut Ctx<'_>, cmd: BoardCmd) -> Res<()> {
    match cmd {
        BoardCmd::List => list(ctx),
        BoardCmd::Show { board } => show(ctx, board.as_deref()),
        BoardCmd::Create { name, columns } => create(ctx, &name, columns.as_deref()),
        BoardCmd::Rename { board, name } => rename(ctx, &board, &name),
        BoardCmd::Delete { board, yes } => delete(ctx, &board, yes),
    }
}

fn list(ctx: &mut Ctx<'_>) -> Res<()> {
    let boards = ctx.store.boards()?;
    if ctx.out.json {
        return ctx.out.json(&boards);
    }
    if boards.is_empty() {
        ctx.out
            .line("Досок пока нет. Создайте первую: verstak board create \"Работа\"");
        return Ok(());
    }
    let style = ctx.out.style;
    let mut rows = vec![vec![
        style.dim("№"),
        style.dim("Доска"),
        style.dim("Открыто"),
    ]];
    for board in &boards {
        rows.push(vec![
            board.id.to_string(),
            board.name.clone(),
            count(board.open_tasks, TASKS),
        ]);
    }
    ctx.out.lines(table(&rows, 0));
    Ok(())
}

/// Карточка одной строкой: номер, заголовок, счётчик пунктов, ближайший срок.
pub fn card_row(ctx: &Ctx<'_>, card: &TaskCard) -> Vec<String> {
    let style = ctx.out.style;
    let progress = if card.items_total > 0 {
        format!("{}/{}", card.items_done, card.items_total)
    } else {
        String::new()
    };
    let due = card
        .next_due
        .as_ref()
        .map(|due| due_styled(style, due, ctx.now))
        .unwrap_or_default();
    let mark = if card.from_event { " ◷" } else { "" };
    vec![
        style.dim(&format!("#{}", card.id)),
        format!("{}{mark}", truncate(&card.title, 48)),
        progress,
        due,
    ]
}

fn show(ctx: &mut Ctx<'_>, key: Option<&str>) -> Res<()> {
    let view = ctx.board_view(key)?;
    if ctx.out.json {
        return ctx.out.json(&view);
    }
    let style = ctx.out.style;
    ctx.out.line(format!(
        "{}  {}",
        style.bold(&view.board.name),
        style.dim(&format!(
            "№ {} · открыто: {}",
            view.board.id,
            count(view.board.open_tasks, TASKS)
        ))
    ));
    for (index, column) in view.columns.iter().enumerate() {
        ctx.out.blank();
        let tail = if column.column.is_done {
            " · завершающая"
        } else {
            ""
        };
        ctx.out.line(format!(
            "{} {}",
            style.bold(&format!("{}. {}", index + 1, column.column.name)),
            style.dim(&format!(
                "— {}{tail}",
                count(column.cards.len() as i64, TASKS)
            ))
        ));
        if column.cards.is_empty() {
            ctx.out.line(format!("   {}", style.dim("пусто")));
            continue;
        }
        let rows: Vec<Vec<String>> = column.cards.iter().map(|c| card_row(ctx, c)).collect();
        ctx.out.lines(table(&rows, 3));
    }
    Ok(())
}

/// Разбирает `--columns "Идеи,В работе,Готово"`: последняя колонка завершающая.
pub fn parse_columns(text: &str) -> Res<Vec<NewColumn>> {
    let names: Vec<&str> = text
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect();
    if names.is_empty() {
        return Err(CliError::invalid(
            "В --columns нет ни одного названия. Пример: --columns \"Идеи,В работе,Готово\"",
        ));
    }
    let last = names.len() - 1;
    Ok(names
        .iter()
        .enumerate()
        .map(|(i, name)| NewColumn {
            name: (*name).to_string(),
            is_done: i == last,
        })
        .collect())
}

fn create(ctx: &mut Ctx<'_>, name: &str, columns: Option<&str>) -> Res<()> {
    let columns = columns.map(parse_columns).transpose()?.unwrap_or_default();
    let board = ctx.store.create_board(name.trim(), &columns)?;
    if ctx.out.json {
        return ctx.out.json(&board);
    }
    ctx.out
        .line(format!("Создана доска «{}» (№ {}).", board.name, board.id));
    Ok(())
}

fn rename(ctx: &mut Ctx<'_>, key: &str, name: &str) -> Res<()> {
    let board = ctx.board(Some(key))?;
    let renamed = ctx.store.rename_board(board.id, name.trim())?;
    if ctx.out.json {
        return ctx.out.json(&renamed);
    }
    ctx.out.line(format!(
        "Доска «{}» переименована в «{}».",
        board.name, renamed.name
    ));
    Ok(())
}

fn delete(ctx: &mut Ctx<'_>, key: &str, yes: bool) -> Res<()> {
    let board = ctx.board(Some(key))?;
    let tasks = card_count(&ctx.store.board_view(board.id)?);
    if tasks > 0 {
        confirm(
            ctx.env,
            yes,
            &format!(
                "Удалить доску «{}» вместе с задачами ({})? Это нельзя отменить.",
                board.name,
                count(tasks, TASKS)
            ),
        )?;
    }
    ctx.store.delete_board(board.id)?;
    if ctx.out.json {
        return ctx.out.json(&json!({ "deleted": true, "id": board.id }));
    }
    ctx.out.line(format!("Доска «{}» удалена.", board.name));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_column_is_done() {
        let columns = parse_columns("Идеи, В работе ,Готово").unwrap();
        let names: Vec<_> = columns.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Идеи", "В работе", "Готово"]);
        let done: Vec<_> = columns.iter().map(|c| c.is_done).collect();
        assert_eq!(done, [false, false, true]);
    }

    #[test]
    fn empty_columns_are_rejected() {
        assert_eq!(parse_columns(" , ,").unwrap_err().code, 2);
    }
}
