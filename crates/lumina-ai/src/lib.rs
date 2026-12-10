pub mod duplicates;
pub mod events;
pub mod faces;
pub mod memories;
pub mod nl_search;
pub mod registry;
pub mod tokenizer;

pub use duplicates::{find_exact_duplicates, find_similar_photos, sort_best_first, DuplicateGroup};
pub use faces::{find_face_model, run_smart_gps_and_faces_scan, FaceDetector, SmartScanSummary, FACE_MODEL_FILENAME};
pub use events::{detect_and_save_events, SuggestedEvent};
pub use memories::{generate_memories, MemoryCard};
pub use nl_search::{parse_natural_query, SearchCriteria};
pub use registry::{ModelInfo, OfflineModelRegistry};
pub use tokenizer::{ClipBPETokenizer, CLIP_CONTEXT_LEN, CLIP_EOT_TOKEN, CLIP_SOT_TOKEN};

#[cfg(test)]
mod tests {
    use super::*;
    use lumina_db::MediaItem;
    use std::collections::HashMap;

    fn mock_item(id: i64, sha: &str, phash: &str, date: &str, quality: f64, fav: bool) -> MediaItem {
        MediaItem {
            id,
            file_path: format!("C:\\p\\img_{id}.jpg"),
            original_filename: format!("img_{id}.jpg"),
            media_type: "photo".into(),
            mime_type: Some("image/jpeg".into()),
            file_size: 1000 * id,
            sha256: sha.into(),
            phash: Some(phash.into()),
            width: Some(1200),
            height: Some(800),
            duration_ms: None,
            date_taken: date.into(),
            date_added: date.into(),
            file_mtime: 0.0,
            camera_make: None,
            camera_model: None,
            gps_lat: None,
            gps_lon: None,
            orientation: 1,
            is_favorite: fav,
            is_archived: false,
            is_trashed: false,
            is_locked: false,
            import_mode: "index".into(),
            thumb_relpath: None,
            trashed_at: None,
            notes: None,
            location_label: None,
            quality_score: quality,
            stack_id: None,
        }
    }

    #[test]
    fn nl_query_parser_extracts_filters() {
        let c = parse_natural_query("favorite videos from august 2026 wedding flower");
        assert_eq!(c.media_type.as_deref(), Some("video"));
        assert!(c.favorites_only);
        assert_eq!(c.year, Some(2026));
        assert_eq!(c.month, Some(8));
        assert_eq!(c.keywords, vec!["wedding", "flower"]);
    }

    #[test]
    fn clip_bpe_tokenizer_roundtrip() {
        let mut enc = HashMap::new();
        enc.insert("cat</w>".into(), 2368);
        let tok = ClipBPETokenizer::from_maps(enc, vec![("c".into(), "a".into()), ("ca".into(), "t</w>".into())]);
        let ids = tok.encode("Cat");
        assert_eq!(ids[0], CLIP_SOT_TOKEN);
        assert_eq!(ids[1], 2368);
        assert_eq!(ids[2], CLIP_EOT_TOKEN);
    }

    #[test]
    fn duplicates_and_memories_work() {
        let items = vec![
            mock_item(1, "same_sha", "0000000000000000", "2026-08-13 10:00:00", 50.0, true),
            mock_item(2, "same_sha", "0000000000000001", "2026-08-13 10:01:00", 95.0, false),
            mock_item(3, "other_sha", "ffffffffffffffff", "2026-08-13 10:02:00", 80.0, false),
        ];
        let exact = find_exact_duplicates(&items);
        assert_eq!(exact.len(), 1);
        assert_eq!(exact[0].items[0].id, 2); // highest quality first

        let sim = find_similar_photos(&items, 4);
        assert_eq!(sim.len(), 1);

        let mems = generate_memories(&items);
        assert!(mems.iter().any(|m| m.key == "favorites_collection"));
        assert!(mems.iter().any(|m| m.key == "best_of_2026"));
    }
}