use crate::compare::{CompareAction, CompareState};
use crate::creations_ui::CreationsState;
use crate::duplicates_ui::{DuplicatesAction, DuplicatesCleanerState};
use crate::editor_ui::{EditorAction, PhotoEditorState};
use crate::i18n::Lang;
use crate::icons::{cover_uv, IconAtlas};
use crate::loader::ImageLoader;
use crate::locked_ui::LockedFolderState;
use crate::places_ui::PlacesMapState;
use crate::tokens::{
    apple_card, apply_palette, chip_button, load_native_windows_font, primary_button, sidebar_row, DARK, FOOTER_HEIGHT,
    GRID_GAP, LIGHT, SIDEBAR_WIDTH,
};
use crate::viewer::{ViewerAction, ViewerState};
use eframe::egui::{self, Align, Color32, Key, Layout, Pos2, Rect, Rounding, Sense, Stroke, Vec2};
use lumina_ai::{
    detect_and_save_events, find_exact_duplicates, find_similar_photos, generate_memories,
    parse_natural_query, MemoryCard, OfflineModelRegistry,
};
use lumina_core::{
    create_verified_backup, format_bytes, reveal_in_explorer, set_as_desktop_wallpaper,
    ConfigManager, UndoEntry, UndoManager,
};
use lumina_db::{
    run_migrations, Album, Database, EditsRepository, EventRecord, EventsAndMemoriesRepository,
    LibraryScope, MediaItem, MediaRepository, PeopleRepository, PersonRecord, PlaceCluster,
    SearchAndPlacesRepository, VaultRepository,
};
use lumina_media::{MediaImportEngine, ThumbnailEngine};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver},
    Arc,
};
use std::thread;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavSection {
    Search,
    Photos,
    Videos,
    Recent,
    Albums,
    Favorites,
    Archive,
    Trash,
    People,
    Places,
    Events,
    Memories,
    Documents,
    Creations,
    Locked,
    Settings,
}

impl NavSection {
    pub fn title(self) -> &'static str {
        match self {
            Self::Search => "Search",
            Self::Photos => "Photos",
            Self::Videos => "Videos",
            Self::Recent => "Recently Added",
            Self::Albums => "Albums",
            Self::Favorites => "Favorites",
            Self::Archive => "Archive",
            Self::Trash => "Trash",
            Self::People => "People",
            Self::Places => "Places",
            Self::Events => "Events",
            Self::Memories => "Memories",
            Self::Documents => "Documents",
            Self::Creations => "Creations",
            Self::Locked => "Locked Folder",
            Self::Settings => "Settings",
        }
    }
}

pub enum BgTaskMsg {
    Progress { done: usize, total: usize, label: String },
    Finished { message: String, reload: bool },
}

pub struct ActiveTask {
    pub title: String,
    pub done: usize,
    pub total: usize,
    pub cancel: Arc<AtomicBool>,
    pub rx: Receiver<BgTaskMsg>,
}

pub struct LuminaApp {
    cfg: ConfigManager,
    media_repo: MediaRepository,
    edits_repo: EditsRepository,
    people_repo: PeopleRepository,
    search_repo: SearchAndPlacesRepository,
    events_repo: EventsAndMemoriesRepository,
    icons: IconAtlas,
    loader: ImageLoader,
    places_map: PlacesMapState,
    undo: UndoManager,

    section: NavSection,
    active_album: Option<Album>,
    active_person: Option<PersonRecord>,
    active_place_label: Option<String>,
    doc_category: String,
    search_filter_chip: String,

    items: Vec<MediaItem>,
    albums: Vec<Album>,
    people: Vec<PersonRecord>,
    events: Vec<EventRecord>,
    memories: Vec<MemoryCard>,
    places: Vec<PlaceCluster>,
    creations: CreationsState,
    duplicates: DuplicatesCleanerState,

    selected_ids: HashSet<i64>,
    last_clicked_row: Option<usize>,
    theme_sync_frames: u8,
    marquee_anchor: Option<Pos2>,
    marquee_dragged: bool,
    marquee_base_selection: HashSet<i64>,

    search_query: String,
    granularity: String,
    dark_mode: bool,
    lang: Lang,
    update_status: String,
    update_url: Option<String>,
    update_rx: Option<std::sync::mpsc::Receiver<Result<lumina_core::ReleaseCheck, String>>>,
    update_latest_ver: Option<String>,
    update_banner_dismissed: bool,
    update_silent_check: bool,
    thumb_size: f32,
    shortcuts_open: bool,
    new_album_name: String,
    rename_person_draft: String,
    active_event: Option<EventRecord>,
    rename_event_draft: String,
    confirm_empty_trash: bool,
    person_fallback_thumbs: std::collections::HashMap<i64, PathBuf>,
    toast: Option<(String, std::time::Instant)>,
    active_task: Option<ActiveTask>,
    viewer: ViewerState,
    editor: PhotoEditorState,
    compare: CompareState,
    locked: LockedFolderState,
    model_count: usize,
}

