use crate::connection::Database;
use crate::error::DbResult;
use rusqlite::{params, OptionalExtension};

#[derive(Debug, Clone)]
pub struct EditsRepository {
    db: Database,
}

impl EditsRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn save_edit_params(&self, media_id: i64, params_json: &str) -> DbResult<()> {
        let conn = self.db.connect()?;
        conn.execute(
            "INSERT INTO media_edits (media_id, params_json, updated_at)
             VALUES (?1, ?2, datetime('now'))
             ON CONFLICT(media_id) DO UPDATE SET params_json = excluded.params_json, updated_at = datetime('now')",
            params![media_id, params_json],
        )?;
        Ok(())
    }

    pub fn get_edit_params(&self, media_id: i64) -> DbResult<Option<String>> {
        let conn = self.db.connect()?;
        Ok(conn
            .query_row(
                "SELECT params_json FROM media_edits WHERE media_id = ?1",
                params![media_id],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn delete_edit_params(&self, media_id: i64) -> DbResult<()> {
        let conn = self.db.connect()?;
        conn.execute("DELETE FROM media_edits WHERE media_id = ?1", params![media_id])?;
        Ok(())
    }

    pub fn has_edits(&self, media_id: i64) -> DbResult<bool> {
        Ok(self.get_edit_params(media_id)?.is_some())
    }
}