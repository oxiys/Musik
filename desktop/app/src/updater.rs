use futures_util::StreamExt;
use glassmusic_core::AppUpdateInfo;
use serde::Deserialize;
use std::path::Path;
use tokio::io::AsyncWriteExt;

const LATEST_RELEASE_URL: &str = "https://api.github.com/repos/oxiys/Musik/releases/latest";

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

/// Parses `"v0.1.11"`, `"0.1.11-beta"`, etc. into `(major, minor, patch)`.
pub fn parse_semver(raw: &str) -> Option<(u32, u32, u32)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts
        .next()
        .and_then(|p| p.parse::<u32>().ok())
        .unwrap_or(0);
    let patch = parts
        .next()
        .and_then(|p| p.parse::<u32>().ok())
        .unwrap_or(0);
    Some((major, minor, patch))
}

pub fn is_newer_version(remote: &str, current: &str) -> bool {
    match (parse_semver(remote), parse_semver(current)) {
        (Some(r), Some(c)) => r > c,
        _ => false,
    }
}

/// Checks GitHub Releases once (zero polling). Returns `Ok(Some(info))` only when a strictly
/// newer version is published; `Ok(None)` when already up to date.
pub async fn check_latest_release(
    http: &reqwest::Client,
    current_version: &str,
) -> Result<Option<AppUpdateInfo>, String> {
    let resp = http
        .get(LATEST_RELEASE_URL)
        .header(
            reqwest::header::USER_AGENT,
            format!("Musik-Desktop/{current_version}"),
        )
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Errore di rete: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API HTTP {}", resp.status().as_u16()));
    }

    let rel: GithubRelease = resp
        .json()
        .await
        .map_err(|e| format!("Risposta GitHub non valida: {e}"))?;

    if !is_newer_version(&rel.tag_name, current_version) {
        return Ok(None);
    }

    let zip_asset = rel.assets.iter().find(|a| {
        let lower = a.name.to_ascii_lowercase();
        lower.ends_with(".zip") && (lower.contains("windows") || lower.contains("win"))
    });

    let clean_ver = rel
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_owned();
    let html_url = if rel.html_url.is_empty() {
        format!(
            "https://github.com/oxiys/Musik/releases/tag/{}",
            rel.tag_name
        )
    } else {
        rel.html_url
    };

    Ok(Some(AppUpdateInfo {
        version: clean_ver,
        tag: rel.tag_name,
        changelog: rel.body.trim().to_owned(),
        download_url: zip_asset.map(|a| a.browser_download_url.clone()),
        html_url,
        asset_name: zip_asset.map(|a| a.name.clone()).unwrap_or_default(),
        asset_size_bytes: zip_asset.map(|a| a.size).unwrap_or(0),
    }))
}

/// Streams the Windows ZIP release into `%TEMP%\MusikUpdate\` and stages a detached PowerShell
/// swap script that waits for this process to exit, extracts the new binary, and relaunches Musik.
pub async fn download_and_launch_windows_update<F>(
    http: &reqwest::Client,
    current_version: &str,
    download_url: &str,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(u8),
{
    let stage_dir = std::env::temp_dir().join("MusikUpdate");
    let _ = tokio::fs::remove_dir_all(&stage_dir).await;
    tokio::fs::create_dir_all(&stage_dir)
        .await
        .map_err(|e| format!("Impossibile creare directory temporanea: {e}"))?;

    let zip_path = stage_dir.join("Musik-Windows-x64.zip");

    let resp = http
        .get(download_url)
        .header(
            reqwest::header::USER_AGENT,
            format!("Musik-Desktop/{current_version}"),
        )
        .send()
        .await
        .map_err(|e| format!("Download fallito: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Download HTTP {}", resp.status().as_u16()));
    }

    let total = resp.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&zip_path)
        .await
        .map_err(|e| format!("Impossibile salvare il pacchetto: {e}"))?;

    let mut downloaded: u64 = 0;
    let mut last_pct: u8 = 0;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| format!("Errore lettura stream: {e}"))?;
        file.write_all(&bytes)
            .await
            .map_err(|e| format!("Errore scrittura disco: {e}"))?;
        downloaded = downloaded.saturating_add(bytes.len() as u64);
        if let Some(raw_pct) = downloaded.saturating_mul(100).checked_div(total) {
            let pct = raw_pct.min(100) as u8;
            if pct != last_pct {
                last_pct = pct;
                on_progress(pct);
            }
        }
    }
    file.flush()
        .await
        .map_err(|e| format!("Errore flush disco: {e}"))?;
    drop(file);
    on_progress(100);

    spawn_windows_swap_script(&stage_dir, &zip_path)
}

#[cfg(windows)]
fn spawn_windows_swap_script(stage_dir: &Path, zip_path: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;

    let current_exe =
        std::env::current_exe().map_err(|e| format!("Percorso eseguibile non disponibile: {e}"))?;
    let install_dir = current_exe
        .parent()
        .ok_or_else(|| String::from("Directory eseguibile non trovata"))?;
    let pid = std::process::id();

    let script_path = stage_dir.join("apply-update.ps1");
    let extract_dir = stage_dir.join("extracted");

    let script = format!(
        r#"$ErrorActionPreference = 'Stop'
$pidToWait = {pid}
try {{
    $p = Get-Process -Id $pidToWait -ErrorAction SilentlyContinue
    if ($p) {{ $p.WaitForExit(15000) | Out-Null }}
}} catch {{}}
Start-Sleep -Milliseconds 400
$zip = '{zip}'
$ext = '{ext}'
$dest = '{dest}'
if (Test-Path $ext) {{ Remove-Item -Recurse -Force $ext }}
Expand-Archive -Path $zip -DestinationPath $ext -Force
$exeFound = Get-ChildItem -Path $ext -Recurse -Filter 'Musik.exe' | Select-Object -First 1
if (-not $exeFound) {{
    Start-Process explorer.exe $ext
    exit 0
}}
$srcDir = $exeFound.DirectoryName
try {{
    Copy-Item -Path (Join-Path $srcDir '*') -Destination $dest -Recurse -Force
    Start-Process -FilePath (Join-Path $dest 'Musik.exe') -WorkingDirectory $dest
}} catch {{
    Start-Process explorer.exe $srcDir
}}
"#,
        pid = pid,
        zip = zip_path.display().to_string().replace('\'', "''"),
        ext = extract_dir.display().to_string().replace('\'', "''"),
        dest = install_dir.display().to_string().replace('\'', "''"),
    );

    std::fs::write(&script_path, script)
        .map_err(|e| format!("Impossibile preparare lo script di aggiornamento: {e}"))?;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &script_path.to_string_lossy(),
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Impossibile avviare l'aggiornamento: {e}"))?;

    Ok(())
}

#[cfg(not(windows))]
fn spawn_windows_swap_script(_stage_dir: &Path, _zip_path: &Path) -> Result<(), String> {
    Err(String::from(
        "Auto-aggiornamento supportato solo su Windows",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_semver_comparison() {
        assert_eq!(parse_semver("v0.1.11"), Some((0, 1, 11)));
        assert_eq!(parse_semver("0.2.0-rc1"), Some((0, 2, 0)));
        assert!(is_newer_version("v0.1.12", "0.1.11"));
        assert!(is_newer_version("v0.2.0", "0.1.11"));
        assert!(!is_newer_version("v0.1.11", "0.1.11"));
        assert!(!is_newer_version("v0.1.10", "0.1.11"));
    }
}
