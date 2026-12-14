<div align="center">

<img src="assets/musik-logo.png" alt="Musik Logo" width="112" height="112" />

# Musik

**Ultra-lightweight, native, anonymous YouTube Music client for Windows 11 and Android — engineered in Rust, Slint, Jetpack Compose, and in-process ARM64 NEON FFmpeg.**

*Zero Electron · Zero Chromium WebView · Zero Google account · Zero telemetry*

[![Latest Release](https://img.shields.io/github/v/release/oxiys/Musik?style=flat-square&color=fa2d48&label=Release)](https://github.com/oxiys/Musik/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-1.89%2B-orange?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Audio Engine](https://img.shields.io/badge/Audio-libmpv%20%2B%20FFmpeg%20NEON-fa2d48?style=flat-square)](#verified-performance-benchmarks)
[![Footprint](https://img.shields.io/badge/Footprint-60%20MB%20Win%20%C2%B7%2091%20MB%20Android-1f883d?style=flat-square)](#verified-performance-benchmarks)
[![Platform](https://img.shields.io/badge/Platform-Windows%2011%20%7C%20Android%208%2B-0078d4?style=flat-square)](https://github.com/oxiys/Musik/releases/latest)
[![License: GPL-3.0](https://img.shields.io/badge/License-GPL--3.0--only-crimson?style=flat-square)](LICENSE)

[**Download Latest Release**](https://github.com/oxiys/Musik/releases/latest) · [**Benchmarks**](#verified-performance-benchmarks) · [**Screenshots**](#screenshots) · [**Key Features**](#key-features) · [**Architecture**](#workspace-architecture) · [**Build from Source**](#getting-started)

</div>

---

## Verified Performance Benchmarks

Musik is built from the ground up to deliver native speed with minimal RAM, CPU, and battery drain across both mobile and desktop.

<table align="center">
  <tr>
    <td align="center" width="25%">
      <h3><code>7.3×</code></h3>
      <sub><b>Lower software power drain</b><br/>than Spotify (<code>4.0×</code> vs Metrolist)</sub>
    </td>
    <td align="center" width="25%">
      <h3><code>3.7×</code></h3>
      <sub><b>Less Android BG RAM</b><br/><code>91.6 MB</code> vs <code>342.5 MB</code> Spotify</sub>
    </td>
    <td align="center" width="25%">
      <h3><code>60.3 MB</code></h3>
      <sub><b>Windows 11 streaming RAM</b><br/><code>7–15×</code> lighter than Electron apps</sub>
    </td>
    <td align="center" width="25%">
      <h3><code>0 ms</code></h3>
      <sub><b>Idle background service leak</b><br/>Auto-stops FGS; rivals stay stuck</sub>
    </td>
  </tr>
</table>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/benchmarks/android-benchmark-dark.svg" />
    <source media="(prefers-color-scheme: light)" srcset="docs/benchmarks/android-benchmark-light.svg" />
    <img src="docs/benchmarks/android-benchmark-dark.svg" alt="Musik vs Metrolist vs Spotify Android Performance Benchmark on Google Pixel 10 Pro" width="100%" />
  </picture>
</p>

### Android Head-to-Head — Google Pixel 10 Pro (`Tensor G5`, Android 16)

Isolated back-to-back runs (`am force-stop`, `dumpsys batterystats --reset`, simulated battery discharge via `dumpsys battery unplug`) with **identical ~66.5 s of verified continuous audio playback** per app (`Musik: 66.8 s`, `Metrolist: 66.1 s`, `Spotify: 67.2 s`), followed by a 70 s paused background lifecycle check.

| Metric | **Musik (`v0.1.11` · FFmpeg NEON)** | Metrolist (`v14.1.0`) | Spotify (`9.2.8.2987`) | Musik Advantage |
| :--- | :---: | :---: | :---: | :--- |
| **APK Size** | `15.06 MB` | **`13.36 MB`** | `134.68 MB` | **8.9× lighter** than Spotify *(+1.7 MB vs Metrolist for bundled NEON FFmpeg)* |
| **Cold Start (`TotalTime`)** | **`168 ms`** | `380 ms` | `269 ms` | **2.3× faster** than Metrolist · **1.6× faster** than Spotify |
| **RAM — Home Idle (`Total PSS`)** | **`131.1 MB`** *(Dalvik 6.8 MB)* | `171.8 MB` *(Dalvik 23.8 MB)* | `393.8 MB` *(Dalvik 69.2 MB)* | **−23.7%** vs Metrolist · **3.0× less** than Spotify |
| **RAM — Foreground Playing (`Total PSS`)** | **`150.5 MB`** *(1 proc)* | `290.6 MB` *(2 procs)* | `426.7 MB` *(1 proc)* | **1.9× less** than Metrolist · **2.8× less** than Spotify |
| **RAM — Background Playing (`Total PSS`)** | **`91.6 MB`** *(Dalvik 13.5 MB)* | `182.4 MB` *(Dalvik 54.7 MB)* | `342.5 MB` *(Dalvik 71.4 MB)* | **2.0× less** than Metrolist · **3.7× less** than Spotify |
| **RAM — Paused +70s (`Total PSS`)** | **`83.4 MB`** | `156.0 MB` | `332.9 MB` | **1.9× less** than Metrolist · **4.0× less** than Spotify |
| **Foreground Playing CPU (25 s window)** | **`3,250 ms`** *(12.7% of 1 core)* | `9,350 ms` *(36.6%)* | `14,410 ms` *(56.5%)* | **2.9× less** than Metrolist · **4.4× less** than Spotify |
| **Background Playing CPU (25 s continuous)** | **`2,510 ms`** *(9.8% of 1 core)* | `2,890 ms` *(11.3%)* | `3,080 ms` *(12.1%)* | **−13.1%** vs Metrolist · **−18.5%** vs Spotify |
| **Total Session CPU (`batterystats`)** | **`10.9 s`** (`0.144 mAh`) | `36.8 s` (`0.562 mAh`) | `50.9 s` (`0.833 mAh`) | **3.9× less CPU energy** vs Metrolist · **5.8× less** vs Spotify |
| **Session Non-Screen Battery¹** | **`0.615 mAh`** | `1.063 mAh` | `1.558 mAh` | **−42.1%** vs Metrolist · **−60.5%** vs Spotify |
| **App Software Power Overhead²** | **`0.150 mAh`** | `0.604 mAh` | `1.092 mAh` | **4.0× lower** than Metrolist · **7.3× lower** than Spotify |
| **Full Wi-Fi Wake Lock Held** | **`0 ms`** | `35.7 s` *(22.3% of session)* | `0 ms` | Zero high-power Wi-Fi wake locks |
| **Service State at Paused +70s** | **Stopped (`FGS=False`)** | **Stuck (`FGS=True`)** | **Stuck (`FGS=True`)** | Only Musik enters `Cached` (`16 s` vs `32 ms` / `31 ms`) |
| **Hidden Processes & Bloat** | **1 proc · 0 WebView · 0 sensors** | **3 procs** (`:potoken` + WebView) | **2 procs** (WebView) · **2 sensors** · **`9.4 s` video ad** | Zero hidden telemetry or browser processes |

> [!TIP]
> **In-Process ARM64 NEON FFmpeg Optimization:** Replacing default out-of-process Android `MediaCodec` Binder IPC (`media.swcodec`) with an in-process native `FfmpegAudioRenderer` and a pure-audio `RenderersFactory` slashed Musik's background playback CPU by **−67.7%** (`7,780 ms → 2,510 ms`) and foreground CPU by **−56.6%** (`7,480 ms → 3,250 ms`) — outperforming both Metrolist (`2,890 ms`, even excluding Metrolist's external `media.swcodec` CPU) and Spotify's native C++ engine (`3,080 ms`). See the full engineering report in **[`BENCHMARK.md`](BENCHMARK.md)**.

<sub>¹ <b>Non-Screen Battery</b> = <code>CPU + Audio + Wi-Fi + Video + Sensors</code> (excludes OLED screen attribution so all three runs are strictly apples-to-apples; hardware audio DAC draw was identical at <code>0.459–0.466 mAh</code> across all three apps).<br/>
² <b>App Software Power Overhead</b> = <code>CPU + Wi-Fi + Video + Sensors</code> (isolates controllable app energy by removing both OLED display and hardware audio DAC). 75% of Musik's non-screen energy goes strictly to the phone's audio hardware.</sub>

---

### Windows 11 Desktop (`Musik.exe`, 33.25 MB LTO Release)

| Scenario | Task Manager RAM (`Private WS`) | Private Commit | CPU Usage | Notes |
| :--- | :---: | :---: | :---: | :--- |
| **Home (Idle, loaded artwork)** | **`52.4 MB`** | `70.3 MB` | **`0.00%`** | Slint software renderer, `6 MB` RAM LRU artwork cap |
| **Active Streaming + Synced Lyrics** | **`60.3 MB`** | `77.4 MB` | **`0.44%`** | `libmpv` WASAPI (`4 MiB` audio-only demuxer) |
| **12 s Cold-Start (`measure.ps1`)** | — | **`87.4 MB` avg** (`87.9 MB` peak) | **`0.76%` avg** (`0.0%` after 1.1 s) | Automated cold boot to steady state |
| **Minimized to System Tray** | **`75.2 MB`** | `77.8 MB` | **`0.00%`** | Auto-trimmed after 30 s (`K32EmptyWorkingSet` + `PRAGMA shrink_memory`) |
| *Typical Electron / Chromium Player* | *450 – 900 MB* | *500 – 1,000+ MB* | *1 – 5%* | *Multi-process browser engine & GPU compositor overhead* |

<details>
<summary><b>Raw Benchmark Outputs, Methodology & Verification Logs (click to expand)</b></summary>

#### 1. Android (Pixel 10 Pro) — `dumpsys batterystats` Power Breakdown (Identical ~66.5 s Audio Sessions)
```text
Musik (FFmpeg NEON) — UID u0a416:
  non-screen=0.615 mAh  | cpu=0.144 mAh (u=8s 822ms s=2s 109ms) | audio=0.464 mAh (1m 6s 789ms) | wifi=0.00642 mAh
  Full Wifi Lock: 0ms   | Paused +70s: ActiveSvc=False, FGS=False, Cached=16.0s | Procs: 1 (no WebView)

Metrolist v14.1.0 — UID u0a418:
  total=1.81 mAh (non-screen=1.063 mAh) | cpu=0.562 mAh (u=27s 63ms s=9s 694ms) | audio=0.459 mAh (1m 6s 73ms) | wifi=0.0424 mAh
  Full Wifi Lock: 35s 730ms (22.3%) | Paused +70s: ActiveSvc=True, FGS=True (MusicService), Cached=32ms | Procs: 3 (+:potoken + Chromium WebView)

Spotify 9.2.8.2987 — UID u0a415:
  total=2.31 mAh (non-screen=1.558 mAh) | cpu=0.833 mAh (u=36s 866ms s=14s 58ms) | audio=0.466 mAh (1m 7s 172ms) | video=0.195 mAh (9.4s) | wifi=0.0644 mAh
  Sensors: 2 active (2m 39s) | Paused +70s: ActiveSvc=True, FGS=True (ForegroundKeeperService), Cached=31ms | Procs: 2 (+ Chromium WebView)
```

#### 2. Windows 11 — Official `.\scripts\measure.ps1 -DurationSeconds 12 -Renderer software`
```text
[software] Avg Private RAM: 87.4 MB | Peak Private RAM: 87.9 MB | Avg CPU: 0.76%
"ElapsedSec","Renderer","PrivateMB","WorkingMB","CpuPercent","Threads"
"1.1","software","87.92","122.12","8.24","291"
"2.3","software","87.92","122.24","0","291"
"5.3","software","87.92","122.24","0","291"
"10.3","software","84.85","120.6","0","239"
"11.3","software","84.85","120.6","0.1","239"
```

#### 3. Windows 11 — Live Performance Counters (`\Process(Musik)\Working Set - Private`)
```text
METRIC [Desktop Home (Idle)]:       PrivateWS=52.4 MB | CommitPrivate=70.3 MB | TotalWS=108.2 MB | CPU=0.00%
METRIC [Desktop Playback + Lyrics]: PrivateWS=60.3 MB | CommitPrivate=77.4 MB | TotalWS=122.0 MB | CPU=0.44%
METRIC [System Tray (Idle)]:        PrivateWS=75.2 MB | CommitPrivate=77.8 MB | TotalWS=291.2 MB | CPU=0.00%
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

Read the complete benchmark report and before/after decoder analysis in **[`BENCHMARK.md`](BENCHMARK.md)**.

</details>

### How Musik Achieves This Footprint
- **In-process native audio pipeline**: `FfmpegAudioRenderer` (ARM64 NEON) inside a pure-audio `RenderersFactory` on Android (zero `MediaCodec` Binder IPC overhead, zero video/subtitle renderers) and audio-only `libmpv` WASAPI (`4 MiB` demuxer) on Windows.
- **Zero browser or WebView runtimes**: Native Slint software rendering on Windows (no Chromium / GPU compositor overhead) and pure Kotlin + Jetpack Compose on Android (no `:potoken` helper process, no Chromium WebView sandbox).
- **Automatic background service shutdown**: `MusikPlaybackService` automatically stops itself `5 s` after becoming empty or `60 s` after pause in background, allowing Android's App Freezer to freeze the process overnight with zero phantom wakeups (while instant resume stays zero-latency).
- **Strictly bounded caches & zero idle polling**: `6 MB` RAM LRU artwork cache on Desktop (`200 MB` SSD cache), `8 MB` `RGB_565` Coil cache + `48 MB` flash `SimpleCache` on Android, `2 MB` SQLite page cache, no 250 ms polling loops when backgrounded, and off-path Scudo `M_PURGE` / Windows tray working-set trims.

---

## Overview

**Musik** pairs a shared cross-platform **Rust** engine (`crates/*`) with deeply native interfaces on both platforms: YouTube Music catalog & instant-start stream resolver, local chunked `RangeProxy` with Chunk-0 warm-up, 5-provider synchronized karaoke lyrics, SQLite WAL library, universal playlist importer, and **Musik Connect** LAN handoff.

- **Windows 11 Desktop (`Musik.exe`)**: Native **Slint** UI inspired by Apple Music / macOS Sequoia (bundled **Inter v4.1**, DWM Mica, OKLCH cover-reactive accents, morphing **Dynamic Island**, system tray popup, SMTC media keys, `libmpv` WASAPI playback + 6-band ISO EQ).
- **Native Android (`com.musik.app`, `arm64-v8a`)**: **Kotlin + Jetpack Compose + Media3 + FFmpeg NEON** backed by `libmusik_core.so` via JNI, with Bento Library, floating track action sheet, playlist mosaic artwork, on-device Home personalization, 48 MB flash audio cache, resumable offline downloads, Liquid Drop **Dynamic Island**, silent in-app GitHub Releases updater, and QR-paired **Musik Connect**.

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
| <sub>Personalized local Home, Charts, Top Artists, New Releases, and auto-localized `EN` / `IT` UI.</sub> | <sub>Inline ghost completion, suggestion chips, Top Result card, and instant tracks.</sub> | <sub>Cover-reactive dynamic backdrop, artist navigation, codec badge, offline download, lyrics & queue tabs.</sub> |

---

## Key Features

### Instant-Start Streaming & Resilient Offline Downloads
- **Zero-account anonymous extraction** via a 3-tier pipeline: RustyPipe (`L1`/`L2`) with optional `yt-dlp` (`L3`) fallback on Desktop and an embedded loopback `RangeProxy`.
- **Single-RTT PO-token detection & fast backoff**: verifies full-track access in **1 single 16 KiB probe** past the ~1 MiB cutoff (`max(75%, 1 MiB)`), activating a 15-minute backoff (auto-reset on network switch) to route directly to progressive `DesktopMusic` streams in `~340–440 ms`.
- **Streaming Chunk-0 warm-up & lookahead prefetch**: `RangeProxy` fetches the first 512 KiB concurrently on both Desktop and Android, paired with 2-stage zero-waste Next prefetch on Android (URL at 5 s, Chunk-0 warm-up 15 s before EOF) and 20 s lookahead warm-up on Desktop.
- **Resumable offline downloads (Android)**: streams `.m4a` tracks via `Range: bytes=<offset>-` resumption (up to 6 retries + instant stream refresh on `HTTP 502` or format changes) to `Music/Musik` (`MediaStore`) or any user-selected SAF directory, with automatic offline playback when present.

### Native Android Client (`arm64-v8a`)
- **In-process FFmpeg NEON audio engine + shared Rust JNI core (`libmusik_core.so`)**: 16 KB page-aligned native library with 2 Tokio workers, HTTP/1.1 + `TCP_USER_TIMEOUT` sockets, automatic network-change reset, `300 ms` start buffer, and 48 MB flash `SimpleCache`.
- **Tactile Playback & Playlist Management**:
  - **Floating Track Action Sheet**: long-press any track (or tap `⋮`) across Home, Search, Library, Artist, Album, Playlist, and Now Playing for instant *Add to Playlist*, *Play Next*, *Add to Queue*, *Like*, *Download*, *Go to Artist*, and *Share*.
  - **Multi-Select Playlist Picker & Mosaic Covers**: add or remove a track across multiple playlists in one tap (with inline playlist creation) and browse playlists with auto-generated single covers or **2×2 mosaic artwork**.
  - **Gesture-First Now Playing**: swipe left/right on the mini-player pill or full-screen artwork to skip tracks, tap the artist name in Now Playing to open their full discography page, and enjoy cover-reactive dynamic backgrounds.
  - **Zero-Overhead Local Home Personalization**: tailors your Home recommendations strictly from your on-device SQLite listening history with zero cloud profiling and zero extra battery cost.
- **Status-Bar Safe Liquid Drop Dynamic Island**: optional background Dynamic Island overlay (`SYSTEM_ALERT_WINDOW`, toggleable ON/OFF in Settings) cleanly tucked away from notification icons and signal indicators, displaying live waveform bars while playing and a clean Stop badge when paused.
- **Silent In-App GitHub Releases Updater**: lazy 30-day check on app launch (plus manual *"Check for updates"* in Settings) with **zero background services or WorkManager jobs**, showing the release changelog and installing the new APK in one tap via `FileProvider`.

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
├── android/                    # Native Android app (Kotlin + Jetpack Compose + Media3 + FFmpeg NEON + Musik Connect)
├── mobile-remote/              # Standalone Apple-style mobile PWA (HTML/CSS/JS + Web Manifest)
├── docs/
│   ├── benchmarks/             # Dark & light vector SVG benchmark charts rendered in README
│   └── screenshots/            # Desktop & Android UI screenshots used in documentation
├── assets/                     # Brand icons (.ico, .png, .rgba) and bundled Inter v4.1 fonts
├── scripts/                    # fetch-mpv.ps1, package.ps1, measure.ps1, build-android-rust.ps1, package-android.ps1
├── tests/smoke/                # Live YouTube Music & full-download RangeProxy smoke test suite
└── BENCHMARK.md                # Full Pixel 10 Pro benchmark methodology, raw breakdowns & decoder analysis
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
Compiles `libmusik_core.so` (16 KB page-aligned) and builds the standalone Compose + Media3 + FFmpeg NEON APK (`dist\Musik-Android\Musik-arm64.apk`):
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
