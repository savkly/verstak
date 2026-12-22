//! Доски и колонки.

use super::util::{
    clean_name, ids_of, insert_at, not_found, set_column_positions, set_task_positions,
};
use super::*;

const BOARD_SELECT: &str = "SELECT b.id, b.name,
    (SELECT COUNT(*) FROM tasks t JOIN columns c ON c.id = t.column_id
      WHERE c.board_id = b.id AND c.is_done = 0)
    FROM boards b";

fn board_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Board> {
    Ok(Board {
        id: BoardId(row.get(0)?),
        name: row.get(1)?,
        open_tasks: row.get(2)?,
    })
}

pub(super) fn load_board(conn: &Connection, id: BoardId) -> Result<Board> {
    let sql = format!("{BOARD_SELECT} WHERE b.id = ?1");
    conn.query_row(&sql, [id.0], board_from_row)
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => not_found("Доска", id),
            e => e.into(),
        })
}

fn column_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Column> {
    Ok(Column {
        id: ColumnId(row.get(0)?),
        board_id: BoardId(row.get(1)?),
        name: row.get(2)?,
        is_done: row.get(3)?,
    })
}

pub(super) fn load_column(conn: &Connection, id: ColumnId) -> Result<Column> {
    conn.query_row(
        "SELECT id, board_id, name, is_done FROM columns WHERE id = ?1",
        [id.0],
        column_from_row,
    )
    .map_err(|e| match e {
        rusqlite::Error::QueryReturnedNoRows => not_found("Колонка", id),
        e => e.into(),
    })
}

fn insert_column(
    conn: &Connection,
    board_id: BoardId,
    name: &str,
    is_done: bool,
    position: i64,
) -> Result<ColumnId> {
    conn.execute(
        "INSERT INTO columns(board_id, name, is_done, position) VALUES (?1, ?2, ?3, ?4)",
        params![board_id.0, name, is_done, position],
    )?;
    Ok(ColumnId(conn.last_insert_rowid()))
}

impl Store {
    /// Все доски по порядку.
    pub fn boards(&self) -> Result<Vec<Board>> {
        let sql = format!("{BOARD_SELECT} ORDER BY b.position, b.id");
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], board_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Создаёт доску. Пустой `columns` — «Входящие», «В работе», «Готово» (завершающая).
    pub fn create_board(&mut self, name: &str, columns: &[NewColumn]) -> Result<Board> {
        let name = clean_name(name, "Название доски")?;
        let columns: Vec<NewColumn> = if columns.is_empty() {
            [("Входящие", false), ("В работе", false), ("Готово", true)]
                .into_iter()
                .map(|(name, is_done)| NewColumn {
                    name: name.into(),
                    is_done,
                })
                .collect()
        } else {
            columns.to_vec()
        };
        let columns = columns
            .into_iter()
            .map(|c| {
                Ok(NewColumn {
                    name: clean_name(&c.name, "Название колонки")?,
                    is_done: c.is_done,
                })
            })
            .collect::<Result<Vec<_>>>()?;

        let tx = self.write_tx()?;
        let position: i64 = tx.query_row("SELECT COUNT(*) FROM boards", [], |r| r.get(0))?;
        tx.execute(
            "INSERT INTO boards(name, position) VALUES (?1, ?2)",
            params![name, position],
        )?;
        let id = BoardId(tx.last_insert_rowid());
        for (pos, column) in columns.iter().enumerate() {
            insert_column(&tx, id, &column.name, column.is_done, pos as i64)?;
        }
        let board = load_board(&tx, id)?;
        tx.commit()?;
        Ok(board)
    }

    /// Переименовывает доску.
    pub fn rename_board(&mut self, id: BoardId, name: &str) -> Result<Board> {
        let name = clean_name(name, "Название доски")?;
        let tx = self.write_tx()?;
        let changed = tx.execute(
            "UPDATE boards SET name = ?1 WHERE id = ?2",
            params![name, id.0],
        )?;
        if changed == 0 {
            return Err(not_found("Доска", id));
        }
        let board = load_board(&tx, id)?;
        tx.commit()?;
        Ok(board)
    }

