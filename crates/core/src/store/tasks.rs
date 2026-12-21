//! Задачи: создание, правка с ревизиями, перенос, удаление, поиск.

use super::boards::{column_task_ids, load_column, renumber_column};
use super::items::reindex;
use super::util::{clean_name, fold, not_found, set_task_positions, ts_from_text, ts_to_text};
use super::*;

const TASK_COLS: &str = "id, column_id, title, body, revision, event_key, created_at, updated_at, \
     (SELECT board_id FROM columns WHERE id = tasks.column_id)";

fn task_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Task> {
    Ok(Task {
        id: TaskId(row.get(0)?),
        column_id: ColumnId(row.get(1)?),
        title: row.get(2)?,
        body: row.get(3)?,
        revision: row.get(4)?,
        event_key: row.get(5)?,
        created_at: ts_from_text(&row.get::<_, String>(6)?, 6)?,
        updated_at: ts_from_text(&row.get::<_, String>(7)?, 7)?,
        board_id: BoardId(row.get(8)?),
    })
}

pub(super) fn load_task(conn: &Connection, id: TaskId) -> Result<Task> {
    let sql = format!("SELECT {TASK_COLS} FROM tasks WHERE id = ?1");
    conn.query_row(&sql, [id.0], task_from_row)
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => not_found("Задача", id),
            e => e.into(),
        })
}

/// Записывает заголовок и тело, поднимает ревизию. Чекбоксы сверяет вызывающий.
pub(super) fn write_content(
    conn: &Connection,
    id: TaskId,
    title: &str,
    body: &str,
    now: NaiveDateTime,
) -> Result<()> {
    let search = format!("{}\n{}", fold(title), fold(body));
    conn.execute(
        "UPDATE tasks SET title = ?1, body = ?2, search = ?3, revision = revision + 1,
                updated_at = ?4 WHERE id = ?5",
        params![title, body, search, ts_to_text(now), id.0],
    )?;
    Ok(())
}

/// Экранирует `%`, `_` и сам `\` для `LIKE ... ESCAPE '\'`.
fn like_pattern(folded: &str) -> String {
    let mut out = String::with_capacity(folded.len() + 2);
    out.push('%');
    for ch in folded.chars() {
        if matches!(ch, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('%');
    out
}

impl Store {
    /// Создаёт задачу в конце колонки и индексирует чекбоксы.
    pub fn create_task(&mut self, task: &NewTask, now: NaiveDateTime) -> Result<Task> {
        let title = clean_name(&task.title, "Заголовок задачи")?;
        let tx = self.write_tx()?;
        load_column(&tx, task.column_id)?;
        if let Some(key) = &task.event_key {
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM tasks WHERE event_key = ?1)",
                [key],
                |r| r.get(0),
            )?;
            if exists {
                return Err(Error::Invalid("Задача из этой встречи уже создана.".into()));
            }
        }
        let position: i64 = tx.query_row(
            "SELECT COUNT(*) FROM tasks WHERE column_id = ?1",
            [task.column_id.0],
            |r| r.get(0),
        )?;
        let stamp = ts_to_text(now);
        let search = format!("{}\n{}", fold(&title), fold(&task.body));
        tx.execute(
            "INSERT INTO tasks(column_id, title, body, search, position, revision, event_key,
                               created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?7, ?7)",
            params![
                task.column_id.0,
                title,
                task.body,
                search,
                position,
                task.event_key,
                stamp
            ],
        )?;
        let id = TaskId(tx.last_insert_rowid());
        reindex(&tx, id, &task.body, None)?;
        let created = load_task(&tx, id)?;
        tx.commit()?;
        Ok(created)
    }

    /// Задача целиком.
    pub fn task(&self, id: TaskId) -> Result<Task> {
        load_task(&self.conn, id)
    }

    /// Меняет задачу и сверяет чекбоксы. `base_revision` не совпала — `Error::Conflict`.
    /// Если ничего не изменилось, ревизия не растёт.
    pub fn update_task(
        &mut self,
        id: TaskId,
        patch: &TaskPatch,
        base_revision: Option<i64>,
        now: NaiveDateTime,
    ) -> Result<Task> {
        let title = patch
            .title
            .as_deref()
            .map(|t| clean_name(t, "Заголовок задачи"))
            .transpose()?;
        let tx = self.write_tx()?;
        let current = load_task(&tx, id)?;
        if base_revision.is_some_and(|base| base != current.revision) {
            return Err(Error::Conflict);
        }
        let title = title.unwrap_or_else(|| current.title.clone());
        let body = patch.body.clone().unwrap_or_else(|| current.body.clone());
        if title == current.title && body == current.body {
            return Ok(current);
        }
        write_content(&tx, id, &title, &body, now)?;
        if body != current.body {
            reindex(&tx, id, &body, None)?;
        }
        let updated = load_task(&tx, id)?;
        tx.commit()?;
        Ok(updated)
    }

    /// Переносит задачу в колонку на место `index` (считая без самой задачи).
    pub fn move_task(&mut self, id: TaskId, column_id: ColumnId, index: usize) -> Result<()> {
        let tx = self.write_tx()?;
        let task = load_task(&tx, id)?;
        load_column(&tx, column_id)?;
        let others = column_task_ids(&tx, column_id, id)?;
        if task.column_id != column_id {
            tx.execute(
                "UPDATE tasks SET column_id = ?1 WHERE id = ?2",
                params![column_id.0, id.0],
            )?;
        }
        set_task_positions(&tx, &util::insert_at(others, id.0, index))?;
        if task.column_id != column_id {
            renumber_column(&tx, task.column_id)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Удаляет задачу.
    pub fn delete_task(&mut self, id: TaskId) -> Result<()> {
        let tx = self.write_tx()?;
        let task = load_task(&tx, id)?;
        tx.execute("DELETE FROM tasks WHERE id = ?1", [id.0])?;
        renumber_column(&tx, task.column_id)?;
        tx.commit()?;
        Ok(())
    }

    /// Ищет по заголовку и тексту без учёта регистра, в том числе кириллицы.
    pub fn search(&self, query: &str) -> Result<Vec<SearchHit>> {
        let folded = fold(query.trim());
        if folded.is_empty() {
            return Ok(Vec::new());
        }
        let mut stmt = self.conn.prepare_cached(
            "SELECT t.id, t.title, b.name, c.name FROM tasks t
             JOIN columns c ON c.id = t.column_id JOIN boards b ON b.id = c.board_id
             WHERE t.search LIKE ?1 ESCAPE '\\'
             ORDER BY t.updated_at DESC, t.id DESC LIMIT 50",
        )?;
        let rows = stmt.query_map([like_pattern(&folded)], |r| {
            Ok(SearchHit {
                task_id: TaskId(r.get(0)?),
                title: r.get(1)?,
                board_name: r.get(2)?,
                column_name: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Задачи, созданные из встреч: ключ встречи → задача.
    pub fn event_tasks(&self) -> Result<HashMap<String, TaskId>> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT event_key, id FROM tasks WHERE event_key IS NOT NULL")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, TaskId(r.get(1)?))))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
