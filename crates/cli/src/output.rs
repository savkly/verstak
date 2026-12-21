//! Вывод: цвет, склонения, выравнивание по символам, подписи сроков, запись в stdout.

use std::io::{self, Write};

use chrono::{Datelike, NaiveDate, NaiveDateTime};
use serde::Serialize;
use verstak_core::Due;

use crate::error::Res;

/// Раскраска. Без цвета возвращает текст как есть.
#[derive(Debug, Clone, Copy)]
pub struct Style {
    color: bool,
}

impl Style {
    /// Стиль с цветом или без.
    pub fn new(color: bool) -> Self {
        Self { color }
    }

    fn paint(self, code: &str, text: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }

    /// Жирный.
    pub fn bold(self, text: &str) -> String {
        self.paint("1", text)
    }

    /// Приглушённый.
    pub fn dim(self, text: &str) -> String {
        self.paint("2", text)
    }

    /// Красный: просрочено.
    pub fn red(self, text: &str) -> String {
        self.paint("31", text)
    }

    /// Зелёный: выполнено.
    pub fn green(self, text: &str) -> String {
        self.paint("32", text)
    }

    /// Жёлтый: сегодня.
    pub fn yellow(self, text: &str) -> String {
        self.paint("33", text)
    }
}

/// Цвет нужен, если вывод — терминал и `NO_COLOR` не задана (или пуста).
pub fn color_enabled(stdout_is_terminal: bool, no_color: Option<&std::ffi::OsStr>) -> bool {
    stdout_is_terminal && no_color.is_none_or(|value| value.is_empty())
}

/// Три формы существительного: «1 задача», «2 задачи», «5 задач».
#[derive(Debug, Clone, Copy)]
pub struct Forms(pub &'static str, pub &'static str, pub &'static str);

/// Задачи.
pub const TASKS: Forms = Forms("задача", "задачи", "задач");
/// Пункты (чекбоксы).
pub const ITEMS: Forms = Forms("пункт", "пункта", "пунктов");
/// Дни.
pub const DAYS: Forms = Forms("день", "дня", "дней");
/// Встречи.
pub const EVENTS: Forms = Forms("встреча", "встречи", "встреч");
/// Шаблоны.
pub const TEMPLATES: Forms = Forms("шаблон", "шаблона", "шаблонов");
/// Результаты поиска.
pub const RESULTS: Forms = Forms("результат", "результата", "результатов");

/// Выбирает форму по числу.
pub fn plural(n: i64, forms: Forms) -> &'static str {
    let n = n.unsigned_abs();
    match (n % 10, n % 100) {
        (_, 11..=14) => forms.2,
        (1, _) => forms.0,
        (2..=4, _) => forms.1,
        _ => forms.2,
    }
}

/// «5 задач».
pub fn count(n: i64, forms: Forms) -> String {
    format!("{n} {}", plural(n, forms))
}

/// Ширина в символах без управляющих последовательностей цвета.
pub fn width(text: &str) -> usize {
    let mut chars = text.chars();
    let mut total = 0;
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            // Пропускаем `ESC [ ... m`.
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            total += 1;
        }
    }
    total
}

/// Дополняет пробелами справа до `target` символов.
pub fn pad_right(text: &str, target: usize) -> String {
    let current = width(text);
    let mut padded = text.to_string();
    padded.extend(std::iter::repeat_n(' ', target.saturating_sub(current)));
    padded
}

/// Обрезает до `max` символов, заменяя хвост на «…».
pub fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(max.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

/// Таблица: колонки выровнены по числу символов, последняя не дополняется.
pub fn table(rows: &[Vec<String>], indent: usize) -> Vec<String> {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..columns)
        .map(|i| {
            rows.iter()
                .filter_map(|row| row.get(i))
                .map(|cell| width(cell))
                .max()
                .unwrap_or(0)
        })
        .collect();
    rows.iter()
        .map(|row| {
            let mut line = " ".repeat(indent);
            for (i, cell) in row.iter().enumerate() {
                if i + 1 == row.len() {
                    line.push_str(cell);
                } else {
                    line.push_str(&pad_right(cell, widths[i] + 2));
                }
            }
            line.trim_end().to_string()
        })
        .collect()
}