impl LuminaApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let cfg = ConfigManager::new(None).expect("Failed to initialize ConfigManager");
        let db = Database::new(&cfg.db_path).expect("Failed to open SQLite DB");
        let _ = run_migrations(&db);

        let media_repo = MediaRepository::new(db.clone());
        let edits_repo = EditsRepository::new(db.clone());
        let people_repo = PeopleRepository::new(db.clone());
        let search_repo = SearchAndPlacesRepository::new(db.clone());
        let events_repo = EventsAndMemoriesRepository::new(db.clone());
        let vault_repo = VaultRepository::new(db);

        load_native_windows_font(&cc.egui_ctx);
        let dark_mode = cfg.config.theme != "light";
        let lang = Lang::from_code(&cfg.config.language);
        apply_palette(&cc.egui_ctx, if dark_mode { DARK } else { LIGHT });

        let thumb_size = (cfg.config.grid_thumb_size as f32).clamp(110.0, 320.0);
        let interval = cfg.config.slideshow_interval_sec;
        let granularity = cfg.config.default_view_mode.clone();
        let model_count = OfflineModelRegistry::new(vec![cfg.models_dir.clone()]).list_available().len();
        let vault_dir = cfg.vault_dir.clone();
        let map_cache_dir = cfg.data_dir.join("cache").join("map_tiles");

        let mut app = Self {
            cfg,
            media_repo,
            edits_repo,
            people_repo,
            search_repo,
            events_repo,
            icons: IconAtlas::load(&cc.egui_ctx),
            loader: ImageLoader::new(cc.egui_ctx.clone(), 500),
            places_map: PlacesMapState::new(cc.egui_ctx.clone(), map_cache_dir),
            undo: UndoManager::default(),
            section: NavSection::Photos,
            active_album: None,
            active_person: None,
            active_place_label: None,
            doc_category: "All".into(),
            search_filter_chip: "All".into(),
            items: Vec::new(),
            albums: Vec::new(),
            people: Vec::new(),
            events: Vec::new(),
            memories: Vec::new(),
            places: Vec::new(),
            creations: CreationsState::default(),
            duplicates: DuplicatesCleanerState::new(cc.egui_ctx.clone()),
            selected_ids: HashSet::new(),
            last_clicked_row: None,
            theme_sync_frames: 0,
            marquee_anchor: None,
            marquee_dragged: false,
            marquee_base_selection: HashSet::new(),
            search_query: String::new(),
            granularity,
            dark_mode,
            lang,
            update_status: String::new(),
            update_url: None,
            update_rx: {
                let (tx, rx) = std::sync::mpsc::channel();
                let ctx_u = cc.egui_ctx.clone();
                std::thread::spawn(move || {
                    let r = lumina_core::check_github_release(
                        "MohamedTurkiDev/Lumina-Photo-Studio-Rust",
                        env!("CARGO_PKG_VERSION"),
                    )
                    .map_err(|e| e.to_string());
                    let _ = tx.send(r);
                    ctx_u.request_repaint();
                });
                Some(rx)
            },
            update_latest_ver: None,
            update_banner_dismissed: false,
            update_silent_check: true,
            thumb_size,
            shortcuts_open: false,
            new_album_name: String::new(),
            rename_person_draft: String::new(),
            active_event: None,
            rename_event_draft: String::new(),
            confirm_empty_trash: false,
            person_fallback_thumbs: std::collections::HashMap::new(),
            toast: None,
            active_task: None,
            viewer: ViewerState::new(interval),
            editor: PhotoEditorState::new(cc.egui_ctx.clone()),
            compare: CompareState::default(),
            locked: LockedFolderState::new(vault_dir, vault_repo),
            model_count,
        };
        app.albums = app.media_repo.list_albums().unwrap_or_default();
        app.reload_current_section();
        app
    }

    fn notify(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), std::time::Instant::now()));
    }

    fn start_import_folder(&mut self, ctx: &egui::Context) {
        if self.active_task.is_some() {
            self.notify("Wait for the current task to finish or cancel it");
            return;
        }
        let Some(folder) = rfd::FileDialog::new().set_title("Import Photos & Videos Folder").pick_folder() else {
            return;
        };
        let repo = self.media_repo.clone();
        let thumb_dir = self.cfg.thumb_cache_dir.clone();
        let people_repo = self.people_repo.clone();
        let face_cache_dir = self.cfg.face_cache_dir.clone();
        let models_dir = self.cfg.models_dir.clone();
        let do_faces = self.cfg.config.face_recognition_enabled;
        let mode = self.cfg.config.default_import_mode.clone();
        let managed = PathBuf::from(&self.cfg.config.managed_library_dir);
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_bg = cancel.clone();
        let (tx, rx) = mpsc::channel();
        let ctx_bg = ctx.clone();

        thread::spawn(move || {
            let Ok(thumbs) = ThumbnailEngine::new(thumb_dir, 360) else {
                let _ = tx.send(BgTaskMsg::Finished { message: "Thumbnail cache error".into(), reload: false });
                return;
            };
            let engine = MediaImportEngine::new(repo.clone(), thumbs);
            let managed_opt = if mode == "copy" { Some(managed.as_path()) } else { None };
            let res = engine.run_import(&[folder], &mode, managed_opt, &cancel_bg, |done, total, fname| {
                let _ = tx.send(BgTaskMsg::Progress {
                    done,
                    total,
                    label: format!("Importing ({done}/{total}): {fname}"),
                });
                ctx_bg.request_repaint();
            });
            let message = match res {
                Ok(s) if s.cancelled => format!("Import cancelled ({} imported)", s.imported),
                Ok(s) => {
                    if do_faces && s.imported > 0 && s.imported <= 150 && !cancel_bg.load(Ordering::Relaxed) {
                        let scan = lumina_ai::run_smart_gps_and_faces_scan(
                            &repo,
                            &people_repo,
                            &face_cache_dir,
                            &[models_dir],
                            &cancel_bg,
                            |done, total, fname| {
                                let _ = tx.send(BgTaskMsg::Progress {
                                    done,
                                    total,
                                    label: format!("Scanning GPS & Faces ({done}/{total}): {fname}"),
                                });
                                ctx_bg.request_repaint();
                            },
                        );
                        format!(
                            "Imported {} item(s) | GPS: {} | Faces: {} ({} people)",
                            s.imported, scan.gps_updated, scan.faces_found, scan.people_created
                        )
                    } else {
                        if do_faces && s.imported > 150 { format!("Imported {} items! Run Settings -> Scan GPS & Faces Now for multi-core scan.", s.imported) } else { format!("Imported {} new item(s) ({} skipped, {} errors)", s.imported, s.skipped, s.errors) }
                    }
                }
                Err(e) => format!("Import error: {e}"),
            };
            let _ = tx.send(BgTaskMsg::Finished { message, reload: true });
            ctx_bg.request_repaint();
        });

        self.active_task = Some(ActiveTask {
            title: "Importing media...".into(),
            done: 0,
            total: 0,
            cancel,
            rx,
        });
    }

    fn start_smart_scan(&mut self, ctx: &egui::Context, reset_faces: bool) {
        if self.active_task.is_some() { return; }
        let repo = self.media_repo.clone();
        let people_repo = self.people_repo.clone();
        let face_cache_dir = self.cfg.face_cache_dir.clone();
        let models_dir = self.cfg.models_dir.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_bg = cancel.clone();
        let (tx, rx) = mpsc::channel();
        let ctx_bg = ctx.clone();

        thread::spawn(move || {
            if reset_faces {
                let _ = people_repo.wipe_all_biometrics();
            }
            let scan = lumina_ai::run_smart_gps_and_faces_scan(
                &repo,
                &people_repo,
                &face_cache_dir,
                &[models_dir],
                &cancel_bg,
                |done, total, fname| {
                    let _ = tx.send(BgTaskMsg::Progress {
                        done,
                        total,
                        label: format!("Scanning GPS & Faces ({done}/{total}): {fname}"),
                    });
                    ctx_bg.request_repaint();
                },
            );
            let message = if scan.model_found {
                format!(
                    "Scan complete | GPS: {} | Scanned: {} | Faces: {} ({} people)",
                    scan.gps_updated, scan.photos_scanned, scan.faces_found, scan.people_created
                )
            } else {
                format!("GPS updated: {} (face model version-RFB-320.onnx not found)", scan.gps_updated)
            };
            let _ = tx.send(BgTaskMsg::Finished { message, reload: true });
            ctx_bg.request_repaint();
        });

        self.active_task = Some(ActiveTask {
            title: "Scanning GPS & Faces...".into(),
            done: 0,
            total: 0,
            cancel,
            rx,
        });
    }

    fn poll_active_task(&mut self) {
        let mut finished: Option<(String, bool)> = None;
        if let Some(task) = &mut self.active_task {
            while let Ok(msg) = task.rx.try_recv() {
                match msg {
                    BgTaskMsg::Progress { done, total, label } => {
                        task.done = done;
                        task.total = total;
                        task.title = label;
                    }
                    BgTaskMsg::Finished { message, reload } => {
                        finished = Some((message, reload));
                    }
                }
            }
        }
        if let Some((msg, reload)) = finished {
            self.active_task = None;
            self.notify(msg);
            if reload {
                self.reload_current_section();
            }
        }
    }

    fn reload_current_section(&mut self) {
        self.selected_ids.clear();
        self.last_clicked_row = None;
        self.albums = self.media_repo.list_albums().unwrap_or_default();
        let sort = self.cfg.config.sort_order.clone();

        match self.section {
            NavSection::Photos => {
                self.active_album = None;
                self.active_person = None;
                self.active_place_label = None;
                self.items = self.media_repo.list_scope(LibraryScope::Photos, &sort).unwrap_or_default();
            }
            NavSection::Videos => {
                self.items = self.media_repo.list_scope(LibraryScope::Videos, &sort).unwrap_or_default();
            }
            NavSection::Recent => {
                self.items = self.media_repo.list_scope(LibraryScope::Recent, &sort).unwrap_or_default();
            }
            NavSection::Favorites => {
                self.items = self.media_repo.list_scope(LibraryScope::Favorites, &sort).unwrap_or_default();
            }
            NavSection::Archive => {
                self.items = self.media_repo.list_scope(LibraryScope::Archive, &sort).unwrap_or_default();
            }
            NavSection::Trash => {
                self.items = self.media_repo.list_scope(LibraryScope::Trash, &sort).unwrap_or_default();
            }
            NavSection::Albums => {
                self.albums = self.media_repo.list_albums().unwrap_or_default();
                if let Some(alb) = &self.active_album {
                    self.items = self.media_repo.list_scope(LibraryScope::Album(alb.id), &sort).unwrap_or_default();
                } else {
                    self.items.clear();
                }
            }
            NavSection::People => {
                self.people = self.people_repo.list_people(Some("person")).unwrap_or_default();
                self.person_fallback_thumbs.clear();
                for p in &self.people {
                    let has_crop = p.cover_crop_relpath.as_deref().map(|r| self.cfg.face_cache_dir.join(r).exists()).unwrap_or(false);
                    if !has_crop {
                        if let Ok(pm) = self.people_repo.list_media_for_person(p.id) {
                            if let Some(first) = pm.first() {
                                self.person_fallback_thumbs.insert(p.id, self.thumb_path_for(first));
                            }
                        }
                    }
                }
                if let Some(p) = &self.active_person {
                    self.items = self.people_repo.list_media_for_person(p.id).unwrap_or_default();
                } else {
                    self.items.clear();
                }
            }
            NavSection::Documents => {
                let cat = if self.doc_category == "All" { None } else { Some(self.doc_category.as_str()) };
                self.items = self.search_repo.list_documents(cat).unwrap_or_default();
            }
            NavSection::Places => {
                self.places = self.search_repo.list_place_clusters(0.15).unwrap_or_default();
                self.items = self.media_repo.list_scope(LibraryScope::Photos, &sort).unwrap_or_default();
            }
            NavSection::Events => {
                self.events = self.events_repo.list_events().unwrap_or_default();
                let all = self.media_repo.list_scope(LibraryScope::Photos, &sort).unwrap_or_default();
                if let Some(ev) = &self.active_event {
                    let s = ev.start_date.clone();
                    let e = ev.end_date.clone();
                    self.items = all.into_iter().filter(|m| {
                        let d = m.date_taken.get(0..10).unwrap_or("");
                        !d.is_empty() && d >= s.as_str() && d <= e.as_str()
                    }).collect();
                } else {
                    self.items = all;
                }
            }
            NavSection::Memories => {
                let all = self.media_repo.list_scope(LibraryScope::Photos, &sort).unwrap_or_default();
                let mut mems = generate_memories(&all);
                let mut used_covers: HashSet<i64> = HashSet::new();
                for m in &mut mems {
                    if let Some(cid) = m.cover_media_id {
                        if !used_covers.insert(cid) {
                            if let Some(&alt) = m.media_ids.iter().find(|id| !used_covers.contains(id)) {
                                m.cover_media_id = Some(alt);
                                used_covers.insert(alt);
                            }
                        }
                    }
                }
                self.memories = mems;
                self.items = all;
            }
            NavSection::Creations => {
                if self.items.is_empty() {
                    self.items = self.media_repo.list_scope(LibraryScope::Photos, &sort).unwrap_or_default();
                }
            }
            NavSection::Search => {
                self.run_search();
            }
            NavSection::Locked | NavSection::Settings => {}
        }
    }

    fn run_search(&mut self) {
        let q = self.search_query.trim();
        let sort = self.cfg.config.sort_order.clone();
        let mut all = self.media_repo.list_scope(LibraryScope::Photos, &sort).unwrap_or_default();

        // Quick chip filter
        match self.search_filter_chip.as_str() {
            "Photos" => all.retain(|m| m.media_type == "photo"),
            "Videos" => all.retain(|m| m.media_type == "video"),
            "Favorites" => all.retain(|m| m.is_favorite),
            _ => {}
        }

        if q.is_empty() {
            self.items = all;
            return;
        }

        let crit = parse_natural_query(q);
        let mut deep_hits: HashSet<i64> = HashSet::new();
        if !crit.keywords.is_empty() {
            let fts_q = crit.keywords.join(" ");
            for id in self.search_repo.search_fts(&fts_q, 400).unwrap_or_default() {
                deep_hits.insert(id);
            }
            for kw in &crit.keywords {
                for id in self.search_repo.search_tags_and_people(kw).unwrap_or_default() {
                    deep_hits.insert(id);
                }
            }
        }

        self.items = all
            .into_iter()
            .filter(|m| {
                if let Some(ref mt) = crit.media_type {
                    if &m.media_type != mt {
                        return false;
                    }
                }
                if crit.favorites_only && !m.is_favorite {
                    return false;
                }
                if let Some(y) = crit.year {
                    if !m.date_taken.starts_with(&y.to_string()) {
                        return false;
                    }
                }
                if let Some(mo) = crit.month {
                    let target = format!("-{:02}-", mo);
                    if !m.date_taken.contains(&target) {
                        return false;
                    }
                }
                if crit.keywords.is_empty() {
                    return true;
                }
                if deep_hits.contains(&m.id) {
                    return true;
                }
                let hay = format!(
                    "{} {} {}",
                    m.original_filename.to_ascii_lowercase(),
                    m.location_label.as_deref().unwrap_or("").to_ascii_lowercase(),
                    m.notes.as_deref().unwrap_or("").to_ascii_lowercase()
                );
                crit.keywords.iter().all(|kw| hay.contains(kw))
            })
            .collect();
    }

    fn open_duplicates_scan(&mut self) {
        let all = self.media_repo.list_scope(LibraryScope::Photos, "newest").unwrap_or_default();
        let mut groups = find_exact_duplicates(&all);
        let thresh = self.cfg.config.duplicate_similarity_threshold;
        groups.extend(find_similar_photos(&all, thresh));
        self.duplicates.open_with(groups);
    }

    fn thumb_path_for(&self, item: &MediaItem) -> PathBuf {
        if let Some(rel) = &item.thumb_relpath {
            let p = self.cfg.thumb_cache_dir.join(rel);
            if p.exists() {
                return p;
            }
        }
        PathBuf::from(&item.file_path)
    }

    fn trash_ids(&mut self, ids: Vec<i64>) {
        if ids.is_empty() {
            return;
        }
        if self.media_repo.move_to_trash(&ids).is_ok() {
            let repo = self.media_repo.clone();
            let undo_ids = ids.clone();
            self.undo.push(UndoEntry::new("Move to Trash", move || {
                let _ = repo.restore_from_trash(&undo_ids);
            }));
            self.notify(format!("Moved {} item(s) to Trash (Ctrl+Z to undo)", ids.len()));
            self.reload_current_section();
        }
    }

    fn toggle_fav_ids(&mut self, ids: Vec<i64>, fav: bool) {
        if ids.is_empty() {
            return;
        }
        if self.media_repo.set_favorite(&ids, fav).is_ok() {
            let repo = self.media_repo.clone();
            let undo_ids = ids.clone();
            self.undo.push(UndoEntry::new("Favorite", move || {
                let _ = repo.set_favorite(&undo_ids, !fav);
            }));
            self.notify(if fav { "Added to Favorites" } else { "Removed from Favorites" });
            for it in &mut self.items {
                if ids.contains(&it.id) {
                    it.is_favorite = fav;
                }
            }
        }
    }

    fn add_ids_to_album(&mut self, album_id: i64, album_name: &str, ids: Vec<i64>) {
        if ids.is_empty() {
            return;
        }
        if self.media_repo.add_to_album(album_id, &ids).is_ok() {
            self.albums = self.media_repo.list_albums().unwrap_or_default();
            self.notify(format!("Added {} item(s) to '{}'", ids.len(), album_name));
        }
    }

    fn handle_global_shortcuts(&mut self, ctx: &egui::Context) {
        if self.viewer.open || self.editor.open || self.compare.open || self.duplicates.open || ctx.wants_keyboard_input() {
            return;
        }
        let mut trigger_import = false;
        let mut trigger_compare = false;
        let mut trigger_edit = false;
        let mut trigger_slideshow = false;
        let mut trigger_open = false;
        ctx.input(|i| {
            if i.key_pressed(Key::F1) {
                self.shortcuts_open = !self.shortcuts_open;
            } else if i.modifiers.ctrl && i.key_pressed(Key::I) {
                trigger_import = true;
            } else if i.key_pressed(Key::C) && !i.modifiers.ctrl {
                trigger_compare = true;
            } else if i.key_pressed(Key::E) && !i.modifiers.ctrl {
                trigger_edit = true;
            } else if i.modifiers.ctrl && i.key_pressed(Key::A) {
                self.selected_ids = self.items.iter().map(|m| m.id).collect();
            } else if i.key_pressed(Key::Escape) {
                self.selected_ids.clear();
                self.shortcuts_open = false;
            } else if i.modifiers.ctrl && i.key_pressed(Key::Z) {
                if let Some(lbl) = self.undo.undo() {
                    self.notify(format!("Undid: {lbl}"));
                    self.reload_current_section();
                }
            } else if i.modifiers.ctrl && i.key_pressed(Key::F) {
                self.section = NavSection::Search;
                self.reload_current_section();
            } else if i.key_pressed(Key::F5) && !self.items.is_empty() {
                trigger_slideshow = true;
            } else if i.key_pressed(Key::Enter) && !self.items.is_empty() {
                trigger_open = true;
            } else if i.key_pressed(Key::Delete) && !self.selected_ids.is_empty() {
                let ids: Vec<i64> = self.selected_ids.iter().copied().collect();
                self.trash_ids(ids);
            } else if i.modifiers.ctrl {
                let scroll = i.raw_scroll_delta.y;
                if scroll.abs() > 0.1 {
                    self.thumb_size = (self.thumb_size + if scroll > 0.0 { 16.0 } else { -16.0 }).clamp(110.0, 320.0);
                    self.cfg.config.grid_thumb_size = self.thumb_size as u32;
                }
            }
        });
        if trigger_import {
            self.start_import_folder(ctx);
        }
        if trigger_slideshow && !self.items.is_empty() {
            let start = self.last_clicked_row.unwrap_or(0).min(self.items.len() - 1);
            self.viewer.open_at(start, true, ctx);
        }
        if trigger_open && !self.items.is_empty() {
            let start = self.last_clicked_row.unwrap_or(0).min(self.items.len() - 1);
            self.viewer.open_at(start, false, ctx);
        }
        if trigger_compare {
            let sel: Vec<MediaItem> = self.items.iter().filter(|m| self.selected_ids.contains(&m.id)).cloned().collect();
            if sel.len() >= 2 {
                self.compare.open_items(sel, ctx);
            } else {
                self.notify("Select 2 to 4 photos first, then press C to compare");
            }
        }
        if trigger_edit {
            let target = self
                .items
                .iter()
                .find(|m| self.selected_ids.contains(&m.id) && m.media_type == "photo")
                .cloned();
            if let Some(it) = target {
                let ej = self.edits_repo.get_edit_params(it.id).ok().flatten();
                self.editor.open_for(&it, ej, ctx);
            }
        }
    }
}

