<div align="center">

<img src="assets/musik-logo.png" alt="Musik Logo" width="120" height="120" />

# Musik

**A lightweight, native, anonymous YouTube Music client for Windows 11 and Android — built in Rust, Slint, and Jetpack Compose with a floating Dynamic Island, resumable offline downloads, and zero-cloud Wi-Fi handoff.**

[![Latest Release](https://img.shields.io/github/v/release/oxiys/Musik?style=flat-square&color=fa2d48&label=Release)](https://github.com/oxiys/Musik/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-1.89%2B-orange?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![UI](https://img.shields.io/badge/UI-Slint%201.19%20%2B%20Compose-2b74ff?style=flat-square)](https://slint.dev/)
[![Audio](https://img.shields.io/badge/Audio-libmpv%20%2B%20Media3-fa2d48?style=flat-square)](https://mpv.io/)
[![Platform](https://img.shields.io/badge/Platform-Windows%2011%20%7C%20Android%208%2B-0078d4?style=flat-square)](https://github.com/oxiys/Musik/releases/latest)
[![License: GPL-3.0](https://img.shields.io/badge/License-GPL--3.0--only-crimson?style=flat-square)](LICENSE)

[**Download Latest Release**](https://github.com/oxiys/Musik/releases/latest) · [**Screenshots**](#screenshots) · [**Resource Benchmarks**](#measured-performance--low-resource-footprint) · [**Architecture**](#workspace-architecture) · [**Build from Source**](#getting-started)

</div>

---

## Overview

**Musik** is a fast, privacy-first YouTube Music client engineered from the ground up in **Rust** — **no Electron, no Chromium, no WebView bloat, and no Google account required**.

Both platforms share the exact same cross-platform Rust engine (`crates/*`): YouTube Music catalog & instant-start stream resolver, local chunked `RangeProxy` with Chunk-0 warm-up, 5-provider synchronized karaoke lyrics, SQLite WAL library, and **Musik Connect** LAN handoff.

- **Windows 11 Desktop (`Musik.exe`)**: Native **Slint** software-rendered UI inspired by Apple Music / macOS Sequoia (bundled **Inter v4.1**, DWM Mica, OKLCH cover-reactive accents, morphing **Dynamic Island**, system tray popup, SMTC media keys, `libmpv` WASAPI playback + 6-band ISO EQ).
- **Native Android (`com.musik.app`, `arm64-v8a`)**: **Kotlin + Jetpack Compose + Media3/ExoPlayer** backed by `libmusik_core.so` via JNI, with Bento Library, 48 MB flash audio cache, resumable offline downloads (`Music/Musik` or custom SAF folder), background **Dynamic Island** overlay, and QR-paired **Musik Connect**.

---

## Screenshots

### Windows 11 Desktop

<p align="center">
  <img src="docs/screenshots/desktop-home.png" alt="Musik Desktop Home" width="100%" />
  <br />
  <sub><b>Home</b> — Cover-reactive OKLCH backdrop, Continue Listening, YouTube Charts hero, Musik Connect status, and native libmpv transport bar.</sub>
</p>

| Live Search Assist (1:1 Android Parity) | Multi-Provider Synced Karaoke Lyrics |
| :---: | :---: |
| <img src="docs/screenshots/desktop-search.png" alt="Musik Desktop Search Assist" width="100%" /> | <img src="docs/screenshots/desktop-lyrics.png" alt="Musik Desktop Synced Lyrics" width="100%" /> |
| <sub>Recent search chips, recently played tracks, 120 ms debounced suggestions with inline ghost completion (`Tab`/`→`), and 260 ms live results.</sub> | <sub>Line-synced karaoke lyrics (YouTube Music / LyricFind, SimpMusic, BetterLyrics TTML, LRCLIB) with active highlight and live `±100 ms` offset calibration.</sub> |

### Android (`arm64-v8a` — Pixel 10 Pro)

| Home & Explore | Live Search Assist | Now Playing & Offline Downloads |
| :---: | :---: | :---: |
| <img src="docs/screenshots/android-home.png" alt="Musik Android Home" width="250" /> | <img src="docs/screenshots/android-search.png" alt="Musik Android Live Search" width="250" /> | <img src="docs/screenshots/android-nowplaying.png" alt="Musik Android Now Playing" width="250" /> |
| <sub>Charts, Top Artists, New Releases, and auto-localized `EN` / `IT` UI.</sub> | <sub>Inline ghost completion, suggestion chips, Top Result card, and instant tracks.</sub> | <sub>Cover-reactive gradient, codec badge, offline checkmark, lyrics & queue tabs.</sub> |

---

## Measured Performance & Low-Resource Footprint

Musik is architected to stay **6–10× lighter** than Electron/Chromium-based desktop music players (`450–900 MB` RAM) while keeping mobile RAM and battery drain minimal. All numbers below were measured directly on `v0.1.6` release binaries.

### Windows 11 Desktop (`Musik.exe`, 33.25 MB release LTO)

| Scenario | Task Manager RAM (`Private WS`) | Private Commit | CPU Usage | Notes |
| :--- | :---: | :---: | :---: | :--- |
| **Home (Idle, loaded artwork)** | **52.4 MB** | 70.3 MB | **0.00%** | Software renderer, 6 MB RAM LRU artwork cap |
| **Active Streaming + Synced Lyrics** | **60.3 MB** | 77.4 MB | **0.44%** | `libmpv` WASAPI (`4 MiB` audio-only demuxer) |
| **12 s Cold-Start Benchmark (`measure.ps1`)** | — | **87.4 MB avg** (87.9 MB peak) | **0.76% avg** (`0.0%` after 1.1 s) | Automated cold boot to steady state |
| **Minimized to System Tray** | **75.2 MB** | 77.8 MB | **0.00%** | Further trimmed after 30 s (`K32EmptyWorkingSet` + `PRAGMA shrink_memory`) |
| *Typical Electron / Chromium Player* | *450 – 900 MB* | *500 – 1000+ MB* | *1 – 5%* | *Multi-process browser engine overhead* |

### Android (`com.musik.app` v0.1.6 on Google Pixel 10 Pro, Android 16)

| Scenario | Measured Footprint / Latency | Details |
| :--- | :---: | :--- |
| **Background / Idle (`dumpsys meminfo`)** | **37.6 MB Total PSS** (`2.3 MB` Private Dirty) | Java Heap `88 KB` PSS, Native Heap `1.8 MB` PSS, Graphics `60 KB`, **0 background polling** |
| **Active Foreground Playback** | **12.1 MB Java** + **39.4 MB Native** (`154.4 MB` Total PSS) | Media3/ExoPlayer + `libmusik_core.so` (`arm64-v8a`) + 8 MB Coil `RGB_565` image cache |
| **Warm Stream Resolution (`RangeProxy`)** | **338 – 443 ms** (verified end-to-end) | Single-RTT late-range probe + automatic PO-token backoff (zero 15-RTT waterfalls) |
| **Tap-to-Audio Startup (`v0.1.6` vs `v0.1.4`)** | **0.68 – 0.98 s** cold · **< 0.35 s** cached/prefetched | **6–8× faster** than `v0.1.4` (`5.73 s`), powered by Chunk-0 warm-up + 48 MB flash `SimpleCache` |

<details>
<summary><b>Raw Benchmark Outputs & Verification Logs (click to expand)</b></summary>

#### 1. Windows 11 — Official `.\scripts\measure.ps1 -DurationSeconds 12 -Renderer software`
```text
[software] Avg Private RAM: 87.4 MB | Peak Private RAM: 87.9 MB | Avg CPU: 0.76%
"ElapsedSec","Renderer","PrivateMB","WorkingMB","CpuPercent","Threads"
"1.1","software","87.92","122.12","8.24","291"
"2.3","software","87.92","122.24","0","291"
"5.3","software","87.92","122.24","0","291"
"10.3","software","84.85","120.6","0","239"
"11.3","software","84.85","120.6","0.1","239"
```

#### 2. Windows 11 — Live Performance Counters (`\Process(Musik)\Working Set - Private`)
```text
METRIC [Desktop Home (Idle)]:       PrivateWS=52.4 MB | CommitPrivate=70.3 MB | TotalWS=108.2 MB | CPU=0.00%
METRIC [Desktop Playback + Lyrics]: PrivateWS=60.3 MB | CommitPrivate=77.4 MB | TotalWS=122.0 MB | CPU=0.44%
METRIC [System Tray (Idle)]:        PrivateWS=75.2 MB | CommitPrivate=77.8 MB | TotalWS=291.2 MB | CPU=0.00%
```

#### 3. Android (Pixel 10 Pro) — `adb shell dumpsys meminfo com.musik.app` (Backgrounded)
```text
** MEMINFO in pid 31214 [com.musik.app] **
                   Pss  Private  Private  SwapPss      Rss     Heap     Heap     Heap
                 Total    Dirty    Clean    Dirty    Total     Size    Alloc     Free
  Native Heap     1988     1796      184    10944     6284    46308    12520    30391
  Dalvik Heap       80       40        4     6120     8636   262144     7120   255024
        TOTAL    37576     2360    11512    21866   161556   308452    19640   285415

 App Summary
           Java Heap:       88 KB PSS
         Native Heap:     1796 KB PSS
                Code:    11120 KB PSS
            Graphics:       60 KB PSS
```

#### 4. Live Stream & Full-File Download Smoke Test (`cargo test -p glassmusic-smoke --features smoke`)
```text
Or Sum          (rwNFmGQ-fE8) | resolve=1201ms dl= 349ms | RustyPipeL2("DesktopMusic") itag=18 | st=200 OK | clen=Some(2717155)  read=2717155
LEGGENDA        (3S8ppIHWDew) | resolve= 338ms dl= 279ms | RustyPipeL2("DesktopMusic") itag=18 | st=200 OK | clen=Some(2585016)  read=2585016
One More Time   (FGBhQbmPwH8) | resolve= 443ms dl=1663ms | RustyPipeL2("DesktopMusic") itag=18 | st=200 OK | clen=Some(12226727) read=12226727
Get Lucky       (5NV6Rdv1a3I) | resolve= 441ms dl= 556ms | RustyPipeL2("DesktopMusic") itag=18 | st=200 OK | clen=Some(4443994)  read=4443994
Shape of You    (JGwWNGJdvx8) | resolve= 439ms dl=1321ms | RustyPipeL2("DesktopMusic") itag=18 | st=200 OK | clen=Some(11131062) read=11131062
test smoke_tests::smoke_download_prefer_mp4_via_proxy ... ok
```

</details>

### How Musik Keeps RAM & Battery Low
- **No browser runtime**: Slint software renderer on Windows (no GPU compositor context overhead) and native Jetpack Compose on Android.
- **Strictly bounded caches**: `6 MB` RAM LRU artwork cache on Desktop (`200 MB` SSD disk cache), `8 MB` `RGB_565` Coil memory cache + `48 MB` flash `SimpleCache` on Android, `4 MiB` audio-only `libmpv` demuxer buffer, `2 MB` SQLite page cache, and at most **2 Chunk-0 warm-up buffers (`≤ 1 MiB`)** freed immediately once streamed.
- **Zero idle background polling**: Android replaces the 250 ms UI ticker with single one-shot timers when backgrounded or screen-off, defers lyrics/radio/enrichment until `STATE_READY`, and triggers off-path Scudo `M_PURGE` heap purges + `30 s` Windows tray working-set trims (`PRAGMA shrink_memory` + `HeapOptimizeResources` + `K32EmptyWorkingSet`).

---

## Key Features

### Instant-Start Streaming & Resilient Offline Downloads
- **Zero-account anonymous extraction** via a 3-tier pipeline: RustyPipe (`L1`/`L2`) with optional `yt-dlp` (`L3`) fallback on Desktop and an embedded loopback `RangeProxy`.
- **Single-RTT PO-token detection & fast backoff**: verifies full-track access in **1 single 16 KiB probe** past the ~1 MiB cutoff (`max(75%, 1 MiB)`). When YouTube enforces PO-token `403` cutoffs on adaptive streams, Musik activates a 15-minute backoff (auto-reset on network switch) and routes directly to progressive `DesktopMusic` `itag 18` in `~340–440 ms` — eliminating multi-second probe waterfalls and mid-track/download `403`/`502`/`unexpected end of stream` failures.
- **Streaming Chunk-0 warm-up & lookahead prefetch**: `RangeProxy` starts fetching the first 512 KiB concurrently on both Desktop and Android, paired with 2-stage zero-waste Next prefetch on Android (URL at 5 s, Chunk-0 warm-up 15 s before EOF) and 20 s lookahead warm-up on Desktop.
- **Resumable offline downloads (Android)**: streams `.m4a` tracks via `Range: bytes=<offset>-` resumption (up to 6 retries + instant stream refresh on `HTTP 502` or format changes) to `Music/Musik` (`MediaStore`) or any user-selected SAF directory, with automatic offline playback when present.

### Unified Live Search Assist (Desktop & Android 1:1 Parity)
- **Instant autocomplete**: 120 ms debounced YouTube Music suggestions with continuous inline ghost completion (`Tab` / `→` to accept on Desktop, arrow chip on Android) and 260 ms live search results as you type.
- **Zero-friction idle view**: displays persistent recent search chips (removable individually or cleared in one click) alongside recently played tracks, filter pills (`All`, `Songs`, `Albums`, `Artists`, `Playlists`, `Videos`), and `Top Result` cards.

### Universal Library Import & Portable Backup (Desktop & Android)
- **One-click offline import (auto-detected)**: reads backups directly from **SimpMusic** (`.backup` ZIP / SQLite), **Metrolist / InnerTune / OuterTune** (`.backup` ZIP / `song.db`), **RiMusic / ViMusic / Kreate** (`.db`), and **Musik** (`.json` / `.db`), importing Favorites, local playlists, and saved collections in `< 0.2 s` with automatic deduplication.
- **Spotify & YouTube Music import (zero login / zero API keys)**: paste a public Spotify playlist/album/track link (or import **Exportify CSV**, **Spotify Privacy JSON**, or **`.m3u` / `.m3u8`** playlists) to match tracks concurrently on YouTube Music with live progress tracking, or paste any YouTube Music playlist link for instant exact import.
- **Portable JSON export**: export and sync your entire Musik library seamlessly between Windows 11 and Android.

### Refined Windows 11 Desktop Experience
- **Apple-inspired native UI**: bundled **Inter v4.1**, collapsible sidebar (`240 px` ↔ `72 px` icon rail), cover-reactive OKLCH accents, and active magnification on navigation items and karaoke lyrics.
- **Floating Dynamic Island**: liquid-glass pill anchored at the top-center of your monitor that morphs smoothly across *Compact*, *Peek*, and *Expanded* states with animated waveform bars and pixel-accurate hit regions.
- **Native Windows 11 integration**: DWM Mica material, Windows SMTC media controls (lock screen & media keys), compact Apple-style system tray popup with auto-dismiss watchdog, `libmpv` WASAPI playback with **6-band ISO equalizer** & Sleep Timer, and single-instance deep-links (`musik://watch/...`).

### Native Android Client (`arm64-v8a`)
- **Shared Rust core via JNI (`libmusik_core.so`)**: 16 KB page-aligned native library with 2 Tokio workers + up to 16 idle-expiring blocking threads for resilient 4G/5G DNS, HTTP/1.1 + `TCP_USER_TIMEOUT` sockets, and automatic network-change socket & cache reset (`ConnectivityManager.NetworkCallback`).
- **Fast Media3/ExoPlayer playback**: `300 ms` start buffer (`bufferForPlaybackMs`), hardware audio offload, and 48 MB flash `SimpleCache` for instant replays.
- **Bento Library, Navigation & Dynamic Island**: pure Bento hub (*Favorites*, *Most Played*, *Recent*, *New Playlist*, *Downloaded*, plus local playlists), horizontal swipe-to-delete animations, scrolling marquee titles, dedicated bottom-bar **Settings** tab (with gear icon, audio quality, audio-only radio, sleep timer, global lyrics offset, cache clear, **Dynamic Island ON/OFF switch**, and **Import & Backup**), top-right **Musik Connect** shortcut with live status dot, automatic `EN`/`IT` localization, and a background **Dynamic Island** overlay (`SYSTEM_ALERT_WINDOW`) showing animated waves while playing and a clean Stop badge when paused.

### Multi-Provider Synchronized Karaoke Lyrics
- Automatically resolves line-synced lyrics across **YouTube Music (LyricFind / Musixmatch)**, **SimpMusic**, **BetterLyrics (Apple Music TTML)**, **LRCLIB**, and manual YouTube timed captions.
- Smooth active-line highlight with auto-centering, click/tap-to-seek, Focus Karaoke mode, retry on transient errors (`15 min` negative cache TTL), and live `±100 ms` timing offset calibration.

### Musik Connect — Zero-Cloud LAN Remote & 2-Way Handoff
- Built-in local HTTP + WebSocket server (`axum`) paired via an in-app **QR code** protected by a revocable 128-bit token — runs purely over local Wi-Fi with zero cloud relay.
- Works seamlessly from both the native **Android Connect** tab and an installable **PWA** on Chrome/Safari to control playback, volume, seek, search, queue, synced lyrics, PC library, equalizer, sleep timer, and two-way phone ↔ PC handoff (*Listen here* / *Send to PC*).

---

## Workspace Architecture

```text
Musik/
├── crates/                     # Cross-platform shared Rust engine
│   ├── core/                   # Domain models, QueueManager, OKLCH color & backdrop math, Command/UiPatch
│   ├── yt/                     # YouTube Music catalog, PO-aware 3-tier stream resolver, RangeProxy & Spotify/YT importer
│   ├── lyrics/                 # 5-provider synced/plain lyrics client & LRC/TTML/XML parsers
│   ├── store/                  # SQLite (WAL) library, multi-app backup importer (ZIP/SQLite/CSV/M3U/JSON) & LRU ImageCache
│   ├── connect/                # Musik Connect Axum HTTP/WS server, protocol v1, LAN discovery & QR renderer
│   └── android-ffi/            # Thin JNI bridge (libmusik_core.so, arm64-v8a, 16 KB aligned, 2-worker Tokio)
├── desktop/                    # Windows 11 native application
│   ├── app/                    # Musik binary (Slint UI, AppController, modular UiBridge)
│   ├── player/                 # Native libmpv FFI wrapper, state machine & 6-band lavfi EQ
│   └── win/                    # DWM Mica, Dynamic Island subclass, Tray popup watchdog, SMTC & memory trim
├── android/                    # Native Android app (Kotlin + Jetpack Compose + Media3/ExoPlayer + Musik Connect)
├── mobile-remote/              # Standalone Apple-style mobile PWA (HTML/CSS/JS + Web Manifest)
├── docs/screenshots/           # Desktop & Android UI screenshots used in documentation
├── assets/                     # Brand icons (.ico, .png, .rgba) and bundled Inter v4.1 fonts
├── scripts/                    # fetch-mpv.ps1, package.ps1, measure.ps1, build-android-rust.ps1, package-android.ps1
└── tests/smoke/                # Live YouTube Music & full-download RangeProxy smoke test suite
```

---

## Getting Started

### Prebuilt Binaries (Recommended)
Download the latest release directly from [**GitHub Releases**](https://github.com/oxiys/Musik/releases/latest):
- **Windows 11**: `Musik-Windows-x64.zip` (portable bundle containing `Musik.exe` + `libmpv-2.dll` — extract and run `Musik.exe`).
- **Android (`arm64-v8a`, Android 8.0+)**: `Musik-arm64.apk`.

### Build from Source

#### Prerequisites
- **Windows 11** (64-bit)
- **Rust toolchain** `1.89+` (pinned via `rust-toolchain.toml`, edition 2024)
- **PowerShell 7+** or Windows PowerShell 5.1
- *(For Android builds)* Android NDK + `aarch64-linux-android` Rust target + JDK 17+

#### 1. Fetch `libmpv-2.dll`
Downloads the verified `libmpv-2.dll` release into `vendor/mpv/` with SHA-256 verification:
```powershell
.\scripts\fetch-mpv.ps1
```

#### 2. Run Desktop in Development
```powershell
cargo run -p glassmusic
```

#### 3. Build Desktop Release Bundle or Per-User Install
Builds an LTO-optimized release binary (`dist\Musik\Musik.exe`) alongside `libmpv-2.dll`:
```powershell
# Portable bundle -> dist\Musik\Musik.exe
.\scripts\package.ps1

# Install for current user (%LocalAppData%\Programs\Musik) + Start Menu shortcut
.\scripts\package.ps1 -Install
```

#### 4. Build Android App (`arm64-v8a` APK)
Compiles `libmusik_core.so` (16 KB page-aligned) and builds the standalone Compose + Media3 APK (`dist\Musik-Android\Musik-arm64.apk`):
```powershell
# Build release APK -> dist\Musik-Android\Musik-arm64.apk
.\scripts\package-android.ps1 -Release

# Build and install directly onto a USB-connected Android phone via adb
.\scripts\package-android.ps1 -Release -Install
```

#### 5. Format, Lint, Test & Benchmark
```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Live YouTube Music + full RangeProxy download smoke test
cargo test -p glassmusic-smoke --features smoke smoke_download_prefer_mp4_via_proxy -- --nocapture

# Automated 12-second Desktop RAM/CPU benchmark
.\scripts\measure.ps1 -DurationSeconds 12 -Renderer software
```

---

## Using Musik Connect

1. Open **Impostazioni → Musik Connect** inside Musik on Windows.
2. Ensure your smartphone is on the **same Wi-Fi network** as your PC.
3. Scan the **QR code** using the **Connect** tab inside Musik for Android (or your phone camera for the browser PWA).
4. Optional: in Chrome on Android or Safari on iOS, choose **"Add to Home Screen"** to run the mobile web remote fullscreen.
5. Click **Rigenera QR** at any time to rotate the 128-bit pairing token and revoke all previous sessions.

---

## Keyboard Shortcuts (Desktop)

| Shortcut | Action |
| :--- | :--- |
| `Space` | Play / Pause |
| `←` / `→` | Seek `-5s` / `+5s` |
| `Ctrl + ←` / `Ctrl + →` | Previous / Next track |
| `Ctrl + ↑` / `Ctrl + ↓` | Volume `+5%` / `-5%` |
| `Ctrl + F` | Focus search bar (`Tab` / `→` accepts inline ghost completion) |
| `Ctrl + B` | Collapse / Expand sidebar |
| `Ctrl + M` | Toggle Dynamic Island mini-player |
| `Alt + ←` / `Alt + →` | Navigate Back / Forward |
| `Q` / `L` | Toggle Queue / Synced Lyrics side panel |
| `F` | Toggle Focus Karaoke mode |
| `H` | Like / Unlike current track |
| `E` | Open Audio EQ & Sleep Timer sheet |
| `?` or `F1` | Open Shortcuts overlay |
| `Esc` | Close active dialog / Exit Focus mode |

---

## Local Data & Privacy

Musik does **not** require a Google/YouTube account, collects zero telemetry, and keeps all user data strictly on-device:
- **Windows 11** (`%LocalAppData%\GlassMusic`, preserved for seamless library upgrades):
  - `data\glassmusic.db` — SQLite WAL database (liked songs, playlists, play history, search history, saved collections, settings) with one-click JSON export/import.
  - `cache\img\` — Compressed artwork disk cache (`200 MB` LRU cap).
  - `logs\` — Rolling diagnostic logs.
- **Android** (`com.musik.app` private app storage):
  - `files/data/musik.db` — SQLite WAL library & caches.
  - `cache/audio_disk_cache/` — `48 MB` flash LRU audio cache.
  - Offline downloads saved to public `Music/Musik` (`MediaStore`) or your chosen SAF folder.

---

## License

Distributed under the **GNU General Public License v3.0 (`GPL-3.0-only`)**. See [LICENSE](LICENSE) for details.
