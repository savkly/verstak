//! Срок чекбокса и разбор дат на русском.

use std::cmp::Ordering;

use chrono::{Datelike, Days, Months, NaiveDate, NaiveTime, Weekday};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{Error, Result};

/// Срок: день и необязательное время. Запись — `2026-12-25` или `2026-12-25 15:00`.
///
/// Порядок: в пределах дня срок без времени идёт после сроков со временем.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Due {
    /// День.
    pub date: NaiveDate,
    /// Время с точностью до минуты.
    pub time: Option<NaiveTime>,
}

impl std::fmt::Display for Due {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.date.format("%Y-%m-%d"))?;
        match self.time {
            Some(time) => write!(f, " {}", time.format("%H:%M")),
            None => Ok(()),
        }
    }
}

impl std::str::FromStr for Due {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        parse_iso(s).ok_or_else(|| {
            Error::Invalid(format!(
                "«{s}» не похоже на срок: напишите 2026-12-25 или 2026-12-25 15:00"
            ))
        })
    }
}

impl Ord for Due {
    fn cmp(&self, other: &Self) -> Ordering {
        let key = |due: &Self| (due.date, due.time.is_none(), due.time);
        key(self).cmp(&key(other))
    }
}

impl PartialOrd for Due {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Serialize for Due {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Due {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// Разбирает срок, написанный человеком; вся строка должна быть сроком.
///
/// Понимает ISO, `сегодня`, `завтра`, `послезавтра`, `вчера`, `позавчера`, дни недели (`пт`, `в пятницу` — ближайшая
/// будущая), `25.12`, `25.12.2026`, `25 декабря`, `через 3 дня`, `через неделю`, и время после
/// даты: `15:00`, `в 15:00`, `в 15`. Дата без года — ближайшая не прошедшая. Только время — сегодня.
pub fn parse_human(input: &str, today: NaiveDate) -> Option<Due> {
    let lowered = input
        .trim()
        .to_lowercase()
        .replace('ё', "е")
        .replace(',', " ");
    let norm = lowered.trim_start_matches('@');
    if let Ok(due) = input.trim().trim_start_matches('@').parse::<Due>() {
        return Some(due);
    }
    let mut tokens: Vec<&str> = norm.split_whitespace().collect();
    let time = take_time(&mut tokens)?;
    if tokens.is_empty() {
        return time.map(|time| Due {
            date: today,
            time: Some(time),
        });
    }
    let date = parse_date(&tokens, today)?;
    Some(Due { date, time })
}

/// Строгий разбор `ГГГГ-ММ-ДД` и `ГГГГ-ММ-ДД ЧЧ:ММ` (между ними пробел или `T`).
fn parse_iso(s: &str) -> Option<Due> {
    let date = parse_iso_date(s.get(..10)?)?;
    let rest = s.get(10..)?;
    if rest.is_empty() {
        return Some(Due { date, time: None });
    }
    let time = rest.strip_prefix([' ', 'T'])?;
    if time.len() != 5 {
        return None;
    }
    let (h, m) = time.split_once(':')?;
    if h.len() != 2 {
        return None;
    }
    Some(Due {
        date,
        time: Some(hm(h, m)?),
    })
}

fn parse_iso_date(s: &str) -> Option<NaiveDate> {
    let mut parts = s.split('-');
    let (y, m, d) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || y.len() != 4 || m.len() != 2 || d.len() != 2 {
        return None;
    }
    NaiveDate::from_ymd_opt(number(y)?.try_into().ok()?, number(m)?, number(d)?)
}

/// Число из одних цифр (без знака и пробелов).
fn number(s: &str) -> Option<u32> {
    if s.is_empty() || s.len() > 9 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

fn hm(h: &str, m: &str) -> Option<NaiveTime> {
    if m.len() != 2 || h.len() > 2 {
        return None;
    }
    NaiveTime::from_hms_opt(number(h)?, number(m)?, 0)
}

/// Снимает время с хвоста. Внешний `None` — время написано, но неверно; внутренний — времени нет.
fn take_time(tokens: &mut Vec<&str>) -> Option<Option<NaiveTime>> {
    let Some(&last) = tokens.last() else {
        return Some(None);
    };
    if let Some((h, m)) = last.split_once(':') {
        let time = hm(h, m)?;
        tokens.pop();
        if tokens.last() == Some(&"в") {
            tokens.pop();
        }
        return Some(Some(time));
    }
    let len = tokens.len();
    let hour = number(last).filter(|_| last.len() <= 2);
    if let (true, Some(h)) = (len >= 2 && tokens.get(len - 2) == Some(&"в"), hour) {
        let time = NaiveTime::from_hms_opt(h, 0, 0)?;
        tokens.truncate(len - 2);
        return Some(Some(time));
    }
    Some(None)
}

fn parse_date(tokens: &[&str], today: NaiveDate) -> Option<NaiveDate> {
    match tokens {
        ["через", rest @ ..] => relative(rest, today),
        [one] => single(one, today),
        [prep, day] if matches!(*prep, "в" | "во") => weekday(day, today),
        [day, month] => day_month(day, month, None, today),
        [day, month, year] => {
            let year = year.trim_end_matches('.').trim_end_matches('г');
            day_month(day, month, Some(year), today)
        }
        _ => None,
    }
}

fn single(word: &str, today: NaiveDate) -> Option<NaiveDate> {
    match word {
        "сегодня" => Some(today),
        "завтра" => today.checked_add_days(Days::new(1)),
        "послезавтра" => today.checked_add_days(Days::new(2)),
        "вчера" => today.checked_sub_days(Days::new(1)),
        "позавчера" => today.checked_sub_days(Days::new(2)),
        _ => weekday(word, today)
            .or_else(|| parse_iso_date(word))
            .or_else(|| dotted(word.strip_suffix('.').unwrap_or(word), today)),
    }
}

/// Ближайший будущий день недели; если сегодня он же — через неделю.
fn weekday(word: &str, today: NaiveDate) -> Option<NaiveDate> {
    let target = match word.trim_end_matches('.') {
        "пн" | "понедельник" => Weekday::Mon,
        "вт" | "вторник" => Weekday::Tue,
        "ср" | "среда" | "среду" => Weekday::Wed,
        "чт" | "четверг" => Weekday::Thu,
        "пт" | "пятница" | "пятницу" => Weekday::Fri,
        "сб" | "суббота" | "субботу" => Weekday::Sat,
        "вс" | "воскресенье" => Weekday::Sun,
        _ => return None,
    };
    let from = today.weekday().num_days_from_monday();
    let to = target.num_days_from_monday();
    let ahead = match (to + 7 - from) % 7 {
        0 => 7,
        n => n,
    };
    today.checked_add_days(Days::new(u64::from(ahead)))
}

/// `25.12`, `25.12.2026`, `25.12.26`.
fn dotted(word: &str, today: NaiveDate) -> Option<NaiveDate> {
    let mut parts = word.split('.');
    let (d, m) = (parts.next()?, parts.next()?);
    let year = parts.next();
    if parts.next().is_some() || d.len() > 2 || m.len() > 2 {
        return None;
    }
    let (day, month) = (number(d)?, number(m)?);
    match year {
        None => nearest(month, day, today),
        Some(y) if y.len() == 4 => NaiveDate::from_ymd_opt(number(y)?.try_into().ok()?, month, day),
        Some(y) if y.len() == 2 => {
            NaiveDate::from_ymd_opt(2000 + i32::try_from(number(y)?).ok()?, month, day)
        }
        Some(_) => None,
    }
}

fn day_month(day: &str, month: &str, year: Option<&str>, today: NaiveDate) -> Option<NaiveDate> {
    if day.len() > 2 {
        return None;
    }
    let (day, month) = (number(day)?, month_number(month.trim_end_matches('.'))?);
    match year {
        None => nearest(month, day, today),
        Some(y) if y.len() == 4 => NaiveDate::from_ymd_opt(number(y)?.try_into().ok()?, month, day),
        Some(_) => None,
    }
}

/// Ближайшая не прошедшая дата с таким днём и месяцем (29 февраля ждёт високосного года).
fn nearest(month: u32, day: u32, today: NaiveDate) -> Option<NaiveDate> {
    (today.year()..today.year() + 9)
        .filter_map(|year| NaiveDate::from_ymd_opt(year, month, day))
        .find(|date| *date >= today)
}

fn month_number(word: &str) -> Option<u32> {
    Some(match word {
        "января" | "янв" | "январь" => 1,
        "февраля" | "фев" | "февр" | "февраль" => 2,
        "марта" | "мар" | "март" => 3,
        "апреля" | "апр" | "апрель" => 4,
        "мая" | "май" => 5,
        "июня" | "июн" | "июнь" => 6,
        "июля" | "июл" | "июль" => 7,
        "августа" | "авг" | "август" => 8,
        "сентября" | "сен" | "сент" | "сентябрь" => 9,
        "октября" | "окт" | "октябрь" => 10,
        "ноября" | "ноя" | "нояб" | "ноябрь" => 11,
        "декабря" | "дек" | "декабрь" => 12,
        _ => return None,
    })
}

/// `через неделю`, `через 3 дня`, `через месяц`.
fn relative(rest: &[&str], today: NaiveDate) -> Option<NaiveDate> {
    let (count, unit) = match rest {
        [unit] => (1, *unit),
        [count, unit] => (number(count)?, *unit),
        _ => return None,
    };
    let days = |n: u32| today.checked_add_days(Days::new(u64::from(n)));
    let months = |n: u32| today.checked_add_months(Months::new(n));
    match unit {
        "день" | "дня" | "дней" => days(count),
        "неделю" | "недели" | "недель" => days(count.checked_mul(7)?),
        "месяц" | "месяца" | "месяцев" => months(count),
        "год" | "года" | "лет" => months(count.checked_mul(12)?),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }
    fn due(y: i32, m: u32, day: u32, t: Option<(u32, u32)>) -> Due {
        Due {
            date: d(y, m, day),
            time: t.map(|(h, mi)| NaiveTime::from_hms_opt(h, mi, 0).unwrap()),
        }
    }
    /// Понедельник 2026-12-21.
    fn today() -> NaiveDate {
        d(2026, 12, 21)
    }
    fn p(s: &str) -> Option<Due> {
        parse_human(s, today())
    }

    #[test]
    fn iso_roundtrip() {
        for s in ["2026-12-25", "2026-12-25 15:00", "2026-01-05 00:00"] {
            assert_eq!(s.parse::<Due>().unwrap().to_string(), s);
        }
        assert_eq!(
            "2026-12-25T09:05".parse::<Due>().unwrap(),
            due(2026, 12, 25, Some((9, 5)))
        );
    }

    #[test]
    fn iso_rejects_loose_forms_with_example() {
        for s in [
            "",
            "2026-1-5",
            "2026-02-30",
            "2026-12-25 25:00",
            "2026-12-25 9:00",
            "2026-12-25  15:00",
            " 2026-12-25",
            "2026-12-25 ",
            "26-12-25",
            "2026-12-25 15:00:00",
            "завтра",
            "+026-12-25",
        ] {
            match s.parse::<Due>() {
                Err(Error::Invalid(msg)) => assert!(msg.contains("2026-12-25 15:00"), "{s}"),
                other => panic!("{s:?} -> {other:?}"),
            }
        }
    }

    #[test]
    fn ordering_puts_all_day_last() {
        assert!(due(2026, 12, 25, Some((23, 0))) < due(2026, 12, 25, None));
        assert!(due(2026, 12, 25, None) < due(2026, 12, 26, Some((1, 0))));
    }

    #[test]
    fn words() {
        assert_eq!(p("сегодня"), Some(due(2026, 12, 21, None)));
        assert_eq!(p("завтра"), Some(due(2026, 12, 22, None)));
        assert_eq!(p("послезавтра"), Some(due(2026, 12, 23, None)));
        assert_eq!(p("вчера"), Some(due(2026, 12, 20, None)));
        assert_eq!(p("позавчера"), Some(due(2026, 12, 19, None)));
        assert_eq!(p("  @ЗАВТРА   "), Some(due(2026, 12, 22, None)));
    }

    #[test]
    fn times() {
        assert_eq!(p("завтра 15:00"), Some(due(2026, 12, 22, Some((15, 0)))));
        assert_eq!(p("завтра в 15:00"), Some(due(2026, 12, 22, Some((15, 0)))));
        assert_eq!(p("завтра в 9"), Some(due(2026, 12, 22, Some((9, 0)))));
        assert_eq!(p("9:05"), Some(due(2026, 12, 21, Some((9, 5)))));
        assert_eq!(p("в 9"), Some(due(2026, 12, 21, Some((9, 0)))));
        assert_eq!(
            p("25 декабря в 15:00"),
            Some(due(2026, 12, 25, Some((15, 0))))
        );
        assert_eq!(p("25.12 15:00"), Some(due(2026, 12, 25, Some((15, 0)))));
        assert_eq!(
            p("2026-12-25T10:30"),
            Some(due(2026, 12, 25, Some((10, 30))))
        );
        assert_eq!(p("завтра 25:00"), None);
        assert_eq!(p("завтра в 24"), None);
        assert_eq!(p("завтра 10:5"), None);
    }

    #[test]
    fn dotted_is_date_not_time() {
        assert_eq!(p("09.30"), None);
        assert_eq!(p("9.3"), Some(due(2027, 3, 9, None)));
        assert_eq!(p("25.12"), Some(due(2026, 12, 25, None)));
        assert_eq!(p("21.12"), Some(due(2026, 12, 21, None)));
        assert_eq!(p("20.12"), Some(due(2027, 12, 20, None)));
        assert_eq!(p("25.12.2027"), Some(due(2027, 12, 25, None)));
        assert_eq!(p("21.12."), Some(due(2026, 12, 21, None)));
        assert_eq!(p("25.12.2027."), Some(due(2027, 12, 25, None)));
        assert_eq!(p("21.12. 15:00"), Some(due(2026, 12, 21, Some((15, 0)))));
        assert_eq!(p("."), None);
    }

    #[test]
    fn weekdays() {
        assert_eq!(p("пт"), Some(due(2026, 12, 25, None)));
        assert_eq!(p("в пятницу"), Some(due(2026, 12, 25, None)));
        assert_eq!(p("Понедельник"), Some(due(2026, 12, 28, None)));
        assert_eq!(p("в среду 10:00"), Some(due(2026, 12, 23, Some((10, 0)))));
        let friday = d(2026, 12, 25);
        assert_eq!(
            parse_human("в пятницу", friday),
            Some(due(2027, 1, 1, None))
        );
    }

    #[test]
    fn month_names() {
        assert_eq!(p("25 дек"), Some(due(2026, 12, 25, None)));
        assert_eq!(p("25 дек."), Some(due(2026, 12, 25, None)));
        assert_eq!(p("1 января"), Some(due(2027, 1, 1, None)));
        assert_eq!(p("25 декабря 2027"), Some(due(2027, 12, 25, None)));
        assert_eq!(p("5 Мая"), Some(due(2027, 5, 5, None)));
        assert_eq!(p("29 февраля"), Some(due(2028, 2, 29, None)));
    }

    #[test]
    fn impossible_dates() {
        assert_eq!(p("31.02"), None);
        assert_eq!(p("31 февраля"), None);
        assert_eq!(p("30.02.2028"), None);
        assert_eq!(p("0.1"), None);
    }

    #[test]
    fn relative_dates() {
        assert_eq!(p("через 3 дня"), Some(due(2026, 12, 24, None)));
        assert_eq!(p("через день"), Some(due(2026, 12, 22, None)));
        assert_eq!(p("через неделю"), Some(due(2026, 12, 28, None)));
        assert_eq!(p("через 2 недели"), Some(due(2027, 1, 4, None)));
        assert_eq!(p("через месяц"), Some(due(2027, 1, 21, None)));
        assert_eq!(
            p("через 2 месяца в 10:00"),
            Some(due(2027, 2, 21, Some((10, 0))))
        );
        assert_eq!(p("через 99999999999 дней"), None);
        assert_eq!(p("через 999999999 недель"), None);
    }

    #[test]
    fn yo_and_spaces() {
        assert_eq!(p("  в   пятницу   "), Some(due(2026, 12, 25, None)));
    }

    #[test]
    fn garbage_never_panics() {
        for s in [
            "",
            " ",
            "@",
            "в",
            "через",
            "через через",
            "абракадабра",
            "🙂",
            "ё",
            "в в в",
            ":",
            "::",
            "1:",
            ":1",
            "-1",
            "2026-12-25 25",
            "25 дек 99999999999",
            "через -1 день",
            "\u{0}",
            "в 99999999999999",
            "99999.99999",
            "а:б",
        ] {
            // Важно лишь отсутствие паники.
            let _ = p(s);
        }
        assert_eq!(p(""), None);
        assert_eq!(p("абракадабра"), None);
        assert_eq!(p("через"), None);
    }
}
