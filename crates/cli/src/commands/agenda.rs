//! Команды `today` и `search`.

use chrono::{Days, NaiveDate};
use verstak_core::AgendaItem;

use super::Ctx;
use crate::error::{CliError, Res};
use crate::output::{DAYS, RESULTS, count, day_heading, due_label, is_overdue, table, truncate};

/// Строка «Сегодня»: номер пункта, срок, текст, откуда он.
fn row(ctx: &Ctx<'_>, item: &AgendaItem, overdue: bool) -> Vec<String> {
    let style = ctx.out.style;
    let when = if overdue {
        style.red(&format!("! {}", due_label(&item.due, ctx.today())))
    } else {
        item.due.time.map_or_else(
            || "весь день".to_string(),
            |t| t.format("%H:%M").to_string(),
        )
    };
    vec![
        style.dim(&format!("[{}]", item.item_id)),
        when,
        truncate(&item.text, 60),
        style.dim(&format!(
            "#{} {} · {}",
            item.task_id,
            truncate(&item.task_title, 30),
            item.board_name
        )),
    ]
}

/// Выполняет `today [--days N]`.
pub fn today(ctx: &mut Ctx<'_>, days: u32) -> Res<()> {
    let today = ctx.today();
    let until = today
        .checked_add_days(Days::new(u64::from(days)))
        .ok_or_else(|| CliError::invalid("Слишком далёкий срок."))?;
    let items = ctx.store.agenda(until)?;
    if ctx.out.json {
        return ctx.out.json(&items);
    }
    if items.is_empty() {
        let text = if days == 0 {
            "На сегодня ничего нет.".to_string()
        } else {
            format!("На ближайшие {} ничего нет.", count(i64::from(days), DAYS))
        };
        ctx.out.line(text);
        return Ok(());
    }
    let style = ctx.out.style;
    let now = ctx.now;
    let (late, upcoming): (Vec<&AgendaItem>, Vec<&AgendaItem>) =
        items.iter().partition(|i| is_overdue(&i.due, now));
    if !late.is_empty() {
        ctx.out.line(style.red(&style.bold("Просрочено")));
        let rows: Vec<_> = late.iter().map(|i| row(ctx, i, true)).collect();
        ctx.out.lines(table(&rows, 2));
    }
    let mut dates: Vec<NaiveDate> = upcoming.iter().map(|i| i.due.date).collect();
    dates.dedup();
    for date in dates {
        if !ctx.out.is_empty() {
            ctx.out.blank();
        }
        ctx.out.line(style.bold(&day_heading(date, today)));
        let rows: Vec<_> = upcoming
            .iter()
            .filter(|i| i.due.date == date)
            .map(|i| row(ctx, i, false))
            .collect();
        ctx.out.lines(table(&rows, 2));
    }
    Ok(())
}

/// Выполняет `search <запрос>`.
pub fn search(ctx: &mut Ctx<'_>, query: &str) -> Res<()> {
    let query = query.trim();
    if query.is_empty() {
        return Err(CliError::invalid(
            "Запрос пустой. Пример: verstak search молоко",
        ));
    }
    let hits = ctx.store.search(query)?;
    if ctx.out.json {
        return ctx.out.json(&hits);
    }
    if hits.is_empty() {
        ctx.out
            .line(format!("По запросу «{query}» ничего не найдено."));
        return Ok(());
    }
    let style = ctx.out.style;
    let rows: Vec<Vec<String>> = hits
        .iter()
        .map(|hit| {
            vec![
                style.dim(&format!("#{}", hit.task_id)),
                hit.title.clone(),
                style.dim(&format!("{} / {}", hit.board_name, hit.column_name)),
            ]
        })
        .collect();
    ctx.out.lines(table(&rows, 0));
    ctx.out.blank();
    ctx.out.line(style.dim(&count(hits.len() as i64, RESULTS)));
    Ok(())
}
