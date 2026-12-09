pub mod connection;
pub mod edits_repo;
pub mod error;
pub mod events_repo;
pub mod media_repo;
pub mod migrations;
pub mod people_repo;
pub mod search_repo;
pub mod vault_repo;

pub use connection::Database;
pub use edits_repo::EditsRepository;
pub use error::{DbError, DbResult};
pub use events_repo::{EventRecord, EventsAndMemoriesRepository};
pub use media_repo::{Album, LibraryScope, MediaItem, MediaRepository, NewMediaItem, WatchedFolder};
pub use migrations::run_migrations;
pub use people_repo::{decode_vec_f32, encode_vec_f32, PeopleRepository, PersonRecord};
pub use search_repo::{cosine_similarity, haversine_km, PlaceCluster, SearchAndPlacesRepository};
pub use vault_repo::{VaultItemRow, VaultRepository};

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn sample_media(path: &str, name: &str, date: &str) -> NewMediaItem {
        NewMediaItem {
            file_path: path.into(),
            original_filename: name.into(),
            media_type: "photo".into(),
            mime_type: Some("image/jpeg".into()),
            file_size: 2048,
            sha256: "abc123".into(),
            phash: Some("ff00ff00".into()),
            width: Some(1200),
            height: Some(1600),
            duration_ms: None,
            date_taken: date.into(),
            file_mtime: 1700000000.0,
            camera_make: Some("Canon".into()),
            camera_model: Some("EOS R6".into()),
            gps_lat: Some(34.74),
            gps_lon: Some(10.76),
            orientation: 1,
            import_mode: "index".into(),
            thumb_relpath: Some("ab/abc123.webp".into()),
            quality_score: 92.5,
        }
    }

    #[test]
    fn migrations_v1_to_v8_are_idempotent() {
        let dir = tempdir().unwrap();
        let db = Database::new(dir.path().join("lumina.db")).unwrap();
        assert_eq!(run_migrations(&db).unwrap(), 8);
        assert_eq!(run_migrations(&db).unwrap(), 8);
    }

    #[test]
    fn media_albums_edits_people_fts_and_semantic_parity() {
        let dir = tempdir().unwrap();
        let db = Database::new(dir.path().join("lumina.db")).unwrap();
        run_migrations(&db).unwrap();

        let media = MediaRepository::new(db.clone());
        let edits = EditsRepository::new(db.clone());
        let people = PeopleRepository::new(db.clone());
        let search = SearchAndPlacesRepository::new(db.clone());
        let events = EventsAndMemoriesRepository::new(db.clone());

        let m1 = media.insert_media(&sample_media("C:\\p\\flower.jpg", "flower.jpg", "2026-08-13 10:00:00")).unwrap();
        assert!(media.path_exists("C:\\p\\flower.jpg").unwrap());

        media.set_favorite(&[m1], true).unwrap();
        assert_eq!(media.list_scope(LibraryScope::Favorites, "newest").unwrap().len(), 1);

        media.move_to_trash(&[m1]).unwrap();
        assert_eq!(media.list_scope(LibraryScope::Photos, "newest").unwrap().len(), 0);
        assert_eq!(media.list_scope(LibraryScope::Trash, "newest").unwrap().len(), 1);
        media.restore_from_trash(&[m1]).unwrap();
        assert_eq!(media.list_scope(LibraryScope::Photos, "newest").unwrap().len(), 1);

        let alb = media.create_album("Summer", "Trip").unwrap();
        media.add_to_album(alb, &[m1]).unwrap();
        assert_eq!(media.list_scope(LibraryScope::Album(alb), "newest").unwrap().len(), 1);

        edits.save_edit_params(m1, r#"{"brightness":12.0}"#).unwrap();
        assert!(edits.has_edits(m1).unwrap());

        let p1 = people.create_person(Some("Nour"), "person", None).unwrap();
        assert_eq!(people.list_people(Some("person")).unwrap()[0].display_name(), "Nour");
        people.rename_person(p1, "Nawara").unwrap();
        assert_eq!(people.list_people(None).unwrap()[0].display_name(), "Nawara");

        search.save_intel_results(m1, "wedding bouquet", "rapidocr", &[("flower", "object", 0.95)]).unwrap();
        let fts_hits = search.search_fts("flower", 10).unwrap();
        assert_eq!(fts_hits, vec![m1]);

        search.save_semantic_embedding(m1, "clip-vit-b32", &[1.0, 0.0, 0.0]).unwrap();
        let sem_hits = search.search_semantic_cosine(&[0.99, 0.05, 0.0], 5, 0.5).unwrap();
        assert_eq!(sem_hits[0].0, m1);

        let ev = events.create_event("Wedding", "occasion", "suggested", "2026-08-13", "2026-08-14").unwrap();
        events.confirm_event(ev).unwrap();
        assert_eq!(events.list_events().unwrap()[0].status, "confirmed");

        let (_f, p_del) = people.wipe_all_biometrics().unwrap();
        assert_eq!(p_del, 1);
    }
}