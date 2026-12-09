use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use lumina_media::ffmpeg_available;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(windows)]
#[link(name = "winmm")]
extern "system" {
    fn mciSendStringW(
        lpsz_command: *const u16,
        lpsz_return_string: *mut u16,
        cch_return: u32,
        hwnd_callback: isize,
    ) -> u32;
}

#[cfg(windows)]
fn mci_cmd(cmd: &str) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = OsStr::new(cmd).encode_wide().chain(std::iter::once(0)).collect();
    unsafe {
        let _ = mciSendStringW(wide.as_ptr(), std::ptr::null_mut(), 0, 0);
    }
}

#[cfg(not(windows))]
fn mci_cmd(_cmd: &str) {}

fn bg_cmd(exe: &Path) -> Command {
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

pub fn find_ffmpeg_binary() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let bundled = dir.join("bin").join("ffmpeg.exe");
            if bundled.is_file() {
                return Some(bundled);
            }
        }
    }
    if let Some(p) = ffmpeg_available() {
        if p.is_file() {
            return Some(p);
        }
    }
    let mut fallbacks = vec![PathBuf::from(r"C:\Users\Kastich\Desktop\Lumina_Photos_Project\bin\ffmpeg.exe")];
    if let Ok(la) = std::env::var("LOCALAPPDATA") {
        fallbacks.push(PathBuf::from(la).join("Programs").join("Lumina Photo Studio").join("bin").join("ffmpeg.exe"));
    }
    fallbacks.into_iter().find(|p| p.is_file())
}

fn find_ffprobe_for(ffmpeg: &Path) -> Option<PathBuf> {
    let sib = ffmpeg.parent()?.join("ffprobe.exe");
    if sib.is_file() { Some(sib) } else { None }
}

pub fn even_fit_dims(w: u32, h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    if w == 0 || h == 0 {
        return (640, 360);
    }
    let scale = (max_w as f32 / w as f32).min(max_h as f32 / h as f32).min(1.0);
    let nw = (((w as f32 * scale).round() as u32) / 2 * 2).max(16);
    let nh = (((h as f32 * scale).round() as u32) / 2 * 2).max(16);
    (nw, nh)
}

pub fn format_mmss(sec: f32) -> String {
    let s = sec.max(0.0).round() as u64;
    format!("{:02}:{:02}", s / 60, s % 60)
}

