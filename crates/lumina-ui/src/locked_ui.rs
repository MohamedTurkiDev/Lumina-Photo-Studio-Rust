use crate::tokens::{apple_card, primary_button, Palette};
use eframe::egui::{self, Color32, ColorImage, Context, Pos2, Rect, Rounding, Sense, TextureHandle, TextureOptions, Vec2};
use lumina_core::{format_bytes, LockedVaultEngine};
use lumina_db::VaultRepository;
use lumina_media::{classify_extension, compute_sha256, MediaKind};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct VaultMeta {
    original_filename: String,
    #[serde(default)]
    date_taken: String,
}

#[derive(Debug, Clone)]
pub struct DecryptedVaultCard {
    pub id: i64,
    pub vault_uid: String,
    pub filename: String,
    pub media_type: String,
    pub file_size: i64,
    pub enc_file_relpath: String,
    pub enc_thumb_relpath: Option<String>,
}

pub struct LockedFolderState {
    vault: LockedVaultEngine,
    repo: VaultRepository,
    pass_input: String,
    pass_confirm: String,
    status_msg: String,
    entries: Vec<DecryptedVaultCard>,
    thumb_tex: HashMap<i64, TextureHandle>,
    preview_open: bool,
    preview_title: String,
    preview_tex: Option<TextureHandle>,
}

impl LockedFolderState {
    pub fn new(vault_dir: PathBuf, repo: VaultRepository) -> Self {
        let vault = LockedVaultEngine::new(vault_dir).expect("Vault init failed");
        Self {
            vault,
            repo,
            pass_input: String::new(),
            pass_confirm: String::new(),
            status_msg: String::new(),
            entries: Vec::new(),
            thumb_tex: HashMap::new(),
            preview_open: false,
            preview_title: String::new(),
            preview_tex: None,
        }
    }

    pub fn check_auto_lock(&mut self, timeout_minutes: u32) {
        if self.vault.check_auto_lock(timeout_minutes) {
            self.clear_ram_cache();
            self.status_msg = "Vault auto-locked due to inactivity.".into();
        }
    }

    pub fn lock_now(&mut self) {
        self.vault.lock();
        self.clear_ram_cache();
    }

    fn clear_ram_cache(&mut self) {
        self.entries.clear();
        self.thumb_tex.clear();
        self.preview_open = false;
        self.preview_tex = None;
        self.pass_input.clear();
        self.pass_confirm.clear();
    }

    fn reload_entries(&mut self, ctx: &Context) {
        self.entries.clear();
        self.thumb_tex.clear();
        let rows = self.repo.list_vault_items().unwrap_or_default();
        for r in rows {
            let aad_meta = format!("meta:{}", r.vault_uid);
            let filename = self
                .vault
                .decrypt_raw(&r.meta_nonce, &r.meta_blob, aad_meta.as_bytes())
                .ok()
                .and_then(|b| serde_json::from_slice::<VaultMeta>(&b).ok())
                .map(|m| m.original_filename)
                .unwrap_or_else(|| format!("vault_item_{}", r.id));

            if let Some(ref trel) = r.enc_thumb_relpath {
                let tp = self.vault.vault_dir().join(trel);
                if let Ok(raw) = fs::read(&tp) {
                    let aad_t = format!("thumb:{}", r.vault_uid);
                    if let Ok(plain) = self.vault.decrypt_blob(&raw, aad_t.as_bytes()) {
                        if let Ok(img) = image::load_from_memory(&plain) {
                            let rgb = img.to_rgb8();
                            let ci = ColorImage::from_rgb([rgb.width() as usize, rgb.height() as usize], rgb.as_raw());
                            self.thumb_tex.insert(r.id, ctx.load_texture(format!("vthumb_{}", r.id), ci, TextureOptions::LINEAR));
                        }
                    }
                }
            }

            self.entries.push(DecryptedVaultCard {
                id: r.id,
                vault_uid: r.vault_uid,
                filename,
                media_type: r.media_type,
                file_size: r.file_size,
                enc_file_relpath: r.enc_file_relpath,
                enc_thumb_relpath: r.enc_thumb_relpath,
            });
        }
    }

