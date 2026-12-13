use crate::connection::Database;
use crate::error::DbResult;
use rusqlite::params;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventRecord {
    pub id: i64,
    pub name: String,
    pub event_type: String,
    pub status: String,
    pub start_date: String,
    pub end_date: String,
    pub location_label: String,
    pub cover_media_id: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct EventsAndMemoriesRepository {
    db: Database,
}

impl EventsAndMemoriesRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn create_event(&self, name: &str, event_type: &str, status: &str, start_date: &str, end_date: &str) -> DbResult<i64> {
        let conn = self.db.connect()?;
        conn.execute(
            "INSERT INTO events (name, event_type, status, start_date, end_date) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![name, event_type, status, start_date, end_date],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn confirm_event(&self, event_id: i64) -> DbResult<()> {
        let conn = self.db.connect()?;
        conn.execute("UPDATE events SET status = 'confirmed', updated_at = datetime('now') WHERE id = ?1", params![event_id])?;
        Ok(())
    }

    pub fn rename_event(&self, event_id: i64, new_name: &str) -> DbResult<()> {
        let conn = self.db.connect()?;
        conn.execute(
            "UPDATE events SET name = ?1, status = 'confirmed' WHERE id = ?2",
            rusqlite::params![new_name.trim(), event_id],
        )?;
        Ok(())
    }

    pub fn delete_event(&self, event_id: i64) -> DbResult<()> {
        let conn = self.db.connect()?;
        conn.execute("DELETE FROM events WHERE id = ?1", rusqlite::params![event_id])?;
        Ok(())
    }

    pub fn list_events(&self) -> DbResult<Vec<EventRecord>> {
        let conn = self.db.connect()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, event_type, status, start_date, end_date, location_label, cover_media_id
             FROM events ORDER BY start_date DESC, id DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(EventRecord {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    event_type: r.get(2)?,
                    status: r.get(3)?,
                    start_date: r.get(4)?,
                    end_date: r.get(5)?,
                    location_label: r.get(6)?,
                    cover_media_id: r.get(7)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn add_memory_exclusion(&self, exclusion_type: &str, value: &str) -> DbResult<()> {
        let conn = self.db.connect()?;
        conn.execute(
            "INSERT OR IGNORE INTO memory_exclusions (exclusion_type, value) VALUES (?1, ?2)",
            params![exclusion_type, value],
        )?;
        Ok(())
    }
}