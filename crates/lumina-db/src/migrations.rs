use crate::connection::Database;
use crate::error::DbResult;
use rusqlite::params;

pub const MIGRATIONS: &[(i32, &str, &str)] = &[
    (
        1,
        "initial_milestone1_schema",
        r#"
        CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            applied_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        CREATE TABLE IF NOT EXISTS media_items (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            file_path TEXT NOT NULL UNIQUE,
            original_filename TEXT NOT NULL,
            media_type TEXT NOT NULL CHECK(media_type IN ('photo', 'video')),
            mime_type TEXT,
            file_size INTEGER NOT NULL,
            sha256 TEXT NOT NULL,
            phash TEXT,
            width INTEGER,
            height INTEGER,
            duration_ms INTEGER,
            date_taken TEXT NOT NULL,
            date_added TEXT NOT NULL DEFAULT (datetime('now')),
            file_mtime REAL NOT NULL,
            camera_make TEXT,
            camera_model TEXT,
            gps_lat REAL,
            gps_lon REAL,
            orientation INTEGER DEFAULT 1,
            is_favorite INTEGER NOT NULL DEFAULT 0,
            is_archived INTEGER NOT NULL DEFAULT 0,
            is_trashed INTEGER NOT NULL DEFAULT 0,
            is_locked INTEGER NOT NULL DEFAULT 0,
            import_mode TEXT NOT NULL DEFAULT 'index' CHECK(import_mode IN ('index', 'copy')),
            thumb_relpath TEXT
        );

        CREATE INDEX IF NOT EXISTS idx_media_timeline
            ON media_items (is_trashed, is_archived, is_locked, date_taken DESC);
        CREATE INDEX IF NOT EXISTS idx_media_type
            ON media_items (media_type, is_trashed, date_taken DESC);
        CREATE INDEX IF NOT EXISTS idx_media_added
            ON media_items (is_trashed, date_added DESC);
        CREATE INDEX IF NOT EXISTS idx_media_sha256
            ON media_items (sha256);

        CREATE TABLE IF NOT EXISTS import_sessions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            source_path TEXT NOT NULL,
            import_mode TEXT NOT NULL CHECK(import_mode IN ('index', 'copy')),
            destination_dir TEXT,
            status TEXT NOT NULL CHECK(status IN ('running', 'paused', 'completed', 'cancelled', 'failed')),
            total_files INTEGER NOT NULL DEFAULT 0,
            processed_files INTEGER NOT NULL DEFAULT 0,
            imported_files INTEGER NOT NULL DEFAULT 0,
            skipped_files INTEGER NOT NULL DEFAULT 0,
            error_count INTEGER NOT NULL DEFAULT 0,
            started_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now')),
            completed_at TEXT
        );

        CREATE TABLE IF NOT EXISTS import_session_files (
            session_id INTEGER NOT NULL REFERENCES import_sessions(id) ON DELETE CASCADE,
            source_file TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'pending'
                CHECK(status IN ('pending', 'imported', 'skipped', 'error')),
            error_message TEXT,
            PRIMARY KEY (session_id, source_file)
        );

        CREATE TABLE IF NOT EXISTS import_errors (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            session_id INTEGER REFERENCES import_sessions(id) ON DELETE SET NULL,
            file_path TEXT NOT NULL,
            reason TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        "#,
    ),
    (
        2,
        "milestone2_albums_stacks_trash_watcher",
        r#"
        ALTER TABLE media_items ADD COLUMN trashed_at TEXT;
        ALTER TABLE media_items ADD COLUMN notes TEXT;
        ALTER TABLE media_items ADD COLUMN location_label TEXT;
        ALTER TABLE media_items ADD COLUMN quality_score REAL NOT NULL DEFAULT 0.0;
        ALTER TABLE media_items ADD COLUMN stack_id INTEGER;

        CREATE INDEX IF NOT EXISTS idx_media_favorite
            ON media_items (is_favorite, is_trashed, is_locked, date_taken DESC);
        CREATE INDEX IF NOT EXISTS idx_media_archived
            ON media_items (is_archived, is_trashed, is_locked, date_taken DESC);
        CREATE INDEX IF NOT EXISTS idx_media_trashed
            ON media_items (is_trashed, trashed_at DESC);
        CREATE INDEX IF NOT EXISTS idx_media_phash
            ON media_items (phash);
        CREATE INDEX IF NOT EXISTS idx_media_stack
            ON media_items (stack_id);

        CREATE TABLE IF NOT EXISTS albums (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT '',
            notes TEXT NOT NULL DEFAULT '',
            location_label TEXT NOT NULL DEFAULT '',
            cover_media_id INTEGER REFERENCES media_items(id) ON DELETE SET NULL,
            sort_mode TEXT NOT NULL DEFAULT 'newest'
                CHECK(sort_mode IN ('newest', 'oldest', 'custom')),
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        CREATE TABLE IF NOT EXISTS album_items (
            album_id INTEGER NOT NULL REFERENCES albums(id) ON DELETE CASCADE,
            media_id INTEGER NOT NULL REFERENCES media_items(id) ON DELETE CASCADE,
            position INTEGER NOT NULL DEFAULT 0,
            added_at TEXT NOT NULL DEFAULT (datetime('now')),
            PRIMARY KEY (album_id, media_id)
        );

        CREATE INDEX IF NOT EXISTS idx_album_items_order
            ON album_items (album_id, position ASC);

        CREATE TABLE IF NOT EXISTS photo_stacks (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            best_media_id INTEGER REFERENCES media_items(id) ON DELETE SET NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        CREATE TABLE IF NOT EXISTS watched_folders (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            folder_path TEXT NOT NULL UNIQUE,
            import_mode TEXT NOT NULL DEFAULT 'index' CHECK(import_mode IN ('index', 'copy')),
            enabled INTEGER NOT NULL DEFAULT 1,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        "#,
    ),
    (
        3,
        "milestone3_people_pets_faces_biometrics",
        r#"
        CREATE TABLE IF NOT EXISTS people (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT,
            entity_type TEXT NOT NULL DEFAULT 'person' CHECK(entity_type IN ('person', 'pet')),
            species TEXT,
            cover_face_id INTEGER,
            is_hidden_from_memories INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        CREATE INDEX IF NOT EXISTS idx_people_type
            ON people (entity_type, is_hidden_from_memories);

        CREATE TABLE IF NOT EXISTS faces (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            media_id INTEGER NOT NULL REFERENCES media_items(id) ON DELETE CASCADE,
            entity_type TEXT NOT NULL DEFAULT 'person' CHECK(entity_type IN ('person', 'pet')),
            species TEXT,
            bbox_x REAL NOT NULL DEFAULT 0.0,
            bbox_y REAL NOT NULL DEFAULT 0.0,
            bbox_w REAL NOT NULL DEFAULT 0.0,
            bbox_h REAL NOT NULL DEFAULT 0.0,
            det_confidence REAL NOT NULL DEFAULT 1.0,
            match_confidence REAL,
            is_manual INTEGER NOT NULL DEFAULT 0,
            embedding BLOB,
            embedding_dim INTEGER NOT NULL DEFAULT 0,
            embedding_model TEXT NOT NULL DEFAULT '',
            person_id INTEGER REFERENCES people(id) ON DELETE SET NULL,
            crop_relpath TEXT,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        CREATE INDEX IF NOT EXISTS idx_faces_media ON faces (media_id);
        CREATE INDEX IF NOT EXISTS idx_faces_person ON faces (person_id);
        CREATE INDEX IF NOT EXISTS idx_faces_entity ON faces (entity_type, person_id);

        CREATE TABLE IF NOT EXISTS ai_scan_state (
            media_id INTEGER PRIMARY KEY REFERENCES media_items(id) ON DELETE CASCADE,
            faces_engine TEXT,
            faces_scanned_at TEXT
        );
        "#,
    ),
    (
        4,
        "milestone4_search_ocr_categories_places",
        r#"
        ALTER TABLE ai_scan_state ADD COLUMN intel_engine TEXT;
        ALTER TABLE ai_scan_state ADD COLUMN intel_scanned_at TEXT;

        CREATE TABLE IF NOT EXISTS media_tags (
            media_id INTEGER NOT NULL REFERENCES media_items(id) ON DELETE CASCADE,
            tag TEXT NOT NULL,
            category TEXT NOT NULL CHECK(category IN ('object', 'scene', 'document_category', 'color')),
            confidence REAL NOT NULL DEFAULT 1.0,
            source TEXT NOT NULL DEFAULT 'local',
            PRIMARY KEY (media_id, tag, category)
        );

        CREATE INDEX IF NOT EXISTS idx_media_tags_lookup
            ON media_tags (category, tag, media_id);

        CREATE TABLE IF NOT EXISTS media_ocr (
            media_id INTEGER PRIMARY KEY REFERENCES media_items(id) ON DELETE CASCADE,
            extracted_text TEXT NOT NULL DEFAULT '',
            engine TEXT NOT NULL DEFAULT '',
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        CREATE VIRTUAL TABLE IF NOT EXISTS media_fts USING fts5(
            media_id UNINDEXED,
            filename,
            ocr_text,
            tags,
            people,
            location,
            notes,
            camera
        );

        CREATE INDEX IF NOT EXISTS idx_media_gps
            ON media_items (gps_lat, gps_lon)
            WHERE gps_lat IS NOT NULL AND gps_lon IS NOT NULL;
        "#,
    ),
    (
        5,
        "milestone5_events_smart_albums_memories",
        r#"
        CREATE TABLE IF NOT EXISTS events (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            event_type TEXT NOT NULL DEFAULT 'occasion',
            status TEXT NOT NULL DEFAULT 'suggested'
                CHECK(status IN ('suggested', 'confirmed', 'manual')),
            start_date TEXT NOT NULL,
            end_date TEXT NOT NULL,
            location_label TEXT NOT NULL DEFAULT '',
            cover_media_id INTEGER REFERENCES media_items(id) ON DELETE SET NULL,
            related_album_id INTEGER REFERENCES albums(id) ON DELETE SET NULL,
            notes TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        CREATE INDEX IF NOT EXISTS idx_events_dates ON events (start_date DESC, end_date DESC);

        CREATE TABLE IF NOT EXISTS event_items (
            event_id INTEGER NOT NULL REFERENCES events(id) ON DELETE CASCADE,
            media_id INTEGER NOT NULL REFERENCES media_items(id) ON DELETE CASCADE,
            confidence REAL NOT NULL DEFAULT 1.0,
            needs_review INTEGER NOT NULL DEFAULT 0,
            is_manual INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (event_id, media_id)
        );

        CREATE INDEX IF NOT EXISTS idx_event_items_media ON event_items (media_id);

        CREATE TABLE IF NOT EXISTS smart_albums (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT '',
            rules_json TEXT NOT NULL DEFAULT '{}',
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        CREATE TABLE IF NOT EXISTS memory_exclusions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            exclusion_type TEXT NOT NULL CHECK(exclusion_type IN ('date', 'folder', 'memory_key')),
            value TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            UNIQUE (exclusion_type, value)
        );

        CREATE TABLE IF NOT EXISTS saved_memories (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            memory_key TEXT NOT NULL UNIQUE,
            title TEXT NOT NULL,
            subtitle TEXT NOT NULL DEFAULT '',
            memory_type TEXT NOT NULL DEFAULT 'collection',
            cover_media_id INTEGER REFERENCES media_items(id) ON DELETE SET NULL,
            media_ids_json TEXT NOT NULL DEFAULT '[]',
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        "#,
    ),
    (
        6,
        "milestone6_nondestructive_edits",
        r#"
        CREATE TABLE IF NOT EXISTS media_edits (
            media_id INTEGER PRIMARY KEY REFERENCES media_items(id) ON DELETE CASCADE,
            params_json TEXT NOT NULL DEFAULT '{}',
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        "#,
    ),
    (
        7,
        "milestone7_vault_and_backups",
        r#"
        CREATE TABLE IF NOT EXISTS vault_items (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            vault_uid TEXT NOT NULL UNIQUE,
            media_id INTEGER REFERENCES media_items(id) ON DELETE SET NULL,
            media_type TEXT NOT NULL CHECK(media_type IN ('photo', 'video')),
            orig_sha256 TEXT NOT NULL,
            enc_file_relpath TEXT NOT NULL,
            enc_thumb_relpath TEXT,
            meta_blob BLOB NOT NULL,
            meta_nonce BLOB NOT NULL,
            file_size INTEGER NOT NULL,
            locked_at TEXT NOT NULL DEFAULT (datetime('now'))
        );

        CREATE INDEX IF NOT EXISTS idx_vault_items_locked ON vault_items (locked_at DESC);

        CREATE TABLE IF NOT EXISTS backup_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            backup_path TEXT NOT NULL,
            archive_sha256 TEXT NOT NULL,
            size_bytes INTEGER NOT NULL,
            includes_vault INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        "#,
    ),
    (
        8,
        "v130_semantic_clip_embeddings",
        r#"
        CREATE TABLE IF NOT EXISTS media_semantic_embeddings (
            media_id INTEGER PRIMARY KEY REFERENCES media_items(id) ON DELETE CASCADE,
            model_name TEXT NOT NULL,
            embedding BLOB NOT NULL,
            embedding_dim INTEGER NOT NULL,
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        "#,
    ),
];

pub fn run_migrations(db: &Database) -> DbResult<i32> {
    let conn = db.connect()?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            applied_at TEXT NOT NULL DEFAULT (datetime('now'))
        );",
    )?;
    let mut current: i32 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |r| r.get(0),
    )?;
    for &(version, name, sql) in MIGRATIONS {
        if version > current {
            conn.execute_batch(sql)?;
            conn.execute(
                "INSERT INTO schema_migrations (version, name) VALUES (?1, ?2)",
                params![version, name],
            )?;
            current = version;
        }
    }
    Ok(current)
}