    fn import_files(&mut self, ctx: &Context) {
        let Some(files) = rfd::FileDialog::new().set_title("Encrypt Files into Locked Folder").pick_files() else {
            return;
        };
        let files_dir = self.vault.vault_dir().join("files");
        let thumbs_dir = self.vault.vault_dir().join("thumbs");
        let _ = fs::create_dir_all(&files_dir);
        let _ = fs::create_dir_all(&thumbs_dir);

        let mut added = 0usize;
        for (idx, src) in files.iter().enumerate() {
            let Some(kind) = classify_extension(src) else { continue };
            let Ok(plain) = fs::read(src) else { continue };
            let Ok(sha) = compute_sha256(src) else { continue };
            let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
            let uid = format!("{:x}_{idx}", nanos);
            let fname = src.file_name().and_then(|s| s.to_str()).unwrap_or("file").to_string();

            let aad_file = format!("file:{uid}");
            let Ok(enc_file) = self.vault.encrypt_blob(&plain, aad_file.as_bytes()) else { continue };
            let enc_file_rel = format!("files/{uid}.lmv");
            if fs::write(self.vault.vault_dir().join(&enc_file_rel), &enc_file).is_err() {
                continue;
            }

            let mut enc_thumb_rel: Option<String> = None;
            if kind == MediaKind::Photo {
                if let Ok(img) = image::load_from_memory(&plain) {
                    let thumb = img.thumbnail(240, 240).to_rgb8();
                    let mut buf = std::io::Cursor::new(Vec::new());
                    if image::DynamicImage::ImageRgb8(thumb).write_to(&mut buf, image::ImageFormat::Jpeg).is_ok() {
                        let aad_t = format!("thumb:{uid}");
                        if let Ok(enc_t) = self.vault.encrypt_blob(buf.get_ref(), aad_t.as_bytes()) {
                            let rel = format!("thumbs/{uid}.lmv");
                            if fs::write(self.vault.vault_dir().join(&rel), &enc_t).is_ok() {
                                enc_thumb_rel = Some(rel);
                            }
                        }
                    }
                }
            }

            let meta_bytes = serde_json::to_vec(&VaultMeta {
                original_filename: fname,
                date_taken: String::new(),
            })
            .unwrap_or_default();
            let aad_meta = format!("meta:{uid}");
            let Ok((meta_nonce, meta_blob)) = self.vault.encrypt_raw(&meta_bytes, aad_meta.as_bytes()) else { continue };

            let mtype = if kind == MediaKind::Photo { "photo" } else { "video" };
            if self
                .repo
                .insert_vault_item(
                    &uid,
                    None,
                    mtype,
                    &sha,
                    &enc_file_rel,
                    enc_thumb_rel.as_deref(),
                    &meta_blob,
                    &meta_nonce,
                    plain.len() as i64,
                )
                .is_ok()
            {
                added += 1;
            }
        }
        self.status_msg = format!("Encrypted {added} file(s) with AES-256-GCM.");
        self.reload_entries(ctx);
    }

