use crate::error::{LuminaError, Result};
use crate::http::https_get_bytes;
use serde_json::Value;

#[derive(Debug, Clone)]
pub struct ReleaseCheck {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_url: String,
    pub download_url: Option<String>,
}

fn parse_semver_tuple(v: &str) -> (u32, u32, u32) {
    let clean = v.trim().trim_start_matches('v').trim_start_matches('V');
    let mut parts = clean.split('.');
    let next_num = |p: Option<&str>| -> u32 {
        p.unwrap_or("0")
            .split('-')
            .next()
            .unwrap_or("0")
            .parse::<u32>()
            .unwrap_or(0)
    };
    (next_num(parts.next()), next_num(parts.next()), next_num(parts.next()))
}

pub fn parse_github_release_json(json_bytes: &[u8], current_version: &str) -> Result<ReleaseCheck> {
    let v: Value = serde_json::from_slice(json_bytes)
        .map_err(|e| LuminaError::Platform(format!("Invalid GitHub JSON: {e}")))?;
    let tag = v
        .get("tag_name")
        .and_then(Value::as_str)
        .ok_or_else(|| LuminaError::Platform("Missing tag_name in release JSON".into()))?;
    let latest_version = tag.trim().trim_start_matches('v').trim_start_matches('V').to_string();
    let release_url = v
        .get("html_url")
        .and_then(Value::as_str)
        .unwrap_or("https://github.com/MohamedTurkiDev/Lumina-Photo-Studio-Rust/releases/latest")
        .to_string();

    let mut download_url = None;
    if let Some(assets) = v.get("assets").and_then(Value::as_array) {
        for a in assets {
            let name = a.get("name").and_then(Value::as_str).unwrap_or("");
            let url = a.get("browser_download_url").and_then(Value::as_str);
            if name.to_ascii_lowercase().ends_with(".exe") {
                download_url = url.map(str::to_string);
                if name.to_ascii_lowercase().contains("setup") {
                    break;
                }
            }
        }
    }

    let cur_t = parse_semver_tuple(current_version);
    let lat_t = parse_semver_tuple(&latest_version);
    Ok(ReleaseCheck {
        current_version: current_version.trim_start_matches('v').to_string(),
        latest_version,
        has_update: lat_t > cur_t,
        release_url,
        download_url,
    })
}

pub fn check_github_release(repo_slug: &str, current_version: &str) -> Result<ReleaseCheck> {
    let path = format!("/repos/{repo_slug}/releases/latest");
    let ua = format!("LuminaPhotoStudio/{current_version}");
    let bytes = https_get_bytes("api.github.com", &path, &ua)?;
    parse_github_release_json(&bytes, current_version)
}

pub fn open_external_url(url: &str) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = url;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_release_parser_detects_newer_setup_exe() {
        let sample = br#"{"tag_name":"v1.5.2","html_url":"https://example.com/rel","assets":[{"name":"SHA256SUMS.txt","browser_download_url":"https://example.com/sum"},{"name":"Lumina_Photo_Studio_Rust_Setup_1.5.2.exe","browser_download_url":"https://example.com/setup.exe"}]}"#;
        let r = parse_github_release_json(sample, "1.5.1").unwrap();
        assert!(r.has_update);
        assert_eq!(r.latest_version, "1.5.2");
        assert_eq!(r.download_url.as_deref(), Some("https://example.com/setup.exe"));
        let same = parse_github_release_json(sample, "1.5.2").unwrap();
        assert!(!same.has_update);
    }
}
