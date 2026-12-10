# Lumina Photo Studio (Native Rust Edition)

A clean, unbloated, native Rust rebuild of **Lumina Photo Studio v1.7.2** for **Windows 8.1, 10, and 11 (64-bit)** — built with `x86_64-win7-windows-msvc` and static CRT (zero VC++ Redistributable required) while preserving 100% SQLite (`lumina.db` v1-v8 + FTS5), `config.json`, `media_edits`, and `LMV1` encrypted Locked Folder compatibility with `%LOCALAPPDATA%\Lumina Photo Studio`.

## Verified Benchmarks (Python v1.7.2 vs. Rust Native)

| Metric | Python v1.7.2 (PyQt5) | Rust Native (`eframe`/`egui`) | Improvement |
| :--- | :---: | :---: | :---: |
| **App Footprint (Disk)** | 719.02 MB | **9.5 MB** | **~75.7x smaller** |
| **Cold `--self-check` Startup** | 2,664.6 ms | **123.9 ms** | **~21.5x faster** |
| **Live Idle RAM (305 items)** | 195.3 MB | **82.7 MB** | **~58% less RAM** |

## Highlights

- **Universal Windows 8.1 / 10 / 11 (x64):** Built against `x86_64-win7-windows-msvc` with static CRT (requires OpenGL 2.0+ GPU driver on Windows 8.1).
- **Mouse Marquee Drag Selection:** Left-click and drag across the photo grid to multi-select (hold Ctrl to add to selection).
- **Pure-Rust Face Detection, EXIF GPS & Portable Mode:** Offline UltraFace (	ract-onnx) face detection & clustering, EXIF GPS + offline world/Tunisia city geocoding, 1-click *Scan GPS & Faces Now* in Settings, and Portable Mode (portable.txt) for external/USB drives.
- **Inline Video Playback & Explorer Open With:** Stream `.mp4`/`.mov`/`.mkv`/`.webm` directly inside the Viewer with audio + timeline scrub, and double-click any photo/video in Windows Explorer to open Quick Viewer.
- **In-App GitHub Releases Updater:** 1-click update check & installer download directly from Settings (native WinHttp, zero extra crates).
- **Bilingual UI (English / Francais):** 1-click live language switching in the footer (`EN` / `FR`) or Settings, persisted in `config.json`.
- **Apple iOS/macOS Design System:** Native Segoe UI typography, 56 custom SVG-rendered icons, crisp Light & Dark modes, virtualized 8px grid, floating multi-selection action bar, and deadlock-free `F11` borderless fullscreen + Diaporama.
- **Swipe-to-Clean Duplicate Studio:** Visual side-by-side EXIF-rotated comparison with drag-left to Trash, drag-right to Keep, and 1-click *Keep Best, Trash All Extras*.
- **Non-Destructive Photo Editor (`E`) & Side-by-Side Compare (`C`):** Background-threaded live adjustments, filters, crop/rotate, and synced zoom/pan comparison.
- **RAM-Only `LMV1` Locked Folder:** Scrypt + AES-256-GCM encryption with zero unencrypted temp files on disk and idle auto-lock.
- **Interactive Places Map, Creations Studio & Verified Backups:** Keyless Esri Dark/Light slippy map tiles, Collage / Animated GIF / FFmpeg Highlight export, and SHA-256 verified backups.

## Build & Package (Windows 8.1/10/11 Universal)

```powershell
rustup toolchain install nightly --profile minimal --component rust-src
powershell -ExecutionPolicy Bypass -File packaging\build_release.ps1
```