fn probe_video(ffmpeg: &Path, path: &Path) -> (u32, u32, f32) {
    let Some(ffprobe) = find_ffprobe_for(ffmpeg) else {
        return (640, 360, 0.0);
    };
    let out = bg_cmd(&ffprobe)
        .args([
            "-v", "error",
            "-select_streams", "v:0",
            "-show_entries", "stream=width,height",
            "-show_entries", "format=duration",
            "-of", "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path)
        .output();
    let Ok(out) = out else {
        return (640, 360, 0.0);
    };
    let txt = String::from_utf8_lossy(&out.stdout);
    let mut nums = txt.lines().map(str::trim).filter(|l| !l.is_empty());
    let w = nums.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(640);
    let h = nums.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(360);
    let dur = nums.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
    let (fw, fh) = even_fit_dims(w, h, 960, 540);
    (fw, fh, dur.max(0.0))
}

struct DecodedFrame {
    image: ColorImage,
    pts_sec: f32,
}

pub struct InlineVideoPlayer {
    pub current_path: Option<PathBuf>,
    pub has_ffmpeg: bool,
    pub playing: bool,
    pub muted: bool,
    pub duration_sec: f32,
    pub position_sec: f32,
    pub texture: Option<TextureHandle>,
    stop_flag: Arc<AtomicBool>,
    paused_flag: Arc<AtomicBool>,
    frame_rx: Option<Receiver<DecodedFrame>>,
    meta_rx: Option<Receiver<(u32, u32, f32)>>,
    audio_rx: Option<Receiver<PathBuf>>,
    audio_wav: Option<PathBuf>,
    audio_opened: bool,
}

impl Default for InlineVideoPlayer {
    fn default() -> Self {
        Self {
            current_path: None,
            has_ffmpeg: find_ffmpeg_binary().is_some(),
            playing: false,
            muted: false,
            duration_sec: 0.0,
            position_sec: 0.0,
            texture: None,
            stop_flag: Arc::new(AtomicBool::new(true)),
            paused_flag: Arc::new(AtomicBool::new(false)),
            frame_rx: None,
            meta_rx: None,
            audio_rx: None,
            audio_wav: None,
            audio_opened: false,
        }
    }
}

impl InlineVideoPlayer {
    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        self.frame_rx = None;
        self.meta_rx = None;
        self.audio_rx = None;
        self.playing = false;
        self.close_audio();
        self.current_path = None;
        self.texture = None;
        self.position_sec = 0.0;
        self.duration_sec = 0.0;
    }

    fn close_audio(&mut self) {
        if self.audio_opened {
            mci_cmd("stop lumina_vid_aud");
            mci_cmd("close lumina_vid_aud");
            self.audio_opened = false;
        }
        if let Some(wav) = self.audio_wav.take() {
            let _ = std::fs::remove_file(wav);
        }
    }

    pub fn ensure_loaded(&mut self, path: &Path, ctx: &Context) {
        if self.current_path.as_deref() == Some(path) {
            return;
        }
        self.stop();
        self.current_path = Some(path.to_path_buf());
        let Some(ffmpeg) = find_ffmpeg_binary() else {
            self.has_ffmpeg = false;
            return;
        };
        self.has_ffmpeg = true;
        self.start_stream(ffmpeg.clone(), path.to_path_buf(), 0.0, ctx.clone());

        let (atx, arx) = mpsc::channel();
        self.audio_rx = Some(arx);
        let wav_path = std::env::temp_dir().join(format!("lumina_aud_{}.wav", std::process::id()));
        let vpath = path.to_path_buf();
        let stop_ref = self.stop_flag.clone();
        let ctx_a = ctx.clone();
        thread::spawn(move || {
            let status = bg_cmd(&ffmpeg)
                .args(["-y", "-v", "error", "-i"])
                .arg(&vpath)
                .args(["-vn", "-ac", "2", "-ar", "44100", "-t", "1800", "-f", "wav"])
                .arg(&wav_path)
                .status();
            if !stop_ref.load(Ordering::Relaxed) && status.map(|s| s.success()).unwrap_or(false) && wav_path.is_file() {
                let _ = atx.send(wav_path);
                ctx_a.request_repaint();
            }
        });
    }

    fn start_stream(&mut self, ffmpeg: PathBuf, path: PathBuf, start_sec: f32, ctx: Context) {
        self.stop_flag.store(true, Ordering::Relaxed);
        let stop = Arc::new(AtomicBool::new(false));
        let paused = Arc::new(AtomicBool::new(false));
        self.stop_flag = stop.clone();
        self.paused_flag = paused.clone();
        self.playing = true;
        self.position_sec = start_sec;

        let (ftx, frx) = mpsc::sync_channel::<DecodedFrame>(3);
        let (mtx, mrx) = mpsc::channel::<(u32, u32, f32)>();
        self.frame_rx = Some(frx);
        self.meta_rx = Some(mrx);

        thread::Builder::new()
            .name("lumina-video-decode".into())
            .spawn(move || {
                let (w, h, dur) = probe_video(&ffmpeg, &path);
                let _ = mtx.send((w, h, dur));
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                let vf = format!("scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,fps=24");
                let mut cmd = bg_cmd(&ffmpeg);
                if start_sec > 0.05 {
                    cmd.args(["-ss", &format!("{start_sec:.2}")]);
                }
                let Ok(mut child) = cmd
                    .args(["-v", "error", "-i"])
                    .arg(&path)
                    .args(["-vf", &vf, "-an", "-sn", "-dn", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn()
                else {
                    return;
                };
                let Some(mut stdout) = child.stdout.take() else {
                    let _ = child.kill();
                    let _ = child.wait();
                    return;
                };

                let frame_bytes = (w as usize) * (h as usize) * 3;
                let mut buf = vec![0u8; frame_bytes];
                let mut frame_idx: u64 = 0;
                let mut base_time = Instant::now();

                while !stop.load(Ordering::Relaxed) {
                    if paused.load(Ordering::Relaxed) {
                        thread::sleep(Duration::from_millis(30));
                        base_time = Instant::now() - Duration::from_secs_f64(frame_idx as f64 / 24.0);
                        continue;
                    }
                    if stdout.read_exact(&mut buf).is_err() {
                        break;
                    }
                    let target = Duration::from_secs_f64(frame_idx as f64 / 24.0);
                    let elapsed = base_time.elapsed();
                    if target > elapsed {
                        let wait = (target - elapsed).min(Duration::from_millis(60));
                        thread::sleep(wait);
                    }
                    let img = ColorImage::from_rgb([w as usize, h as usize], &buf);
                    let pts_sec = start_sec + (frame_idx as f32 / 24.0);
                    if ftx.send(DecodedFrame { image: img, pts_sec }).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                    frame_idx += 1;
                }
                let _ = child.kill();
                let _ = child.wait();
            })
            .ok();
    }

    pub fn toggle_play(&mut self, ctx: &Context) {
        if self.playing {
            self.playing = false;
            self.paused_flag.store(true, Ordering::Relaxed);
            if self.audio_opened {
                mci_cmd("pause lumina_vid_aud");
            }
        } else {
            if self.duration_sec > 0.5 && self.position_sec >= self.duration_sec - 0.3 {
                self.seek_to(0.0, ctx);
                return;
            }
            self.playing = true;
            self.paused_flag.store(false, Ordering::Relaxed);
            if self.audio_opened && !self.muted {
                let ms = (self.position_sec.max(0.0) * 1000.0) as u64;
                mci_cmd(&format!("play lumina_vid_aud from {ms}"));
            }
        }
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        if self.audio_opened {
            if self.muted {
                mci_cmd("pause lumina_vid_aud");
            } else if self.playing {
                let ms = (self.position_sec.max(0.0) * 1000.0) as u64;
                mci_cmd(&format!("play lumina_vid_aud from {ms}"));
            }
        }
    }

    pub fn seek_to(&mut self, sec: f32, ctx: &Context) {
        let Some(path) = self.current_path.clone() else { return; };
        let Some(ffmpeg) = find_ffmpeg_binary() else { return; };
        let clamped = sec.max(0.0);
        self.start_stream(ffmpeg, path, clamped, ctx.clone());
        if self.audio_opened {
            if self.muted {
                mci_cmd("pause lumina_vid_aud");
            } else {
                let ms = (clamped * 1000.0) as u64;
                mci_cmd(&format!("play lumina_vid_aud from {ms}"));
            }
        }
    }

    pub fn poll(&mut self, ctx: &Context) {
        if let Some(rx) = &self.meta_rx {
            if let Ok((_, _, dur)) = rx.try_recv() {
                if dur > 0.0 {
                    self.duration_sec = dur;
                }
            }
        }
        if let Some(arx) = &self.audio_rx {
            if let Ok(wav) = arx.try_recv() {
                let pstr = wav.to_string_lossy().to_string();
                self.audio_wav = Some(wav);
                mci_cmd("close lumina_vid_aud");
                mci_cmd(&format!("open \"{pstr}\" type waveaudio alias lumina_vid_aud"));
                mci_cmd("set lumina_vid_aud time format milliseconds");
                self.audio_opened = true;
                if self.playing && !self.muted {
                    let ms = (self.position_sec.max(0.0) * 1000.0) as u64;
                    mci_cmd(&format!("play lumina_vid_aud from {ms}"));
                }
            }
        }
        if let Some(frx) = &self.frame_rx {
            let mut latest = None;
            while let Ok(f) = frx.try_recv() {
                latest = Some(f);
            }
            if let Some(f) = latest {
                self.position_sec = f.pts_sec;
                if let Some(tex) = &mut self.texture {
                    tex.set(f.image, TextureOptions::LINEAR);
                } else {
                    self.texture = Some(ctx.load_texture("lumina_video_frame", f.image, TextureOptions::LINEAR));
                }
            }
        }
        if self.playing {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
    }
}

impl Drop for InlineVideoPlayer {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn even_fit_and_mmss_helpers_work() {
        let (w, h) = even_fit_dims(1920, 1080, 960, 540);
        assert_eq!((w, h), (960, 540));
        assert_eq!(w % 2, 0);
        assert_eq!(h % 2, 0);
        assert_eq!(format_mmss(125.0), "02:05");
    }
}
