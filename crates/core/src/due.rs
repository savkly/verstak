//! Срок чекбокса и разбор дат на русском.

use std::cmp::Ordering;

use chrono::{NaiveDate, NaiveTime};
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
        todo!("{s}")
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
/// Понимает ISO, `сегодня`, `завтра`, `послезавтра`, дни недели (`пт`, `в пятницу` — ближайшая
/// будущая), `25.12`, `25.12.2026`, `25 декабря`, `через 3 дня`, `через неделю`, и время после
/// даты: `15:00`, `в 15:00`, `в 15`. Дата без года — ближайшая не прошедшая. Только время — сегодня.
pub fn parse_human(input: &str, today: NaiveDate) -> Option<Due> {
    todo!("{input} {today}")
}
