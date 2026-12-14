<div align="center">

<img src="assets/musik-logo.png" alt="Musik Logo" width="112" height="112" />

# Musik

**Ultra-lightweight, native, anonymous YouTube Music client for Windows 11 and Android — engineered in Rust, Slint (Zen UI), Jetpack Compose, `libmpv`, and in-process ARM64 NEON FFmpeg.**

*Zero Electron · Zero Chromium WebView · Zero Google account · Zero telemetry*

[![Latest Release](https://img.shields.io/github/v/release/oxiys/Musik?style=flat-square&color=fa2d48&label=Release)](https://github.com/oxiys/Musik/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-1.89%2B-orange?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Audio Engine](https://img.shields.io/badge/Audio-libmpv%20%2B%20FFmpeg%20NEON-fa2d48?style=flat-square)](#verified-performance-benchmarks)
[![Footprint](https://img.shields.io/badge/Footprint-60%20MB%20Win%20%C2%B7%2091%20MB%20Android-1f883d?style=flat-square)](#verified-performance-benchmarks)
[![Platform](https://img.shields.io/badge/Platform-Windows%2011%20%7C%20Android%208%2B-0078d4?style=flat-square)](https://github.com/oxiys/Musik/releases/latest)
[![License: GPL-3.0](https://img.shields.io/badge/License-GPL--3.0--only-crimson?style=flat-square)](LICENSE)

[**Download Latest Release**](https://github.com/oxiys/Musik/releases/latest) · [**Benchmarks**](#verified-performance-benchmarks) · [**Platform Overview**](#platform-overview) · [**Key Features**](#key-features) · [**Architecture**](#workspace-architecture) · [**Build from Source**](#getting-started)

</div>

---

## Verified Performance Benchmarks

Musik is architected from the ground up to deliver native speed with minimal RAM, CPU, and battery drain across both mobile and desktop.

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

### Windows 11 Desktop (`Musik.exe`, Zen UI Release LTO)

| Scenario | Task Manager RAM (`Private WS`) | Private Commit | CPU Usage | Notes |
| :--- | :---: | :---: | :---: | :--- |
| **Cold Boot to First Window Paint** | **`26.4 MB`** | — | — | `206 ms` cold start (`Musik.exe` Zen UI) |
| **Home (Idle, loaded artwork & queue)** | **`52 – 71 MB`** | `70 – 89 MB` | **`0.00%`** | Slint software renderer + `mpv_wakeup` deep idle sleep (`0` wakeups/s) |
| **Active Streaming + Synced Lyrics** | **`60.3 MB`** | `77.4 MB` | **`0.44%`** | In-process `libmpv` FFmpeg WASAPI (`ad-lavc-threads=1`, `4 MiB` demuxer) |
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

#### 2. Windows 11 — Live Launch (`v0.1.11` Zen UI) & `measure.ps1`
```text
INFO glassmusic_player: Dedicated libmpv (in-process FFmpeg WASAPI) thread initialized
INFO glassmusic: Musik window ready cold_start_ms=206 ram_private_mb="26.4"
LIVE [Zen UI Idle + Restored Queue]: PrivateWS=71.4 MB | PrivateCommit=89.4 MB | IdleCPU=0.00%
LIVE [Playback + Synced Lyrics]:     PrivateWS=60.3 MB | PrivateCommit=77.4 MB | CPU=0.44%

[software] Avg Private RAM: 87.4 MB | Peak Private RAM: 87.9 MB | Avg CPU: 0.76%
```

#### 3. Live Stream & Full-File Download Smoke Test (`cargo test -p glassmusic-smoke --features smoke`)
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
- **In-process native audio on both platforms**: `FfmpegAudioRenderer` (ARM64 NEON) inside a pure-audio `RenderersFactory` on Android (zero `MediaCodec` Binder IPC) and audio-only `libmpv` FFmpeg WASAPI (`ad-lavc-threads=1`, `mpv_wakeup` deep idle sleep, `4 MiB` demuxer) on Windows.
- **Zero browser or WebView runtimes**: Native Slint software rendering on Windows (no Chromium / GPU compositor) and pure Kotlin + Jetpack Compose on Android (no `:potoken` process, no Chromium WebView sandbox).
- **Zero idle background drain**: Android `MusikPlaybackService` automatically stops `5 s` after emptying or `60 s` after pause so Android's App Freezer freezes the process cleanly overnight; Windows puts the audio thread to sleep via `mpv_wakeup` (`0.00%` idle CPU) and trims working sets after 30 s in tray.
- **Strictly bounded caches**: `6 MB` RAM LRU artwork cache on Desktop (`200 MB` SSD cache), `8 MB` `RGB_565` Coil cache + `48 MB` flash `SimpleCache` on Android, `2 MB` SQLite WAL page cache, and at most two `512 KiB` Chunk-0 warm-up buffers freed immediately once streamed.

---

## Platform Overview

Both platforms share the exact same cross-platform **Rust core (`crates/*`)** — YouTube Music extraction, local `RangeProxy`, 5-provider synced lyrics, SQLite WAL library, universal playlist importer, and **Musik Connect** LAN handoff — paired with deeply native UIs:

| Capability | Windows 11 Desktop (`Musik.exe`) | Native Android (`com.musik.app`, `arm64-v8a`) |
| :--- | :--- | :--- |
| **UI Architecture** | **Slint 1.19 Zen UI** — frameless 2-state sidebar (`68 px` icon rail ↔ `238 px` expanded), floating canvas, Split View Lyrics/Queue, centered floating player capsule, OKLCH cover backdrop, bundled Inter v4.1 | **Kotlin + Jetpack Compose** — Bento Library, cover-reactive Now Playing, gesture swipe-to-skip, floating track action sheet, auto-localized `EN` / `IT` |
| **Audio Engine** | In-process **`libmpv` FFmpeg WASAPI** (`ad-lavc-threads=1`, `mpv_wakeup` deep sleep, 6-band ISO EQ, ReplayGain) | **Media3/ExoPlayer + In-process ARM64 NEON FFmpeg** (`FfmpegAudioRenderer` + pure-audio `RenderersFactory`, 48 MB flash `SimpleCache`) |
| **Dynamic Island** | Top-center liquid-glass pill (*Compact*, *Peek*, *Expanded*), live waveform while playing, clean Stop badge when paused, Settings toggle & `Ctrl+M` | Status-bar safe **Liquid Drop** overlay (`SYSTEM_ALERT_WINDOW`), live waveform while playing, clean Stop badge when paused, ON/OFF switch in Settings |
| **Library & Playlists** | Real cover thumbnails in Zen sidebar & picker, multi-select playlist picker modal with inline creation, SQLite WAL, universal importer | Auto-generated covers & **2×2 mosaic artwork**, long-press floating `TrackActionSheet`, multi-select playlist picker, resumable offline `.m4a` downloads |
| **Home Personalization** | Zero-overhead on-device SQLite taste profiler (*Top Artists*, *Most Played*, cached *Picked for You*) | Zero-overhead on-device SQLite taste profiler (*Quick Picks*, *Top Artists*, *Heavy Rotation*, cached *Picked for You*) |
| **App Updates** | Silent lazy 30-day GitHub Releases checker + manual check in Settings, changelog dialog, one-click `Musik-Windows-x64.zip` download & auto-restart | Silent lazy 30-day GitHub Releases checker + manual check in Settings, changelog sheet, one-tap `Musik-arm64.apk` install via `FileProvider` |
| **System Integration** | DWM Mica, Windows SMTC media keys & lock screen, custom system tray popup, `musik://` deep-links, **Musik Connect** LAN server | MediaSession controls, automatic FGS idle shutdown for App Freezer, `ConnectivityManager` network reset, **Musik Connect** QR client |

---

## Key Features

### Windows 11 Desktop — Zen UI Edition
- **Minimal Zen Browser-inspired workspace**: frameless 2-state sidebar (`68 px` compressed Icon Rail with smooth mouse-wheel playlist scrolling ↔ `238 px` expanded sidebar), a single symmetrical bottom-left Settings tile with live Connect/Update status indicator (zero bottom-corner clutter), floating rounded main canvas, side-by-side Split View for Lyrics/Queue, and a centered floating player capsule.
- **Tactile playlist management**: real playlist cover thumbnails directly in the compressed rail and expanded sidebar, plus a floating **Multi-Select Playlist Picker** (`Aggiungi a playlist…`) with checkboxes and inline playlist creation.
- **Native Windows 11 polish**: DWM Mica material, cover-reactive OKLCH ambient glow, Windows SMTC media keys, custom Apple-style system tray popup with auto-dismiss watchdog, morphing **Dynamic Island** with Stop badge in pause, **6-band ISO equalizer**, Sleep Timer, and single-instance `musik://watch/...` deep-links.
- **Silent in-app GitHub Releases updater**: checks once every 30 days on launch (plus manual *"Verifica aggiornamenti"* in Settings) with zero resident background tasks, displaying release notes and applying `Musik-Windows-x64.zip` automatically.

### Native Android Client (`arm64-v8a`)
- **In-process FFmpeg NEON engine + Rust JNI (`libmusik_core.so`)**: 16 KB page-aligned native library with 2 Tokio workers, HTTP/1.1 + `TCP_USER_TIMEOUT` sockets, automatic network-change socket & cache reset, `300 ms` start buffer, and 48 MB flash `SimpleCache`.
- **Gesture-first playback & Bento Library**: swipe left/right on the mini-player pill or full-screen artwork to skip tracks, tap the artist name in Now Playing for their full discography, long-press any track (or tap `⋮`) for the floating `TrackActionSheet` & multi-select playlist picker, and browse playlists with single or **2×2 mosaic covers**.
- **Resumable offline downloads**: streams `.m4a` tracks via `Range: bytes=<offset>-` resumption (up to 6 retries + instant stream refresh on `HTTP 502` or format changes) to `Music/Musik` (`MediaStore`) or any user-selected SAF folder, with automatic offline playback.
- **Status-bar safe Liquid Drop Dynamic Island & in-app APK updater**: clean Dynamic Island overlay (ON/OFF in Settings) and silent 30-day GitHub Releases checker with one-tap `FileProvider` installation.

### Shared Cross-Platform Rust Engine
- **Instant-start anonymous streaming**: 3-tier RustyPipe (`L1`/`L2`) + optional `yt-dlp` (`L3`) pipeline behind an embedded loopback `RangeProxy` with **Single-RTT PO-token detection** (16 KiB probe + 15-minute backoff auto-reset on network switch) and **512 KiB Chunk-0 warm-up** + lookahead prefetch.
- **Zero-overhead local Home personalization**: computes *Top Artists* and *Most Played* strictly in memory from local SQLite history (`< 0.2 ms`, zero network, zero cloud profiling) plus at most 1 cached radio RPC (30-min TTL) for *Picked for You*.
- **Unified Live Search Assist**: 120 ms debounced suggestions with continuous inline ghost completion (`Tab` / `→` on Desktop, arrow chip on Android), 260 ms live results, removable search history chips, filter pills, and `Top Result` cards.
- **Universal Library Import & Portable Backup**: auto-detects **SimpMusic** (`.backup` ZIP / SQLite), **Metrolist / InnerTune / OuterTune** (`.backup` ZIP / `song.db`), **RiMusic / ViMusic / Kreate** (`.db`), **Spotify** public URLs / Exportify CSV / Privacy JSON (zero login), **YouTube Music** playlist URLs, **`.m3u` / `.m3u8`**, and portable **Musik `.json`** backups.
- **5-Provider Synchronized Karaoke Lyrics**: resolves line-synced lyrics across **YouTube Music (LyricFind / Musixmatch)**, **SimpMusic**, **BetterLyrics (Apple Music TTML)**, **LRCLIB**, and timed captions with click/tap-to-seek, Focus Karaoke mode, and live `±100 ms` timing calibration.
- **Musik Connect — Zero-Cloud LAN Remote & 2-Way Handoff**: local `axum` HTTP + WebSocket server paired via revocable 128-bit **QR code** over local Wi-Fi — control playback, volume, search, queue, synced lyrics, PC library, EQ, sleep timer, and two-way phone ↔ PC handoff from both the Android **Connect** tab and an installable browser **PWA**.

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
├── desktop/                    # Windows 11 native application (Zen UI)
│   ├── app/                    # Musik binary (Slint Zen UI, AppController, modular UiBridge, GitHub updater)
│   ├── player/                 # Native libmpv FFI wrapper (in-process FFmpeg WASAPI, mpv_wakeup, 6-band lavfi EQ)
│   └── win/                    # DWM Mica, Dynamic Island subclass, Tray popup watchdog, SMTC & memory trim
├── android/                    # Native Android app (Kotlin + Jetpack Compose + Media3 + FFmpeg NEON + Musik Connect)
├── mobile-remote/              # Standalone Apple-style mobile PWA (HTML/CSS/JS + Web Manifest)
├── docs/benchmarks/            # Dark & light vector SVG benchmark charts rendered in README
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
- **Rust toolchain** `1.89+` (edition 2024, MSVC or MinGW-w64 GNU)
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
| `Ctrl + B` | Expand / Collapse Zen sidebar |
| `Ctrl + M` | Toggle Dynamic Island mini-player |
| `Alt + ←` / `Alt + →` | Navigate Back / Forward |
| `Q` / `L` | Toggle Split View Queue / Synced Lyrics pane |
| `F` | Toggle Focus Karaoke mode |
| `H` | Like / Unlike current track |
| `E` | Open Audio EQ & Sleep Timer popover |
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
