//! Хранилище для движка синхронизации: снимки, связи, tombstones, применение чужих изменений.

use super::items::{ItemRow, apply_to_body, item_from_row, load_item};
use super::tasks::load_task;
use super::util::{due_to_text, not_found};
use super::*;
use crate::checklist;

/// Заголовок напоминания в виде одной строки: переводы строк — пробелы.
fn single_line(title: &str) -> String {
    title
        .replace("\r\n", " ")
        .replace(['\n', '\r'], " ")
        .trim()
        .to_owned()
}

impl Store {
    /// Чекбоксы, которые связаны с напоминанием или имеют срок.
    pub fn sync_items(&self) -> Result<Vec<SyncItem>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT i.id, i.task_id, i.line, i.text, i.done, i.due_date, i.due_time,
                    i.reminder_id, i.synced_title, i.synced_due, i.synced_done, i.suppressed_due,
                    b.name, t.title
             FROM items i JOIN tasks t ON t.id = i.task_id
             JOIN columns c ON c.id = t.column_id JOIN boards b ON b.id = c.board_id
             WHERE i.reminder_id IS NOT NULL OR i.due_date IS NOT NULL
                   OR i.suppressed_due IS NOT NULL
             ORDER BY i.id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                item_from_row(r)?,
                r.get::<_, String>(12)?,
                r.get::<_, String>(13)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (row, board, task_title) = row?;
            let link = row.reminder_id.map(|reminder_id| ReminderLink {
                reminder_id,
                synced: ReminderState {
                    title: row.synced_title.unwrap_or_default(),
                    due: row.synced_due,
                    done: row.synced_done.unwrap_or(false),
                },
            });
            out.push(SyncItem {
                id: row.id,
                local: ReminderState {
                    title: checklist::plain_text(&row.parsed.text),
                    due: row.parsed.due,
                    done: row.parsed.done,
                },
                link,
                suppressed_due: row.suppressed_due,
                notes: format!("{board} → {task_title} (№ {})", row.task_id),
            });
        }
        Ok(out)
    }

    /// Напоминания, которые надо удалить.
    pub fn tombstones(&self) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT reminder_id FROM tombstones ORDER BY reminder_id")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Забывает удалённое напоминание.
    pub fn clear_tombstone(&mut self, reminder_id: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM tombstones WHERE reminder_id = ?1",
            [reminder_id],
        )?;
        Ok(())
    }

    /// Связывает чекбокс с напоминанием и запоминает согласованное состояние.
    pub fn link_reminder(
        &mut self,
        id: ItemId,
        reminder_id: &str,
        synced: &ReminderState,
    ) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE items SET reminder_id = ?1, synced_title = ?2, synced_due = ?3,
                    synced_done = ?4, suppressed_due = NULL WHERE id = ?5",
            params![
                reminder_id,
                synced.title,
                due_to_text(synced.due),
                synced.done,
                id.0
            ],
        )?;
        if changed == 0 {
            return Err(not_found("Чекбокс", id));
        }
        Ok(())
    }

    /// Отвязывает напоминание. `suppressed_due` — срок, при котором не создавать новое.
    /// В `tombstones` ничего не попадает.
    pub fn unlink_reminder(&mut self, id: ItemId, suppressed_due: Option<Due>) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE items SET reminder_id = NULL, synced_title = NULL, synced_due = NULL,
                    synced_done = NULL, suppressed_due = ?1 WHERE id = ?2",
            params![due_to_text(suppressed_due), id.0],
        )?;
        if changed == 0 {
            return Err(not_found("Чекбокс", id));
        }
        Ok(())
    }

    /// Одной транзакцией вносит в markdown отличия `remote` от снимка и обновляет снимок.
    /// Текст меняется, только если изменился заголовок напоминания, — разметка не теряется.
    pub fn apply_remote(
        &mut self,
        id: ItemId,
        remote: &ReminderState,
        now: NaiveDateTime,
    ) -> Result<Task> {
        let tx = self.write_tx()?;
        let row = load_item(&tx, id)?;
        let ItemRow {
            task_id,
            parsed: current,
            reminder_id,
            synced_title,
            synced_due,
            synced_done,
            ..
        } = row;
        let (Some(_), Some(snapshot_title)) = (reminder_id, synced_title) else {
            return Err(Error::Invalid(
                "Чекбокс не связан с напоминанием, забирать изменения не из чего.".into(),
            ));
        };

        let title = single_line(&remote.title);
        // Пустой заголовок — не правка: так выглядит напоминание, которое не успели назвать.
        let mut updated = current.clone();
        // Если локально уже тот же текст (снимок отстал), разметку не трогаем.
        if !title.is_empty()
            && title != snapshot_title
            && title != checklist::plain_text(&current.text)
        {
            updated.text = title;
        }
        if remote.due != synced_due {
            updated.due = remote.due;
        }
        if Some(remote.done) != synced_done {
            updated.done = remote.done;
        }
        if updated != current {
            apply_to_body(&tx, task_id, id, &updated, now)?;
        }

        // Снимок — то, что теперь лежит в базе; заголовок берём так же, как `sync_items`.
        let fresh = load_item(&tx, id)?.parsed;
        tx.execute(
            "UPDATE items SET synced_title = ?1, synced_due = ?2, synced_done = ?3 WHERE id = ?4",
            params![
                checklist::plain_text(&fresh.text),
                due_to_text(fresh.due),
                fresh.done,
                id.0
            ],
        )?;
        let task = load_task(&tx, task_id)?;
        tx.commit()?;
        Ok(task)
    }
}
