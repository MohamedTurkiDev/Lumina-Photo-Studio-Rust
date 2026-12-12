use crate::error::MediaResult;
use crate::exif::{extract_exif_metadata, format_unix_timestamp};
use crate::formats::{apply_exif_orientation, classify_extension, MediaKind};
use crate::geocoder::reverse_geocode_offline;
use crate::hashing::{compute_dhash, compute_quality_score, compute_sha256};
use crate::thumbnails::ThumbnailEngine;
use lumina_db::{MediaRepository, NewMediaItem};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::UNIX_EPOCH;
use walkdir::WalkDir;

#[derive(Debug, Default, Clone)]
pub struct ImportSummary {
    pub total: usize,
    pub imported: usize,
    pub skipped: usize,
    pub errors: usize,
    pub cancelled: bool,
}

pub fn discover_media_files(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in roots {
        if root.is_file() {
            if classify_extension(root).is_some() {
                out.push(root.clone());
            }
        } else if root.is_dir() {
            for entry in WalkDir::new(root).follow_links(false).into_iter().filter_map(|e| e.ok()) {
                if entry.file_type().is_file() && classify_extension(entry.path()).is_some() {
                    out.push(entry.into_path());
                }
            }
        }
    }
    out
}

fn safe_unique_dest(dest_dir: &Path, filename: &str) -> PathBuf {
    let base = dest_dir.join(filename);
    if !base.exists() {
        return base;
    }
    let stem = base.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = base.extension().and_then(|s| s.to_str()).unwrap_or("");
    for i in 1..10_000 {
        let cand = if ext.is_empty() {
            dest_dir.join(format!("{stem}_{i}"))
        } else {
            dest_dir.join(format!("{stem}_{i}.{ext}"))
        };
        if !cand.exists() {
            return cand;
        }
    }
    dest_dir.join(format!("{stem}_copy"))
}

struct PreparedJob {
    target_path: PathBuf,
    target_str: String,
    fname: String,
    kind: MediaKind,
}

enum WorkerMsg {
    Ready {
        fname: String,
        item: NewMediaItem,
        loc_label: Option<String>,
    },
    Error {
        fname: String,
    },
}

pub struct MediaImportEngine {
    repo: MediaRepository,
    thumbs: ThumbnailEngine,
}

impl MediaImportEngine {
    pub fn new(repo: MediaRepository, thumbs: ThumbnailEngine) -> Self {
        Self { repo, thumbs }
    }

