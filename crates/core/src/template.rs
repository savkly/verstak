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
            Some(Value::Inline(value)) => out.push_str(&escape_inline(&value, at_line_start(&out))),
            Some(Value::Block(value)) => {
                push_block(&mut out, &value, after[close + 2..].chars().next())
            }
            Some(Value::Plain(value)) => out.push_str(&value),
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

fn substitute(inner: &str, context: &TemplateContext<'_>) -> Option<Value> {
    let key: String = inner
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_lowercase()
        .replace('ё', "е");
    let event = context.event;
    let start = event.map_or(context.now, |e| e.start);
    let field = |value: Option<&String>| value.cloned().unwrap_or_default();
    // Поля встречи приходят снаружи: однострочные не должны ломать строку, описание — цитата.
    let inline = |text: String| Some(Value::Inline(text));
    if let Some(e) = event {
        match key.as_str() {
            "место" => return inline(field(e.location.as_ref())),
            "ссылка" => return inline(field(e.url.as_ref())),
            "описание" => return Some(Value::Block(field(e.notes.as_ref()))),
            "участники" => return inline(e.attendees.join(", ")),
            _ => {}
        }
    }
    let plain = |text: String| Some(Value::Plain(text));
    match key.as_str() {
        "дата" => plain(start.date().format("%Y-%m-%d").to_string()),
        "время" if event.is_some_and(|e| e.all_day) => plain(String::new()),
        "время" => plain(start.format("%H:%M").to_string()),
        "доска" => inline(context.board.to_string()),
        "название" => inline(context.title.to_string()),
        other => {
            let offset = other.strip_prefix("дата")?;
            let sign = offset.chars().next()?;
            let days: u64 = offset.get(1..)?.parse().ok()?;
            let date = match sign {
                '+' => start.date().checked_add_days(Days::new(days)),
                '-' => start.date().checked_sub_days(Days::new(days)),
                _ => None,
            }?;
            plain(date.format("%Y-%m-%d").to_string())
        }
    }
}

/// Подставляемое значение и то, как его обезопасить.
enum Value {
    /// Наше собственное: дата и время.
    Plain(String),
    /// Однострочное чужое поле.
    Inline(String),
    /// Многострочное чужое поле: цитата.
    Block(String),
}

fn at_line_start(out: &str) -> bool {
    out.is_empty() || out.ends_with('\n')
}

/// Однострочное чужое значение: одна строка, без чекбоксов, ограждений и сроков.
fn escape_inline(value: &str, line_start: bool) -> String {
    let flat = one_line(value);
    let mut out = String::with_capacity(flat.len() + 2);
    let mut prev_blank = true;
    for ch in flat.chars() {
        // `@` в начале слова мог бы стать сроком чекбокса.
        if ch == '@' && prev_blank {
            out.push('\\');
        }
        prev_blank = ch.is_whitespace();
        out.push(ch);
    }
    if line_start {
        let digits = out.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 && matches!(out.as_bytes().get(digits), Some(b'.' | b')')) {
            out.insert(digits, '\\');
        } else if out.starts_with(['-', '*', '+', '#', '>', '`', '~', '=', '|', '[']) {
            out.insert(0, '\\');
        }
    }
    out
}

/// Вставляет многострочное значение цитатой на отдельных строках.
fn push_block(out: &mut String, value: &str, next: Option<char>) {
    let quoted = quote(value);
    if quoted.is_empty() {
        return;
    }
    if !at_line_start(out) {
        out.push('\n');
    }
    out.push_str(&quoted);
    if next.is_some_and(|c| c != '\n' && c != '\r') {
        out.push('\n');
    }
}

/// Каждая строка текста — цитата `> `: так внешний текст не становится чекбоксом, сроком или
/// блоком кода. Заканчивается переводом строки; пустой текст даёт пустую строку.
pub(crate) fn quote(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    if text.trim().is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for line in text.trim_end().lines() {
        if line.trim().is_empty() {
            out.push_str(">\n");
        } else {
            out.push_str(&format!("> {line}\n"));
        }
    }
    out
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

    let quoted = quote(event.notes.as_deref().unwrap_or(""));
    if !quoted.is_empty() {
        out.push('\n');
        out.push_str(&quoted);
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
            "{{доска}}|\n> {{доска}}\n"
        );
    }

    #[test]
    fn description_is_quoted_everywhere() {
        let mut e = event();
        e.notes = Some("- [ ] задача @2026-12-30\n```\nкод\r\n\nконец @завтра".into());
        let c = ctx(Some(&e));
        let at_start = render("{{описание}}", &c);
        assert_eq!(
            at_start,
            "> - [ ] задача @2026-12-30\n> ```\n> код\n>\n> конец @завтра\n"
        );
        assert!(parse(&at_start).is_empty());
        let mid = render("Описание: {{описание}} и всё\n- [ ] своя @2026-12-31", &c);
        assert!(mid.starts_with("Описание: \n> - [ ] задача"), "{mid}");
        // Незакрытое ограждение внутри цитаты не съедает чекбоксы шаблона.
        let items = parse(&mid);
        assert_eq!(items.len(), 1, "{mid}");
        assert_eq!(items[0].text, "своя");
        e.notes = None;
        assert_eq!(render("[{{описание}}]", &ctx(Some(&e))), "[]");
    }

    #[test]
    fn single_line_fields_cannot_make_checkboxes_or_dues() {
        let mut e = event();
        e.location = Some("- [ ] x\nвторая @2026-12-30".into());
        e.url = Some("```\nurl".into());
        e.attendees = vec!["@завтра".into(), "1. a".into()];
        let c = TemplateContext {
            title: "- [ ] t",
            ..ctx(Some(&e))
        };
        let out = render(
            "{{место}}\n{{ссылка}}\n{{участники}}\n{{название}}\n- [ ] ехать: {{место}}",
            &c,
        );
        assert_eq!(out.lines().count(), 5, "{out}");
        let items = parse(&out);
        assert_eq!(items.len(), 1, "{out}");
        assert_eq!(items[0].due, None, "{out}");
        assert!(items[0].text.contains("\\@2026-12-30"), "{out}");
        assert!(out.contains("\\@завтра"), "{out}");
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
