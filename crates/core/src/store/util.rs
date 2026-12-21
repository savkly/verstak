//! Мелкие помощники хранилища: форматы времени и сроков, проверка имён, позиции.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use rusqlite::types::Type;
use rusqlite::{Connection, params};

use crate::{Due, Error, Result};

const DATETIME: &str = "%Y-%m-%d %H:%M:%S%.f";

pub(super) fn ts_to_text(value: NaiveDateTime) -> String {
    value.format(DATETIME).to_string()
}

pub(super) fn ts_from_text(text: &str, idx: usize) -> rusqlite::Result<NaiveDateTime> {
    NaiveDateTime::parse_from_str(text, DATETIME).map_err(|e| conversion_error(idx, e))
}

fn conversion_error<E: std::error::Error + Send + Sync + 'static>(
    idx: usize,
    error: E,
) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(idx, Type::Text, Box::new(error))
}

/// Срок в двух столбцах: день и необязательное время.
pub(super) fn due_to_cols(due: Option<Due>) -> (Option<String>, Option<String>) {
    match due {
        Some(due) => (
            Some(due.date.format("%Y-%m-%d").to_string()),
            due.time.map(|t| t.format("%H:%M").to_string()),
        ),
        None => (None, None),
    }
}

pub(super) fn due_from_cols(
    date: Option<String>,
    time: Option<String>,
    idx: usize,
) -> rusqlite::Result<Option<Due>> {
    let Some(date) = date else { return Ok(None) };
    let date =
        NaiveDate::parse_from_str(&date, "%Y-%m-%d").map_err(|e| conversion_error(idx, e))?;
    let time = match time {
        Some(text) => {
            Some(NaiveTime::parse_from_str(&text, "%H:%M").map_err(|e| conversion_error(idx, e))?)
        }
        None => None,
    };
    Ok(Some(Due { date, time }))
}

/// Срок одной строкой (`2026-12-25` или `2026-12-25 15:00`) — формат снимков синхронизации.
pub(super) fn due_to_text(due: Option<Due>) -> Option<String> {
    due.map(|d| d.to_string())
}

pub(super) fn due_from_text(text: Option<String>, idx: usize) -> rusqlite::Result<Option<Due>> {
    let Some(text) = text else { return Ok(None) };
    let (date, time) = match text.split_once(' ') {
        Some((date, time)) => (date.to_owned(), Some(time.to_owned())),
        None => (text, None),
    };
    due_from_cols(Some(date), time, idx)
}

/// Для поиска и сортировки: нижний регистр, `ё` = `е`.
pub(super) fn fold(text: &str) -> String {
    text.to_lowercase().replace('ё', "е")
}

/// Обрезает имя по краям; пустое — ошибка с понятным текстом.
pub(super) fn clean_name(value: &str, label: &str) -> Result<String> {
    let value = value.trim();
    if value.is_empty() {
        return Err(Error::Invalid(format!(
            "{label} не может быть пустым — введите текст."
        )));
    }
    Ok(value.to_owned())
}

pub(super) fn not_found(what: &str, id: impl std::fmt::Display) -> Error {
    Error::NotFound(format!("{what} {id} не найдена"))
}

/// Вставляет `id` на место `index` (лишнее — в конец) среди `ids`.
pub(super) fn insert_at(mut ids: Vec<i64>, id: i64, index: usize) -> Vec<i64> {
    let index = index.min(ids.len());
    ids.insert(index, id);
    ids
}

/// Плотная нумерация колонок доски в заданном порядке.
pub(super) fn set_column_positions(conn: &Connection, ids: &[i64]) -> Result<()> {
    let mut stmt = conn.prepare_cached("UPDATE columns SET position = ?1 WHERE id = ?2")?;
    for (pos, id) in ids.iter().enumerate() {
        stmt.execute(params![pos as i64, id])?;
    }
    Ok(())
}

/// Плотная нумерация задач колонки в заданном порядке.
pub(super) fn set_task_positions(conn: &Connection, ids: &[i64]) -> Result<()> {
    let mut stmt = conn.prepare_cached("UPDATE tasks SET position = ?1 WHERE id = ?2")?;
    for (pos, id) in ids.iter().enumerate() {
        stmt.execute(params![pos as i64, id])?;
    }
    Ok(())
}

/// Идентификаторы по запросу с одним параметром.
pub(super) fn ids_of(conn: &Connection, sql: &str, param: i64) -> Result<Vec<i64>> {
    let mut stmt = conn.prepare_cached(sql)?;
    let rows = stmt.query_map([param], |r| r.get::<_, i64>(0))?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}