    pub fn show(&mut self, ui: &mut egui::Ui, ctx: &Context, pal: Palette) {
        if !self.vault.is_unlocked() {
            ui.add_space(48.0);
            let card_w = 400.0_f32.min(ui.available_width() - 32.0);
            let pad = ((ui.available_width() - card_w) * 0.5).max(0.0);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                apple_card(pal).show(ui, |ui| {
                    ui.set_width(card_w);
                    ui.vertical_centered(|ui| {
                let init = self.vault.is_initialized();
                ui.heading(if init { "Unlock Locked Folder" } else { "Set Up Locked Folder (AES-256-GCM)" });
                ui.add_space(6.0);
                ui.label("Protected with Scrypt + AES-256-GCM. Decrypted previews stay strictly in RAM.");
                ui.add_space(12.0);
                ui.add(egui::TextEdit::singleline(&mut self.pass_input).password(true).hint_text("Vault Password").desired_width(280.0));
                if !init {
                    ui.add_space(6.0);
                    ui.add(egui::TextEdit::singleline(&mut self.pass_confirm).password(true).hint_text("Confirm Password").desired_width(280.0));
                }
                ui.add_space(10.0);
                let btn_txt = if init { crate::i18n::tr("Unlock") } else { "Create Vault" };
                if primary_button(ui, btn_txt, pal).clicked() {
                    if !init {
                        if self.pass_input != self.pass_confirm {
                            self.status_msg = "Passwords do not match.".into();
                        } else if let Err(e) = self.vault.setup_password(&self.pass_input) {
                            self.status_msg = format!("{e}");
                        } else {
                            self.pass_input.clear();
                            self.pass_confirm.clear();
                            self.status_msg = "Locked Folder initialized.".into();
                            self.reload_entries(ctx);
                        }
                    } else {
                        match self.vault.unlock(&self.pass_input) {
                            Ok(true) => {
                                self.pass_input.clear();
                                self.status_msg.clear();
                                self.reload_entries(ctx);
                            }
                            Ok(false) => self.status_msg = "Incorrect vault password.".into(),
                            Err(e) => self.status_msg = format!("{e}"),
                        }
                    }
                }
                if !self.status_msg.is_empty() {
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(&self.status_msg).color(pal.accent));
                }
                    });
                });
            });
            return;
        }

        // Unlocked Toolbar
        ui.horizontal(|ui| {
            ui.label(format!("{} encrypted item(s) · AES-256-GCM", self.entries.len()));
            ui.separator();
            if ui.button("+ Import Files to Vault").clicked() {
                self.import_files(ctx);
            }
            if ui.button(crate::i18n::tr("Lock Now")).clicked() {
                self.lock_now();
                return;
            }
            if !self.status_msg.is_empty() {
                ui.label(egui::RichText::new(&self.status_msg).color(pal.accent));
            }
        });
        ui.add_space(10.0);

        let mut open_id: Option<i64> = None;
        let mut del_id: Option<i64> = None;

        egui::ScrollArea::vertical().show(ui, |ui| {
            if self.entries.is_empty() {
                ui.label("Locked Folder is empty. Click '+ Import Files to Vault' to encrypt private photos.");
            }
            for ent in &self.entries {
                ui.horizontal(|ui| {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::click());
                    ui.painter().rect_filled(rect, Rounding::same(6.0), pal.surface_alt);
                    if let Some(tex) = self.thumb_tex.get(&ent.id) {
                        let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
                        ui.painter().image(tex.id(), rect, uv, Color32::WHITE);
                    }
                    if resp.clicked() {
                        open_id = Some(ent.id);
                    }
                    ui.vertical(|ui| {
                        ui.strong(&ent.filename);
                        ui.label(format!("{} · {}", ent.media_type, format_bytes(ent.file_size.max(0) as u64)));
                        ui.horizontal(|ui| {
                            if ui.button("Preview (RAM)").clicked() {
                                open_id = Some(ent.id);
                            }
                            if ui.button("Delete Permanently").clicked() {
                                del_id = Some(ent.id);
                            }
                        });
                    });
                });
                ui.separator();
            }
        });

        if let Some(id) = open_id {
            if let Some(ent) = self.entries.iter().find(|e| e.id == id).cloned() {
                let fp = self.vault.vault_dir().join(&ent.enc_file_relpath);
                if let Ok(raw) = fs::read(&fp) {
                    let aad = format!("file:{}", ent.vault_uid);
                    if let Ok(plain) = self.vault.decrypt_blob(&raw, aad.as_bytes()) {
                        if let Ok(img) = image::load_from_memory(&plain) {
                            let rgb = img.to_rgb8();
                            let ci = ColorImage::from_rgb([rgb.width() as usize, rgb.height() as usize], rgb.as_raw());
                            self.preview_tex = Some(ctx.load_texture("vault_ram_preview", ci, TextureOptions::LINEAR));
                            self.preview_title = ent.filename;
                            self.preview_open = true;
                        }
                    }
                }
            }
        }

        if let Some(id) = del_id {
            if let Some(ent) = self.entries.iter().find(|e| e.id == id).cloned() {
                let _ = fs::remove_file(self.vault.vault_dir().join(&ent.enc_file_relpath));
                if let Some(trel) = ent.enc_thumb_relpath {
                    let _ = fs::remove_file(self.vault.vault_dir().join(trel));
                }
                let _ = self.repo.delete_vault_item(id);
                self.reload_entries(ctx);
            }
        }

        if self.preview_open {
            egui::Window::new(format!("RAM-Only Preview: {}", self.preview_title))
                .collapsible(false)
                .default_size([720.0, 540.0])
                .open(&mut self.preview_open)
                .show(ctx, |ui| {
                    if let Some(tex) = &self.preview_tex {
                        let avail = ui.available_rect_before_wrap();
                        let ts = tex.size_vec2();
                        let scale = (avail.width() / ts.x).min(avail.height() / ts.y);
                        let draw = Rect::from_center_size(avail.center(), ts * scale);
                        let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
                        ui.painter().image(tex.id(), draw, uv, Color32::WHITE);
                    }
                });
        }
    }
}