const MONTHS_GENITIVE: [&str; 12] = [
    "января",
    "февраля",
    "марта",
    "апреля",
    "мая",
    "июня",
    "июля",
    "августа",
    "сентября",
    "октября",
    "ноября",
    "декабря",
];

const WEEKDAYS_SHORT: [&str; 7] = ["пн", "вт", "ср", "чт", "пт", "сб", "вс"];

/// Короткий день недели: «пт».
pub fn weekday_short(date: NaiveDate) -> &'static str {
    WEEKDAYS_SHORT[date.weekday().num_days_from_monday() as usize % 7]
}

/// «25 декабря».
pub fn day_month(date: NaiveDate) -> String {
    let month = MONTHS_GENITIVE[date.month0() as usize % 12];
    format!("{} {month}", date.day())
}

/// Заголовок дня: «Сегодня, 21 декабря», «Завтра, 22 декабря», «пт, 25 декабря».
pub fn day_heading(date: NaiveDate, today: NaiveDate) -> String {
    let prefix = match (date - today).num_days() {
        0 => "Сегодня".to_string(),
        1 => "Завтра".to_string(),
        _ => weekday_short(date).to_string(),
    };
    let mut text = format!("{prefix}, {}", day_month(date));
    if date.year() != today.year() {
        text.push_str(&format!(" {}", date.year()));
    }
    text
}

/// Короткая подпись срока: «сегодня 15:00», «завтра», «25.12 09:30», «01.02.2027».
pub fn due_label(due: &Due, today: NaiveDate) -> String {
    let day = match (due.date - today).num_days() {
        0 => "сегодня".to_string(),
        1 => "завтра".to_string(),
        -1 => "вчера".to_string(),
        _ if due.date.year() == today.year() => due.date.format("%d.%m").to_string(),
        _ => due.date.format("%d.%m.%Y").to_string(),
    };
    match due.time {
        Some(time) => format!("{day} {}", time.format("%H:%M")),
        None => day,
    }
}

/// Просрочен ли срок: со временем — по минуте, без времени — по дню.
pub fn is_overdue(due: &Due, now: NaiveDateTime) -> bool {
    match due.time {
        Some(time) => due.date.and_time(time) < now,
        None => due.date < now.date(),
    }
}

/// Подпись срока с цветом и пометкой `!` у просроченного.
pub fn due_styled(style: Style, due: &Due, now: NaiveDateTime) -> String {
    let label = due_label(due, now.date());
    if is_overdue(due, now) {
        style.red(&format!("! {label}"))
    } else if due.date == now.date() {
        style.yellow(&label)
    } else {
        label
    }
}

/// Буфер вывода. Печатается один раз в конце, чтобы закрытый pipe не вызывал панику.
#[derive(Debug)]
pub struct Out {
    /// Нужен ли JSON вместо текста.
    pub json: bool,
    /// Стиль человекочитаемого вывода.
    pub style: Style,
    buf: String,
}

impl Out {
    /// Пустой буфер.
    pub fn new(json: bool, style: Style) -> Self {
        Self {
            json,
            style,
            buf: String::new(),
        }
    }

    /// Строка текста.
    pub fn line(&mut self, text: impl AsRef<str>) {
        self.buf.push_str(text.as_ref());
        self.buf.push('\n');
    }

    /// Пустая строка.
    pub fn blank(&mut self) {
        self.buf.push('\n');
    }

    /// Несколько строк.
    pub fn lines(&mut self, lines: impl IntoIterator<Item = String>) {
        for line in lines {
            self.line(line);
        }
    }

    /// Значение в JSON.
    pub fn json<T: Serialize + ?Sized>(&mut self, value: &T) -> Res<()> {
        self.line(serde_json::to_string_pretty(value)?);
        Ok(())
    }

