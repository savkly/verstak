//! Подстановки в шаблонах задач.

use chrono::{Days, NaiveDateTime};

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
///
/// Шаблон читается один раз слева направо: подставленные значения не раскрываются повторно.
/// Дата — `ГГГГ-ММ-ДД`, поэтому `@{{дата+1}} 10:00` становится сроком; время — `ЧЧ:ММ`
/// (у встречи на весь день `{{время}}` пусто).
pub fn render(template: &str, context: &TemplateContext<'_>) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find("{{") {
        out.push_str(&rest[..open]);
        let after = &rest[open + 2..];
        let Some(close) = after.find("}}") else {
            out.push_str(&rest[open..]);
            return out;
        };
        let inner = &after[..close];
        if inner.contains("{{") {
            // Внутри ещё одна открывающая пара: первая — просто текст.
            out.push_str("{{");
            rest = after;
            continue;
        }
        match substitute(inner, context) {
            Some(value) => out.push_str(&value),
            None => {
                out.push_str("{{");
                out.push_str(inner);
                out.push_str("}}");
            }
        }
        rest = &after[close + 2..];
    }
    out.push_str(rest);
    out
}

fn substitute(inner: &str, context: &TemplateContext<'_>) -> Option<String> {
    let key: String = inner
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_lowercase()
        .replace('ё', "е");
    let event = context.event;
    let start = event.map_or(context.now, |e| e.start);
    let field = |value: Option<&String>| value.cloned().unwrap_or_default();
    Some(match key.as_str() {
        "дата" => start.date().format("%Y-%m-%d").to_string(),
        "время" if event.is_some_and(|e| e.all_day) => String::new(),
        "время" => start.format("%H:%M").to_string(),
        "доска" => context.board.to_string(),
        "название" => context.title.to_string(),
        "место" => event.map(|e| field(e.location.as_ref()))?,
        "ссылка" => event.map(|e| field(e.url.as_ref()))?,
        "описание" => event.map(|e| field(e.notes.as_ref()))?,
        "участники" => event.map(|e| e.attendees.join(", "))?,
        other => {
            let offset = other.strip_prefix("дата")?;
            let sign = offset.chars().next()?;
            let days: u64 = offset.get(1..)?.parse().ok()?;
            let date = match sign {
                '+' => start.date().checked_add_days(Days::new(days)),
                '-' => start.date().checked_sub_days(Days::new(days)),
                _ => None,
            }?;
            date.format("%Y-%m-%d").to_string()
        }
    })
}