impl eframe::App for LuminaApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.loader.poll(ctx);
        self.poll_active_task();
        self.locked.check_auto_lock(self.cfg.config.vault_auto_lock_minutes);
        let pal = if self.dark_mode { DARK } else { LIGHT };
        if self.theme_sync_frames < 3 {
            apply_palette(ctx, pal);
            self.theme_sync_frames += 1;
        }

        if let Some(res) = self.update_rx.as_ref().map(|rx| rx.try_recv()) {
            match res {
                Ok(Ok(info)) => {
                    if info.has_update {
                        self.update_status = format!("{} v{}", self.lang.t("Update available:"), info.latest_version);
                        self.update_url = Some(info.download_url.unwrap_or(info.release_url));
                        self.update_latest_ver = Some(info.latest_version);
                        self.update_banner_dismissed = false;
                    } else if !self.update_silent_check {
                        self.update_status = format!("{} (v{})", self.lang.t("You are up to date"), info.current_version);
                        self.update_url = None;
                        self.update_latest_ver = None;
                    }
                    self.update_rx = None;
                    self.update_silent_check = false;
                }
                Ok(Err(e)) => {
                    if !self.update_silent_check {
                        self.update_status = format!("{}: {e}", self.lang.t("Update check failed"));
                    }
                    self.update_rx = None;
                    self.update_silent_check = false;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(250));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.update_rx = None;
                    self.update_silent_check = false;
                }
            }
        }

        if !self.update_banner_dismissed {
            if let (Some(url), Some(ver)) = (self.update_url.clone(), self.update_latest_ver.clone()) {
                egui::TopBottomPanel::top("lumina_update_banner")
                    .frame(egui::Frame::none().fill(pal.accent).inner_margin(egui::Margin::symmetric(14.0, 6.0)))
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(format!("{} v{}", self.lang.t("Update available:"), ver)).strong().color(Color32::WHITE));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button(egui::RichText::new("X").strong()).clicked() {
                                    self.update_banner_dismissed = true;
                                }
                                if ui.button(egui::RichText::new(self.lang.t("Download Update")).strong()).clicked() {
                                    ctx.open_url(egui::OpenUrl::new_tab(url));
                                }
                            });
                        });
                    });
            }
        }

        if self.editor.open {
            match self.editor.show(ctx, pal) {
                EditorAction::Saved { media_id, recipe_json } => {
                    if let Some(j) = recipe_json {
                        let _ = self.edits_repo.save_edit_params(media_id, &j);
                    } else {
                        let _ = self.edits_repo.delete_edit_params(media_id);
                    }
                    self.loader.full_texture = None;
                    self.notify("Non-destructive edits saved");
                }
                EditorAction::Exported(p) => self.notify(format!("Exported edited copy to {p}")),
                EditorAction::Close | EditorAction::None => {}
            }
            return;
        }

        if self.compare.open {
            match self.compare.show(ctx, pal) {
                CompareAction::ToggleFavorite(id, fav) => self.toggle_fav_ids(vec![id], fav),
                CompareAction::Trash(id) => self.trash_ids(vec![id]),
                CompareAction::Close | CompareAction::None => {}
            }
            return;
        }

        if self.duplicates.open {
            match self.duplicates.show(ctx, &self.icons, &mut self.loader, &self.cfg.thumb_cache_dir, pal) {
                DuplicatesAction::TrashIds(ids) => self.trash_ids(ids),
                DuplicatesAction::Close | DuplicatesAction::None => {}
            }
            return;
        }

        if self.viewer.open {
            let edit_json = self
                .items
                .get(self.viewer.index)
                .and_then(|it| self.edits_repo.get_edit_params(it.id).ok().flatten());
            match self.viewer.show(ctx, &self.items, &mut self.loader, &self.icons, self.lang, pal, edit_json, &self.cfg.thumb_cache_dir) {
                ViewerAction::ToggleFavorite(id, fav) => self.toggle_fav_ids(vec![id], fav),
                ViewerAction::Trash(id) => self.trash_ids(vec![id]),
                ViewerAction::SaveMetadata { id, location, notes } => {
                    let _ = self.media_repo.update_item_metadata(id, Some(&notes), Some(&location));
                    self.notify("Details saved");
                    self.reload_current_section();
                }
                ViewerAction::Reveal(path) => {
                    let _ = reveal_in_explorer(std::path::Path::new(&path));
                }
                ViewerAction::SetWallpaper(path) => {
                    match set_as_desktop_wallpaper(std::path::Path::new(&path)) {
                        Ok(_) => self.notify("Desktop wallpaper updated"),
                        Err(e) => self.notify(format!("Wallpaper error: {e}")),
                    }
                }
                ViewerAction::OpenEditor(id) => {
                    if let Some(it) = self.items.iter().find(|m| m.id == id).cloned() {
                        let ej = self.edits_repo.get_edit_params(id).ok().flatten();
                        self.editor.open_for(&it, ej, ctx);
                    }
                }
                ViewerAction::Close | ViewerAction::None => {}
            }
            return;
        }

        self.handle_global_shortcuts(ctx);

        // Left Apple-Pro Sidebar (clean left-aligned rows, icons, guaranteed high-contrast active pill)
        egui::SidePanel::left("lumina_sidebar")
            .exact_width(SIDEBAR_WIDTH)
            .frame(egui::Frame::none().fill(pal.sidebar).inner_margin(egui::Margin::symmetric(12.0, 14.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (lrect, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                    if let Some(logo) = &self.icons.app_logo { egui::Image::new((logo.id(), lrect.size())).rounding(Rounding::same(6.0)).paint_at(ui, lrect); } else { ui.painter().circle_filled(lrect.center(), 8.0, pal.accent); }
                    ui.label(egui::RichText::new("Lumina").size(18.0).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(egui::RichText::new("Studio").small().color(pal.text_tertiary));
                    });
                });
                ui.add_space(12.0);

                let nav_groups: &[(&str, &[(NavSection, &str, &str)])] = &[
                    ("", &[(NavSection::Search, "search", "Search")]),
                    (
                        "LIBRARY",
                        &[
                            (NavSection::Photos, "photos", "Photos"),
                            (NavSection::Videos, "videos", "Videos"),
                            (NavSection::Recent, "recent", "Recently Added"),
                        ],
                    ),
                    (
                        "COLLECTIONS",
                        &[
                            (NavSection::Albums, "albums", "Albums"),
                            (NavSection::Favorites, "favorites", "Favorites"),
                            (NavSection::Trash, "trash", "Trash"),
                        ],
                    ),
                    (
                        "DISCOVER",
                        &[
                            (NavSection::People, "people", "People"),
                            (NavSection::Places, "places", "Places"),
                            (NavSection::Events, "events", "Events"),
                            (NavSection::Memories, "memories", "Memories"),
                            (NavSection::Documents, "documents", "Documents"),
                        ],
                    ),
                    ("CREATE", &[(NavSection::Creations, "creations", "Creations")]),
                    ("PRIVATE", &[(NavSection::Locked, "locked", "Locked Folder")]),
                ];

                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (hdr, entries) in nav_groups {
                        if !hdr.is_empty() {
                            ui.add_space(10.0);
                            ui.label(egui::RichText::new(self.lang.t(hdr)).size(10.5).strong().color(pal.text_tertiary));
                            ui.add_space(2.0);
                        }
                        for &(sec, ico, lbl) in *entries {
                            let badge = if sec == NavSection::Albums {
                                Some(self.albums.len())
                            } else {
                                None
                            };
                            if sidebar_row(ui, &self.icons, ico, self.lang.t(lbl), badge, self.section == sec, pal) {
                                self.section = sec;
                                self.active_album = None;
                                self.active_person = None;
                                self.active_place_label = None;
                                self.reload_current_section();
                            }
                        }
                    }
                    ui.add_space(14.0);
                    ui.separator();
                    ui.add_space(4.0);
                    if sidebar_row(ui, &self.icons, "settings", self.lang.t("Settings"), None, self.section == NavSection::Settings, pal) {
                        self.section = NavSection::Settings;
                    }
                });
            });

        // Bottom Status & Zoom Footer
        egui::TopBottomPanel::bottom("lumina_footer")
            .exact_height(FOOTER_HEIGHT)
            .frame(egui::Frame::none().fill(pal.sidebar).inner_margin(egui::Margin::symmetric(16.0, 6.0)))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let sel_count = self.selected_ids.len();
                    if sel_count > 0 {
                        let sel_bytes: u64 = self
                            .items
                            .iter()
                            .filter(|m| self.selected_ids.contains(&m.id))
                            .map(|m| m.file_size.max(0) as u64)
                            .sum();
                        ui.label(
                            egui::RichText::new(format!(
                                "{} {}  ·  {} {} ({})",
                                self.items.len(),
                                self.lang.t("items"),
                                sel_count,
                                self.lang.t("selected"),
                                format_bytes(sel_bytes)
                            ))
                            .color(pal.text_secondary),
                        );
                    } else {
                        ui.label(egui::RichText::new(format!("{} {}", self.items.len(), self.lang.t("items"))).color(pal.text_secondary));
                    }

                    if let Some(task) = &self.active_task {
                        ui.separator();
                        ui.label(&task.title);
                        let frac = if task.total > 0 {
                            (task.done as f32 / task.total as f32).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        ui.add_sized([120.0, 16.0], egui::ProgressBar::new(frac).show_percentage());
                        if ui.button("Cancel").clicked() {
                            task.cancel.store(true, Ordering::Relaxed);
                        }
                    } else if let Some((msg, t)) = &self.toast {
                        if t.elapsed().as_secs() < 4 {
                            ui.add_space(14.0);
                            ui.label(egui::RichText::new(msg).color(pal.accent));
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.icons.icon_btn(ui, "zoom_in", "+", pal.text).on_hover_text("Zoom In").clicked() {
                            self.thumb_size = (self.thumb_size + 24.0).min(320.0);
                            self.cfg.config.grid_thumb_size = self.thumb_size as u32;
                        }
                        if ui.add(egui::Slider::new(&mut self.thumb_size, 110.0..=320.0).show_value(false)).changed() {
                            self.cfg.config.grid_thumb_size = self.thumb_size as u32;
                        }
                        if self.icons.icon_btn(ui, "zoom_out", "-", pal.text).on_hover_text("Zoom Out").clicked() {
                            self.thumb_size = (self.thumb_size - 24.0).max(110.0);
                            self.cfg.config.grid_thumb_size = self.thumb_size as u32;
                        }
                        ui.separator();
                        if self.icons.icon_btn(ui, "info", "?", pal.text).on_hover_text("Shortcuts (F1)").clicked() {
                            self.shortcuts_open = !self.shortcuts_open;
                        }
                        let lang_lbl = if self.lang == Lang::Fr { "FR" } else { "EN" };
                        if ui.button(egui::RichText::new(lang_lbl).strong()).on_hover_text("Switch Language (EN / FR)").clicked() {
                            self.lang = self.lang.toggle();
                            self.cfg.config.language = self.lang.code().into();
                            let _ = self.cfg.save();
                            self.notify(if self.lang == Lang::Fr { "Langue : Français" } else { "Language: English" });
                        }
                        if self.icons.icon_text_btn(ui, "play", self.lang.t("Slideshow"), pal.text).on_hover_text("Start Diaporama (F5)").clicked() && !self.items.is_empty() {
                            self.viewer.open_at(0, true, ctx);
                        }
                    });
                });
            });

        // Floating Multi-Selection Action Bar (appears automatically when 1+ photos are selected!)
        if !self.selected_ids.is_empty() {
            let mut do_fav = false;
            let mut do_trash = false;
            let mut do_restore = false;
            let mut do_perm_delete = false;
            let mut do_compare = false;
            let mut do_edit = false;
            let mut do_clear = false;
            let mut add_album_target: Option<(i64, String)> = None;
            let mut remove_from_cur_album = false;

            egui::TopBottomPanel::bottom("selection_action_bar")
                .exact_height(46.0)
                .frame(egui::Frame::none().fill(pal.window).inner_margin(egui::Margin::symmetric(20.0, 4.0)))
                .show(ctx, |ui| {
                    let est_w = 520.0_f32.min(ui.available_width());
                    let pad = ((ui.available_width() - est_w) * 0.5).max(0.0);
                    ui.horizontal(|ui| {
                        ui.add_space(pad);
                        egui::Frame::none()
                            .fill(pal.surface)
                            .stroke(Stroke::new(1.0_f32, pal.separator))
                            .rounding(Rounding::same(16.0))
                            .inner_margin(egui::Margin::symmetric(14.0, 6.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.strong(format!("{} {}", self.selected_ids.len(), self.lang.t("selected")));
                                    ui.separator();
                                    if self.section == NavSection::Trash {
                                        if primary_button(ui, self.lang.t("Restore"), pal).clicked() {
                                            do_restore = true;
                                        }
                                        if ui.button(self.lang.t("Delete Permanently")).clicked() {
                                            do_perm_delete = true;
                                        }
                                    } else {
                                        if self.icons.icon_text_btn(ui, "favorites", self.lang.t("Favorite"), pal.text).clicked() {
                                            do_fav = true;
                                        }
                                        ui.menu_button(self.lang.t("+ Add to Album"), |ui| {
                                            if self.albums.is_empty() {
                                                ui.label("Create an album in Albums first");
                                            }
                                            for alb in &self.albums {
                                                if ui.button(format!("❐ {} ({})", alb.name, alb.item_count)).clicked() {
                                                    add_album_target = Some((alb.id, alb.name.clone()));
                                                    ui.close_menu();
                                                }
                                            }
                                        });
                                        if self.active_album.is_some() && ui.button(self.lang.t("Remove from Album")).clicked() {
                                            remove_from_cur_album = true;
                                        }
                                        if self.selected_ids.len() == 1 && self.icons.icon_text_btn(ui, "edit", self.lang.t("Edit"), pal.text).clicked() {
                                            do_edit = true;
                                        }
                                        if (2..=4).contains(&self.selected_ids.len()) && self.icons.icon_text_btn(ui, "grid", self.lang.t("Compare"), pal.text).clicked() {
                                            do_compare = true;
                                        }
                                        if self.icons.icon_text_btn(ui, "trash", self.lang.t("Trash"), pal.danger).clicked() {
                                            do_trash = true;
                                        }
                                    }
                                    ui.separator();
                                    if self.icons.icon_btn(ui, "close", "X", pal.text_secondary).on_hover_text("Clear Selection (Esc)").clicked() {
                                        do_clear = true;
                                    }
                                });
                            });
                    });
                });

            let ids: Vec<i64> = self.selected_ids.iter().copied().collect();
            if do_fav {
                self.toggle_fav_ids(ids.clone(), true);
            }
            if let Some((aid, aname)) = add_album_target {
                self.add_ids_to_album(aid, &aname, ids.clone());
            }
            if remove_from_cur_album {
                if let Some(alb) = &self.active_album {
                    let _ = self.media_repo.remove_from_album(alb.id, &ids);
                    self.notify("Removed from album");
                    self.reload_current_section();
                }
            }
            if do_edit {
                if let Some(it) = self.items.iter().find(|m| self.selected_ids.contains(&m.id) && m.media_type == "photo").cloned() {
                    let ej = self.edits_repo.get_edit_params(it.id).ok().flatten();
                    self.editor.open_for(&it, ej, ctx);
                }
            }
            if do_compare {
                let sel: Vec<MediaItem> = self.items.iter().filter(|m| self.selected_ids.contains(&m.id)).cloned().collect();
                self.compare.open_items(sel, ctx);
            }
            if do_trash {
                self.trash_ids(ids.clone());
            }
            if do_restore {
                let _ = self.media_repo.restore_from_trash(&ids);
                self.notify("Restored from Trash");
                self.reload_current_section();
            }
            if do_perm_delete {
                let _ = self.media_repo.permanently_delete(&ids);
                self.notify("Permanently removed from catalog");
                self.reload_current_section();
            }
            if do_clear {
                self.selected_ids.clear();
            }
        }

        // Main Content Canvas
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(pal.window).inner_margin(egui::Margin::symmetric(22.0, 16.0)))
            .show(ctx, |ui| {
                // Clean Context-Aware Apple Header
                ui.horizontal(|ui| {
                    if self.active_album.is_some() {
                        if ui.button("< Albums").clicked() {
                            self.active_album = None;
                            self.reload_current_section();
                        }
                        ui.add_space(6.0);
                    } else if self.active_person.is_some() {
                        if ui.button("< People").clicked() {
                            self.active_person = None;
                            self.reload_current_section();
                        }
                        ui.add_space(6.0);
                    } else if self.active_place_label.is_some() {
                        if ui.button("< Places").clicked() {
                            self.active_place_label = None;
                            self.section = NavSection::Places;
                            self.reload_current_section();
                        }
                        ui.add_space(6.0);
                    }

                    let heading = if let Some(alb) = &self.active_album {
                        alb.name.clone()
                    } else if let Some(p) = &self.active_person {
                        p.display_name()
                    } else if let Some(loc) = &self.active_place_label {
                        format!("Place: {loc}")
                    } else {
                        self.lang.t(self.section.title()).to_string()
                    };
                    ui.label(egui::RichText::new(heading).size(26.0).strong());

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.icons.primary_icon_btn(ui, "import", self.lang.t("Import"), pal).on_hover_text("Import Folder (Ctrl+I)").clicked() {
                            self.start_import_folder(ctx);
                        }
                        if self.icons.icon_text_btn(ui, "grid", self.lang.t("Duplicates"), pal.text).clicked() {
                            self.open_duplicates_scan();
                        }
                        if self.icons.icon_btn(ui, if self.dark_mode { "sun" } else { "moon" }, "Theme", pal.text).on_hover_text(if self.dark_mode { "Switch to Light Mode" } else { "Switch to Dark Mode" }).clicked() {
                            self.dark_mode = !self.dark_mode;
                            self.cfg.config.theme = if self.dark_mode { "dark" } else { "light" }.into();
                            let _ = self.cfg.save();
                            apply_palette(ctx, if self.dark_mode { DARK } else { LIGHT });
                        }
                        // Only show Years/Months/Days segmented control on timeline photo views
                        if matches!(self.section, NavSection::Photos | NavSection::Recent) && self.active_place_label.is_none() {
                            ui.add_space(6.0);
                            for (code, label) in [("day", "Days"), ("month", "Months"), ("year", "Years")] {
                                if chip_button(ui, self.lang.t(label), self.granularity == code, pal) {
                                    self.granularity = code.into();
                                    self.cfg.config.default_view_mode = code.into();
                                    let _ = self.cfg.save();
                                }
                            }
                        }
                    });
                });
                ui.add_space(10.0);

                // Section-Specific Controls & Views
                match self.section {
                    NavSection::Search => {
                        apple_card(pal).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut self.search_query)
                                        .hint_text("Search by filename, person name, location, camera, or year (2026)...")
                                        .desired_width(420.0),
                                );
                                if resp.changed() {
                                    self.run_search();
                                }
                                if !self.search_query.is_empty() && ui.button("Clear").clicked() {
                                    self.search_query.clear();
                                    self.run_search();
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(
                                        egui::RichText::new(format!("{} {}", self.items.len(), self.lang.t("results")))
                                            .strong()
                                            .color(pal.accent),
                                    );
                                });
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                for chip in ["All", "Photos", "Videos", "Favorites"] {
                                    if chip_button(ui, self.lang.t(chip), self.search_filter_chip == chip, pal) {
                                        self.search_filter_chip = chip.into();
                                        self.run_search();
                                    }
                                }
                            });
                            let named_people: Vec<String> = self.people.iter().filter_map(|p| p.name.clone()).filter(|n| !n.trim().is_empty()).take(5).collect();
                            let mut locs: Vec<String> = self.places.iter().map(|c| c.label.clone()).filter(|l| !l.trim().is_empty()).collect();
                            locs.sort(); locs.dedup(); locs.truncate(4);
                            if !named_people.is_empty() || !locs.is_empty() {
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(egui::RichText::new("Quick:").small().color(pal.text_tertiary));
                                    for term in named_people.into_iter().chain(locs.into_iter()) {
                                        if chip_button(ui, &term, self.search_query.eq_ignore_ascii_case(&term), pal) {
                                            self.search_query = term;
                                            self.run_search();
                                        }
                                    }
                                });
                            }
                        });
                        ui.add_space(10.0);
                        self.draw_virtual_photo_grid(ui, ctx, pal);
                    }

                    NavSection::Documents => {
                        ui.horizontal(|ui| {
                            for cat in ["All", "Receipt", "ID", "Note", "Screenshot"] {
                                if chip_button(ui, self.lang.t(cat), self.doc_category == cat, pal) {
                                    self.doc_category = cat.into();
                                    self.reload_current_section();
                                }
                            }
                        });
                        ui.add_space(10.0);
                        if self.items.is_empty() {
                            ui.centered_and_justified(|ui| {
                                ui.label(
                                    egui::RichText::new("No document-tagged photos found in this category.")
                                        .color(pal.text_secondary),
                                );
                            });
                        } else {
                            self.draw_virtual_photo_grid(ui, ctx, pal);
                        }
                    }

                    NavSection::Albums if self.active_album.is_none() => {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.new_album_name)
                                    .hint_text("New album name...")
                                    .desired_width(240.0),
                            );
                            if primary_button(ui, self.lang.t("+ Create Album"), pal).clicked() && !self.new_album_name.trim().is_empty() {
                                let name = self.new_album_name.trim().to_string();
                                let _ = self.media_repo.create_album(&name, "");
                                self.new_album_name.clear();
                                self.notify(format!("Created album '{name}'"));
                                self.reload_current_section();
                            }
                        });
                        ui.add_space(14.0);
                        if self.albums.is_empty() {
                            ui.label(egui::RichText::new("No albums yet. Create one above, then select photos and click '+ Add to Album'.").color(pal.text_secondary));
                        } else {
                            let mut open_alb: Option<Album> = None;
                            let mut del_alb: Option<i64> = None;
                            let avail_w = ui.available_width();
                            let cols = ((avail_w / 220.0).floor() as usize).max(1);
                            egui::ScrollArea::vertical().show(ui, |ui| {
                                egui::Grid::new("albums_card_grid").spacing(Vec2::splat(14.0)).show(ui, |ui| {
                                    let albums_list = self.albums.clone();
                                    for (i, alb) in albums_list.iter().enumerate() {
                                        apple_card(pal).show(ui, |ui| {
                                            ui.vertical(|ui| {
                                            ui.set_width(190.0);
                                            let (rect, resp) = ui.allocate_exact_size(Vec2::new(190.0, 120.0), Sense::click());
                                            ui.painter().rect_filled(rect, Rounding::same(10.0), pal.surface_alt);
                                            if let Some(cid) = alb.cover_media_id {
                                                if let Ok(Some(cm)) = self.media_repo.get_media_by_id(cid) {
                                                    let tp = cm.thumb_relpath.as_deref().map(|r| self.cfg.thumb_cache_dir.join(r)).filter(|p| p.exists()).unwrap_or_else(|| PathBuf::from(&cm.file_path));
                                                    if let Some(tex) = self.loader.get_or_request_thumb(cm.id, tp) {
                                                        let uv = cover_uv(tex.size_vec2(), rect.size(), 0.5);
                                                        egui::Image::new((tex.id(), rect.size()))
                                                            .uv(uv)
                                                            .rounding(Rounding::same(10.0))
                                                            .paint_at(ui, rect);
                                                    }
                                                }
                                            } else {
                                                let ire = Rect::from_center_size(rect.center(), Vec2::splat(32.0));
                                                self.icons.paint(ui, "albums", ire, pal.text_tertiary);
                                            }
                                            if resp.clicked() {
                                                open_alb = Some(alb.clone());
                                            }
                                            ui.add_space(6.0);
                                            ui.horizontal(|ui| {
                                                ui.strong(&alb.name);
                                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                    if ui.small_button("X").on_hover_text("Delete album").clicked() {
                                                        del_alb = Some(alb.id);
                                                    }
                                                });
                                            });
                                            ui.label(egui::RichText::new(format!("{} items", alb.item_count)).small().color(pal.text_secondary));
                                            });
                                        });
                                        if (i + 1) % cols == 0 {
                                            ui.end_row();
                                        }
                                    }
                                });
                            });
                            if let Some(a) = open_alb {
                                self.active_album = Some(a);
                                self.reload_current_section();
                            }
                            if let Some(did) = del_alb {
                                let _ = self.media_repo.delete_album(did);
                                self.notify("Album deleted");
                                self.reload_current_section();
                            }
                        }
                    }

                    NavSection::People if self.active_person.is_none() => {
                        if self.people.is_empty() {
                            ui.label(egui::RichText::new("No clustered people or pets yet.").color(pal.text_secondary));
                        } else {
                            let mut open_person: Option<PersonRecord> = None;
                            let avail_w = ui.available_width();
                            let cols = ((avail_w / 150.0).floor() as usize).max(2);
                            egui::ScrollArea::vertical().show(ui, |ui| {
                                egui::Grid::new("people_avatar_grid").spacing(Vec2::splat(16.0)).show(ui, |ui| {
                                    for (i, p) in self.people.iter().enumerate() {
                                        ui.vertical_centered(|ui| {
                                            ui.set_width(130.0);
                                            let sz = 96.0;
                                            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(sz), Sense::click());
                                            ui.painter().circle_filled(rect.center(), sz * 0.5, pal.surface_alt);

                                            let mut drew_crop = false;
                                            let crop_opt = p.cover_crop_relpath.as_deref().map(|r| self.cfg.face_cache_dir.join(r)).filter(|f| f.exists()).or_else(|| self.person_fallback_thumbs.get(&p.id).cloned()); if let Some(cp) = crop_opt {
                                                                                                let key = -(1_000_000 + p.id);
                                                if let Some(tex) = self.loader.get_or_request_sized(key, cp, 220) {
                                                    let uv = cover_uv(tex.size_vec2(), rect.size(), 0.35);
                                                    egui::Image::new((tex.id(), rect.size()))
                                                        .uv(uv)
                                                        .rounding(Rounding::same(sz * 0.5))
                                                        .paint_at(ui, rect);
                                                    drew_crop = true;
                                                }
                                            }
                                            if !drew_crop {
                                                ui.painter().text(
                                                    rect.center(),
                                                    egui::Align2::CENTER_CENTER,
                                                    if p.entity_type == "pet" { "Pet" } else { "P" },
                                                    egui::FontId::proportional(28.0),
                                                    pal.text_tertiary,
                                                );
                                            }
                                            if resp.hovered() {
                                                ui.painter().circle_stroke(rect.center(), sz * 0.5, Stroke::new(2.0_f32, pal.accent));
                                            }
                                            if resp.clicked() {
                                                open_person = Some(p.clone());
                                            }
                                            ui.add_space(4.0);
                                            ui.strong(p.display_name());
                                            ui.label(egui::RichText::new(format!("{} photos", p.face_count)).small().color(pal.text_secondary));
                                        });
                                        if (i + 1) % cols == 0 {
                                            ui.end_row();
                                        }
                                    }
                                });
                            });
                            if let Some(p) = open_person {
                                self.rename_person_draft = p.name.clone().unwrap_or_default();
                                self.active_person = Some(p);
                                self.reload_current_section();
                            }
                        }
                    }

                    NavSection::People => {
                        // Person detail bar (Rename + Photo Grid)
                        if let Some(p) = self.active_person.clone() {
                            ui.horizontal(|ui| {
                                let (av_rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                                ui.painter().circle_filled(av_rect.center(), 19.0, pal.surface_alt);
                                let crop_opt = p.cover_crop_relpath.as_deref().map(|r| self.cfg.face_cache_dir.join(r)).filter(|f| f.exists()).or_else(|| self.person_fallback_thumbs.get(&p.id).cloned()); if let Some(cp) = crop_opt {
                                                                        let key = -(1_000_000 + p.id);
                                    if let Some(tex) = self.loader.get_or_request_sized(key, cp, 220) {
                                        let uv = cover_uv(tex.size_vec2(), av_rect.size(), 0.35);
                                        egui::Image::new((tex.id(), av_rect.size())).uv(uv).rounding(Rounding::same(19.0)).paint_at(ui, av_rect);
                                    }
                                }
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.rename_person_draft)
                                        .hint_text("Name this person...")
                                        .desired_width(220.0),
                                );
                                if primary_button(ui, self.lang.t("Save Name"), pal).clicked() && !self.rename_person_draft.trim().is_empty() {
                                    let clean = self.rename_person_draft.trim().to_string();
                                    let existing = self.people.iter().find(|o| o.id != p.id && o.name.as_deref().map(|n| n.eq_ignore_ascii_case(&clean)).unwrap_or(false)).cloned();
                                    if let Some(target) = existing {
                                        if self.people_repo.merge_people(p.id, target.id).is_ok() {
                                            self.active_person = Some(target);
                                            self.notify(format!("Merged into {clean}!"));
                                            self.reload_current_section();
                                        }
                                    } else {
                                        let _ = self.people_repo.rename_person(p.id, &clean);
                                        let mut updated = p.clone();
                                        updated.name = Some(clean);
                                        self.active_person = Some(updated);
                                        self.notify("Person renamed");
                                        self.reload_current_section();
                                    }
                                }
                                ui.add_space(6.0);
                                let mut merge_target: Option<(i64, String)> = None;
                                egui::ComboBox::from_id_salt(("merge_person_cb", p.id))
                                    .selected_text("Merge into...")
                                    .width(150.0)
                                    .show_ui(ui, |ui| {
                                        for other in &self.people {
                                            if other.id == p.id { continue; }
                                            let lbl = other.display_name();
                                            if ui.selectable_label(false, &lbl).clicked() {
                                                merge_target = Some((other.id, other.display_name()));
                                            }
                                        }
                                    });
                                if let Some((tid, tname)) = merge_target {
                                    if self.people_repo.merge_people(p.id, tid).is_ok() {
                                        self.active_person = self.people.iter().find(|o| o.id == tid).cloned();
                                        self.notify(format!("Merged into {tname}"));
                                        self.reload_current_section();
                                    }
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.button(egui::RichText::new("Delete Face").color(Color32::from_rgb(248, 113, 113))).clicked() {
                                        if self.people_repo.delete_person(p.id).is_ok() {
                                            self.active_person = None;
                                            self.notify("Removed person cluster");
                                            self.reload_current_section();
                                        }
                                    }
                                });
                            });
                            ui.add_space(8.0);
                        }
                        self.draw_virtual_photo_grid(ui, ctx, pal);
                    }

                    NavSection::Events => {
                        if let Some(ev) = self.active_event.clone() {
                            apple_card(pal).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    if ui.button("< Back to Events").clicked() {
                                        self.active_event = None;
                                        self.reload_current_section();
                                    }
                                    ui.add_space(6.0);
                                    ui.add(egui::TextEdit::singleline(&mut self.rename_event_draft).hint_text("Give this event a title...").desired_width(260.0));
                                    if primary_button(ui, "Save Title", pal).clicked() && !self.rename_event_draft.trim().is_empty() {
                                        let title = self.rename_event_draft.trim().to_string();
                                        let _ = self.events_repo.rename_event(ev.id, &title);
                                        let mut updated = ev.clone();
                                        updated.name = title;
                                        updated.status = "confirmed".into();
                                        self.active_event = Some(updated);
                                        self.notify("Event saved");
                                        self.reload_current_section();
                                    }
                                    let range = if ev.start_date == ev.end_date { ev.start_date.clone() } else { format!("{} \u{2192} {}", ev.start_date, ev.end_date) };
                                    ui.label(egui::RichText::new(format!("{} \u{00b7} {} items", range, self.items.len())).small().color(pal.text_secondary));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.button(egui::RichText::new("Delete Event").color(Color32::from_rgb(248, 113, 113))).clicked() {
                                            let _ = self.events_repo.delete_event(ev.id);
                                            self.active_event = None;
                                            self.notify("Event deleted");
                                            self.reload_current_section();
                                        }
                                    });
                                });
                            });
                            ui.add_space(10.0);
                            self.draw_virtual_photo_grid(ui, ctx, pal);
                        } else {
                            if primary_button(ui, self.lang.t("Detect Events from Library"), pal).clicked() {
                                let all = self.media_repo.list_scope(LibraryScope::Photos, "newest").unwrap_or_default();
                                let found = detect_and_save_events(&all, &self.events_repo);
                                self.notify(format!("Detected {} event cluster(s)", found.len()));
                                self.reload_current_section();
                            }
                            ui.add_space(12.0);
                            let mut open_ev: Option<EventRecord> = None;
                            let mut delete_ev_id: Option<i64> = None;
                            let events_list = self.events.clone();
                            egui::ScrollArea::vertical().show(ui, |ui| {
                                if events_list.is_empty() {
                                    ui.label(egui::RichText::new("No events yet. Click 'Detect Events from Library' to group photos & videos by date.").color(pal.text_secondary));
                                }
                                for ev in &events_list {
                                    let mut match_count: usize = 0;
                                    let mut preview_thumbs: Vec<(i64, PathBuf)> = Vec::new();
                                    for m in &self.items {
                                        let d = m.date_taken.get(0..10).unwrap_or("");
                                        if !d.is_empty() && d >= ev.start_date.as_str() && d <= ev.end_date.as_str() {
                                            match_count += 1;
                                            if preview_thumbs.len() < 4 {
                                                preview_thumbs.push((m.id, self.thumb_path_for(m)));
                                            }
                                        }
                                    }
                                    apple_card(pal).show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            // Up to 4 preview thumbnails (photos & videos)
                                            for (mid, tp) in &preview_thumbs {
                                                let (tr_rect, tr_resp) = ui.allocate_exact_size(Vec2::splat(60.0), Sense::click());
                                                ui.painter().rect_filled(tr_rect, Rounding::same(8.0), pal.surface_alt);
                                                if let Some(tex) = self.loader.get_or_request_thumb(*mid, tp.clone()) {
                                                    let uv = cover_uv(tex.size_vec2(), tr_rect.size(), 0.35);
                                                    egui::Image::new((tex.id(), tr_rect.size())).uv(uv).rounding(Rounding::same(8.0)).paint_at(ui, tr_rect);
                                                }
                                                if tr_resp.clicked() {
                                                    open_ev = Some(ev.clone());
                                                }
                                            }
                                            ui.add_space(8.0);
                                            ui.vertical(|ui| {
                                                ui.label(egui::RichText::new(&ev.name).size(15.0).strong());
                                                let range = if ev.start_date == ev.end_date { ev.start_date.clone() } else { format!("{} \u{2192} {}", ev.start_date, ev.end_date) };
                                                let badge = if ev.status == "confirmed" { "Saved Event" } else { "Suggested" };
                                                ui.label(egui::RichText::new(format!("{}  \u{00b7}  {} items  \u{00b7}  {}", range, match_count, badge)).small().color(pal.text_secondary));
                                            });
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if ui.button("X").on_hover_text("Delete event").clicked() {
                                                    delete_ev_id = Some(ev.id);
                                                }
                                                if primary_button(ui, "Open & Name", pal).clicked() {
                                                    open_ev = Some(ev.clone());
                                                }
                                            });
                                        });
                                    });
                                    ui.add_space(8.0);
                                }
                            });
                            if let Some(ev) = open_ev {
                                self.rename_event_draft = ev.name.clone();
                                self.active_event = Some(ev);
                                self.reload_current_section();
                            }
                            if let Some(id) = delete_ev_id {
                                let _ = self.events_repo.delete_event(id);
                                self.reload_current_section();
                            }
                        }
                    }

                    NavSection::Memories => {
                        if self.memories.is_empty() {
                            ui.label(egui::RichText::new("Import more photos to generate Memories.").color(pal.text_secondary));
                        } else {
                            let mut play_mem: Option<Vec<i64>> = None;
                            let mem_list = self.memories.clone();
                            let cols = ((ui.available_width() / 310.0).floor() as usize).max(1);
                            egui::ScrollArea::vertical().show(ui, |ui| {
                                egui::Grid::new("memories_hero_grid").spacing(Vec2::splat(16.0)).show(ui, |ui| {
                                    for (i, m) in mem_list.iter().enumerate() {
                                        apple_card(pal).show(ui, |ui| {
                                            ui.vertical(|ui| {
                                            ui.set_width(280.0);
                                            let (rect, resp) = ui.allocate_exact_size(Vec2::new(280.0, 170.0), Sense::click());
                                            ui.painter().rect_filled(rect, Rounding::same(10.0), pal.surface_alt);
                                            if let Some(cid) = m.cover_media_id {
                                                if let Ok(Some(cm)) = self.media_repo.get_media_by_id(cid) {
                                                    let tp = cm.thumb_relpath.as_deref()
                                                        .map(|r| self.cfg.thumb_cache_dir.join(r))
                                                        .filter(|p| p.exists())
                                                        .unwrap_or_else(|| PathBuf::from(&cm.file_path));
                                                    if let Some(tex) = self.loader.get_or_request_thumb(cm.id, tp) {
                                                        let uv = cover_uv(tex.size_vec2(), rect.size(), 0.4);
                                                        egui::Image::new((tex.id(), rect.size()))
                                                            .uv(uv)
                                                            .rounding(Rounding::same(10.0))
                                                            .paint_at(ui, rect);
                                                    }
                                                }
                                            }
                                            if resp.clicked() {
                                                play_mem = Some(m.media_ids.clone());
                                            }
                                            ui.add_space(8.0);
                                            ui.horizontal(|ui| {
                                                ui.vertical(|ui| {
                                                    ui.label(egui::RichText::new(&m.title).size(15.5).strong());
                                                    ui.label(egui::RichText::new(&m.subtitle).small().color(pal.text_secondary));
                                                });
                                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                    if primary_button(ui, self.lang.t("Play"), pal).clicked() {
                                                        play_mem = Some(m.media_ids.clone());
                                                    }
                                                });
                                            });
                                            });
                                        });
                                        if (i + 1) % cols == 0 {
                                            ui.end_row();
                                        }
                                    }
                                });
                            });
                            if let Some(ids) = play_mem {
                                let id_set: HashSet<i64> = ids.into_iter().collect();
                                self.items.retain(|it| id_set.contains(&it.id));
                                if !self.items.is_empty() {
                                    self.viewer.open_at(0, true, ctx);
                                }
                            }
                        }
                    }

                    NavSection::Places => {
                        let mut place_thumbs: std::collections::HashMap<i64, PathBuf> = std::collections::HashMap::new();
                        for c in &self.places {
                            if let Some(&mid) = c.media_ids.first() {
                                if let Some(item) = self.items.iter().find(|m| m.id == mid) {
                                    place_thumbs.insert(mid, self.thumb_path_for(item));
                                }
                            }
                        }
                        let loader = &mut self.loader;
                        let mut get_thumb = |id: i64| -> Option<(egui::TextureId, Vec2)> {
                            let tpath = place_thumbs.get(&id)?.clone();
                            let tex = loader.get_or_request_thumb(id, tpath)?;
                            Some((tex.id(), tex.size_vec2()))
                        };
                        if let Some((label, ids)) = self.places_map.show(ui, ctx, &self.places, &mut get_thumb, pal) {
                            let set: HashSet<i64> = ids.into_iter().collect();
                            self.items.retain(|m| set.contains(&m.id));
                            self.active_place_label = Some(label);
                            self.section = NavSection::Photos;
                        }
                    }

                    NavSection::Creations => {
                        let pool: Vec<MediaItem> = if !self.selected_ids.is_empty() {
                            self.items.iter().filter(|m| self.selected_ids.contains(&m.id)).cloned().collect()
                        } else {
                            self.items.clone()
                        };
                        let from_sel = !self.selected_ids.is_empty();
                        self.creations.show(ui, &pool, from_sel, &mut self.loader, &self.cfg.thumb_cache_dir, pal);
                    }

                    NavSection::Locked => self.locked.show(ui, ctx, pal),

                    NavSection::Settings => {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            ui.set_max_width(760.0);
                            let recv_res = self.update_rx.as_ref().map(|rx| rx.try_recv());
                            if let Some(res) = recv_res {
                                match res {
                                    Ok(Ok(info)) => {
                                        if info.has_update {
                                            self.update_status = format!("{} v{}", self.lang.t("Update available:"), info.latest_version);
                                            self.update_url = Some(info.download_url.unwrap_or(info.release_url));
                                        } else {
                                            self.update_status = format!("{} (v{})", self.lang.t("You are up to date"), info.current_version);
                                            self.update_url = None;
                                        }
                                        self.update_rx = None;
                                    }
                                    Ok(Err(e)) => {
                                        self.update_status = format!("{}: {e}", self.lang.t("Update check failed"));
                                        self.update_rx = None;
                                    }
                                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                                        ctx.request_repaint_after(std::time::Duration::from_millis(120));
                                    }
                                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                                        self.update_rx = None;
                                    }
                                }
                            }
                            apple_card(pal).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.strong(self.lang.t("Software Update"));
                                        ui.label(egui::RichText::new(format!("Lumina Photo Studio v{} (Rust Native - Win 8.1/10/11 x64)", env!("CARGO_PKG_VERSION"))).small().color(pal.text_secondary));
                                        if !self.update_status.is_empty() {
                                            ui.label(egui::RichText::new(&self.update_status).small().color(pal.accent));
                                        }
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if let Some(url) = self.update_url.clone() {
                                            if primary_button(ui, self.lang.t("Download Installer"), pal).clicked() {
                                                lumina_core::open_external_url(&url);
                                            }
                                        }
                                        let checking = self.update_rx.is_some();
                                        let lbl = self.lang.t(if checking { "Checking..." } else { "Check for Updates" });
                                        if ui.add_enabled(!checking, egui::Button::new(lbl)).clicked() {
                                            self.update_status = self.lang.t("Checking...").into(); self.update_silent_check = false; self.update_banner_dismissed = false;
                                            self.update_url = None;
                                            let (tx, rx) = std::sync::mpsc::channel();
                                            self.update_rx = Some(rx);
                                            std::thread::spawn(move || {
                                                let r = lumina_core::check_github_release("MohamedTurkiDev/Lumina-Photo-Studio-Rust", env!("CARGO_PKG_VERSION")).map_err(|e| e.to_string());
                                                let _ = tx.send(r);
                                            });
                                        }
                                    });
                                });
                            });
                            ui.add_space(10.0);
                            apple_card(pal).show(ui, |ui| {
                                ui.strong(self.lang.t("Appearance & Language"));
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.label(self.lang.t("Theme:"));
                                    if chip_button(ui, self.lang.t("Dark"), self.dark_mode, pal) {
                                        self.dark_mode = true;
                                        self.cfg.config.theme = "dark".into();
                                        apply_palette(ctx, DARK);
                                    }
                                    if chip_button(ui, self.lang.t("Light"), !self.dark_mode, pal) {
                                        self.dark_mode = false;
                                        self.cfg.config.theme = "light".into();
                                        apply_palette(ctx, LIGHT);
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label(self.lang.t("Language:"));
                                    if chip_button(ui, "English", self.lang == Lang::En, pal) {
                                        self.lang = Lang::En;
                                        self.lang.activate();
                                        self.cfg.config.language = "en".into();
                                        let _ = self.cfg.save();
                                        self.notify("Language: English");
                                    }
                                    if chip_button(ui, "Français", self.lang == Lang::Fr, pal) {
                                        self.lang = Lang::Fr;
                                        self.lang.activate();
                                        self.cfg.config.language = "fr".into();
                                        let _ = self.cfg.save();
                                        self.notify("Langue : Français");
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label(self.lang.t("Diaporama Speed:"));
                                    for sec in [3u32, 5, 8] {
                                        if chip_button(ui, &format!("{sec}s"), self.cfg.config.slideshow_interval_sec == sec, pal) {
                                            self.cfg.config.slideshow_interval_sec = sec;
                                            self.viewer.interval_sec = sec;
                                        }
                                    }
                                });
                            });
                            ui.add_space(10.0);
                            apple_card(pal).show(ui, |ui| {
                                ui.strong(self.lang.t("Library & Import"));
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.label(self.lang.t("Default Import Mode:"));
                                    for (m, lbl) in [("index", "Index in Place"), ("copy", "Copy to Managed Library")] {
                                        if chip_button(ui, self.lang.t(lbl), self.cfg.config.default_import_mode == m, pal) {
                                            self.cfg.config.default_import_mode = m.into();
                                        }
                                    }
                                });
                                ui.label(egui::RichText::new(format!("Database: {}", self.cfg.db_path.display())).small().color(pal.text_secondary));
                                let mode_lbl = if lumina_core::is_portable_mode() {
                                    self.lang.t("Portable Mode (External Drive)")
                                } else {
                                    self.lang.t("Standard Mode (Local AppData)")
                                };
                                ui.label(egui::RichText::new(mode_lbl).small().color(pal.accent));
                                let face_ready = lumina_ai::find_face_model(&[self.cfg.models_dir.clone()]).is_some();
                                let face_lbl = self.lang.t(if face_ready { "Face Detection Model: Ready" } else { "Face Detection Model: Missing" });
                                ui.label(egui::RichText::new(face_lbl).small().color(pal.text_secondary));
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    if ui.add_enabled(self.active_task.is_none(), egui::Button::new(egui::RichText::new(self.lang.t("Scan GPS & Faces Now")).strong())).clicked() {
                                        self.start_smart_scan(ctx, false);
                                    }
                                    if ui.add_enabled(self.active_task.is_none(), egui::Button::new(self.lang.t("Reset & Re-scan Faces"))).clicked() {
                                        self.start_smart_scan(ctx, true);
                                    }
                                });
                            });
                            ui.add_space(10.0);
                            apple_card(pal).show(ui, |ui| {
                                ui.strong(self.lang.t("Security & Verified Backups"));
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.label(self.lang.t("Locked Folder Auto-Lock (minutes):"));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.add(egui::Slider::new(&mut self.cfg.config.vault_auto_lock_minutes, 1..=30));
                                    });
                                });
                                ui.add_space(8.0);
                                ui.horizontal(|ui| {
                                    if primary_button(ui, self.lang.t("Save Preferences"), pal).clicked() {
                                        let _ = self.cfg.save();
                                        self.notify("Settings saved to config.json");
                                    }
                                    if ui.button(self.lang.t("Create Verified Backup Now")).clicked() {
                                        let base = PathBuf::from(&self.cfg.config.backup_dir);
                                        let target = base.join("Lumina_Backups").join(format!("Backup_{}", Self::backup_timestamp_str()));
                                        let _ = std::fs::create_dir_all(&target);
                                        match create_verified_backup(&self.cfg, &target, true) {
                                            Ok(s) => self.notify(format!("Backup saved in {} ({} files, {})", target.display(), s.file_count, format_bytes(s.total_bytes))),
                                            Err(e) => self.notify(format!("Backup error: {e}")),
                                        }
                                    }
                                    if ui.button(self.lang.t("Open Data Folder")).clicked() {
                                        let _ = reveal_in_explorer(&self.cfg.db_path);
                                    }
                                });
                            });
                        });
                    }

                    NavSection::Trash => {
                        if !self.items.is_empty() {
                            apple_card(pal).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(format!("{} item(s) in Trash", self.items.len())).strong());
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if self.confirm_empty_trash {
                                            if ui.button("Cancel").clicked() { self.confirm_empty_trash = false; }
                                            if ui.button(egui::RichText::new("Confirm Permanent Delete").strong().color(Color32::from_rgb(248, 113, 113))).clicked() {
                                                let all_ids: Vec<i64> = self.items.iter().map(|m| m.id).collect();
                                                let _ = self.media_repo.permanently_delete(&all_ids);
                                                self.confirm_empty_trash = false;
                                                self.selected_ids.clear();
                                                self.notify("Trash emptied");
                                                self.reload_current_section();
                                            }
                                        } else {
                                            if ui.button(egui::RichText::new("Empty Trash").color(Color32::from_rgb(248, 113, 113))).clicked() {
                                                self.confirm_empty_trash = true;
                                            }
                                            if ui.button("Restore All").clicked() {
                                                let all_ids: Vec<i64> = self.items.iter().map(|m| m.id).collect();
                                                let _ = self.media_repo.restore_from_trash(&all_ids);
                                                self.notify("Restored all items from Trash");
                                                self.reload_current_section();
                                            }
                                            if ui.button("Select All").clicked() {
                                                self.selected_ids = self.items.iter().map(|m| m.id).collect();
                                            }
                                        }
                                    });
                                });
                            });
                            ui.add_space(8.0);
                        }
                        self.draw_virtual_photo_grid(ui, ctx, pal);
                    }

                    NavSection::Photos | NavSection::Recent if self.active_place_label.is_none() => {
                        self.draw_grouped_timeline_grid(ui, ctx, pal);
                    }

                    _ => self.draw_virtual_photo_grid(ui, ctx, pal),
                }
            });

        // F1 Shortcuts Modal
        if self.shortcuts_open {
            egui::Window::new("Keyboard & Mouse Shortcuts (F1)")
                .collapsible(false)
                .resizable(false)
                .open(&mut self.shortcuts_open)
                .show(ctx, |ui| {
                    ui.label("Grid: Click select | Ctrl+Click multi | Shift+Click range | Ctrl+A all | Esc clear");
                    ui.label("Grid: Double-Click / Enter open | Ctrl+Wheel zoom | Ctrl+I import | Delete trash | Ctrl+Z undo");
                    ui.label("Viewer: Left / Right / Home / End navigate | I Inspector | E Edit Photo | C Compare (2-4) | L Favorite");
                    ui.label("Fullscreen: F11 / F / Double-Click | M Fit/Fill | F5 / Space Diaporama | Esc exit");
                });
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let _ = self.cfg.save();
    }
}

