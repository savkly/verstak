//! Команды `item`.

use verstak_core::{ChecklistItem, ItemId, TaskId, TaskPatch, checklist};

use super::Ctx;
use crate::args::ItemCmd;
use crate::error::{CliError, Res};
use crate::output::{ITEMS, count, due_styled, table};
use crate::text::{checkbox_line, parse_due};

/// Выполняет `item ...`.
pub fn run(ctx: &mut Ctx<'_>, cmd: ItemCmd) -> Res<()> {
    match cmd {
        ItemCmd::List { task } => list(ctx, task),
        ItemCmd::Add { task, text, due } => add(ctx, task, &text, due.as_deref()),
        ItemCmd::Done { id } => set_done(ctx, id, true),
        ItemCmd::Undone { id } => set_done(ctx, id, false),
        ItemCmd::Due { id, due, clear: _ } => set_due(ctx, id, due.as_deref()),
    }
}

/// Пункт одной строкой: номер, галочка, текст, срок.
pub fn item_row(ctx: &Ctx<'_>, item: &ChecklistItem) -> Vec<String> {
    let style = ctx.out.style;
    let mark = if item.done {
        style.green("[x]")
    } else {
        "[ ]".to_string()
    };
    let text = if item.done {
        style.dim(&item.text)
    } else {
        item.text.clone()
    };
    let due = match (&item.due, item.done) {
        (Some(due), false) => due_styled(style, due, ctx.now),
        (Some(due), true) => style.dim(&crate::output::due_label(due, ctx.today())),
        (None, _) => String::new(),
    };
    vec![style.dim(&format!("[{}]", item.id)), mark, text, due]
}

fn print_item(ctx: &mut Ctx<'_>, prefix: &str, item: &ChecklistItem) {
    let row = item_row(ctx, item);
    ctx.out
        .line(format!("{prefix} {}", row[1..].join(" ").trim_end()));
}

fn list(ctx: &mut Ctx<'_>, task: TaskId) -> Res<()> {
    let found = ctx.store.task(task)?;
    let items = ctx.store.items(task)?;
    if ctx.out.json {
        return ctx.out.json(&items);
    }
    if items.is_empty() {
        ctx.out.line(format!(
            "В задаче #{} «{}» нет пунктов. Добавьте: verstak item add {} \"Текст\" --due завтра",
            found.id, found.title, found.id
        ));
        return Ok(());
    }
    ctx.out.line(format!(
        "#{} {} — {}",
        found.id,
        found.title,
        count(items.len() as i64, ITEMS)
    ));
    let rows: Vec<Vec<String>> = items.iter().map(|i| item_row(ctx, i)).collect();
    ctx.out.lines(table(&rows, 2));
    Ok(())
}

fn add(ctx: &mut Ctx<'_>, task: TaskId, text: &str, due: Option<&str>) -> Res<()> {
    if text.trim().is_empty() {
        return Err(CliError::invalid("Текст пункта не может быть пустым."));
    }
    let today = ctx.today();
    let due = due.map(|d| parse_due(d, today)).transpose()?;
    let found = ctx.store.task(task)?;
    let line = checklist::normalize_dues(&checkbox_line(text, due.as_ref()), today);
    let patch = TaskPatch {
        title: None,
        body: Some(checklist::append_block(&found.body, &line)),
    };
    let before: Vec<ItemId> = ctx.store.items(task)?.iter().map(|i| i.id).collect();
    let updated = ctx
        .store
        .update_task(task, &patch, Some(found.revision), ctx.now)?;
    // Новый пункт — тот, чьего номера не было до записи: в конце списка он не обязан оказаться
    // (например, если тело заканчивалось незакрытым блоком кода).
    let added = ctx
        .store
        .items(task)?
        .into_iter()
        .find(|i| !before.contains(&i.id))
        .ok_or_else(|| CliError::internal("Пункт не появился в задаче."))?;
    if ctx.out.json {
        return ctx.out.json(&added);
    }
    print_item(
        ctx,
        &format!("В задачу #{} добавлен пункт [{}]:", updated.id, added.id),
        &added,
    );
    Ok(())
}

fn set_done(ctx: &mut Ctx<'_>, id: ItemId, done: bool) -> Res<()> {
    ctx.store.set_item_done(id, done, ctx.now)?;
    let item = ctx.store.item(id)?;
    if ctx.out.json {
        return ctx.out.json(&item);
    }
    let verb = if done {
        "выполнен"
    } else {
        "снова открыт"
    };
    print_item(ctx, &format!("Пункт [{id}] {verb}:"), &item);
    Ok(())
}

fn set_due(ctx: &mut Ctx<'_>, id: ItemId, due: Option<&str>) -> Res<()> {
    let new_due = due.map(|d| parse_due(d, ctx.today())).transpose()?;
    ctx.store.set_item_due(id, new_due, ctx.now)?;
    let updated = ctx.store.item(id)?;
    if ctx.out.json {
        return ctx.out.json(&updated);
    }
    let prefix = if new_due.is_some() {
        format!("Срок пункта [{id}] обновлён:")
    } else {
        format!("Срок пункта [{id}] снят:")
    };
    print_item(ctx, &prefix, &updated);
    Ok(())
}