    pub fn run_import<F>(
        &self,
        sources: &[PathBuf],
        import_mode: &str,
        managed_dir: Option<&Path>,
        cancel_flag: &AtomicBool,
        mut on_progress: F,
    ) -> MediaResult<ImportSummary>
    where
        F: FnMut(usize, usize, &str),
    {
        let files = discover_media_files(sources);
        let mut summary = ImportSummary {
            total: files.len(),
            ..Default::default()
        };

        if files.is_empty() {
            return Ok(summary);
        }

        if import_mode == "copy" {
            if let Some(dest_dir) = managed_dir {
                fs::create_dir_all(dest_dir)?;
            }
        }

        // Phase 1: Fast pre-filter & copy on main thread (safe for DB + unique filenames)
        let mut jobs = Vec::with_capacity(files.len());
        let mut processed_count = 0usize;

        for src in &files {
            if cancel_flag.load(Ordering::Relaxed) {
                summary.cancelled = true;
                return Ok(summary);
            }
            let fname = src
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("unknown")
                .to_string();

            let Some(kind) = classify_extension(src) else {
                summary.skipped += 1;
                processed_count += 1;
                on_progress(processed_count, summary.total, &fname);
                continue;
            };

            let target_path = if import_mode == "copy" {
                let Some(dest_dir) = managed_dir else {
                    summary.errors += 1;
                    processed_count += 1;
                    on_progress(processed_count, summary.total, &fname);
                    continue;
                };
                let dest = safe_unique_dest(dest_dir, &fname);
                if fs::copy(src, &dest).is_err() {
                    summary.errors += 1;
                    processed_count += 1;
                    on_progress(processed_count, summary.total, &fname);
                    continue;
                }
                dest
            } else {
                src.clone()
            };

            let target_str = target_path.to_string_lossy().into_owned();
            if self.repo.path_exists(&target_str)? {
                summary.skipped += 1;
                processed_count += 1;
                on_progress(processed_count, summary.total, &fname);
                continue;
            }

            jobs.push(PreparedJob {
                target_path,
                target_str,
                fname,
                kind,
            });
        }

        if jobs.is_empty() {
            return Ok(summary);
        }

        // Phase 2: Parallel CPU/IO processing across worker threads
        let worker_count = thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
            .clamp(1, jobs.len());
        let next_idx = AtomicUsize::new(0);
        let (tx, rx) = mpsc::channel::<WorkerMsg>();
        let jobs_ref = &jobs;
        let thumbs_ref = &self.thumbs;
        let mode_str = if import_mode == "copy" { "copy" } else { "index" };

        thread::scope(|s| {
            for _ in 0..worker_count {
                let tx = tx.clone();
                let next_idx = &next_idx;
                s.spawn(move || loop {
                    if cancel_flag.load(Ordering::Relaxed) {
                        break;
                    }
                    let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = jobs_ref.get(idx) else {
                        break;
                    };

                    let Ok(meta) = fs::metadata(&job.target_path) else {
                        let _ = tx.send(WorkerMsg::Error { fname: job.fname.clone() });
                        continue;
                    };
                    let file_size = meta.len() as i64;
                    let file_mtime = meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map(|d| d.as_secs_f64())
                        .unwrap_or(0.0);

                    let Ok(sha256) = compute_sha256(&job.target_path) else {
                        let _ = tx.send(WorkerMsg::Error { fname: job.fname.clone() });
                        continue;
                    };

                    let exif = if job.kind == MediaKind::Photo {
                        extract_exif_metadata(&job.target_path)
                    } else {
                        Default::default()
                    };

                    let (width, height, phash, quality, thumb_rel) = if job.kind == MediaKind::Photo {
                        match image::open(&job.target_path) {
                            Ok(img) => {
                                let img = apply_exif_orientation(img, exif.orientation);
                                let (w, h) = (img.width() as i32, img.height() as i32);
                                let dh = compute_dhash(&img);
                                let q = compute_quality_score(&img);
                                let tr = thumbs_ref.generate_from_image(&img, &sha256).ok();
                                (Some(w), Some(h), Some(dh), q, tr)
                            }
                            Err(_) => {
                                let _ = tx.send(WorkerMsg::Error { fname: job.fname.clone() });
                                continue;
                            }
                        }
                    } else {
                        (None, None, None, 0.0, None)
                    };

                    let date_taken = exif.date_taken.unwrap_or_else(|| {
                        if file_mtime > 1000.0 {
                            format_unix_timestamp(file_mtime as i64)
                        } else {
                            "2026-01-01 00:00:00".into()
                        }
                    });

                    let loc_label = match (exif.gps_lat, exif.gps_lon) {
                        (Some(lat), Some(lon)) => Some(reverse_geocode_offline(lat, lon)),
                        _ => None,
                    };

                    let item = NewMediaItem {
                        file_path: job.target_str.clone(),
                        original_filename: job.fname.clone(),
                        media_type: if job.kind == MediaKind::Photo { "photo" } else { "video" }.into(),
                        mime_type: None,
                        file_size,
                        sha256,
                        phash,
                        width,
                        height,
                        duration_ms: None,
                        date_taken,
                        file_mtime,
                        camera_make: exif.camera_make,
                        camera_model: exif.camera_model,
                        gps_lat: exif.gps_lat,
                        gps_lon: exif.gps_lon,
                        orientation: if exif.orientation > 0 { exif.orientation } else { 1 },
                        import_mode: mode_str.into(),
                        thumb_relpath: thumb_rel,
                        quality_score: quality,
                    };

                    let _ = tx.send(WorkerMsg::Ready {
                        fname: job.fname.clone(),
                        item,
                        loc_label,
                    });
                });
            }
            drop(tx);

            // Phase 3: Sequential DB inserts + UI progress updates on main thread
            for msg in rx {
                processed_count += 1;
                match msg {
                    WorkerMsg::Ready { fname, item, loc_label } => {
                        on_progress(processed_count, summary.total, &fname);
                        if let Ok(new_id) = self.repo.insert_media(&item) {
                            if let Some(ref lbl) = loc_label {
                                let _ = self.repo.update_media_exif(
                                    new_id,
                                    Some(&item.date_taken),
                                    item.camera_make.as_deref(),
                                    item.camera_model.as_deref(),
                                    item.gps_lat,
                                    item.gps_lon,
                                    item.orientation,
                                    Some(lbl.as_str()),
                                );
                            }
                            summary.imported += 1;
                        } else {
                            summary.errors += 1;
                        }
                    }
                    WorkerMsg::Error { fname } => {
                        on_progress(processed_count, summary.total, &fname);
                        summary.errors += 1;
                    }
                }
            }
        });

        if cancel_flag.load(Ordering::Relaxed) {
            summary.cancelled = true;
        }
        Ok(summary)
    }
}
