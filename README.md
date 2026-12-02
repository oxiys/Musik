<div align="center">

<img src="assets/musik-logo.png" alt="Musik Logo" width="124" height="124" />

# Musik

**A lightweight, native, anonymous YouTube Music client for Windows 11 and Android — with a floating Dynamic Island, offline downloads, and Wi-Fi remote control.**

[![Rust](https://img.shields.io/badge/Rust-1.89%2B-orange?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![UI](https://img.shields.io/badge/UI-Slint%201.19%20%2B%20Compose-2b74ff?style=flat-square)](https://slint.dev/)
[![Audio](https://img.shields.io/badge/Audio-libmpv%20%2B%20Media3-fa2d48?style=flat-square)](https://mpv.io/)
[![Platform](https://img.shields.io/badge/Platform-Windows%2011%20%7C%20Android%208%2B-0078d4?style=flat-square)](#)
[![License: GPL-3.0](https://img.shields.io/badge/License-GPL--3.0--only-crimson?style=flat-square)](LICENSE)

</div>

---

## Overview

**Musik** is a fast, privacy-first desktop client for YouTube Music built from the ground up in **Rust** and **Slint** — no Electron, no Chromium, no Google login required.

It blends an **Apple Music / macOS Sequoia-inspired interface** (bundled **Inter** typography, DWM Mica material, OKLCH cover-reactive accents, and MP3-style active magnification in the sidebar and karaoke lyrics) with native **libmpv** WASAPI playback on Windows, a native **Kotlin + Jetpack Compose + Media3** Android app powered by the exact same Rust engine (`libmusik_core.so`), a local **SQLite** library, a morphing **Dynamic Island** mini-player, and **Musik Connect** — a zero-cloud LAN remote & handoff companion.

---

## Key Features

### Native Audio & 3-Tier Stream Extraction
- **Zero-account anonymous streaming** via a 3-tier resilient pipeline: RustyPipe (`L1` / `L2`) with optional `yt-dlp` (`L3`) fallback and an internal HTTP Range proxy for gapless, seek-instant playback.
- **Native `libmpv` WASAPI backend** with **6-band ISO equalizer** (Flat, Bass Boost, Vocal, Late Night, Treble, Custom), ReplayGain support, High / Data-Saver audio quality switching, and built-in **Sleep Timer**.
- **20-second lookahead prefetch** and automatic YouTube Music Radio continuation when the queue runs low.

### Refined Desktop Experience
- **Apple-inspired native UI** with bundled **Inter v4.1** weights, collapsible sidebar (`240px` expanded ↔ `72px` icon rail), cover-reactive OKLCH accents, and **MP3-style active magnification** on selected navigation items and synchronized lyrics.
- **Floating Dynamic Island**: liquid-glass pill anchored at the top-center of your monitor that smoothly morphs across *Compact*, *Peek*, and *Expanded* stages with live animated waveform bars and pixel-accurate hit regions.
- **Windows 11 System Integration**: DWM Mica material, Windows SMTC media controls (lock screen & media keys), compact Apple-style system tray popup with auto-dismiss watchdog, and single-instance deep-link support (`musik://watch/...`).

### Multi-Provider Synchronized Karaoke Lyrics
- Automatically fetches line-synced lyrics from **YouTube Music (LyricFind / Musixmatch)**, **SimpMusic**, **BetterLyrics (Apple Music TTML)**, **LRCLIB**, and manual YouTube timed captions.
- Smooth telescopic magnification on the active lyric line with automatic centering, click-to-seek, Focus Karaoke mode, and live `±100 ms` timing offset calibration.

### Musik Connect — Smartphone Remote & 2-Way Handoff
- Built-in local HTTP + WebSocket server (`axum`) paired via an in-app **QR code** protected by a 128-bit revocable token — works entirely over your local Wi-Fi with zero cloud relay.
- Works both via the native **Android Connect** tab and as an installable **PWA** on Android/Chrome or iOS/Safari to control playback, volume, seek, search, albums/playlists, queue, synced karaoke lyrics, PC library, equalizer, sleep timer, and two-way phone ↔ PC playback handoff.

### Native Android Client (`arm64-v8a`)
- **Shared Rust core via JNI (`libmusik_core.so`)**: zero-account YouTube Music catalog, live Spotify-style instant search suggestions with inline completion, automatic artist/duration enrichment, and multi-provider synced karaoke lyrics.
- **Bento Library & Gesture Polish**: pure Bento hub (*Favorites*, *Most Played*, *Recent*, *New Playlist*, *Downloaded*, plus local playlists below), smooth horizontal swipe-to-delete animations on Recent & Playlists, scrolling marquee track titles, and toast-free actions.
- **Offline Downloads & Custom Folder**: download tracks directly from any row or the Now Playing sheet to a user-selected SAF directory or `Music/Musik` (`MediaStore`), with automatic offline playback when cached on disk.
- **In-App Settings & Auto Localization**: top-right Settings screen (audio quality *High* / *Data saver*, audio-only radio, sleep timer, global lyrics latency offset, cache cleanup, Dynamic Island overlay status) and automatic system language adaptation (`EN` / `IT`).
- **Background Dynamic Island**: floating overlay pill (`SYSTEM_ALERT_WINDOW`) that peeks only outside the app on background transitions or track changes, with zero idle background polling.

### Engineered for Ultra-Low RAM
- Runs on Slint's software renderer with right-sized decoded artwork, a **6 MB** RAM LRU image cache backed by a 200 MB SSD disk cache, a `4 MiB` audio-only `libmpv` demuxer buffer, and a `2 MB` SQLite page cache.
- Automatic off-screen page eviction on navigation plus **30-second tray memory trim** (`PRAGMA shrink_memory` + `HeapOptimizeResources` + `K32EmptyWorkingSet`) that keeps background memory minimal while preserving instant restore.

---

## Workspace Architecture

The workspace cleanly separates cross-platform Rust engine crates, the Windows 11 desktop client, and the mobile PWA frontend so the core engine can also power future native mobile builds:

```text
Musik/
├── crates/                     # Cross-platform shared Rust engine
│   ├── core/                   # Domain models, QueueManager, OKLCH color & backdrop math, Command/UiPatch
│   ├── yt/                     # YouTube Music catalog & 3-tier stream resolver + RangeProxy
│   ├── lyrics/                 # Multi-provider synced/plain lyrics client & LRC/TTML/XML parsers
│   ├── store/                  # SQLite (WAL) local library, playlists, stream/lyrics cache & LRU ImageCache
│   ├── connect/                # Musik Connect Axum HTTP/WS server, protocol v1, LAN discovery & QR renderer
│   └── android-ffi/            # Thin JNI bridge (libmusik_core.so, arm64-v8a, 16 KB aligned, 1-worker Tokio)
├── desktop/                    # Windows 11 native application
│   ├── app/                    # Musik binary (Slint UI, AppController, modular UiBridge)
│   ├── player/                 # Native libmpv FFI wrapper, state machine & 6-band lavfi EQ
│   └── win/                    # DWM Mica, Dynamic Island subclass, Tray popup watchdog, SMTC & memory trim
├── android/                    # Native Android app (Kotlin + Jetpack Compose + Media3/ExoPlayer + Musik Connect)
├── mobile-remote/              # Standalone Apple-style mobile PWA (HTML/CSS/JS + Web Manifest)
├── assets/                     # Brand icons (.ico, .png, .rgba) and bundled Inter v4.1 fonts
├── scripts/                    # fetch-mpv.ps1, package.ps1, build-android-rust.ps1, package-android.ps1
└── tests/smoke/                # Live YouTube Music smoke test suite
```

---

## Getting Started

### Prerequisites
- **Windows 11** (64-bit)
- **Rust toolchain** `1.89+` (pinned via `rust-toolchain.toml`, edition 2024)
- **PowerShell 7+** or Windows PowerShell 5.1

### 1. Fetch `libmpv-2.dll`
Downloads the verified `libmpv-2.dll` release into `vendor/mpv/` with SHA-256 verification:

```powershell
.\scripts\fetch-mpv.ps1
```

### 2. Run in Development
```powershell
cargo run -p glassmusic
```

### 3. Build Portable Release or Install
Builds a fully optimized LTO release binary (`dist\Musik\Musik.exe`) alongside `libmpv-2.dll`:

```powershell
# Portable folder bundle -> dist\Musik\Musik.exe
.\scripts\package.ps1

# Install for current user (%LocalAppData%\Programs\Musik) + Start Menu shortcut
.\scripts\package.ps1 -Install
```

### 4. Build Android App (`arm64-v8a` APK)
Compiles the shared Rust engine (`libmusik_core.so`, 16 KB page-aligned) and builds the standalone Jetpack Compose + Media3 + Musik Connect APK (`dist\Musik-Android\Musik-arm64.apk`):

```powershell
# Build APK -> dist\Musik-Android\Musik-arm64.apk
.\scripts\package-android.ps1

# Build and install directly onto a USB-connected Android phone via adb
.\scripts\package-android.ps1 -Install

# Optional (recommended on Android 15+ devices with Private Space): install strictly to primary user 0
adb install --user 0 -r dist\Musik-Android\Musik-arm64.apk
```

### 5. Format, Lint & Test
```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

---

## Using Musik Connect

1. Open **Impostazioni → Musik Connect** inside Musik on Windows.
2. Make sure your smartphone is on the **same Wi-Fi network** as your PC.
3. Scan the **QR code** with your phone camera (or copy the local LAN URL).
4. Optional: in Chrome on Android (or Safari on iOS), choose **"Add to Home Screen"** to launch **Musik Remote** fullscreen like a native app.
5. Click **Rigenera QR** at any time to rotate the 128-bit pairing token and revoke previous sessions.

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Space` | Play / Pause |
| `←` / `→` | Seek `-5s` / `+5s` |
| `Ctrl + ←` / `Ctrl + →` | Previous / Next track |
| `Ctrl + ↑` / `Ctrl + ↓` | Volume `+5%` / `-5%` |
| `Ctrl + F` | Focus search bar |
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

Musik does **not** require a Google/YouTube account, collects zero telemetry, and stores all library data locally in `%LocalAppData%\GlassMusic`:
- `data\glassmusic.db` — SQLite WAL database (liked songs, playlists, play history, saved collections, settings) with one-click JSON export/import.
- `cache\images\` — Compressed artwork disk cache (200 MB LRU cap).
- `logs\` — Rolling diagnostic logs.

---

## License

Distributed under the **GNU General Public License v3.0 (`GPL-3.0-only`)**. See [LICENSE](LICENSE) for details.
