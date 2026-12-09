use crate::connection::Database;
use crate::error::DbResult;
use rusqlite::{params, OptionalExtension};

#[derive(Debug, Clone)]
pub struct VaultItemRow {
    pub id: i64,
    pub vault_uid: String,
    pub media_id: Option<i64>,
    pub media_type: String,
    pub orig_sha256: String,
    pub enc_file_relpath: String,
    pub enc_thumb_relpath: Option<String>,
    pub meta_blob: Vec<u8>,
    pub meta_nonce: Vec<u8>,
    pub file_size: i64,
    pub locked_at: String,
}

#[derive(Debug, Clone)]
pub struct VaultRepository {
    db: Database,
}

impl VaultRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_vault_item(
        &self,
        vault_uid: &str,
        media_id: Option<i64>,
        media_type: &str,
        orig_sha256: &str,
        enc_file_relpath: &str,
        enc_thumb_relpath: Option<&str>,
        meta_blob: &[u8],
        meta_nonce: &[u8],
        file_size: i64,
    ) -> DbResult<i64> {
        let conn = self.db.connect()?;
        conn.execute(
            "INSERT INTO vault_items (
                vault_uid, media_id, media_type, orig_sha256, enc_file_relpath,
                enc_thumb_relpath, meta_blob, meta_nonce, file_size
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                vault_uid,
                media_id,
                media_type,
                orig_sha256,
                enc_file_relpath,
                enc_thumb_relpath,
                meta_blob,
                meta_nonce,
                file_size
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_vault_items(&self) -> DbResult<Vec<VaultItemRow>> {
        let conn = self.db.connect()?;
        let mut stmt = conn.prepare(
            "SELECT id, vault_uid, media_id, media_type, orig_sha256, enc_file_relpath,
                    enc_thumb_relpath, meta_blob, meta_nonce, file_size, locked_at
             FROM vault_items ORDER BY locked_at DESC, id DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(VaultItemRow {
                    id: r.get(0)?,
                    vault_uid: r.get(1)?,
                    media_id: r.get(2)?,
                    media_type: r.get(3)?,
                    orig_sha256: r.get(4)?,
                    enc_file_relpath: r.get(5)?,
                    enc_thumb_relpath: r.get(6)?,
                    meta_blob: r.get(7)?,
                    meta_nonce: r.get(8)?,
                    file_size: r.get(9)?,
                    locked_at: r.get(10)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn get_vault_item(&self, id: i64) -> DbResult<Option<VaultItemRow>> {
        let conn = self.db.connect()?;
        Ok(conn
            .query_row(
                "SELECT id, vault_uid, media_id, media_type, orig_sha256, enc_file_relpath,
                        enc_thumb_relpath, meta_blob, meta_nonce, file_size, locked_at
                 FROM vault_items WHERE id = ?1",
                params![id],
                |r| {
                    Ok(VaultItemRow {
                        id: r.get(0)?,
                        vault_uid: r.get(1)?,
                        media_id: r.get(2)?,
                        media_type: r.get(3)?,
                        orig_sha256: r.get(4)?,
                        enc_file_relpath: r.get(5)?,
                        enc_thumb_relpath: r.get(6)?,
                        meta_blob: r.get(7)?,
                        meta_nonce: r.get(8)?,
                        file_size: r.get(9)?,
                        locked_at: r.get(10)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn delete_vault_item(&self, id: i64) -> DbResult<()> {
        let conn = self.db.connect()?;
        conn.execute("DELETE FROM vault_items WHERE id = ?1", params![id])?;
        Ok(())
    }
}