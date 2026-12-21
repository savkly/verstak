//! Команды, которым нужен Mac: `calendar`, `sync`, `info`.

use chrono::{Days, NaiveDateTime};
use serde_json::json;
use verstak_core::gateway::CalendarGateway;
use verstak_core::{Access, CalendarEvent, Store, SyncReport, actions, sync};
use verstak_macos::{Calendar, Reminders, calendar_access, reminders_access};

use super::Ctx;
use crate::args::CalendarCmd;
use crate::error::{CliError, Res};
use crate::output::{EVENTS, Out, count, table, weekday_short};

/// Выполняет `calendar ...`.
pub fn calendar(ctx: &mut Ctx<'_>, cmd: CalendarCmd) -> Res<()> {
    match cmd {
        CalendarCmd::List { days } => list(ctx, days),
        CalendarCmd::Import {
            event,
            column,
            template,
            no_template,
            days,
            target,
        } => import(
            ctx,
            &event,
            column.as_deref(),
            template.as_deref(),
            no_template,
            days,
            target.board.as_deref(),
        ),
    }
}

/// Промежуток `[начало сегодняшнего дня, начало дня через N дней)` — один и тот же для `list` и
/// `import`, иначе номера в них разошлись бы.
pub fn event_range(now: NaiveDateTime, days: u32) -> Res<(NaiveDateTime, NaiveDateTime)> {
    let from = now.date().and_time(chrono::NaiveTime::MIN);
    let to = now
        .date()
        .checked_add_days(Days::new(u64::from(days.max(1))))
        .ok_or_else(|| CliError::invalid("Слишком далёкий срок."))?
        .and_time(chrono::NaiveTime::MIN);
    Ok((from, to))
}

fn load_events(ctx: &Ctx<'_>, days: u32) -> Res<Vec<CalendarEvent>> {
    let (from, to) = event_range(ctx.now, days)?;
    let calendar = Calendar::connect()?;
    Ok(calendar.events(from, to)?)
}

fn when(event: &CalendarEvent) -> String {
    let day = format!(
        "{} {}",
        weekday_short(event.start.date()),
        event.start.format("%d.%m")
    );
    if event.all_day {
        format!("{day} весь день")
    } else {
        format!(
            "{day} {}–{}",
            event.start.format("%H:%M"),
            event.end.format("%H:%M")
        )
    }
}

fn list(ctx: &mut Ctx<'_>, days: u32) -> Res<()> {
    let events = load_events(ctx, days)?;
    if ctx.out.json {
        return ctx.out.json(&events);
    }
    if events.is_empty() {
        ctx.out.line(format!(
            "На ближайшие {} встреч нет.",
            count(i64::from(days.max(1)), crate::output::DAYS)
        ));
        return Ok(());
    }
    let style = ctx.out.style;
    let tasks = ctx.store.event_tasks()?;
    let rows: Vec<Vec<String>> = events
        .iter()
        .enumerate()
        .map(|(i, event)| {
            let task = tasks
                .get(&event.key)
                .map(|id| style.green(&format!("задача #{id}")))
                .unwrap_or_default();
            vec![
                style.dim(&format!("{}.", i + 1)),
                when(event),
                event.title.clone(),
                task,
            ]
        })
        .collect();
    ctx.out.lines(table(&rows, 0));
    ctx.out.blank();
    ctx.out.line(style.dim(&format!(
        "{}. Сделать задачу: verstak calendar import <номер>",
        count(events.len() as i64, EVENTS)
    )));
    Ok(())
}

fn import(
    ctx: &mut Ctx<'_>,
    key: &str,
    column: Option<&str>,
    template: Option<&str>,
    no_template: bool,
    days: u32,
    board: Option<&str>,
) -> Res<()> {
    let view = ctx.board_view(board)?;
    let target = ctx.column(&view, column)?.column.clone();
    let choice = ctx.template_choice(view.board.id, template, no_template)?;
    let events = load_events(ctx, days)?;
    let event = pick_event(&events, key)?;
    let existed = ctx.store.event_tasks()?.contains_key(&event.key);
    let task = actions::create_task_from_event(&mut ctx.store, target.id, event, choice, ctx.now)?;
    if ctx.out.json {
        return ctx.out.json(&task);
    }
    let head = if existed {
        "Задача из этой встречи уже была"
    } else {
        "Создана задача"
    };
    ctx.out.line(format!(
        "{head}: #{} «{}» — доска «{}».",
        task.id, task.title, view.board.name
    ));
    Ok(())
}

