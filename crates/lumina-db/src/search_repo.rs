use crate::connection::Database;
use crate::error::DbResult;
use crate::people_repo::{decode_vec_f32, encode_vec_f32};
use rusqlite::params;

pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0f32;
    let mut na = 0.0f32;
    let mut nb = 0.0f32;
    for (&x, &y) in a.iter().zip(b.iter()) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    let denom = na.sqrt() * nb.sqrt();
    if denom <= 1e-8 { 0.0 } else { dot / denom }
}

pub fn haversine_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = 6371.0_f64;
    let dlat = (lat2 - lat1).to_radians();
    let dlon = (lon2 - lon1).to_radians();
    let a = (dlat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (dlon / 2.0).sin().powi(2);
    2.0 * r * a.sqrt().atan2((1.0 - a).sqrt())
}

#[derive(Debug, Clone)]
pub struct SearchAndPlacesRepository {
    db: Database,
}

impl SearchAndPlacesRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn save_intel_results(
        &self,
        media_id: i64,
        ocr_text: &str,
        ocr_engine: &str,
        tags: &[(&str, &str, f32)],
    ) -> DbResult<()> {
        let mut conn = self.db.connect()?;
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO media_ocr (media_id, extracted_text, engine, updated_at)
             VALUES (?1, ?2, ?3, datetime('now'))
             ON CONFLICT(media_id) DO UPDATE SET extracted_text=excluded.extracted_text, engine=excluded.engine, updated_at=datetime('now')",
            params![media_id, ocr_text, ocr_engine],
        )?;
        tx.execute("DELETE FROM media_tags WHERE media_id = ?1", params![media_id])?;
        for &(tag, cat, conf) in tags {
            tx.execute(
                "INSERT OR REPLACE INTO media_tags (media_id, tag, category, confidence) VALUES (?1, ?2, ?3, ?4)",
                params![media_id, tag, cat, conf],
            )?;
        }
        tx.execute(
            "INSERT INTO ai_scan_state (media_id, intel_engine, intel_scanned_at)
             VALUES (?1, ?2, datetime('now'))
             ON CONFLICT(media_id) DO UPDATE SET intel_engine=excluded.intel_engine, intel_scanned_at=datetime('now')",
            params![media_id, ocr_engine],
        )?;
        tx.commit()?;
        self.refresh_fts_for_media(media_id)?;
        Ok(())
    }

    pub fn refresh_fts_for_media(&self, media_id: i64) -> DbResult<()> {
        let mut conn = self.db.connect()?;
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM media_fts WHERE media_id = ?1", params![media_id])?;
        tx.execute(
            "INSERT INTO media_fts (media_id, filename, ocr_text, tags, people, location, notes, camera)
             SELECT
                m.id,
                m.original_filename,
                COALESCE((SELECT extracted_text FROM media_ocr o WHERE o.media_id = m.id), ''),
                COALESCE((SELECT group_concat(tag, ' ') FROM media_tags t WHERE t.media_id = m.id), ''),
                COALESCE((SELECT group_concat(COALESCE(p.name, ''), ' ') FROM faces f JOIN people p ON p.id = f.person_id WHERE f.media_id = m.id), ''),
                COALESCE(m.location_label, ''),
                COALESCE(m.notes, ''),
                TRIM(COALESCE(m.camera_make, '') || ' ' || COALESCE(m.camera_model, ''))
             FROM media_items m WHERE m.id = ?1 AND m.is_trashed = 0 AND m.is_locked = 0",
            params![media_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn search_fts(&self, query: &str, limit: i64) -> DbResult<Vec<i64>> {
        let conn = self.db.connect()?;
        let mut stmt = conn.prepare(
            "SELECT CAST(media_id AS INTEGER) FROM media_fts WHERE media_fts MATCH ?1 LIMIT ?2",
        )?;
        let ids = stmt
            .query_map(params![query, limit], |r| r.get::<_, i64>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ids)
    }

    pub fn save_semantic_embedding(&self, media_id: i64, model_name: &str, embedding: &[f32]) -> DbResult<()> {
        let conn = self.db.connect()?;
        let blob = encode_vec_f32(embedding);
        conn.execute(
            "INSERT INTO media_semantic_embeddings (media_id, model_name, embedding, embedding_dim, updated_at)
             VALUES (?1, ?2, ?3, ?4, datetime('now'))
             ON CONFLICT(media_id) DO UPDATE SET model_name=excluded.model_name, embedding=excluded.embedding, embedding_dim=excluded.embedding_dim, updated_at=datetime('now')",
            params![media_id, model_name, blob, embedding.len() as i64],
        )?;
        Ok(())
    }

    pub fn search_semantic_cosine(&self, query_vec: &[f32], top_k: usize, min_score: f32) -> DbResult<Vec<(i64, f32)>> {
        let conn = self.db.connect()?;
        let mut stmt = conn.prepare(
            "SELECT e.media_id, e.embedding
             FROM media_semantic_embeddings e
             JOIN media_items m ON m.id = e.media_id
             WHERE m.is_trashed = 0 AND m.is_locked = 0",
        )?;
        let mut scored: Vec<(i64, f32)> = stmt
            .query_map([], |r| {
                let id: i64 = r.get(0)?;
                let blob: Vec<u8> = r.get(1)?;
                Ok((id, blob))
            })?
            .filter_map(|res| res.ok())
            .filter_map(|(id, blob)| {
                let vec = decode_vec_f32(&blob);
                let sim = cosine_similarity(query_vec, &vec);
                if sim >= min_score { Some((id, sim)) } else { None }
            })
            .collect();
        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        scored.truncate(top_k);
        Ok(scored)
    }
}
#[derive(Debug, Clone)]
pub struct PlaceCluster {
    pub label: String,
    pub lat: f64,
    pub lon: f64,
    pub media_ids: Vec<i64>,
}

impl SearchAndPlacesRepository {
    pub fn list_place_clusters(&self, radius_km: f64) -> DbResult<Vec<PlaceCluster>> {
        let conn = self.db.connect()?;
        let mut stmt = conn.prepare(
            "SELECT id, gps_lat, gps_lon, COALESCE(location_label, '')
             FROM media_items
             WHERE is_trashed = 0 AND is_locked = 0 AND gps_lat IS NOT NULL AND gps_lon IS NOT NULL
             ORDER BY date_taken DESC",
        )?;
        let points: Vec<(i64, f64, f64, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<Result<Vec<_>, _>>()?;

        let mut clusters: Vec<PlaceCluster> = Vec::new();
        for (id, lat, lon, loc) in points {
            let mut placed = false;
            for c in &mut clusters {
                if haversine_km(c.lat, c.lon, lat, lon) <= radius_km {
                    let n = c.media_ids.len() as f64;
                    c.lat = (c.lat * n + lat) / (n + 1.0);
                    c.lon = (c.lon * n + lon) / (n + 1.0);
                    if c.label.starts_with("GPS ") && !loc.trim().is_empty() {
                        c.label = loc.trim().to_string();
                    }
                    c.media_ids.push(id);
                    placed = true;
                    break;
                }
            }
            if !placed {
                let label = if loc.trim().is_empty() {
                    format!("GPS {:.3}, {:.3}", lat, lon)
                } else {
                    loc.trim().to_string()
                };
                clusters.push(PlaceCluster { label, lat, lon, media_ids: vec![id] });
            }
        }
        clusters.sort_by(|a, b| b.media_ids.len().cmp(&a.media_ids.len()));
        Ok(clusters)
    }
}
impl SearchAndPlacesRepository {
    pub fn list_documents(&self, category_filter: Option<&str>) -> DbResult<Vec<crate::media_repo::MediaItem>> {
        let conn = self.db.connect()?;
        let base = "SELECT DISTINCT m.id, m.file_path, m.original_filename, m.media_type, m.mime_type, m.file_size, m.sha256, m.phash,
                           m.width, m.height, m.duration_ms, m.date_taken, m.date_added, m.file_mtime, m.camera_make, m.camera_model,
                           m.gps_lat, m.gps_lon, m.orientation, m.is_favorite, m.is_archived, m.is_trashed, m.is_locked, m.import_mode,
                           m.thumb_relpath, m.trashed_at, m.notes, m.location_label, m.quality_score, m.stack_id
                    FROM media_items m
                    JOIN media_tags t ON t.media_id = m.id
                    WHERE t.category = 'document_category' AND m.is_trashed = 0 AND m.is_locked = 0";
        if let Some(cat) = category_filter {
            let sql = format!("{base} AND LOWER(t.tag) LIKE LOWER(?1) ORDER BY m.date_taken DESC, m.id DESC");
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt
                .query_map(params![format!("%{cat}%")], crate::media_repo::MediaRepository::row_to_item)?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        } else {
            let sql = format!("{base} ORDER BY m.date_taken DESC, m.id DESC");
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt
                .query_map([], crate::media_repo::MediaRepository::row_to_item)?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        }
    }

    pub fn search_tags_and_people(&self, keyword: &str) -> DbResult<Vec<i64>> {
        let conn = self.db.connect()?;
        let pat = format!("%{}%", keyword.trim().to_ascii_lowercase());
        let mut stmt = conn.prepare(
            "SELECT DISTINCT media_id FROM media_tags WHERE LOWER(tag) LIKE ?1
             UNION
             SELECT DISTINCT f.media_id FROM faces f
             JOIN people p ON p.id = f.person_id
             WHERE LOWER(COALESCE(p.name, '')) LIKE ?1
             UNION
             SELECT DISTINCT media_id FROM media_ocr WHERE LOWER(extracted_text) LIKE ?1",
        )?;
        let ids = stmt
            .query_map(params![pat], |r| r.get::<_, i64>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ids)
    }
}