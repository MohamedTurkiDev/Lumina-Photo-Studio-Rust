use crate::error::{MediaError, MediaResult};
use crate::formats::find_local_tool;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn ffmpeg_cmd(tool: &Path) -> Command {
    let mut cmd = Command::new(tool);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

pub fn ffmpeg_available() -> Option<PathBuf> {
    find_local_tool("ffmpeg")
}

pub fn extract_video_frame(input: &Path, output_jpg: &Path, at_sec: f64) -> MediaResult<()> {
    let ffmpeg = ffmpeg_available().ok_or_else(|| MediaError::Unsupported("ffmpeg.exe not found".into()))?;
    let status = ffmpeg_cmd(&ffmpeg)
        .args(["-y", "-ss", &format!("{:.2}", at_sec.max(0.0)), "-i"])
        .arg(input)
        .args(["-frames:v", "1", "-q:v", "2"])
        .arg(output_jpg)
        .status()?;
    if !status.success() {
        return Err(MediaError::Unsupported("FFmpeg frame extraction failed".into()));
    }
    Ok(())
}

pub fn trim_video(
    input: &Path,
    output: &Path,
    start_sec: f64,
    duration_sec: f64,
    mute: bool,
) -> MediaResult<()> {
    let ffmpeg = ffmpeg_available().ok_or_else(|| MediaError::Unsupported("ffmpeg.exe not found".into()))?;
    let mut cmd = ffmpeg_cmd(&ffmpeg);
    cmd.args(["-y", "-ss", &format!("{:.2}", start_sec.max(0.0)), "-i"])
        .arg(input)
        .args(["-t", &format!("{:.2}", duration_sec.max(0.5)), "-c:v", "libx264", "-preset", "veryfast", "-crf", "22"]);
    if mute {
        cmd.arg("-an");
    } else {
        cmd.args(["-c:a", "aac", "-b:a", "128k"]);
    }
    let status = cmd.arg(output).status()?;
    if !status.success() {
        return Err(MediaError::Unsupported("FFmpeg video trim failed".into()));
    }
    Ok(())
}