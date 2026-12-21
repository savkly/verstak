//! Чекбоксы: индекс `items` как производная от `tasks.body`.

use super::tasks::{load_task, write_content};
use super::util::{due_from_cols, due_from_text, due_to_cols, not_found};
use super::*;
use crate::checklist::{self, ParsedItem};

/// Строка `items` целиком, включая служебные поля синхронизации.
pub(super) struct ItemRow {
    pub(super) id: ItemId,
    pub(super) task_id: TaskId,
    pub(super) parsed: ParsedItem,
    pub(super) reminder_id: Option<String>,
    pub(super) synced_title: Option<String>,
    pub(super) synced_due: Option<Due>,
    pub(super) synced_done: Option<bool>,
    pub(super) suppressed_due: Option<Due>,
}

pub(super) const ITEM_COLS: &str = "id, task_id, line, text, done, due_date, due_time, reminder_id, \
     synced_title, synced_due, synced_done, suppressed_due";

pub(super) fn item_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ItemRow> {
    Ok(ItemRow {
        id: ItemId(row.get(0)?),
        task_id: TaskId(row.get(1)?),
        parsed: ParsedItem {
            line: usize::try_from(row.get::<_, i64>(2)?).unwrap_or(0),
            text: row.get(3)?,
            done: row.get(4)?,
            due: due_from_cols(row.get(5)?, row.get(6)?, 5)?,
        },
        reminder_id: row.get(7)?,
        synced_title: row.get(8)?,
        synced_due: due_from_text(row.get(9)?, 9)?,
        synced_done: row.get(10)?,
        suppressed_due: due_from_text(row.get(11)?, 11)?,
    })
}

pub(super) fn load_item(conn: &Connection, id: ItemId) -> Result<ItemRow> {
    let sql = format!("SELECT {ITEM_COLS} FROM items WHERE id = ?1");
    conn.query_row(&sql, [id.0], item_from_row)
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => not_found("Чекбокс", id),
            e => e.into(),
        })
}

/// Единственное место, где меняется `items` по телу задачи: разбирает markdown, сопоставляет с
/// прежними строками (id, связь с напоминанием и снимок сохраняются), добавляет новые и удаляет
/// пропавшие — для них tombstone ставит триггер.
///
/// `pin` — (чекбокс, строка): принудительно считать строку тем же чекбоксом, даже если текст
/// изменился так, что `reconcile` его не узнал.
pub(super) fn reindex(
    conn: &Connection,
    task_id: TaskId,
    body: &str,
    pin: Option<(ItemId, usize)>,
) -> Result<()> {
    let sql = format!("SELECT {ITEM_COLS} FROM items WHERE task_id = ?1 ORDER BY line, id");
    let old = conn
        .prepare(&sql)?
        .query_map([task_id.0], item_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let old_parsed: Vec<ParsedItem> = old.iter().map(|row| row.parsed.clone()).collect();
    let new = checklist::parse(body);
    let mut mapping = checklist::reconcile(&old_parsed, &new);

    if let Some((id, line)) = pin
        && let Some(old_idx) = old.iter().position(|row| row.id == id)
        && let Some(new_idx) = new.iter().position(|item| item.line == line)
    {
        for slot in &mut mapping {
            if *slot == Some(old_idx) {
                *slot = None;
            }
        }
        mapping[new_idx] = Some(old_idx);
    }

    let mut kept = vec![false; old.len()];
    for (item, matched) in new.iter().zip(&mapping) {
        let (date, time) = due_to_cols(item.due);
        match matched {
            Some(idx) => {
                kept[*idx] = true;
                if old[*idx].parsed != *item {
                    conn.execute(
                        "UPDATE items SET line = ?1, text = ?2, done = ?3, due_date = ?4,
                                due_time = ?5 WHERE id = ?6",
                        params![
                            item.line as i64,
                            item.text,
                            item.done,
                            date,
                            time,
                            old[*idx].id.0
                        ],
                    )?;
                }
            }
            None => {
                conn.execute(
                    "INSERT INTO items(task_id, line, text, done, due_date, due_time)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        task_id.0,
                        item.line as i64,
                        item.text,
                        item.done,
                        date,
                        time
                    ],
                )?;
            }
        }
    }
    for (row, keep) in old.iter().zip(&kept) {
        if !keep {
            conn.execute("DELETE FROM items WHERE id = ?1", [row.id.0])?;
        }
    }
    Ok(())
}

