use crate::connection::Database;
use crate::error::DbResult;
use rusqlite::params;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonRecord {
    pub id: i64,
    pub name: Option<String>,
    pub entity_type: String,
    pub species: Option<String>,
    pub cover_face_id: Option<i64>,
    pub is_hidden_from_memories: bool,
    pub face_count: i64,
}

impl PersonRecord {
    pub fn display_name(&self) -> String {
        if let Some(n) = &self.name {
            if !n.trim().is_empty() {
                return n.clone();
            }
        }
        if self.entity_type == "pet" {
            format!("Pet #{}", self.id)
        } else {
            format!("Person #{}", self.id)
        }
    }
}

pub fn encode_vec_f32(vec: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(vec.len() * 4);
    for &v in vec {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

pub fn decode_vec_f32(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

#[derive(Debug, Clone)]
pub struct PeopleRepository {
    db: Database,
}

impl PeopleRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn create_person(&self, name: Option<&str>, entity_type: &str, species: Option<&str>) -> DbResult<i64> {
        let conn = self.db.connect()?;
        conn.execute(
            "INSERT INTO people (name, entity_type, species) VALUES (?1, ?2, ?3)",
            params![name, entity_type, species],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn rename_person(&self, person_id: i64, new_name: &str) -> DbResult<()> {
        let conn = self.db.connect()?;
        conn.execute(
            "UPDATE people SET name = ?1, updated_at = datetime('now') WHERE id = ?2",
            params![new_name, person_id],
        )?;
        Ok(())
    }

    pub fn merge_people(&self, source_id: i64, target_id: i64) -> DbResult<()> {
        if source_id == target_id {
            return Ok(());
        }
        let mut conn = self.db.connect()?;
        let tx = conn.transaction()?;
        tx.execute("UPDATE faces SET person_id = ?1 WHERE person_id = ?2", params![target_id, source_id])?;
        tx.execute("DELETE FROM people WHERE id = ?1", params![source_id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn list_people(&self, entity_type: Option<&str>) -> DbResult<Vec<PersonRecord>> {
        let conn = self.db.connect()?;
        let sql = match entity_type {
            Some(_) => "SELECT p.id, p.name, p.entity_type, p.species, p.cover_face_id, p.is_hidden_from_memories,
                               (SELECT COUNT(*) FROM faces f WHERE f.person_id = p.id) AS cnt
                        FROM people p WHERE p.entity_type = ?1 ORDER BY cnt DESC, p.id ASC",
            None => "SELECT p.id, p.name, p.entity_type, p.species, p.cover_face_id, p.is_hidden_from_memories,
                            (SELECT COUNT(*) FROM faces f WHERE f.person_id = p.id) AS cnt
                     FROM people p ORDER BY cnt DESC, p.id ASC",
        };
        let mut stmt = conn.prepare(sql)?;
        let mapper = |r: &rusqlite::Row<'_>| -> rusqlite::Result<PersonRecord> {
            Ok(PersonRecord {
                id: r.get(0)?,
                name: r.get(1)?,
                entity_type: r.get(2)?,
                species: r.get(3)?,
                cover_face_id: r.get(4)?,
                is_hidden_from_memories: r.get::<_, i64>(5)? != 0,
                face_count: r.get(6)?,
            })
        };
        let rows = if let Some(et) = entity_type {
            stmt.query_map(params![et], mapper)?.collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], mapper)?.collect::<Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    pub fn wipe_all_biometrics(&self) -> DbResult<(usize, usize)> {
        let mut conn = self.db.connect()?;
        let tx = conn.transaction()?;
        let faces_del = tx.execute("DELETE FROM faces", [])?;
        let people_del = tx.execute("DELETE FROM people", [])?;
        tx.execute("UPDATE ai_scan_state SET faces_engine = NULL, faces_scanned_at = NULL", [])?;
        tx.commit()?;
        Ok((faces_del, people_del))
    }
}