/// Содержимое задачи из встречи, если у доски нет шаблона по умолчанию.
///
/// Описание встречи идёт цитатой (`> `): так его строки не становятся чекбоксами со сроком.
pub fn event_body(event: &CalendarEvent) -> String {
    let mut out = String::new();
    out.push_str(&format!("- **Когда:** {}\n", when(event)));
    let mut field = |label: &str, value: &str| {
        let value = one_line(value);
        if !value.is_empty() {
            out.push_str(&format!("- **{label}:** {value}\n"));
        }
    };
    field("Где", event.location.as_deref().unwrap_or(""));
    field("Участники", &event.attendees.join(", "));
    field("Ссылка", event.url.as_deref().unwrap_or(""));

    let notes = event
        .notes
        .as_deref()
        .unwrap_or("")
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    if !notes.trim().is_empty() {
        out.push('\n');
        for line in notes.trim_end().lines() {
            if line.trim().is_empty() {
                out.push_str(">\n");
            } else {
                out.push_str(&format!("> {line}\n"));
            }
        }
    }
    out.push_str("\n## Повестка\n\n\n## Договорённости\n\n\n");
    let start = if event.all_day {
        event.start.date().format("%Y-%m-%d").to_string()
    } else {
        event.start.format("%Y-%m-%d %H:%M").to_string()
    };
    out.push_str(&format!(
        "- [ ] Подготовиться: {} @{start}\n",
        one_line(&event.title)
    ));
    out
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn when(event: &CalendarEvent) -> String {
    let day = |d: chrono::NaiveDate| d.format("%Y-%m-%d").to_string();
    let (start, end) = (event.start, event.end);
    if event.all_day {
        // Конец всех дневных событий нередко полночь следующего дня — это граница, не день.
        let last = if end > start && end.time() == chrono::NaiveTime::MIN {
            end.date().pred_opt().unwrap_or(end.date())
        } else {
            end.date()
        };
        return if last > start.date() {
            format!("{} – {}", day(start.date()), day(last))
        } else {
            day(start.date())
        };
    }
    if end <= start {
        start.format("%Y-%m-%d %H:%M").to_string()
    } else if end.date() == start.date() {
        format!(
            "{} – {}",
            start.format("%Y-%m-%d %H:%M"),
            end.format("%H:%M")
        )
    } else {
        format!(
            "{} – {}",
            start.format("%Y-%m-%d %H:%M"),
            end.format("%Y-%m-%d %H:%M")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checklist::parse;
    use chrono::NaiveDate;

    fn at(d: u32, h: u32, m: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, d)
            .unwrap()
            .and_hms_opt(h, m, 0)
            .unwrap()
    }
    fn ctx<'a>(event: Option<&'a CalendarEvent>) -> TemplateContext<'a> {
        TemplateContext {
            now: at(21, 9, 5),
            board: "Работа",
            title: "Отчёт",
            event,
        }
    }
    fn event() -> CalendarEvent {
        CalendarEvent {
            key: "k".into(),
            title: "Планёрка".into(),
            start: at(25, 15, 0),
            end: at(25, 16, 30),
            all_day: false,
            location: Some("Переговорка 2".into()),
            url: Some("https://meet.example/1".into()),
            notes: Some("Обсудить план\n- [ ] пункт @2026-12-30\n\nконец @2026-12-31".into()),
            attendees: vec!["Аня".into(), "bob@example.com".into()],
            calendar: "Работа".into(),
        }
    }

    #[test]
    fn basic_substitutions() {
        let c = ctx(None);
        assert_eq!(
            render("{{дата}} {{время}} {{доска}} {{название}}", &c),
            "2026-12-21 09:05 Работа Отчёт"
        );
        assert_eq!(
            render("{{дата+3}} {{дата-1}} {{ ДАТА + 10 }}", &c),
            "2026-12-24 2026-12-20 2026-12-31"
        );
        assert_eq!(render("{{ Доска }}", &c), "Работа");
    }

    #[test]
    fn unknown_and_broken_stay() {
        let c = ctx(None);
        assert_eq!(
            render("{{неизвестно}} {{дата+x}} {{дата*2}} {{", &c),
            "{{неизвестно}} {{дата+x}} {{дата*2}} {{"
        );
        assert_eq!(render("{{ {{дата}} }}", &c), "{{ 2026-12-21 }}");
        assert_eq!(render("{{место}} {{ссылка}}|", &c), "{{место}} {{ссылка}}|");
        assert_eq!(render("}} {дата} {{}}", &c), "}} {дата} {{}}");
        assert_eq!(
            render("{{дата+99999999999999999999}}", &c),
            "{{дата+99999999999999999999}}"
        );
    }

    #[test]
    fn date_makes_a_due() {
        let body = render("- [ ] Позвонить @{{дата+1}} 10:00", &ctx(None));
        assert_eq!(
            parse(&body)[0].due,
            Some("2026-12-22 10:00".parse().unwrap())
        );
    }

    #[test]
    fn event_fields() {
        let e = event();
        let c = ctx(Some(&e));
        assert_eq!(
            render("{{дата}} {{время}} {{место}} {{участники}} {{ссылка}}", &c),
            "2026-12-25 15:00 Переговорка 2 Аня, bob@example.com https://meet.example/1"
        );
        let mut bare = event();
        bare.location = None;
        bare.notes = None;
        bare.attendees.clear();
        assert_eq!(
            render(
                "[{{место}}][{{участники}}][{{описание}}]",
                &ctx(Some(&bare))
            ),
            "[][][]"
        );
        bare.all_day = true;
        assert_eq!(render("[{{время}}]", &ctx(Some(&bare))), "[]");
    }

    #[test]
    fn values_are_not_expanded_again() {
        let mut e = event();
        e.title = "{{название}} {{дата}}".into();
        e.notes = Some("{{доска}}".into());
        let c = TemplateContext {
            title: "{{доска}}",
            ..ctx(Some(&e))
        };
        assert_eq!(
            render("{{название}}|{{описание}}", &c),
            "{{доска}}|{{доска}}"
        );
    }

    #[test]
    fn event_body_layout() {
        let body = event_body(&event());
        assert!(body.starts_with("- **Когда:** 2026-12-25 15:00 – 16:30\n"));
        assert!(body.contains("- **Где:** Переговорка 2\n"));
        assert!(body.contains("- **Участники:** Аня, bob@example.com\n"));
        assert!(body.contains("- **Ссылка:** https://meet.example/1\n"));
        assert!(body.contains("## Повестка"));
        assert!(body.contains("## Договорённости"));
        assert!(
            body.contains("> Обсудить план\n> - [ ] пункт @2026-12-30\n>\n> конец @2026-12-31\n")
        );
        // Единственный чекбокс — «Подготовиться».
        let items = parse(&body);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].text, "Подготовиться: Планёрка");
        assert_eq!(items[0].due, Some("2026-12-25 15:00".parse().unwrap()));
        assert!(body.ends_with('\n'));
    }

    #[test]
    fn event_body_skips_empty_fields_and_handles_all_day() {
        let mut e = event();
        e.location = Some("  ".into());
        e.url = None;
        e.attendees.clear();
        e.notes = Some("  \n".into());
        e.all_day = true;
        e.start = at(25, 0, 0);
        e.end = at(26, 0, 0);
        e.title = "Отпуск\n@2026-01-01".into();
        let body = event_body(&e);
        assert!(body.starts_with("- **Когда:** 2026-12-25\n\n## Повестка"));
        assert!(!body.contains("Где") && !body.contains("Ссылка") && !body.contains("Участники"));
        assert!(!body.contains('>'));
        let items = parse(&body);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].due, Some("2026-12-25".parse().unwrap()));
        assert!(body.contains("- [ ] Подготовиться: Отпуск @2026-01-01 @2026-12-25\n"));
        e.end = at(27, 0, 0);
        assert!(event_body(&e).starts_with("- **Когда:** 2026-12-25 – 2026-12-26\n"));
    }

    #[test]
    fn event_body_multi_day() {
        let mut e = event();
        e.end = at(26, 10, 0);
        assert!(event_body(&e).starts_with("- **Когда:** 2026-12-25 15:00 – 2026-12-26 10:00\n"));
    }
}