/// Встреча по номеру из `calendar list` (с единицы) или по ключу.
pub fn pick_event<'a>(events: &'a [CalendarEvent], key: &str) -> Res<&'a CalendarEvent> {
    if let Some(found) = events.iter().find(|e| e.key == key) {
        return Ok(found);
    }
    match key.trim().parse::<usize>() {
        Ok(n) if (1..=events.len()).contains(&n) => Ok(&events[n - 1]),
        Ok(n) => Err(CliError::not_found(format!(
            "Встречи № {n} нет: в списке {}. Посмотрите: verstak calendar list",
            count(events.len() as i64, EVENTS)
        ))),
        Err(_) => Err(CliError::not_found(format!(
            "Встреча с ключом «{key}» не найдена в выбранном промежутке. Увеличьте --days."
        ))),
    }
}

/// Выполняет `sync`.
pub fn sync(ctx: &mut Ctx<'_>) -> Res<()> {
    let reminders = Reminders::connect()?;
    let report = sync::sync(&mut ctx.store, &reminders, ctx.now)?;
    if ctx.out.json {
        return ctx.out.json(&report);
    }
    describe_report(ctx.out, &report);
    Ok(())
}

fn describe_report(out: &mut Out, report: &SyncReport) {
    let parts = [
        ("создано напоминаний", report.created),
        ("отправлено изменений", report.pushed),
        ("получено изменений", report.pulled),
        ("удалено напоминаний", report.deleted),
        ("отвязано", report.unlinked),
    ];
    let lines: Vec<String> = parts
        .iter()
        .filter(|(_, n)| *n > 0)
        .map(|(label, n)| format!("  {label}: {n}"))
        .collect();
    if lines.is_empty() {
        out.line("Синхронизация завершена: изменений нет.");
    } else {
        out.line("Синхронизация завершена:");
        out.lines(lines);
    }
}

fn access_text(access: Access) -> &'static str {
    match access {
        Access::Granted => "разрешён",
        Access::Denied => "запрещён — включите в Системных настройках → Конфиденциальность",
        Access::NotDetermined => "ещё не запрашивался (запрос появится при первом обращении)",
    }
}

/// Выполняет `info`: путь к базе и доступы, ничего не запрашивая у системы.
pub fn info(out: &mut Out) -> Res<()> {
    let path = Store::default_path()?;
    let reminders = reminders_access();
    let calendar = calendar_access();
    if out.json {
        return out.json(&json!({
            "version": env!("CARGO_PKG_VERSION"),
            "db": path.display().to_string(),
            "reminders": reminders,
            "calendar": calendar,
        }));
    }
    out.line(format!("Верстак {}", env!("CARGO_PKG_VERSION")));
    out.line(format!("База данных: {}", path.display()));
    out.line(format!("«Напоминания»: {}", access_text(reminders)));
    out.line(format!("«Календарь»: {}", access_text(calendar)));
    Ok(())
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;

    fn event(key: &str) -> CalendarEvent {
        let start = NaiveDate::from_ymd_opt(2026, 12, 22)
            .unwrap()
            .and_hms_opt(10, 0, 0)
            .unwrap();
        CalendarEvent {
            key: key.into(),
            title: "Встреча".into(),
            start,
            end: start,
            all_day: false,
            location: None,
            url: None,
            notes: None,
            attendees: vec![],
            calendar: "Работа".into(),
        }
    }

    #[test]
    fn event_picked_by_number_or_key() {
        let events = vec![event("a|1"), event("b|2")];
        assert_eq!(pick_event(&events, "2").unwrap().key, "b|2");
        assert_eq!(pick_event(&events, "a|1").unwrap().key, "a|1");
        assert_eq!(pick_event(&events, "3").unwrap_err().code, 3);
        assert_eq!(pick_event(&events, "zzz").unwrap_err().code, 3);
    }

    #[test]
    fn range_is_the_same_for_list_and_import() {
        let now = NaiveDate::from_ymd_opt(2026, 12, 21)
            .unwrap()
            .and_hms_opt(14, 30, 0)
            .unwrap();
        let (from, to) = event_range(now, 7).unwrap();
        assert_eq!(from.to_string(), "2026-12-21 00:00:00");
        assert_eq!(to.to_string(), "2026-12-28 00:00:00");
        assert_eq!(
            event_range(now, 0).unwrap().1.to_string(),
            "2026-12-22 00:00:00"
        );
    }
}