    /// Удаляет доску со всем содержимым.
    pub fn delete_board(&mut self, id: BoardId) -> Result<()> {
        let tx = self.write_tx()?;
        // Каскад удаляет колонки, задачи и чекбоксы; напоминания помечает триггер.
        let changed = tx.execute("DELETE FROM boards WHERE id = ?1", [id.0])?;
        if changed == 0 {
            return Err(not_found("Доска", id));
        }
        let rest = ids_of(
            &tx,
            "SELECT id FROM boards WHERE id != ?1 ORDER BY position, id",
            id.0,
        )?;
        let mut stmt = tx.prepare_cached("UPDATE boards SET position = ?1 WHERE id = ?2")?;
        for (pos, board) in rest.iter().enumerate() {
            stmt.execute(params![pos as i64, board])?;
        }
        drop(stmt);
        tx.commit()?;
        Ok(())
    }

    /// Доска с колонками и карточками.
    pub fn board_view(&self, id: BoardId) -> Result<BoardView> {
        let board = load_board(&self.conn, id)?;

        let mut stmt = self.conn.prepare(
            "SELECT id, board_id, name, is_done FROM columns
             WHERE board_id = ?1 ORDER BY position, id",
        )?;
        let columns = stmt
            .query_map([id.0], column_from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        // Сводка по чекбоксам: всего, выполнено, ближайший срок среди невыполненных.
        let mut stats: HashMap<i64, (i64, i64, Option<Due>)> = HashMap::new();
        let mut stmt = self.conn.prepare(
            "SELECT i.task_id, i.done, i.due_date, i.due_time FROM items i
             JOIN tasks t ON t.id = i.task_id JOIN columns c ON c.id = t.column_id
             WHERE c.board_id = ?1",
        )?;
        let rows = stmt.query_map([id.0], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, bool>(1)?,
                util::due_from_cols(r.get(2)?, r.get(3)?, 2)?,
            ))
        })?;
        for row in rows {
            let (task, done, due) = row?;
            let entry = stats.entry(task).or_insert((0, 0, None));
            entry.0 += 1;
            if done {
                entry.1 += 1;
            } else if let Some(due) = due {
                entry.2 = Some(entry.2.map_or(due, |cur| cur.min(due)));
            }
        }

        let mut stmt = self.conn.prepare(
            "SELECT t.id, t.column_id, t.title, t.event_key IS NOT NULL FROM tasks t
             JOIN columns c ON c.id = t.column_id
             WHERE c.board_id = ?1 ORDER BY t.position, t.id",
        )?;
        let mut by_column: HashMap<ColumnId, Vec<TaskCard>> = HashMap::new();
        let rows = stmt.query_map([id.0], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                ColumnId(r.get(1)?),
                r.get::<_, String>(2)?,
                r.get::<_, bool>(3)?,
            ))
        })?;
        for row in rows {
            let (task, column_id, title, from_event) = row?;
            let (items_total, items_done, next_due) = stats.get(&task).copied().unwrap_or_default();
            by_column.entry(column_id).or_default().push(TaskCard {
                id: TaskId(task),
                column_id,
                title,
                items_total,
                items_done,
                next_due,
                from_event,
            });
        }

        let columns = columns
            .into_iter()
            .map(|column| ColumnView {
                cards: by_column.remove(&column.id).unwrap_or_default(),
                column,
            })
            .collect();
        Ok(BoardView { board, columns })
    }

    /// Добавляет колонку в конец доски.
    pub fn create_column(&mut self, board_id: BoardId, column: &NewColumn) -> Result<Column> {
        let name = clean_name(&column.name, "Название колонки")?;
        let tx = self.write_tx()?;
        load_board(&tx, board_id)?;
        let position: i64 = tx.query_row(
            "SELECT COUNT(*) FROM columns WHERE board_id = ?1",
            [board_id.0],
            |r| r.get(0),
        )?;
        let id = insert_column(&tx, board_id, &name, column.is_done, position)?;
        let created = load_column(&tx, id)?;
        tx.commit()?;
        Ok(created)
    }

    /// Меняет колонку.
    pub fn update_column(&mut self, id: ColumnId, patch: &ColumnPatch) -> Result<Column> {
        let name = patch
            .name
            .as_deref()
            .map(|n| clean_name(n, "Название колонки"))
            .transpose()?;
        let tx = self.write_tx()?;
        let current = load_column(&tx, id)?;
        tx.execute(
            "UPDATE columns SET name = ?1, is_done = ?2 WHERE id = ?3",
            params![
                name.unwrap_or(current.name),
                patch.is_done.unwrap_or(current.is_done),
                id.0
            ],
        )?;
        let updated = load_column(&tx, id)?;
        tx.commit()?;
        Ok(updated)
    }

    /// Ставит колонку на место `index` (лишнее обрезается до конца).
    pub fn move_column(&mut self, id: ColumnId, index: usize) -> Result<()> {
        let tx = self.write_tx()?;
        load_column(&tx, id)?;
        let others = ids_of(
            &tx,
            "SELECT id FROM columns WHERE board_id = (SELECT board_id FROM columns WHERE id = ?1)
               AND id != ?1 ORDER BY position, id",
            id.0,
        )?;
        set_column_positions(&tx, &insert_at(others, id.0, index))?;
        tx.commit()?;
        Ok(())
    }

    /// Удаляет пустую колонку; непустую или последнюю — `Error::Invalid`.
    pub fn delete_column(&mut self, id: ColumnId) -> Result<()> {
        self.remove_column(id, false)
    }

    /// Удаляет колонку вместе с задачами одной транзакцией; последнюю колонку доски — `Error::Invalid`.
    pub fn delete_column_with_tasks(&mut self, id: ColumnId) -> Result<()> {
        self.remove_column(id, true)
    }

    fn remove_column(&mut self, id: ColumnId, with_tasks: bool) -> Result<()> {
        let tx = self.write_tx()?;
        let column = load_column(&tx, id)?;
        let tasks: i64 = tx.query_row(
            "SELECT COUNT(*) FROM tasks WHERE column_id = ?1",
            [id.0],
            |r| r.get(0),
        )?;
        if tasks > 0 && !with_tasks {
            return Err(Error::Invalid(format!(
                "В колонке «{}» есть задачи ({tasks}). Перенесите или удалите их, затем удалите колонку.",
                column.name
            )));
        }
        let rest = ids_of(
            &tx,
            "SELECT id FROM columns WHERE board_id = (SELECT board_id FROM columns WHERE id = ?1)
               AND id != ?1 ORDER BY position, id",
            id.0,
        )?;
        if rest.is_empty() {
            return Err(Error::Invalid(
                "Это последняя колонка доски — её нельзя удалить. Добавьте другую колонку или удалите доску."
                    .into(),
            ));
        }
        // Каскад удаляет задачи и чекбоксы; напоминания помечает триггер.
        tx.execute("DELETE FROM columns WHERE id = ?1", [id.0])?;
        set_column_positions(&tx, &rest)?;
        tx.commit()?;
        Ok(())
    }
}

/// Задачи колонки без `except`, по порядку.
pub(super) fn column_task_ids(
    conn: &Connection,
    column: ColumnId,
    except: TaskId,
) -> Result<Vec<i64>> {
    // Параметров два, поэтому не через `ids_of`.
    let mut stmt = conn.prepare_cached(
        "SELECT id FROM tasks WHERE column_id = ?1 AND id != ?2 ORDER BY position, id",
    )?;
    let rows = stmt.query_map(params![column.0, except.0], |r| r.get::<_, i64>(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Приводит нумерацию задач колонки к `0..n`.
pub(super) fn renumber_column(conn: &Connection, column: ColumnId) -> Result<()> {
    let ids = column_task_ids(conn, column, TaskId(-1))?;
    set_task_positions(conn, &ids)
}