impl LuminaApp {
    fn draw_virtual_photo_grid(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, pal: crate::tokens::Palette) {
        if self.items.is_empty() {
            let mut clear_search = false;
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(60.0);
                    let msg = if self.section == NavSection::Search && !self.search_query.trim().is_empty() {
                        format!("No photos matched \"{}\"", self.search_query.trim())
                    } else if self.active_album.is_some() {
                        self.lang.t("This album is empty. Select photos in Photos and click '+ Add to Album'.").into()
                    } else {
                        self.lang.t("No items in this view.").into()
                    };
                    ui.add(egui::Label::new(egui::RichText::new(msg).size(15.0).color(pal.text_secondary)).selectable(false));
                    if self.section == NavSection::Search && !self.search_query.trim().is_empty() {
                        ui.add_space(10.0);
                        if primary_button(ui, self.lang.t("Clear Search"), pal).clicked() {
                            clear_search = true;
                        }
                    }
                });
            });
            if clear_search {
                self.search_query.clear();
                self.run_search();
            }
            return;
        }

        let avail_w = (ui.available_width() - 14.0).max(160.0);
        let cols = (((avail_w + GRID_GAP) / (self.thumb_size + GRID_GAP)).floor() as usize).max(1);
        let tile = ((avail_w - (cols as f32 - 1.0) * GRID_GAP) / cols as f32).floor().max(80.0);
        let row_h = tile + GRID_GAP;
        let total_rows = (self.items.len() + cols - 1) / cols;

        let mut open_idx: Option<usize> = None;
        let mut edit_idx: Option<usize> = None;
        let mut fav_action: Option<(Vec<i64>, bool)> = None;
        let mut trash_action: Option<Vec<i64>> = None;
        let mut restore_action: Option<Vec<i64>> = None;
        let mut album_add_action: Option<(i64, String, Vec<i64>)> = None;
        let mut album_rm_action: Option<Vec<i64>> = None;
        let mut reveal_action: Option<String> = None;
        let mut wallpaper_action: Option<String> = None;

        let albums_snap = self.albums.clone();
        let in_album = self.active_album.is_some();
        let in_trash = self.section == NavSection::Trash;

        let grid_clip_rect = ui.available_rect_before_wrap();
        let marquee_zone = Rect::from_min_max(
            grid_clip_rect.min,
            Pos2::new((grid_clip_rect.right() - 18.0).max(grid_clip_rect.left()), grid_clip_rect.bottom()),
        );
        let (p_pressed, p_down, p_pos, ctrl_held) = ctx.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.interact_pos(),
                i.modifiers.ctrl,
            )
        });
        if p_pressed && ui.rect_contains_pointer(marquee_zone) {
            if let Some(pos) = p_pos {
                self.marquee_anchor = Some(pos);
                self.marquee_dragged = false;
                self.marquee_base_selection = if ctrl_held {
                    self.selected_ids.clone()
                } else {
                    HashSet::new()
                };
            }
        }
        let mut marquee_rect: Option<Rect> = None;
        let mut just_finished_marquee = false;
        if p_down {
            if let (Some(anchor), Some(cur)) = (self.marquee_anchor, p_pos) {
                if self.marquee_dragged || cur.distance(anchor) > 6.0 {
                    self.marquee_dragged = true;
                    let mr = Rect::from_two_pos(anchor, cur);
                    marquee_rect = Some(mr);
                    self.selected_ids = self.marquee_base_selection.clone();
                    let fg = ctx
                        .layer_painter(egui::LayerId::new(
                            egui::Order::Foreground,
                            egui::Id::new("lumina_marquee_box"),
                        ))
                        .with_clip_rect(grid_clip_rect);
                    let fill = Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 45);
                    fg.rect(
                        mr.intersect(grid_clip_rect),
                        Rounding::same(4.0),
                        fill,
                        Stroke::new(1.5_f32, pal.accent),
                    );
                }
            }
        } else if self.marquee_anchor.is_some() {
            just_finished_marquee = self.marquee_dragged;
            self.marquee_anchor = None;
            self.marquee_dragged = false;
            self.marquee_base_selection.clear();
        }

        let mut kb_moved_idx: Option<usize> = None;
        if !self.items.is_empty() && !ctx.wants_keyboard_input() && !self.viewer.open && !self.editor.open {
            let (k_left, k_right, k_up, k_down, k_enter, k_shift) = ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::ArrowLeft),
                    i.key_pressed(egui::Key::ArrowRight),
                    i.key_pressed(egui::Key::ArrowUp),
                    i.key_pressed(egui::Key::ArrowDown),
                    i.key_pressed(egui::Key::Enter),
                    i.modifiers.shift,
                )
            });
            let cur = self.last_clicked_row.filter(|&r| r < self.items.len());
            if k_enter {
                if let Some(c) = cur {
                    open_idx = Some(c);
                }
            } else if k_left || k_right || k_up || k_down {
                let next_idx = match cur {
                    None => 0,
                    Some(c) => {
                        if k_left {
                            c.saturating_sub(1)
                        } else if k_right {
                            (c + 1).min(self.items.len() - 1)
                        } else if k_up {
                            c.saturating_sub(cols)
                        } else {
                            (c + cols).min(self.items.len() - 1)
                        }
                    }
                };
                if !k_shift {
                    self.selected_ids.clear();
                }
                if let Some(m) = self.items.get(next_idx) {
                    self.selected_ids.insert(m.id);
                }
                self.last_clicked_row = Some(next_idx);
                kb_moved_idx = Some(next_idx);
            }
        }

        egui::ScrollArea::vertical().auto_shrink([false, false]).drag_to_scroll(false).show_rows(ui, row_h, total_rows, |ui, row_range| {
            if let Some(t_idx) = kb_moved_idx {
                let t_row = t_idx / cols;
                if t_row < row_range.start {
                    ui.scroll_with_delta(Vec2::new(0.0, row_h));
                } else if t_row >= row_range.end {
                    ui.scroll_with_delta(Vec2::new(0.0, -row_h));
                }
            }
            for row in row_range {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = GRID_GAP;
                    for col in 0..cols {
                        let idx = row * cols + col;
                        if idx >= self.items.len() {
                            break;
                        }
                        let item = &self.items[idx];
                        let item_id = item.id;
                        let is_fav = item.is_favorite;
                        let is_video = item.media_type == "video";
                        let file_path = item.file_path.clone();
                        let tpath = self.thumb_path_for(item);

                        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(tile), Sense::click());
                        if kb_moved_idx == Some(idx) { ui.scroll_to_rect(rect, None); }
                        if let Some(mr) = marquee_rect {
                            if rect.intersects(mr) {
                                self.selected_ids.insert(item_id);
                            }
                        }
                        let selected = self.selected_ids.contains(&item_id);

                        ui.painter().rect_filled(rect, Rounding::same(8.0), pal.surface_alt);

                        if let Some(tex) = self.loader.get_or_request_thumb(item_id, tpath) {
                            let ts = tex.size_vec2();
                            let uv = if ts.x > ts.y {
                                let ratio = ts.y / ts.x;
                                let m = (1.0 - ratio) * 0.5;
                                Rect::from_min_max(Pos2::new(m, 0.0), Pos2::new(1.0 - m, 1.0))
                            } else {
                                let ratio = ts.x / ts.y;
                                let m = (1.0 - ratio) * 0.5;
                                Rect::from_min_max(Pos2::new(0.0, m), Pos2::new(1.0, 1.0 - m))
                            };
                            egui::Image::new((tex.id(), rect.shrink(1.0).size()))
                                .uv(uv)
                                .rounding(Rounding::same(7.0))
                                .paint_at(ui, rect.shrink(1.0));
                        }

                        if is_fav {
                            ui.painter().text(
                                Pos2::new(rect.right() - 14.0, rect.top() + 14.0),
                                egui::Align2::CENTER_CENTER,
                                "♥",
                                egui::FontId::proportional(14.0),
                                Color32::from_rgb(255, 70, 90),
                            );
                        }
                        if is_video {
                            let badge = Rect::from_min_size(Pos2::new(rect.left() + 6.0, rect.bottom() - 22.0), Vec2::new(42.0, 16.0));
                            ui.painter().rect_filled(badge, Rounding::same(4.0), Color32::from_rgba_unmultiplied(0, 0, 0, 175));
                            ui.painter().text(badge.center(), egui::Align2::CENTER_CENTER, "VID", egui::FontId::proportional(10.0), Color32::WHITE);
                        }

                        if selected {
                            ui.painter().rect_stroke(rect, Rounding::same(8.0), Stroke::new(2.5_f32, pal.accent));
                        } else if resp.hovered() {
                            ui.painter().rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.5_f32, pal.text_tertiary));
                        }

                        if resp.double_clicked() {
                            open_idx = Some(idx);
                        } else if resp.clicked() && !just_finished_marquee {
                            let (ctrl, shift) = ctx.input(|i| (i.modifiers.ctrl, i.modifiers.shift));
                            if shift {
                                if let Some(anchor) = self.last_clicked_row {
                                    let (lo, hi) = if anchor <= idx { (anchor, idx) } else { (idx, anchor) };
                                    for k in lo..=hi {
                                        if let Some(m) = self.items.get(k) {
                                            self.selected_ids.insert(m.id);
                                        }
                                    }
                                }
                            } else if ctrl {
                                if !self.selected_ids.remove(&item_id) {
                                    self.selected_ids.insert(item_id);
                                }
                                self.last_clicked_row = Some(idx);
                            } else {
                                if self.selected_ids.len() == 1 && self.selected_ids.contains(&item_id) {
                                    self.selected_ids.clear();
                                } else {
                                    self.selected_ids.clear();
                                    self.selected_ids.insert(item_id);
                                }
                                self.last_clicked_row = Some(idx);
                            }
                        }

                        let target_ids = || -> Vec<i64> {
                            if self.selected_ids.contains(&item_id) && self.selected_ids.len() > 1 {
                                self.selected_ids.iter().copied().collect()
                            } else {
                                vec![item_id]
                            }
                        };

                        resp.context_menu(|ui| {
                            if ui.button(self.lang.t("Open")).clicked() {
                                open_idx = Some(idx);
                                ui.close_menu();
                            }
                            if !is_video && ui.button(self.lang.t("Edit Photo (E)")).clicked() {
                                edit_idx = Some(idx);
                                ui.close_menu();
                            }
                            if ui.button(if is_fav { self.lang.t("Remove Favorite") } else { self.lang.t("Favorite") }).clicked() {
                                fav_action = Some((target_ids(), !is_fav));
                                ui.close_menu();
                            }
                            if !in_trash {
                                ui.menu_button(self.lang.t("Add to Album >"), |ui| {
                                    if albums_snap.is_empty() {
                                        ui.label("No albums yet");
                                    }
                                    for alb in &albums_snap {
                                        if ui.button(format!("❐ {}", alb.name)).clicked() {
                                            album_add_action = Some((alb.id, alb.name.clone(), target_ids()));
                                            ui.close_menu();
                                        }
                                    }
                                });
                            }
                            if in_album && ui.button(self.lang.t("Remove from Album")).clicked() {
                                album_rm_action = Some(target_ids());
                                ui.close_menu();
                            }
                            ui.separator();
                            if ui.button(self.lang.t("Reveal in Explorer")).clicked() {
                                reveal_action = Some(file_path.clone());
                                ui.close_menu();
                            }
                            if !is_video && ui.button(self.lang.t("Set as Wallpaper")).clicked() {
                                wallpaper_action = Some(file_path.clone());
                                ui.close_menu();
                            }
                            ui.separator();
                            if in_trash {
                                if ui.button(self.lang.t("Restore from Trash")).clicked() {
                                    restore_action = Some(target_ids());
                                    ui.close_menu();
                                }
                            } else if ui.button(self.lang.t("Move to Trash")).clicked() {
                                trash_action = Some(target_ids());
                                ui.close_menu();
                            }
                        });
                    }
                });
                ui.add_space(GRID_GAP);
            }
        });

        if let Some(idx) = open_idx {
            self.viewer.open_at(idx, false, ctx);
        }
        if let Some(idx) = edit_idx {
            if let Some(it) = self.items.get(idx).cloned() {
                let ej = self.edits_repo.get_edit_params(it.id).ok().flatten();
                self.editor.open_for(&it, ej, ctx);
            }
        }
        if let Some((ids, fav)) = fav_action {
            self.toggle_fav_ids(ids, fav);
        }
        if let Some((aid, aname, ids)) = album_add_action {
            self.add_ids_to_album(aid, &aname, ids);
        }
        if let Some(ids) = album_rm_action {
            if let Some(alb) = &self.active_album {
                let _ = self.media_repo.remove_from_album(alb.id, &ids);
                self.notify("Removed from album");
                self.reload_current_section();
            }
        }
        if let Some(ids) = trash_action {
            self.trash_ids(ids);
        }
        if let Some(ids) = restore_action {
            let _ = self.media_repo.restore_from_trash(&ids);
            self.notify("Restored from Trash");
            self.reload_current_section();
        }
        if let Some(p) = reveal_action {
            let _ = reveal_in_explorer(std::path::Path::new(&p));
        }
        if let Some(p) = wallpaper_action {
            match set_as_desktop_wallpaper(std::path::Path::new(&p)) {
                Ok(_) => self.notify("Desktop wallpaper updated"),
                Err(e) => self.notify(format!("Wallpaper error: {e}")),
            }
        }
    }
}


