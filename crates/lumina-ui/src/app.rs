use crate::compare::{CompareAction, CompareState};
use crate::creations_ui::CreationsState;
use crate::places_ui::show_places_view;
use crate::editor_ui::{EditorAction, PhotoEditorState};
use crate::loader::ImageLoader;
use crate::locked_ui::LockedFolderState;
use crate::tokens::{apply_palette, DARK, FOOTER_HEIGHT, GRID_GAP, LIGHT, SIDEBAR_WIDTH};
use crate::viewer::{ViewerAction, ViewerState};
use eframe::egui::{self, Align, Color32, Key, Layout, Pos2, Rect, Rounding, Sense, Stroke, Vec2};
use lumina_ai::{
    detect_and_save_events, find_exact_duplicates, find_similar_photos, generate_memories,
    parse_natural_query, DuplicateGroup, MemoryCard, OfflineModelRegistry,
};
use lumina_core::{create_verified_backup, format_bytes, reveal_in_explorer, set_as_desktop_wallpaper, ConfigManager, UndoEntry, UndoManager};
use lumina_db::{
    run_migrations, Album, Database, EditsRepository, EventRecord, EventsAndMemoriesRepository,
    LibraryScope, MediaItem, MediaRepository, PeopleRepository, PersonRecord, PlaceCluster, SearchAndPlacesRepository, VaultRepository,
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
            Self::People => "People & Pets",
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
    loader: ImageLoader,
    undo: UndoManager,

    section: NavSection,
    active_album: Option<Album>,
    items: Vec<MediaItem>,
    albums: Vec<Album>,
    people: Vec<PersonRecord>,
    events: Vec<EventRecord>,
    memories: Vec<MemoryCard>,
    places: Vec<PlaceCluster>,
    creations: CreationsState,
    dup_groups: Vec<DuplicateGroup>,
    duplicates_open: bool,

    selected_ids: HashSet<i64>,
    last_clicked_row: Option<usize>,

    search_query: String,
    granularity: String,
    dark_mode: bool,
    thumb_size: f32,
    shortcuts_open: bool,
    new_album_name: String,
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

        let dark_mode = cfg.config.theme != "light";
        apply_palette(&cc.egui_ctx, if dark_mode { DARK } else { LIGHT });

        let thumb_size = (cfg.config.grid_thumb_size as f32).clamp(110.0, 320.0);
        let interval = cfg.config.slideshow_interval_sec;
        let granularity = cfg.config.default_view_mode.clone();
        let model_count = OfflineModelRegistry::new(vec![cfg.models_dir.clone()]).list_available().len();

        let vault_dir = cfg.vault_dir.clone();

        let mut app = Self {
            cfg,
            media_repo,
            edits_repo,
            people_repo,
            search_repo,
            events_repo,
            loader: ImageLoader::new(cc.egui_ctx.clone(), 420),
            undo: UndoManager::default(),
            section: NavSection::Photos,
            active_album: None,
            items: Vec::new(),
            albums: Vec::new(),
            people: Vec::new(),
            events: Vec::new(),
            memories: Vec::new(),
            places: Vec::new(),
            creations: CreationsState::default(),
            dup_groups: Vec::new(),
            duplicates_open: false,
            selected_ids: HashSet::new(),
            last_clicked_row: None,
            search_query: String::new(),
            granularity,
            dark_mode,
            thumb_size,
            shortcuts_open: false,
            new_album_name: String::new(),
            toast: None,
            active_task: None,
            viewer: ViewerState::new(interval),
            editor: PhotoEditorState::new(cc.egui_ctx.clone()),
            compare: CompareState::default(),
            locked: LockedFolderState::new(vault_dir, vault_repo),
            model_count,
        };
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
            let engine = MediaImportEngine::new(repo, thumbs);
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
                Ok(s) => format!("Imported {} new item(s) ({} skipped, {} errors)", s.imported, s.skipped, s.errors),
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
        let sort = self.cfg.config.sort_order.clone();
        match self.section {
            NavSection::Photos => {
                self.active_album = None;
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
                self.people = self.people_repo.list_people(None).unwrap_or_default();
            }
            NavSection::Events => {
                self.events = self.events_repo.list_events().unwrap_or_default();
            }
            NavSection::Places => {
                self.places = self.search_repo.list_place_clusters(25.0).unwrap_or_default();
                self.items = self.media_repo.list_scope(LibraryScope::Photos, &sort).unwrap_or_default();
            }
            NavSection::Creations => {
                self.items = self.media_repo.list_scope(LibraryScope::Photos, &sort).unwrap_or_default();
            }
            NavSection::Memories => {
                let all = self.media_repo.list_scope(LibraryScope::Photos, &sort).unwrap_or_default();
                self.memories = generate_memories(&all);
                self.items = all;
            }
            NavSection::Search => {
                self.run_search();
            }
            _ => {}
        }
    }

    fn run_search(&mut self) {
        let q = self.search_query.trim();
        let sort = self.cfg.config.sort_order.clone();
        let all = self.media_repo.list_scope(LibraryScope::Photos, &sort).unwrap_or_default();
        if q.is_empty() {
            self.items = all;
            return;
        }
        let crit = parse_natural_query(q);
        let fts_hits: HashSet<i64> = if !crit.keywords.is_empty() {
            let fts_q = crit.keywords.join(" ");
            self.search_repo.search_fts(&fts_q, 300).unwrap_or_default().into_iter().collect()
        } else {
            HashSet::new()
        };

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
                if fts_hits.contains(&m.id) {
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
        self.dup_groups = groups;
        self.duplicates_open = true;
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

    fn handle_global_shortcuts(&mut self, ctx: &egui::Context) {
        if self.viewer.open || ctx.wants_keyboard_input() {
            return;
        }
        let mut trigger_import = false;
        let mut trigger_compare = false;
        let mut trigger_edit = false;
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
                self.duplicates_open = false;
            } else if i.modifiers.ctrl && i.key_pressed(Key::Z) {
                if let Some(lbl) = self.undo.undo() {
                    self.notify(format!("Undid: {lbl}"));
                    self.reload_current_section();
                }
            } else if i.modifiers.ctrl && i.key_pressed(Key::F) {
                self.section = NavSection::Search;
                self.reload_current_section();
            } else if i.key_pressed(Key::F5) && !self.items.is_empty() {
                let start = self.last_clicked_row.unwrap_or(0).min(self.items.len() - 1);
                self.viewer.open_at(start, true, ctx);
            } else if i.key_pressed(Key::Enter) && !self.items.is_empty() {
                let start = self.last_clicked_row.unwrap_or(0).min(self.items.len() - 1);
                self.viewer.open_at(start, false, ctx);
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
        if trigger_compare {
            let sel: Vec<MediaItem> = self.items.iter().filter(|m| self.selected_ids.contains(&m.id)).cloned().collect();
            if sel.len() >= 2 {
                self.compare.open_items(sel, ctx);
            } else {
                self.notify("Select 2 to 4 photos first, then press C to compare");
            }
        }
        if trigger_edit {
            let target = self.items.iter().find(|m| self.selected_ids.contains(&m.id) && m.media_type == "photo").cloned();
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

        if self.viewer.open {
            let edit_json = self
                .items
                .get(self.viewer.index)
                .and_then(|it| self.edits_repo.get_edit_params(it.id).ok().flatten());
            match self.viewer.show(ctx, &self.items, &mut self.loader, pal, edit_json) {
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

        // Left Sidebar
        egui::SidePanel::left("lumina_sidebar")
            .exact_width(SIDEBAR_WIDTH)
            .frame(egui::Frame::none().fill(pal.sidebar).inner_margin(egui::Margin::symmetric(12.0, 12.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("Lumina");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(egui::RichText::new("Rust").small().color(pal.accent));
                    });
                });
                ui.add_space(10.0);

                let nav_groups: &[(&str, &[(NavSection, &str)])] = &[
                    ("", &[(NavSection::Search, "Search")]),
                    (
                        "LIBRARY",
                        &[
                            (NavSection::Photos, "Photos"),
                            (NavSection::Videos, "Videos"),
                            (NavSection::Recent, "Recently Added"),
                        ],
                    ),
                    (
                        "COLLECTIONS",
                        &[
                            (NavSection::Albums, "Albums"),
                            (NavSection::Favorites, "Favorites"),
                            (NavSection::Archive, "Archive"),
                            (NavSection::Trash, "Trash"),
                        ],
                    ),
                    (
                        "DISCOVER",
                        &[
                            (NavSection::People, "People & Pets"),
                            (NavSection::Places, "Places"),
                            (NavSection::Events, "Events"),
                            (NavSection::Memories, "Memories"),
                            (NavSection::Documents, "Documents"),
                        ],
                    ),
                    ("CREATE", &[(NavSection::Creations, "Creations")]),
                    ("PRIVATE", &[(NavSection::Locked, "Locked Folder")]),
                ];

                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (hdr, entries) in nav_groups {
                        if !hdr.is_empty() {
                            ui.add_space(10.0);
                            ui.label(egui::RichText::new(*hdr).size(10.5).strong().color(pal.text_tertiary));
                            ui.add_space(2.0);
                        }
                        for &(sec, lbl) in *entries {
                            let active = self.section == sec;
                            let btn = egui::SelectableLabel::new(active, egui::RichText::new(lbl).size(13.5));
                            if ui.add_sized([SIDEBAR_WIDTH - 28.0, 30.0], btn).clicked() {
                                self.section = sec;
                                self.active_album = None;
                                self.reload_current_section();
                            }
                        }
                    }
                    ui.add_space(16.0);
                    ui.separator();
                    let active = self.section == NavSection::Settings;
                    if ui
                        .add_sized(
                            [SIDEBAR_WIDTH - 28.0, 30.0],
                            egui::SelectableLabel::new(active, egui::RichText::new("Settings").size(13.5)),
                        )
                        .clicked()
                    {
                        self.section = NavSection::Settings;
                    }
                });
            });

        // Bottom Footer (with live cancellable progress bar when a background task is active)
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
                        ui.label(format!(
                            "{} items  |  {} selected ({})",
                            self.items.len(),
                            sel_count,
                            format_bytes(sel_bytes)
                        ));
                    } else {
                        ui.label(format!("{} items", self.items.len()));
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
                        if ui.button("X Cancel").clicked() {
                            task.cancel.store(true, Ordering::Relaxed);
                        }
                    } else if let Some((msg, t)) = &self.toast {
                        if t.elapsed().as_secs() < 4 {
                            ui.add_space(16.0);
                            ui.label(egui::RichText::new(msg).color(pal.accent));
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("+").clicked() {
                            self.thumb_size = (self.thumb_size + 24.0).min(320.0);
                            self.cfg.config.grid_thumb_size = self.thumb_size as u32;
                        }
                        if ui.add(egui::Slider::new(&mut self.thumb_size, 110.0..=320.0).show_value(false)).changed() {
                            self.cfg.config.grid_thumb_size = self.thumb_size as u32;
                        }
                        if ui.button("-").clicked() {
                            self.thumb_size = (self.thumb_size - 24.0).max(110.0);
                            self.cfg.config.grid_thumb_size = self.thumb_size as u32;
                        }
                        ui.separator();
                        if ui.button("?").on_hover_text("Shortcuts (F1)").clicked() {
                            self.shortcuts_open = !self.shortcuts_open;
                        }
                        if ui.button("Slideshow").on_hover_text("Start Diaporama (F5)").clicked() && !self.items.is_empty() {
                            self.viewer.open_at(0, true, ctx);
                        }
                    });
                });
            });

        // Main Content Canvas
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(pal.window).inner_margin(egui::Margin::symmetric(20.0, 14.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let heading = if let Some(alb) = &self.active_album {
                        format!("Album: {}", alb.name)
                    } else {
                        self.section.title().to_string()
                    };
                    ui.heading(egui::RichText::new(heading).size(26.0).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("+ Import").on_hover_text("Import Folder (Ctrl+I)").clicked() {
                            self.start_import_folder(ctx);
                        }
                        if ui.button("Duplicates").clicked() {
                            self.open_duplicates_scan();
                        }
                        if ui.button(if self.dark_mode { "Light" } else { "Dark" }).clicked() {
                            self.dark_mode = !self.dark_mode;
                            self.cfg.config.theme = if self.dark_mode { "dark" } else { "light" }.into();
                            let _ = self.cfg.save();
                            apply_palette(ctx, if self.dark_mode { DARK } else { LIGHT });
                        }
                        for (code, label) in [("day", "Days"), ("month", "Months"), ("year", "Years")] {
                            if ui.selectable_label(self.granularity == code, label).clicked() {
                                self.granularity = code.into();
                                self.cfg.config.default_view_mode = code.into();
                                let _ = self.cfg.save();
                            }
                        }
                    });
                });
                ui.add_space(6.0);

                if self.section == NavSection::Search {
                    ui.horizontal(|ui| {
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut self.search_query)
                                .hint_text("Try: 'favorite videos 2026', 'august flower', filename, OCR...")
                                .desired_width(420.0),
                        );
                        if resp.changed() && self.search_query.trim().is_empty() {
                            self.run_search();
                        }
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            self.run_search();
                        }
                        if ui.button("Search").clicked() {
                            self.run_search();
                        }
                        if !self.search_query.is_empty() && ui.button("Clear").clicked() {
                            self.search_query.clear();
                            self.run_search();
                        }
                    });
                    ui.add_space(8.0);
                }

                match self.section {
                    NavSection::Settings => {
                        ui.label(format!("Data Directory: {}", self.cfg.data_dir.display()));
                        ui.label(format!("SQLite Database: {}", self.cfg.db_path.display()));
                        ui.label(format!("Offline AI Models Found: {} / 9", self.model_count));
                        ui.label(format!("Update Repo: {}", self.cfg.config.update_repo));
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if ui.button("Save Preferences").clicked() {
                                let _ = self.cfg.save();
                                self.notify("Settings saved to config.json");
                            }
                            if ui.button("Create Verified Backup Now").clicked() {
                                let bdir = PathBuf::from(&self.cfg.config.backup_dir);
                                match create_verified_backup(&self.cfg, &bdir, true) {
                                    Ok(s) => self.notify(format!("Verified backup ({} files, {}) -> {}", s.file_count, format_bytes(s.total_bytes), s.backup_dir.display())),
                                    Err(e) => self.notify(format!("Backup error: {e}")),
                                }
                            }
                        });
                    }
                    NavSection::Albums if self.active_album.is_none() => {
                        ui.horizontal(|ui| {
                            ui.text_edit_singleline(&mut self.new_album_name);
                            if ui.button("+ Create Album").clicked() && !self.new_album_name.trim().is_empty() {
                                let name = self.new_album_name.trim().to_string();
                                let _ = self.media_repo.create_album(&name, "");
                                self.new_album_name.clear();
                                self.reload_current_section();
                            }
                        });
                        ui.add_space(8.0);
                        if self.albums.is_empty() {
                            ui.label("No albums yet.");
                        } else {
                            let mut open_alb = None;
                            for alb in &self.albums {
                                if ui.button(format!("{} ({} items)", alb.name, alb.item_count)).clicked() {
                                    open_alb = Some(alb.clone());
                                }
                            }
                            if let Some(a) = open_alb {
                                self.active_album = Some(a);
                                self.reload_current_section();
                            }
                        }
                    }
                    NavSection::People => {
                        if self.people.is_empty() {
                            ui.label("No clustered people or pets yet.");
                        } else {
                            for p in &self.people {
                                ui.label(format!("{} ({} faces)", p.display_name(), p.face_count));
                            }
                        }
                    }
                    NavSection::Events => {
                        if ui.button("Detect Events from Library").clicked() {
                            let all = self.media_repo.list_scope(LibraryScope::Photos, "newest").unwrap_or_default();
                            let found = detect_and_save_events(&all, &self.events_repo);
                            self.notify(format!("Detected {} event cluster(s)", found.len()));
                            self.reload_current_section();
                        }
                        ui.add_space(8.0);
                        let mut confirm_id = None;
                        for ev in &self.events {
                            ui.horizontal(|ui| {
                                ui.strong(&ev.name);
                                ui.label(format!("[{}] ({} to {})", ev.status, ev.start_date, ev.end_date));
                                if ev.status == "suggested" && ui.button("Confirm").clicked() {
                                    confirm_id = Some(ev.id);
                                }
                            });
                        }
                        if let Some(id) = confirm_id {
                            let _ = self.events_repo.confirm_event(id);
                            self.reload_current_section();
                        }
                    }
                    NavSection::Memories => {
                        if self.memories.is_empty() {
                            ui.label("Import more photos to generate Memories.");
                        } else {
                            let mut play_mem: Option<Vec<i64>> = None;
                            for m in &self.memories {
                                ui.horizontal(|ui| {
                                    ui.strong(&m.title);
                                    ui.label(&m.subtitle);
                                    if ui.button("▶ Play Memory").clicked() {
                                        play_mem = Some(m.media_ids.clone());
                                    }
                                });
                            }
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
                        if let Some(ids) = show_places_view(ui, &self.places, pal) {
                            let set: HashSet<i64> = ids.into_iter().collect();
                            self.items.retain(|m| set.contains(&m.id));
                            self.section = NavSection::Photos;
                        }
                    }
                    NavSection::Creations => self.creations.show(ui, &self.items, pal),
                    NavSection::Locked => self.locked.show(ui, ctx, pal),
                    _ => self.draw_virtual_photo_grid(ui, ctx, pal),
                }
            });

        // Duplicates Modal
        if self.duplicates_open {
            let mut trash_extras: Vec<i64> = Vec::new();
            egui::Window::new("Exact & Similar Duplicates")
                .collapsible(false)
                .default_width(520.0)
                .open(&mut self.duplicates_open)
                .show(ctx, |ui| {
                    if self.dup_groups.is_empty() {
                        ui.label("No exact or similar duplicates found!");
                    } else {
                        ui.label(format!("Found {} duplicate group(s) (best quality kept first):", self.dup_groups.len()));
                        ui.add_space(6.0);
                        egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                            for (gi, grp) in self.dup_groups.iter().enumerate() {
                                ui.strong(format!("Group #{} [{}] — {} items", gi + 1, grp.kind, grp.items.len()));
                                for (idx, it) in grp.items.iter().enumerate() {
                                    let tag = if idx == 0 { "KEEP (Best)" } else { "Duplicate" };
                                    ui.label(format!("  [{tag}] {} ({}, Q={:.1})", it.original_filename, format_bytes(it.file_size.max(0) as u64), it.quality_score));
                                }
                                if ui.button("Move Extras to Trash").clicked() {
                                    for it in grp.items.iter().skip(1) {
                                        trash_extras.push(it.id);
                                    }
                                }
                                ui.separator();
                            }
                        });
                    }
                });
            if !trash_extras.is_empty() {
                self.trash_ids(trash_extras);
                self.open_duplicates_scan();
            }
        }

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
            ui.centered_and_justified(|ui| ui.label("No items in this view."));
            return;
        }

        let avail_w = (ui.available_width() - 14.0).max(160.0);
        let cols = (((avail_w + GRID_GAP) / (self.thumb_size + GRID_GAP)).floor() as usize).max(1);
        let tile = ((avail_w - (cols as f32 - 1.0) * GRID_GAP) / cols as f32).floor().max(80.0);
        let row_h = tile + GRID_GAP;
        let total_rows = (self.items.len() + cols - 1) / cols;

        let mut open_idx: Option<usize> = None;
        let mut fav_action: Option<(i64, bool)> = None;
        let mut trash_action: Option<i64> = None;
        let mut reveal_action: Option<String> = None;
        let mut wallpaper_action: Option<String> = None;

        egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, row_h, total_rows, |ui, row_range| {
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
                            ui.painter().image(tex.id(), rect.shrink(1.0), uv, Color32::WHITE);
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
                        } else if resp.clicked() {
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

                        resp.context_menu(|ui| {
                            if ui.button("Open").clicked() {
                                open_idx = Some(idx);
                                ui.close_menu();
                            }
                            if ui.button(if is_fav { "Remove Favorite" } else { "Favorite" }).clicked() {
                                fav_action = Some((item_id, !is_fav));
                                ui.close_menu();
                            }
                            if ui.button("Reveal in Explorer").clicked() {
                                reveal_action = Some(file_path.clone());
                                ui.close_menu();
                            }
                            if ui.button("Set as Wallpaper").clicked() {
                                wallpaper_action = Some(file_path.clone());
                                ui.close_menu();
                            }
                            ui.separator();
                            if ui.button("Move to Trash").clicked() {
                                trash_action = Some(item_id);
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
        if let Some((id, fav)) = fav_action {
            self.toggle_fav_ids(vec![id], fav);
        }
        if let Some(id) = trash_action {
            self.trash_ids(vec![id]);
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