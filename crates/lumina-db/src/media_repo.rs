use crate::connection::Database;
use crate::error::DbResult;
use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaItem {
    pub id: i64,
    pub file_path: String,
    pub original_filename: String,
    pub media_type: String,
    pub mime_type: Option<String>,
    pub file_size: i64,
    pub sha256: String,
    pub phash: Option<String>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub duration_ms: Option<i64>,
    pub date_taken: String,
    pub date_added: String,
    pub file_mtime: f64,
    pub camera_make: Option<String>,
    pub camera_model: Option<String>,
    pub gps_lat: Option<f64>,
    pub gps_lon: Option<f64>,
    pub orientation: i32,
    pub is_favorite: bool,
    pub is_archived: bool,
    pub is_trashed: bool,
    pub is_locked: bool,
    pub import_mode: String,
    pub thumb_relpath: Option<String>,
    pub trashed_at: Option<String>,
    pub notes: Option<String>,
    pub location_label: Option<String>,
    pub quality_score: f64,
    pub stack_id: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct NewMediaItem {
    pub file_path: String,
    pub original_filename: String,
    pub media_type: String,
    pub mime_type: Option<String>,
    pub file_size: i64,
    pub sha256: String,
    pub phash: Option<String>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub duration_ms: Option<i64>,
    pub date_taken: String,
    pub file_mtime: f64,
    pub camera_make: Option<String>,
    pub camera_model: Option<String>,
    pub gps_lat: Option<f64>,
    pub gps_lon: Option<f64>,
    pub orientation: i32,
    pub import_mode: String,
    pub thumb_relpath: Option<String>,
    pub quality_score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Album {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub notes: String,
    pub location_label: String,
    pub cover_media_id: Option<i64>,
    pub sort_mode: String,
    pub item_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchedFolder {
    pub id: i64,
    pub folder_path: String,
    pub import_mode: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryScope {
    Photos,
    Videos,
    Recent,
    Favorites,
    Archive,
    Trash,
    Album(i64),
}

#[derive(Debug, Clone)]
pub struct MediaRepository {
    db: Database,
}

pub(crate) const MEDIA_COLS: &str = "id, file_path, original_filename, media_type, mime_type, file_size, sha256, phash,
    width, height, duration_ms, date_taken, date_added, file_mtime, camera_make, camera_model,
    gps_lat, gps_lon, orientation, is_favorite, is_archived, is_trashed, is_locked, import_mode,
    thumb_relpath, trashed_at, notes, location_label, quality_score, stack_id";

impl MediaRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub(crate) fn row_to_item(r: &Row<'_>) -> rusqlite::Result<MediaItem> {
        Ok(MediaItem {
            id: r.get(0)?,
            file_path: r.get(1)?,
            original_filename: r.get(2)?,
            media_type: r.get(3)?,
            mime_type: r.get(4)?,
            file_size: r.get(5)?,
            sha256: r.get(6)?,
            phash: r.get(7)?,
            width: r.get(8)?,
            height: r.get(9)?,
            duration_ms: r.get(10)?,
            date_taken: r.get(11)?,
            date_added: r.get(12)?,
            file_mtime: r.get(13)?,
            camera_make: r.get(14)?,
            camera_model: r.get(15)?,
            gps_lat: r.get(16)?,
            gps_lon: r.get(17)?,
            orientation: r.get::<_, Option<i32>>(18)?.unwrap_or(1),
            is_favorite: r.get::<_, i64>(19)? != 0,
            is_archived: r.get::<_, i64>(20)? != 0,
            is_trashed: r.get::<_, i64>(21)? != 0,
            is_locked: r.get::<_, i64>(22)? != 0,
            import_mode: r.get(23)?,
            thumb_relpath: r.get(24)?,
            trashed_at: r.get(25)?,
            notes: r.get(26)?,
            location_label: r.get(27)?,
            quality_score: r.get::<_, Option<f64>>(28)?.unwrap_or(0.0),
            stack_id: r.get(29)?,
        })
    }

    pub fn path_exists(&self, file_path: &str) -> DbResult<bool> {
        let conn = self.db.connect()?;
        let found: Option<i64> = conn
            .query_row("SELECT 1 FROM media_items WHERE file_path = ?1 LIMIT 1", params![file_path], |r| r.get(0))
            .optional()?;
        Ok(found.is_some())
    }

    pub fn insert_media(&self, item: &NewMediaItem) -> DbResult<i64> {
        let conn = self.db.connect()?;
        conn.execute(
            "INSERT INTO media_items (
                file_path, original_filename, media_type, mime_type, file_size, sha256, phash,
                width, height, duration_ms, date_taken, file_mtime, camera_make, camera_model,
                gps_lat, gps_lon, orientation, import_mode, thumb_relpath, quality_score
            ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20)",
            params![
                item.file_path,
                item.original_filename,
                item.media_type,
                item.mime_type,
                item.file_size,
                item.sha256,
                item.phash,
                item.width,
                item.height,
                item.duration_ms,
                item.date_taken,
                item.file_mtime,
                item.camera_make,
                item.camera_model,
                item.gps_lat,
                item.gps_lon,
                item.orientation,
                item.import_mode,
                item.thumb_relpath,
                item.quality_score,
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn get_media_by_id(&self, media_id: i64) -> DbResult<Option<MediaItem>> {
        let conn = self.db.connect()?;
        let sql = format!("SELECT {MEDIA_COLS} FROM media_items WHERE id = ?1");
        Ok(conn.query_row(&sql, params![media_id], Self::row_to_item).optional()?)
    }

    pub fn list_scope(&self, scope: LibraryScope, sort_order: &str) -> DbResult<Vec<MediaItem>> {
        let conn = self.db.connect()?;
        let order_sql = match sort_order {
            "oldest" => "date_taken ASC, id ASC",
            "largest" => "file_size DESC, date_taken DESC",
            "name" => "original_filename COLLATE NOCASE ASC",
            _ => "date_taken DESC, id DESC",
        };

        let (sql, album_id_opt) = match scope {
            LibraryScope::Photos => (
                format!("SELECT {MEDIA_COLS} FROM media_items WHERE is_trashed=0 AND is_archived=0 AND is_locked=0 ORDER BY {order_sql}"),
                None,
            ),
            LibraryScope::Videos => (
                format!("SELECT {MEDIA_COLS} FROM media_items WHERE media_type='video' AND is_trashed=0 AND is_locked=0 ORDER BY {order_sql}"),
                None,
            ),
            LibraryScope::Recent => (
                format!("SELECT {MEDIA_COLS} FROM media_items WHERE is_trashed=0 AND is_locked=0 ORDER BY date_added DESC, id DESC"),
                None,
            ),
            LibraryScope::Favorites => (
                format!("SELECT {MEDIA_COLS} FROM media_items WHERE is_favorite=1 AND is_trashed=0 AND is_locked=0 ORDER BY {order_sql}"),
                None,
            ),
            LibraryScope::Archive => (
                format!("SELECT {MEDIA_COLS} FROM media_items WHERE is_archived=1 AND is_trashed=0 AND is_locked=0 ORDER BY {order_sql}"),
                None,
            ),
            LibraryScope::Trash => (
                format!("SELECT {MEDIA_COLS} FROM media_items WHERE is_trashed=1 ORDER BY trashed_at DESC, id DESC"),
                None,
            ),
            LibraryScope::Album(aid) => (
                format!(
                    "SELECT m.id, m.file_path, m.original_filename, m.media_type, m.mime_type, m.file_size, m.sha256, m.phash,
                     m.width, m.height, m.duration_ms, m.date_taken, m.date_added, m.file_mtime, m.camera_make, m.camera_model,
                     m.gps_lat, m.gps_lon, m.orientation, m.is_favorite, m.is_archived, m.is_trashed, m.is_locked, m.import_mode,
                     m.thumb_relpath, m.trashed_at, m.notes, m.location_label, m.quality_score, m.stack_id
                     FROM media_items m
                     JOIN album_items ai ON ai.media_id = m.id
                     WHERE ai.album_id = ?1 AND m.is_trashed=0 AND m.is_locked=0
                     ORDER BY ai.position ASC, m.date_taken DESC"
                ),
                Some(aid),
            ),
        };

        let mut stmt = conn.prepare(&sql)?;
        let rows = if let Some(aid) = album_id_opt {
            stmt.query_map(params![aid], Self::row_to_item)?
                .collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], Self::row_to_item)?
                .collect::<Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    pub fn set_favorite(&self, media_ids: &[i64], favorite: bool) -> DbResult<()> {
        let mut conn = self.db.connect()?;
        let tx = conn.transaction()?;
        let val = if favorite { 1 } else { 0 };
        for &id in media_ids {
            tx.execute("UPDATE media_items SET is_favorite = ?1 WHERE id = ?2", params![val, id])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn set_archived(&self, media_ids: &[i64], archived: bool) -> DbResult<()> {
        let mut conn = self.db.connect()?;
        let tx = conn.transaction()?;
        let val = if archived { 1 } else { 0 };
        for &id in media_ids {
            tx.execute("UPDATE media_items SET is_archived = ?1 WHERE id = ?2", params![val, id])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn move_to_trash(&self, media_ids: &[i64]) -> DbResult<()> {
        let mut conn = self.db.connect()?;
        let tx = conn.transaction()?;
        for &id in media_ids {
            tx.execute(
                "UPDATE media_items SET is_trashed = 1, trashed_at = datetime('now') WHERE id = ?1",
                params![id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn restore_from_trash(&self, media_ids: &[i64]) -> DbResult<()> {
        let mut conn = self.db.connect()?;
        let tx = conn.transaction()?;
        for &id in media_ids {
            tx.execute(
                "UPDATE media_items SET is_trashed = 0, trashed_at = NULL WHERE id = ?1",
                params![id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn permanently_delete(&self, media_ids: &[i64]) -> DbResult<()> {
        let mut conn = self.db.connect()?;
        let tx = conn.transaction()?;
        for &id in media_ids {
            tx.execute("DELETE FROM media_items WHERE id = ?1", params![id])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn update_item_metadata(
        &self,
        media_id: i64,
        notes: Option<&str>,
        location_label: Option<&str>,
    ) -> DbResult<()> {
        let conn = self.db.connect()?;
        conn.execute(
            "UPDATE media_items SET notes = COALESCE(?1, notes), location_label = COALESCE(?2, location_label) WHERE id = ?3",
            params![notes, location_label, media_id],
        )?;
        Ok(())
    }

    pub fn update_thumbnail(&self, media_id: i64, thumb_relpath: &str) -> DbResult<()> {
        let conn = self.db.connect()?;
        conn.execute(
            "UPDATE media_items SET thumb_relpath = ?1 WHERE id = ?2",
            params![thumb_relpath, media_id],
        )?;
        Ok(())
    }

    pub fn create_album(&self, name: &str, description: &str) -> DbResult<i64> {
        let conn = self.db.connect()?;
        conn.execute(
            "INSERT INTO albums (name, description) VALUES (?1, ?2)",
            params![name, description],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_albums(&self) -> DbResult<Vec<Album>> {
        let conn = self.db.connect()?;
        let mut stmt = conn.prepare(
            "SELECT a.id, a.name, a.description, a.notes, a.location_label, a.cover_media_id, a.sort_mode,
                    (SELECT COUNT(*) FROM album_items ai JOIN media_items m ON m.id = ai.media_id
                     WHERE ai.album_id = a.id AND m.is_trashed=0 AND m.is_locked=0) AS cnt
             FROM albums a ORDER BY a.updated_at DESC, a.id DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Album {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    description: r.get(2)?,
                    notes: r.get(3)?,
                    location_label: r.get(4)?,
                    cover_media_id: r.get(5)?,
                    sort_mode: r.get(6)?,
                    item_count: r.get(7)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn add_to_album(&self, album_id: i64, media_ids: &[i64]) -> DbResult<()> {
        let mut conn = self.db.connect()?;
        let tx = conn.transaction()?;
        let mut pos: i64 = tx.query_row(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM album_items WHERE album_id = ?1",
            params![album_id],
            |r| r.get(0),
        )?;
        for &mid in media_ids {
            tx.execute(
                "INSERT OR IGNORE INTO album_items (album_id, media_id, position) VALUES (?1, ?2, ?3)",
                params![album_id, mid, pos],
            )?;
            pos += 1;
        }
        tx.execute(
            "UPDATE albums SET updated_at = datetime('now'), cover_media_id = COALESCE(cover_media_id, ?1) WHERE id = ?2",
            params![media_ids.first().copied(), album_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn rename_album(&self, album_id: i64, new_name: &str) -> DbResult<()> {
        let conn = self.db.connect()?;
        conn.execute(
            "UPDATE albums SET name = ?1, updated_at = datetime('now') WHERE id = ?2",
            params![new_name.trim(), album_id],
        )?;
        Ok(())
    }

    pub fn remove_from_album(&self, album_id: i64, media_ids: &[i64]) -> DbResult<()> {
        let mut conn = self.db.connect()?;
        let tx = conn.transaction()?;
        for &mid in media_ids {
            tx.execute(
                "DELETE FROM album_items WHERE album_id = ?1 AND media_id = ?2",
                params![album_id, mid],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn delete_album(&self, album_id: i64) -> DbResult<()> {
        let conn = self.db.connect()?;
        conn.execute("DELETE FROM albums WHERE id = ?1", params![album_id])?;
        Ok(())
    }

    pub fn add_watched_folder(&self, folder_path: &str, import_mode: &str) -> DbResult<i64> {
        let conn = self.db.connect()?;
        conn.execute(
            "INSERT OR IGNORE INTO watched_folders (folder_path, import_mode) VALUES (?1, ?2)",
            params![folder_path, import_mode],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_watched_folders(&self) -> DbResult<Vec<WatchedFolder>> {
        let conn = self.db.connect()?;
        let mut stmt = conn.prepare("SELECT id, folder_path, import_mode, enabled FROM watched_folders ORDER BY id ASC")?;
        let rows = stmt
            .query_map([], |r| {
                Ok(WatchedFolder {
                    id: r.get(0)?,
                    folder_path: r.get(1)?,
                    import_mode: r.get(2)?,
                    enabled: r.get::<_, i64>(3)? != 0,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn count_active_media(&self) -> DbResult<i64> {
        let conn = self.db.connect_readonly()?;
        Ok(conn.query_row(
            "SELECT COUNT(*) FROM media_items WHERE is_trashed=0 AND is_locked=0",
            [],
            |r| r.get(0),
        )?)
    }

    pub fn update_media_exif(
        &self,
        media_id: i64,
        date_taken: Option<&str>,
        camera_make: Option<&str>,
        camera_model: Option<&str>,
        gps_lat: Option<f64>,
        gps_lon: Option<f64>,
        orientation: i32,
        location_label: Option<&str>,
    ) -> DbResult<()> {
        let conn = self.db.connect()?;
        conn.execute(
            "UPDATE media_items SET date_taken = COALESCE(?1, date_taken), camera_make = COALESCE(?2, camera_make), camera_model = COALESCE(?3, camera_model), gps_lat = COALESCE(?4, gps_lat), gps_lon = COALESCE(?5, gps_lon), orientation = ?6, location_label = COALESCE(?7, location_label) WHERE id = ?8",
            params![date_taken, camera_make, camera_model, gps_lat, gps_lon, orientation, location_label, media_id],
        )?;
        Ok(())
    }
}