/// Переписывает чекбокс `item` в теле задачи (если что-то изменилось) и сверяет индекс.
pub(super) fn apply_to_body(
    conn: &Connection,
    task_id: TaskId,
    item_id: ItemId,
    item: &ParsedItem,
    now: NaiveDateTime,
) -> Result<()> {
    let task = load_task(conn, task_id)?;
    let body = checklist::rewrite(&task.body, item)?;
    if body != task.body {
        write_content(conn, task_id, &task.title, &body, now)?;
        reindex(conn, task_id, &body, Some((item_id, item.line)))?;
    }
    Ok(())
}

impl Store {
    /// Чекбоксы задачи по порядку.
    pub fn items(&self, task_id: TaskId) -> Result<Vec<ChecklistItem>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT id, line, text, done, due_date, due_time FROM items
             WHERE task_id = ?1 ORDER BY line, id",
        )?;
        let rows = stmt.query_map([task_id.0], |r| {
            Ok(ChecklistItem {
                id: ItemId(r.get(0)?),
                task_id,
                line: usize::try_from(r.get::<_, i64>(1)?).unwrap_or(0),
                text: r.get(2)?,
                done: r.get(3)?,
                due: due_from_cols(r.get(4)?, r.get(5)?, 4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Чекбокс по идентификатору.
    pub fn item(&self, id: ItemId) -> Result<ChecklistItem> {
        let row = load_item(&self.conn, id)?;
        Ok(ChecklistItem {
            id,
            task_id: row.task_id,
            line: row.parsed.line,
            text: row.parsed.text,
            done: row.parsed.done,
            due: row.parsed.due,
        })
    }

    /// Ставит или снимает галочку, меняя markdown задачи.
    pub fn set_item_done(&mut self, id: ItemId, done: bool, now: NaiveDateTime) -> Result<Task> {
        self.edit_item(id, now, |item| item.done = done)
    }

    /// Меняет или убирает срок чекбокса, меняя markdown задачи.
    pub fn set_item_due(
        &mut self,
        id: ItemId,
        due: Option<Due>,
        now: NaiveDateTime,
    ) -> Result<Task> {
        self.edit_item(id, now, |item| item.due = due)
    }

    fn edit_item(
        &mut self,
        id: ItemId,
        now: NaiveDateTime,
        edit: impl FnOnce(&mut ParsedItem),
    ) -> Result<Task> {
        let tx = self.write_tx()?;
        let row = load_item(&tx, id)?;
        let mut item = row.parsed;
        edit(&mut item);
        apply_to_body(&tx, row.task_id, id, &item, now)?;
        let task = load_task(&tx, row.task_id)?;
        tx.commit()?;
        Ok(task)
    }

    /// Невыполненные чекбоксы со сроком не позже `until` из незавершающих колонок, по сроку.
    pub fn agenda(&self, until: NaiveDate) -> Result<Vec<AgendaItem>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT i.id, t.id, t.title, b.id, b.name, i.text, i.line, i.due_date, i.due_time
             FROM items i JOIN tasks t ON t.id = i.task_id
             JOIN columns c ON c.id = t.column_id JOIN boards b ON b.id = c.board_id
             WHERE i.done = 0 AND i.due_date IS NOT NULL AND i.due_date <= ?1 AND c.is_done = 0",
        )?;
        let rows = stmt.query_map([until.format("%Y-%m-%d").to_string()], |r| {
            // `due_date IS NOT NULL` в запросе гарантирует срок.
            let due =
                due_from_cols(r.get(7)?, r.get(8)?, 7)?.ok_or(rusqlite::Error::InvalidQuery)?;
            Ok((
                r.get::<_, i64>(6)?,
                AgendaItem {
                    item_id: ItemId(r.get(0)?),
                    task_id: TaskId(r.get(1)?),
                    task_title: r.get(2)?,
                    board_id: BoardId(r.get(3)?),
                    board_name: r.get(4)?,
                    text: checklist::plain_text(&r.get::<_, String>(5)?),
                    due,
                },
            ))
        })?;
        let mut items = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        items.sort_by_key(|(line, item)| (item.due, item.task_id, *line, item.item_id));
        Ok(items.into_iter().map(|(_, item)| item).collect())
    }
}
