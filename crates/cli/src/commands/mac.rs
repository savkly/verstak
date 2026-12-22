//! Команды, которым нужен Mac: `calendar`, `sync`, `info`.

use std::path::Path;

use chrono::{Days, NaiveDate, NaiveDateTime};
use serde_json::json;
use verstak_core::gateway::CalendarGateway;
use verstak_core::{Access, CalendarEvent, Store, SyncReport, actions, sync};
use verstak_macos::{Calendar, Reminders, calendar_access, reminders_access};

use super::Ctx;
use crate::args::{CalendarCmd, SyncCmd};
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

/// Когда встреча: день и время; если конец в другой день — дата конца; многодневные
/// «весь день» — диапазон дат.
fn when(event: &CalendarEvent) -> String {
    let day = |d: NaiveDate| format!("{} {}", weekday_short(d), d.format("%d.%m"));
    let start = event.start;
    let end = event.end;
    if event.all_day {
        // Конец такого события — либо 00:00 следующего дня, либо 23:59:59 последнего.
        let last = if end.time() == chrono::NaiveTime::MIN && end > start {
            end.date().pred_opt().unwrap_or(end.date())
        } else {
            end.date()
        };
        return if last > start.date() {
            format!("{} – {} весь день", day(start.date()), day(last))
        } else {
            format!("{} весь день", day(start.date()))
        };
    }
    if end.date() == start.date() {
        format!(
            "{} {}–{}",
            day(start.date()),
            start.format("%H:%M"),
            end.format("%H:%M")
        )
    } else {
        format!(
            "{} {} – {} {}",
            day(start.date()),
            start.format("%H:%M"),
            day(end.date()),
            end.format("%H:%M")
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

/// Настройка: фоновая синхронизация включена (`1`). Та же, что у окна.
const SETTING_ENABLED: &str = "reminders_sync";
/// Настройка: время последней успешной синхронизации. Та же, что у окна.
const SETTING_LAST_SYNC: &str = "last_sync";
const TIME_FORMAT: &str = "%Y-%m-%dT%H:%M:%S";

/// Выполняет `sync [now|on|off]`.
pub fn sync(ctx: &mut Ctx<'_>, cmd: Option<SyncCmd>) -> Res<()> {
    match cmd.unwrap_or(SyncCmd::Now) {
        SyncCmd::Now => {
            let reminders = Reminders::connect()?;
            let report = run_sync(ctx, &reminders)?;
            if ctx.out.json {
                return ctx.out.json(&report);
            }
            describe_report(ctx.out, &report);
            Ok(())
        }
        SyncCmd::On => {
            // Сначала доступ: настройка не должна включиться, если пользователь отказал.
            let reminders = Reminders::connect()?;
            ctx.store.set_setting(SETTING_ENABLED, "1")?;
            let report = run_sync(ctx, &reminders)?;
            if ctx.out.json {
                return ctx.out.json(&json!({ "enabled": true, "report": report }));
            }
            ctx.out.line("Фоновая синхронизация включена.");
            describe_report(ctx.out, &report);
            Ok(())
        }
        SyncCmd::Off => {
            ctx.store.set_setting(SETTING_ENABLED, "0")?;
            if ctx.out.json {
                return ctx.out.json(&json!({ "enabled": false }));
            }
            ctx.out.line("Фоновая синхронизация выключена.");
            Ok(())
        }
    }
}

fn run_sync(ctx: &mut Ctx<'_>, reminders: &Reminders) -> Res<SyncReport> {
    let report = sync::sync(&mut ctx.store, reminders, ctx.now)?;
    if !report.skipped {
        let stamp = ctx.now.format(TIME_FORMAT).to_string();
        ctx.store.set_setting(SETTING_LAST_SYNC, &stamp)?;
    }
    Ok(report)
}

fn describe_report(out: &mut Out, report: &SyncReport) {
    if report.skipped {
        out.line("Синхронизация уже идёт в другом окне или процессе.");
        return;
    }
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

/// Фоновая синхронизация: включена ли и когда была последняя.
fn sync_settings(store: &Store) -> Res<(bool, Option<NaiveDateTime>)> {
    let enabled = store.setting(SETTING_ENABLED)?.as_deref() == Some("1");
    let last = store
        .setting(SETTING_LAST_SYNC)?
        .and_then(|text| NaiveDateTime::parse_from_str(&text, TIME_FORMAT).ok());
    Ok((enabled, last))
}

/// Выполняет `info`: путь к базе, доступы и синхронизация; у системы ничего не запрашивает.
pub fn info(out: &mut Out, path: &Path, store: &Res<Store>) -> Res<()> {
    let reminders = reminders_access();
    let calendar = calendar_access();
    let sync = store.as_ref().map_err(Clone::clone).and_then(sync_settings);
    if out.json {
        let (enabled, last) = match &sync {
            Ok((enabled, last)) => (Some(*enabled), *last),
            Err(_) => (None, None),
        };
        return out.json(&json!({
            "version": env!("CARGO_PKG_VERSION"),
            "db": path.display().to_string(),
            "reminders": reminders,
            "calendar": calendar,
            "sync_enabled": enabled,
            "last_sync": last,
            "db_error": sync.as_ref().err().map(|e| e.message.clone()),
        }));
    }
    out.line(format!("Верстак {}", env!("CARGO_PKG_VERSION")));
    out.line(format!("База данных: {}", path.display()));
    out.line(format!("«Напоминания»: {}", access_text(reminders)));
    out.line(format!("«Календарь»: {}", access_text(calendar)));
    match sync {
        Ok((enabled, last)) => {
            out.line(format!(
                "Фоновая синхронизация: {}",
                if enabled {
                    "включена"
                } else {
                    "выключена"
                }
            ));
            let last = last.map_or_else(
                || "ещё не было".to_string(),
                |t| t.format("%d.%m.%Y %H:%M").to_string(),
            );
            out.line(format!("Последняя синхронизация: {last}"));
        }
        Err(error) => out.line(format!("Состояние синхронизации недоступно: {error}")),
    }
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

    fn at(day: u32, h: u32, m: u32, s: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, day)
            .unwrap()
            .and_hms_opt(h, m, s)
            .unwrap()
    }

    fn ev(start: NaiveDateTime, end: NaiveDateTime, all_day: bool) -> CalendarEvent {
        CalendarEvent {
            start,
            end,
            all_day,
            ..event("k")
        }
    }

    #[test]
    fn when_shows_end_date_for_overnight_events() {
        let same = ev(at(22, 10, 0, 0), at(22, 11, 0, 0), false);
        assert_eq!(when(&same), "вт 22.12 10:00–11:00");
        let night = ev(at(22, 23, 0, 0), at(23, 1, 0, 0), false);
        assert_eq!(when(&night), "вт 22.12 23:00 – ср 23.12 01:00");
    }

    #[test]
    fn when_shows_range_for_multiday_all_day() {
        let one = ev(at(22, 0, 0, 0), at(22, 23, 59, 59), true);
        assert_eq!(when(&one), "вт 22.12 весь день");
        let one_excl = ev(at(22, 0, 0, 0), at(23, 0, 0, 0), true);
        assert_eq!(when(&one_excl), "вт 22.12 весь день");
        let many = ev(at(22, 0, 0, 0), at(24, 23, 59, 59), true);
        assert_eq!(when(&many), "вт 22.12 – чт 24.12 весь день");
        let many_excl = ev(at(22, 0, 0, 0), at(25, 0, 0, 0), true);
        assert_eq!(when(&many_excl), "вт 22.12 – чт 24.12 весь день");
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