impl LuminaApp {
    fn backup_timestamp_str() -> String {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let days = secs.div_euclid(86400);
        let rem = secs.rem_euclid(86400);
        let hh = rem / 3600;
        let mm = (rem % 3600) / 60;
        let ss = rem % 60;
        let z = days + 719468;
        let era = z.div_euclid(146097);
        let doe = (z - era * 146097) as u64;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let y = (yoe as i64) + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = if m <= 2 { y + 1 } else { y };
        format!("{year:04}-{m:02}-{d:02}_{hh:02}-{mm:02}-{ss:02}")
    }

    fn format_timeline_group_label(raw_key: &str, granularity: &str) -> String {
        const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        const MONTHS_FULL: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
        if raw_key == "Unknown Date" {
            return raw_key.to_string();
        }
        match granularity {
            "year" => raw_key.to_string(),
            "month" => {
                let mut parts = raw_key.split('-');
                if let (Some(y), Some(m)) = (parts.next(), parts.next()) {
                    if let Ok(mi) = m.parse::<usize>() {
                        if (1..=12).contains(&mi) {
                            return format!("{} {y}", MONTHS_FULL[mi - 1]);
                        }
                    }
                }
                raw_key.to_string()
            }
            _ => {
                let mut parts = raw_key.split('-');
                if let (Some(y), Some(m), Some(d)) = (parts.next(), parts.next(), parts.next()) {
                    if let (Ok(mi), Ok(di)) = (m.parse::<usize>(), d.parse::<u32>()) {
                        if (1..=12).contains(&mi) {
                            return format!("{di} {} {y}", MONTHS[mi - 1]);
                        }
                    }
                }
                raw_key.to_string()
            }
        }
    }