    /// Пока ничего не напечатано.
    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    /// Печатает накопленное в stdout. Закрытый канал (`| head`) — не ошибка.
    pub fn flush(&mut self) -> io::Result<()> {
        let mut stdout = io::stdout().lock();
        let result = stdout
            .write_all(self.buf.as_bytes())
            .and_then(|()| stdout.flush());
        self.buf.clear();
        match result {
            Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn plural_forms_follow_russian_rules() {
        let cases = [
            (0, "задач"),
            (1, "задача"),
            (2, "задачи"),
            (4, "задачи"),
            (5, "задач"),
            (11, "задач"),
            (12, "задач"),
            (14, "задач"),
            (21, "задача"),
            (22, "задачи"),
            (25, "задач"),
            (101, "задача"),
            (111, "задач"),
            (112, "задач"),
        ];
        for (n, expected) in cases {
            assert_eq!(plural(n, TASKS), expected, "n = {n}");
        }
        assert_eq!(count(3, DAYS), "3 дня");
        assert_eq!(count(1, ITEMS), "1 пункт");
    }

    #[test]
    fn width_counts_chars_not_bytes_and_skips_color() {
        assert_eq!(width("Идеи"), 4);
        assert_eq!(width("\x1b[31mИдеи\x1b[0m"), 4);
        assert_eq!(pad_right("Да", 5), "Да   ");
    }

    #[test]
    fn table_aligns_cyrillic_by_characters() {
        let rows = vec![
            vec!["1".into(), "Работа".into(), "5 задач".into()],
            vec!["12".into(), "Дом".into(), "1 задача".into()],
        ];
        let lines = table(&rows, 0);
        assert_eq!(lines[0], "1   Работа  5 задач");
        assert_eq!(lines[1], "12  Дом     1 задача");
    }

    #[test]
    fn truncate_keeps_whole_chars() {
        assert_eq!(truncate("Привет, мир", 20), "Привет, мир");
        assert_eq!(truncate("Привет, мир", 6), "Приве…");
    }

    #[test]
    fn color_only_on_terminal_without_no_color() {
        use std::ffi::OsStr;
        assert!(color_enabled(true, None));
        assert!(color_enabled(true, Some(OsStr::new(""))));
        assert!(!color_enabled(true, Some(OsStr::new("1"))));
        assert!(!color_enabled(false, None));
    }

    #[test]
    fn due_labels_are_relative_near_today() {
        let today = day(2026, 12, 21);
        let due = |date, time: Option<&str>| Due {
            date,
            time: time.map(|t| chrono::NaiveTime::parse_from_str(t, "%H:%M").unwrap()),
        };
        assert_eq!(
            due_label(&due(today, Some("15:00")), today),
            "сегодня 15:00"
        );
        assert_eq!(due_label(&due(day(2026, 12, 22), None), today), "завтра");
        assert_eq!(due_label(&due(day(2026, 12, 20), None), today), "вчера");
        assert_eq!(due_label(&due(day(2026, 12, 25), None), today), "25.12");
        assert_eq!(due_label(&due(day(2027, 1, 5), None), today), "05.01.2027");
    }

    #[test]
    fn overdue_uses_time_when_present() {
        let now = day(2026, 12, 21).and_hms_opt(12, 0, 0).unwrap();
        let at = |h: u32| Due {
            date: now.date(),
            time: chrono::NaiveTime::from_hms_opt(h, 0, 0),
        };
        assert!(is_overdue(&at(9), now));
        assert!(!is_overdue(&at(15), now));
        let whole_day = Due {
            date: now.date(),
            time: None,
        };
        assert!(!is_overdue(&whole_day, now));
    }

    #[test]
    fn day_heading_names_today_and_tomorrow() {
        let today = day(2026, 12, 21);
        assert_eq!(day_heading(today, today), "Сегодня, 21 декабря");
        assert_eq!(day_heading(day(2026, 12, 22), today), "Завтра, 22 декабря");
        assert_eq!(day_heading(day(2026, 12, 25), today), "пт, 25 декабря");
    }
}
