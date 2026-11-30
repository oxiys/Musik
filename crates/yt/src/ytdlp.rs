use crate::format::parse_url_expiry_utc;
use chrono::Utc;
use glassmusic_core::{AudioQuality, ExtractSource, ResolvedStream, TrackId};
use std::path::{Path, PathBuf};
use thiserror::Error;
use tokio::process::Command;
use tracing::{info, warn};

const YTDLP_RELEASE_URL: &str =
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";

#[derive(Debug, Error)]
pub enum YtDlpError {
    #[error("yt-dlp.exe non è ancora installato (scaricabile su richiesta nelle impostazioni)")]
    NotInstalled,
    #[error("Download di yt-dlp.exe fallito: {0}")]
    Download(String),
    #[error("Esecuzione di yt-dlp fallita: {0}")]
    Exec(String),
    #[error("yt-dlp non ha restituito alcun URL audio valido")]
    NoUrl,
}

/// Locates `yt-dlp.exe` in `%LocalAppData%\GlassMusic\tools\yt-dlp.exe` or system PATH.
pub fn locate_yt_dlp(managed_path: &Path) -> Option<PathBuf> {
    if managed_path.exists() {
        return Some(managed_path.to_path_buf());
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("yt-dlp.exe");
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Downloads `yt-dlp.exe` into `%LocalAppData%\GlassMusic\tools\yt-dlp.exe`.
pub async fn download_yt_dlp(
    http: &reqwest::Client,
    dest_path: &Path,
) -> Result<PathBuf, YtDlpError> {
    if let Some(parent) = dest_path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| YtDlpError::Download(e.to_string()))?;
    }
    info!(url = YTDLP_RELEASE_URL, dest = %dest_path.display(), "Downloading yt-dlp.exe");
    let resp = http
        .get(YTDLP_RELEASE_URL)
        .send()
        .await
        .map_err(|e| YtDlpError::Download(e.to_string()))?;
    if !resp.status().is_success() {
        return Err(YtDlpError::Download(format!("HTTP {}", resp.status())));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| YtDlpError::Download(e.to_string()))?;
    let tmp = dest_path.with_extension("exe.part");
    tokio::fs::write(&tmp, &bytes)
        .await
        .map_err(|e| YtDlpError::Download(e.to_string()))?;
    tokio::fs::rename(&tmp, dest_path)
        .await
        .map_err(|e| YtDlpError::Download(e.to_string()))?;
    info!(size = bytes.len(), "yt-dlp.exe downloaded successfully");
    Ok(dest_path.to_path_buf())
}

/// Runs `yt-dlp.exe -U` weekly to keep the fallback extractor fresh.
pub async fn update_yt_dlp(bin_path: &Path) {
    if !bin_path.exists() {
        return;
    }
    let mut cmd = Command::new(bin_path);
    cmd.arg("-U");
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    match cmd.output().await {
        Ok(out) if out.status.success() => info!("yt-dlp updated cleanly"),
        Ok(out) => warn!(
            status = %out.status,
            stderr = %String::from_utf8_lossy(&out.stderr),
            "yt-dlp -U returned non-zero"
        ),
        Err(err) => warn!("Failed to spawn yt-dlp -U: {err}"),
    }
}

/// Resolves an audio stream URL via `yt-dlp -f "251/140/bestaudio" -g --no-playlist ...` (Level 3).
pub async fn resolve_via_yt_dlp(
    bin_path: &Path,
    track_id: &TrackId,
    quality: AudioQuality,
) -> Result<ResolvedStream, YtDlpError> {
    let watch_url = format!("https://music.youtube.com/watch?v={}", track_id.as_str());
    let mut cmd = Command::new(bin_path);
    cmd.args([
        "-f",
        quality.yt_dlp_format(),
        "-g",
        "--no-playlist",
        "--no-warnings",
        &watch_url,
    ]);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = cmd
        .output()
        .await
        .map_err(|e| YtDlpError::Exec(e.to_string()))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(YtDlpError::Exec(stderr.trim().to_owned()));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let url = stdout
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("http://") || line.starts_with("https://"))
        .ok_or(YtDlpError::NoUrl)?
        .to_owned();

    let itag = extract_itag_from_url(&url).unwrap_or(251);
    let now = Utc::now().timestamp();
    let expires_at_utc = parse_url_expiry_utc(&url, now);

    Ok(ResolvedStream {
        track_id: track_id.clone(),
        url,
        itag,
        bitrate_kbps: if itag == 251 { 160 } else { 128 },
        mime: if itag == 140 || itag == 139 {
            String::from("audio/mp4")
        } else {
            String::from("audio/webm")
        },
        source: ExtractSource::YtDlpL3,
        expires_at_utc,
        user_agent: None,
        content_length: None,
    })
}

fn extract_itag_from_url(raw: &str) -> Option<u32> {
    let parsed = url::Url::parse(raw).ok()?;
    for (k, v) in parsed.query_pairs() {
        if k == "itag" {
            return v.parse::<u32>().ok();
        }
    }
    None
}
