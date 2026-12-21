//! Шаблоны задач.

use super::boards::load_board;
use super::util::{clean_name, fold, not_found};
use super::*;

fn template_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Template> {
    Ok(Template {
        id: TemplateId(row.get(0)?),
        board_id: BoardId(row.get(1)?),
        name: row.get(2)?,
        body: row.get(3)?,
        is_default: row.get(4)?,
    })
}

fn load_template(conn: &Connection, id: TemplateId) -> Result<Template> {
    conn.query_row(
        "SELECT id, board_id, name, body, is_default FROM templates WHERE id = ?1",
        [id.0],
        template_from_row,
    )
    .map_err(|e| match e {
        rusqlite::Error::QueryReturnedNoRows => not_found("Шаблон", id),
        e => e.into(),
    })
}

/// Снимает признак «по умолчанию» с остальных шаблонов доски: на доску он один.
fn clear_other_defaults(
    conn: &Connection,
    board_id: BoardId,
    keep: Option<TemplateId>,
) -> Result<()> {
    conn.execute(
        "UPDATE templates SET is_default = 0
         WHERE board_id = ?1 AND is_default = 1 AND id != ?2",
        params![board_id.0, keep.map_or(-1, |id| id.0)],
    )?;
    Ok(())
}

impl Store {
    /// Шаблоны доски по названию.
    pub fn templates(&self, board_id: BoardId) -> Result<Vec<Template>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT id, board_id, name, body, is_default FROM templates WHERE board_id = ?1",
        )?;
        let mut list = stmt
            .query_map([board_id.0], template_from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        // Сортировка в SQL различала бы регистр и не знала бы кириллицу.
        list.sort_by_key(|t| (fold(&t.name), t.id));
        Ok(list)
    }

    /// Шаблон.
    pub fn template(&self, id: TemplateId) -> Result<Template> {
        load_template(&self.conn, id)
    }

    /// Создаёт шаблон; новый «по умолчанию» снимает этот признак с прежнего.
    pub fn create_template(&mut self, template: &NewTemplate) -> Result<Template> {
        let name = clean_name(&template.name, "Название шаблона")?;
        let tx = self.write_tx()?;
        load_board(&tx, template.board_id)?;
        if template.is_default {
            clear_other_defaults(&tx, template.board_id, None)?;
        }
        tx.execute(
            "INSERT INTO templates(board_id, name, body, is_default) VALUES (?1, ?2, ?3, ?4)",
            params![
                template.board_id.0,
                name,
                template.body,
                template.is_default
            ],
        )?;
        let created = load_template(&tx, TemplateId(tx.last_insert_rowid()))?;
        tx.commit()?;
        Ok(created)
    }

    /// Меняет шаблон.
    pub fn update_template(&mut self, id: TemplateId, patch: &TemplatePatch) -> Result<Template> {
        let name = patch
            .name
            .as_deref()
            .map(|n| clean_name(n, "Название шаблона"))
            .transpose()?;
        let tx = self.write_tx()?;
        let current = load_template(&tx, id)?;
        let is_default = patch.is_default.unwrap_or(current.is_default);
        if is_default {
            clear_other_defaults(&tx, current.board_id, Some(id))?;
        }
        tx.execute(
            "UPDATE templates SET name = ?1, body = ?2, is_default = ?3 WHERE id = ?4",
            params![
                name.unwrap_or(current.name),
                patch.body.clone().unwrap_or(current.body),
                is_default,
                id.0
            ],
        )?;
        let updated = load_template(&tx, id)?;
        tx.commit()?;
        Ok(updated)
    }

    /// Удаляет шаблон.
    pub fn delete_template(&mut self, id: TemplateId) -> Result<()> {
        let changed = self
            .conn
            .execute("DELETE FROM templates WHERE id = ?1", [id.0])?;
        if changed == 0 {
            return Err(not_found("Шаблон", id));
        }
        Ok(())
    }
}