    fn draw_grouped_timeline_grid(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, pal: crate::tokens::Palette) {
        if self.items.is_empty() {
            self.draw_virtual_photo_grid(ui, ctx, pal);
            return;
        }

        let avail_w = ui.available_width().max(240.0);
        let cols = (((avail_w + GRID_GAP) / (self.thumb_size + GRID_GAP)).floor() as usize).max(1);
        let tile = ((avail_w - GRID_GAP * (cols.saturating_sub(1) as f32)) / cols as f32).floor().max(80.0);
        let row_h = tile + GRID_GAP;
        let header_h = 34.0_f32;
        let sec_gap = 10.0_f32;

        let key_len = match self.granularity.as_str() {
            "year" => 4,
            "month" => 7,
            _ => 10,
        };

        // Partition self.items into contiguous date sections (preserving sort order)
        let mut sections: Vec<(String, Vec<usize>)> = Vec::new();
        for (idx, item) in self.items.iter().enumerate() {
            let k = if item.date_taken.len() >= key_len {
                &item.date_taken[..key_len]
            } else {
                "Unknown Date"
            };
            if let Some(last) = sections.last_mut() {
                if last.0 == k {
                    last.1.push(idx);
                    continue;
                }
            }
            sections.push((k.to_string(), vec![idx]));
        }

        // Keyboard arrow navigation across the timeline
        let mut open_idx: Option<usize> = None;
        let mut kb_moved_idx: Option<usize> = None;
        if !self.items.is_empty() && !ctx.wants_keyboard_input() && !self.viewer.open && !self.editor.open {
            let (k_left, k_right, k_up, k_down, k_enter, k_shift) = ctx.input(|i| {
                (
                    i.key_pressed(Key::ArrowLeft),
                    i.key_pressed(Key::ArrowRight),
                    i.key_pressed(Key::ArrowUp),
                    i.key_pressed(Key::ArrowDown),
                    i.key_pressed(Key::Enter),
                    i.modifiers.shift,
                )
            });
            let cur = self.last_clicked_row.filter(|&r| r < self.items.len());
            if k_enter {
                if let Some(c) = cur { open_idx = Some(c); }
            } else if k_left || k_right || k_up || k_down {
                let next_idx = match cur {
                    None => 0,
                    Some(c) => {
                        if k_left { c.saturating_sub(1) }
                        else if k_right { (c + 1).min(self.items.len() - 1) }
                        else if k_up { c.saturating_sub(cols) }
                        else { (c + cols).min(self.items.len() - 1) }
                    }
                };
                if !k_shift { self.selected_ids.clear(); }
                if let Some(m) = self.items.get(next_idx) { self.selected_ids.insert(m.id); }
                self.last_clicked_row = Some(next_idx);
                kb_moved_idx = Some(next_idx);
            }
        }

        let mut ctx_trash: Option<Vec<i64>> = None;
        let mut ctx_fav: Option<(Vec<i64>, bool)> = None;
        let mut ctx_reveal: Option<String> = None;
        let mut ctx_compare = false;

        let grid_bounds = ui.available_rect_before_wrap();
        let pointer_pos = ctx.input(|i| i.pointer.interact_pos());
        let primary_down = ctx.input(|i| i.pointer.primary_down());
        let primary_pressed = ctx.input(|i| i.pointer.primary_pressed());
        let primary_released = ctx.input(|i| i.pointer.primary_released());
        let ctrl_held = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
        let shift_held = ctx.input(|i| i.modifiers.shift);

        if primary_pressed {
            if let Some(pos) = pointer_pos {
                if grid_bounds.contains(pos) {
                    self.marquee_anchor = Some(pos);
                    self.marquee_dragged = false;
                    self.marquee_base_selection = if ctrl_held || shift_held { self.selected_ids.clone() } else { HashSet::new() };
                }
            }
        }
        let mut marquee_rect: Option<Rect> = None;
        if primary_down {
            if let (Some(anchor), Some(pos)) = (self.marquee_anchor, pointer_pos) {
                if anchor.distance(pos) > 8.0 {
                    self.marquee_dragged = true;
                    marquee_rect = Some(Rect::from_two_pos(anchor, pos));
                    self.selected_ids = self.marquee_base_selection.clone();
                }
            }
        }

        let mut section_y = 0.0_f32;
        let gran = self.granularity.clone();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .drag_to_scroll(false)
            .show_viewport(ui, |ui, viewport| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                for (raw_key, indices) in &sections {
                    let n_rows = (indices.len() + cols - 1) / cols;
                    let sec_h = header_h + (n_rows as f32 * row_h) + sec_gap;
                    let sec_top = section_y;
                    let sec_bot = section_y + sec_h;
                    section_y = sec_bot;

                    // Skip completely off-screen sections in O(1)
                    if sec_bot < viewport.min.y - row_h || sec_top > viewport.max.y + row_h {
                        ui.allocate_space(Vec2::new(avail_w, sec_h));
                        continue;
                    }

                    // Date section header
                    let (hrect, _) = ui.allocate_exact_size(Vec2::new(avail_w, header_h), Sense::hover());
                    let nice_title = Self::format_timeline_group_label(raw_key, &gran);
                    ui.painter().text(
                        Pos2::new(hrect.left() + 2.0, hrect.center().y),
                        egui::Align2::LEFT_CENTER,
                        &nice_title,
                        egui::FontId::proportional(15.5),
                        pal.text,
                    );
                    ui.painter().text(
                        Pos2::new(hrect.right() - 4.0, hrect.center().y),
                        egui::Align2::RIGHT_CENTER,
                        format!("{} {}", indices.len(), self.lang.t("items")),
                        egui::FontId::proportional(12.0),
                        pal.text_tertiary,
                    );

                    // Virtualized rows inside this section
                    for r in 0..n_rows {
                        let r_top = sec_top + header_h + r as f32 * row_h;
                        let r_bot = r_top + row_h;
                        if r_bot < viewport.min.y - row_h || r_top > viewport.max.y + row_h {
                            ui.allocate_space(Vec2::new(avail_w, row_h));
                            continue;
                        }
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(GRID_GAP, 0.0);
                            let start_k = r * cols;
                            let end_k = (start_k + cols).min(indices.len());
                            for &idx in &indices[start_k..end_k] {
                                let item = &self.items[idx];
                                let item_id = item.id;
                                let is_fav = item.is_favorite;
                                let is_vid = item.media_type == "video";
                                let fpath = item.file_path.clone();
                                let tpath = self.thumb_path_for(item);

                                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(tile), Sense::click());
                                if kb_moved_idx == Some(idx) {
                                    ui.scroll_to_rect(rect, None);
                                }
                                if let Some(mrect) = marquee_rect {
                                    if mrect.intersects(rect) {
                                        self.selected_ids.insert(item_id);
                                    }
                                }

                                ui.painter().rect_filled(rect, Rounding::same(8.0), pal.surface_alt);
                                if let Some(tex) = self.loader.get_or_request_thumb(item_id, tpath) {
                                    let uv = cover_uv(tex.size_vec2(), rect.size(), 0.35);
                                    egui::Image::new((tex.id(), rect.size())).uv(uv).rounding(Rounding::same(8.0)).paint_at(ui, rect);
                                }
                                if is_vid {
                                    let badge = Rect::from_min_size(Pos2::new(rect.left() + 6.0, rect.bottom() - 22.0), Vec2::new(42.0, 16.0));
                                    ui.painter().rect_filled(badge, Rounding::same(4.0), Color32::from_rgba_unmultiplied(0, 0, 0, 170));
                                    ui.painter().text(badge.center(), egui::Align2::CENTER_CENTER, "VIDEO", egui::FontId::proportional(9.5), Color32::WHITE);
                                }
                                if is_fav {
                                    ui.painter().circle_filled(Pos2::new(rect.right() - 12.0, rect.top() + 12.0), 6.0, Color32::from_rgb(244, 63, 94));
                                }
                                let is_sel = self.selected_ids.contains(&item_id);
                                if is_sel {
                                    ui.painter().rect_stroke(rect.shrink(1.5), Rounding::same(8.0), Stroke::new(3.0_f32, pal.accent));
                                }

                                if resp.double_clicked() {
                                    open_idx = Some(idx);
                                } else if resp.clicked() && !self.marquee_dragged {
                                    if ctrl_held {
                                        if is_sel { self.selected_ids.remove(&item_id); } else { self.selected_ids.insert(item_id); }
                                    } else if shift_held {
                                        if let Some(prev) = self.last_clicked_row {
                                            let (lo, hi) = if prev <= idx { (prev, idx) } else { (idx, prev) };
                                            for k in lo..=hi {
                                                if let Some(m) = self.items.get(k) { self.selected_ids.insert(m.id); }
                                            }
                                        } else {
                                            self.selected_ids.insert(item_id);
                                        }
                                    } else {
                                        self.selected_ids.clear();
                                        self.selected_ids.insert(item_id);
                                    }
                                    self.last_clicked_row = Some(idx);
                                }

                                resp.context_menu(|ui| {
                                    let target_ids: Vec<i64> = if self.selected_ids.contains(&item_id) {
                                        self.selected_ids.iter().copied().collect()
                                    } else {
                                        vec![item_id]
                                    };
                                    if ui.button("Open").clicked() { open_idx = Some(idx); ui.close_menu(); }
                                    if ui.button(if is_fav { "Unfavorite" } else { "Favorite" }).clicked() { ctx_fav = Some((target_ids.clone(), !is_fav)); ui.close_menu(); }
                                    if (2..=4).contains(&target_ids.len()) && ui.button("Compare Selected").clicked() { ctx_compare = true; ui.close_menu(); }
                                    if ui.button("Reveal in Explorer").clicked() { ctx_reveal = Some(fpath.clone()); ui.close_menu(); }
                                    ui.separator();
                                    if ui.button("Move to Trash").clicked() { ctx_trash = Some(target_ids); ui.close_menu(); }
                                });
                            }
                        });
                        ui.add_space(GRID_GAP);
                    }
                    ui.add_space(sec_gap);
                }
            });

        if let Some(mrect) = marquee_rect {
            let painter = ui.painter();
            painter.rect_filled(mrect, Rounding::same(2.0), Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 45));
            painter.rect_stroke(mrect, Rounding::same(2.0), Stroke::new(1.5_f32, pal.accent));
        }
        if primary_released {
            self.marquee_anchor = None;
            self.marquee_dragged = false;
        }

        if let Some(idx) = open_idx { self.viewer.open_at(idx, false, ctx); }
        if let Some((ids, fav)) = ctx_fav { self.toggle_fav_ids(ids, fav); }
        if let Some(ids) = ctx_trash { self.trash_ids(ids); }
        if let Some(p) = ctx_reveal { let _ = reveal_in_explorer(std::path::Path::new(&p)); }
        if ctx_compare {
            let chosen: Vec<MediaItem> = self.items.iter().filter(|m| self.selected_ids.contains(&m.id)).take(4).cloned().collect();
            if chosen.len() >= 2 { self.compare.open_items(chosen, ctx); }
        }
    }
}
