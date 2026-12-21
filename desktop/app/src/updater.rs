use futures_util::StreamExt;
use glassmusic_core::AppUpdateInfo;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::path::Path;
use tokio::io::AsyncWriteExt;

const RELEASES_LIST_URL: &str = "https://api.github.com/repos/oxiys/Musik/releases?per_page=8";

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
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
    #[serde(default)]
    digest: Option<String>,
}

/// Parses `"v0.1.12"`, `"0.1.12-beta"`, etc. into `(major, minor, patch)`.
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

fn is_valid_sha256_hex(raw: &str) -> bool {
    raw.len() == 64 && raw.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn parse_github_sha256_digest(digest: Option<&str>) -> Option<String> {
    let hex = digest?.trim().strip_prefix("sha256:")?.trim();
    is_valid_sha256_hex(hex).then(|| hex.to_ascii_lowercase())
}

/// Extracts the lowercase 64-char SHA-256 hex digest for `asset_name` from standard `sha256sum` output.
pub fn parse_sha256sums(body: &str, asset_name: &str) -> Option<String> {
    let target = asset_name.trim().to_ascii_lowercase();
    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.splitn(2, char::is_whitespace);
        let hash = parts.next()?.trim();
        if !is_valid_sha256_hex(hash) {
            continue;
        }
        let raw_name = parts.next()?.trim().trim_start_matches('*');
        let file_name = raw_name
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(raw_name)
            .to_ascii_lowercase();
        if file_name == target {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

pub fn is_trusted_github_https_url(raw: &str) -> bool {
    let Ok(parsed) = url::Url::parse(raw) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    let Some(host) = parsed.host_str().map(str::to_ascii_lowercase) else {
        return false;
    };
    host == "github.com" || host.ends_with(".githubusercontent.com")
}

fn to_hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Picks the newest non-draft, non-prerelease release that ships a Windows `.zip` asset.
/// Skips Android-only releases so Windows users are never prompted for an unavailable update.
fn pick_windows_release(
    releases: &[GithubRelease],
    current_version: &str,
) -> Option<AppUpdateInfo> {
    for rel in releases {
        if rel.draft || rel.prerelease {
            continue;
        }
        let Some(zip_asset) = rel.assets.iter().find(|a| {
            let lower = a.name.to_ascii_lowercase();
            lower.ends_with(".zip")
                && (lower.contains("windows") || lower.contains("win"))
                && !a.browser_download_url.is_empty()
        }) else {
            continue;
        };

        if !is_newer_version(&rel.tag_name, current_version) {
            return None;
        }

        let checksums_url = rel
            .assets
            .iter()
            .find(|a| {
                a.name.eq_ignore_ascii_case("SHA256SUMS.txt")
                    && is_trusted_github_https_url(&a.browser_download_url)
            })
            .map(|a| a.browser_download_url.clone());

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
            rel.html_url.clone()
        };

        return Some(AppUpdateInfo {
            version: clean_ver,
            tag: rel.tag_name.clone(),
            changelog: rel.body.trim().to_owned(),
            download_url: is_trusted_github_https_url(&zip_asset.browser_download_url)
                .then(|| zip_asset.browser_download_url.clone()),
            html_url,
            asset_name: zip_asset.name.clone(),
            asset_size_bytes: zip_asset.size,
            sha256: parse_github_sha256_digest(zip_asset.digest.as_deref()),
            checksums_url,
        });
    }
    None
}

/// Checks GitHub Releases once (zero polling). Returns `Ok(Some(info))` only when a strictly
/// newer Windows release is published; `Ok(None)` when already up to date.
pub async fn check_latest_release(
    http: &reqwest::Client,
    current_version: &str,
) -> Result<Option<AppUpdateInfo>, String> {
    let resp = http
        .get(RELEASES_LIST_URL)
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

    let releases: Vec<GithubRelease> = resp
        .json()
        .await
        .map_err(|e| format!("Risposta GitHub non valida: {e}"))?;

    Ok(pick_windows_release(&releases, current_version))
}

async fn resolve_expected_sha256(
    http: &reqwest::Client,
    current_version: &str,
    info: &AppUpdateInfo,
) -> Result<String, String> {
    if let Some(ref checksums_url) = info.checksums_url {
        if !is_trusted_github_https_url(checksums_url) {
            return Err(String::from("URL checksum non attendibile"));
        }
        let resp = http
            .get(checksums_url)
            .header(
                reqwest::header::USER_AGENT,
                format!("Musik-Desktop/{current_version}"),
            )
            .send()
            .await
            .map_err(|e| format!("Download SHA256SUMS.txt fallito: {e}"))?;
        if resp.status().is_success() {
            let text = resp
                .text()
                .await
                .map_err(|e| format!("Lettura SHA256SUMS.txt fallita: {e}"))?;
            if let Some(hash) = parse_sha256sums(&text, &info.asset_name) {
                return Ok(hash);
            }
        }
    }

    info.sha256.clone().ok_or_else(|| {
        String::from(
            "Checksum SHA-256 non disponibile per questa release; scarica manualmente da GitHub.",
        )
    })
}

/// Streams the Windows ZIP release into `%TEMP%\MusikUpdate\`, verifies its SHA-256 checksum
/// (fail-closed), and stages a detached PowerShell swap script that relaunches Musik.
pub async fn download_and_launch_windows_update<F>(
    http: &reqwest::Client,
    current_version: &str,
    info: &AppUpdateInfo,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(u8),
{
    let download_url = info
        .download_url
        .as_deref()
        .ok_or_else(|| String::from("Pacchetto Windows non disponibile"))?;
    if !is_trusted_github_https_url(download_url) {
        return Err(String::from("URL di download non attendibile"));
    }

    let expected_sha256 = resolve_expected_sha256(http, current_version, info).await?;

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

    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut last_pct: u8 = 0;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| format!("Errore lettura stream: {e}"))?;
        hasher.update(&bytes);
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

    let actual_sha256 = to_hex_lower(&hasher.finalize());
    if actual_sha256 != expected_sha256 {
        let _ = tokio::fs::remove_dir_all(&stage_dir).await;
        return Err(format!(
            "Verifica SHA-256 fallita (atteso {expected_sha256}, ricevuto {actual_sha256})"
        ));
    }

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
        assert_eq!(parse_semver("v0.1.12"), Some((0, 1, 12)));
        assert_eq!(parse_semver("0.2.0-rc1"), Some((0, 2, 0)));
        assert!(is_newer_version("v0.1.12", "0.1.11"));
        assert!(is_newer_version("v0.2.0", "0.1.11"));
        assert!(!is_newer_version("v0.1.12", "0.1.12"));
        assert!(!is_newer_version("v0.1.10", "0.1.11"));
    }

    #[test]
    fn test_pick_windows_release_skips_android_only_draft_and_prerelease() {
        let hash = "a".repeat(64);
        let releases = vec![
            GithubRelease {
                tag_name: String::from("v0.2.0-beta"),
                body: String::new(),
                draft: false,
                prerelease: true,
                html_url: String::new(),
                assets: vec![GithubAsset {
                    name: String::from("Musik-Windows-x64.zip"),
                    browser_download_url: String::from(
                        "https://github.com/oxiys/Musik/releases/download/v0.2.0-beta/Musik-Windows-x64.zip",
                    ),
                    size: 100,
                    digest: None,
                }],
            },
            GithubRelease {
                tag_name: String::from("v0.1.13"),
                body: String::new(),
                draft: false,
                prerelease: false,
                html_url: String::new(),
                assets: vec![GithubAsset {
                    name: String::from("Musik-arm64.apk"),
                    browser_download_url: String::from(
                        "https://github.com/oxiys/Musik/releases/download/v0.1.13/Musik-arm64.apk",
                    ),
                    size: 15_000_000,
                    digest: None,
                }],
            },
            GithubRelease {
                tag_name: String::from("v0.1.12"),
                body: String::from("Release notes"),
                draft: false,
                prerelease: false,
                html_url: String::from("https://github.com/oxiys/Musik/releases/tag/v0.1.12"),
                assets: vec![
                    GithubAsset {
                        name: String::from("Musik-Windows-x64.zip"),
                        browser_download_url: String::from(
                            "https://github.com/oxiys/Musik/releases/download/v0.1.12/Musik-Windows-x64.zip",
                        ),
                        size: 50_000_000,
                        digest: Some(format!("sha256:{hash}")),
                    },
                    GithubAsset {
                        name: String::from("SHA256SUMS.txt"),
                        browser_download_url: String::from(
                            "https://github.com/oxiys/Musik/releases/download/v0.1.12/SHA256SUMS.txt",
                        ),
                        size: 200,
                        digest: None,
                    },
                ],
            },
        ];

        let picked = pick_windows_release(&releases, "0.1.11").expect("windows release");
        assert_eq!(picked.version, "0.1.12");
        assert_eq!(picked.sha256.as_deref(), Some(hash.as_str()));
        assert!(picked.checksums_url.is_some());
        assert!(pick_windows_release(&releases, "0.1.12").is_none());
    }

    #[test]
    fn test_parse_sha256sums_and_trusted_urls() {
        let win_hash = "0123456789abcdef".repeat(4);
        let apk_hash = "fedcba9876543210".repeat(4);
        let sums = format!(
            "# comment\n{apk_hash}  Musik-arm64.apk\n{} *release-assets/Musik-Windows-x64.zip\n",
            win_hash.to_ascii_uppercase()
        );
        assert_eq!(
            parse_sha256sums(&sums, "Musik-Windows-x64.zip").as_deref(),
            Some(win_hash.as_str())
        );
        assert_eq!(
            parse_sha256sums(&sums, "Musik-arm64.apk").as_deref(),
            Some(apk_hash.as_str())
        );
        assert!(parse_sha256sums(&sums, "other.zip").is_none());

        assert!(is_trusted_github_https_url(
            "https://github.com/oxiys/Musik/releases/download/v0.1.12/Musik-Windows-x64.zip"
        ));
        assert!(is_trusted_github_https_url(
            "https://objects.githubusercontent.com/some/path"
        ));
        assert!(!is_trusted_github_https_url(
            "http://github.com/oxiys/Musik/releases/download/v0.1.12/Musik-Windows-x64.zip"
        ));
        assert!(!is_trusted_github_https_url("https://evil.example/a.zip"));
    }
}
