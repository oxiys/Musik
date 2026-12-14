# Musik — Mobile Performance Benchmark (Pixel 10 Pro)

> **Device:** Google Pixel 10 Pro (`blazer`, Tensor G5, Android 16, 16 GB RAM, `1080×2410` LTPO OLED)  
> **Date:** 2026-12-14  
> **Methodology:** Clean isolated per-app runs (`am force-stop` on all other music apps, `dumpsys batterystats --reset`, simulated battery discharge via `dumpsys battery unplug`, identical Cold Start + 8s Home settle + 25s active Foreground playback + 25s Background playback + 70s Paused background idle & App Freezer check).  
> **Instrumentation:** CPU measured directly via `/proc/<pid>/stat` (`utime + stime`, `CLK_TCK = 100`, summed across all processes belonging to the app's UID); RAM measured via `dumpsys meminfo` (`Total PSS`, `Dalvik Heap`, `Native Heap`, `Graphics`); session power breakdown, Wi-Fi traffic, Wi-Fi locks, sensors, and services read from `dumpsys batterystats` & `dumpsys activity`. Visual proof screenshots captured during active foreground playback for every run.

---

## 1. Three-Way Comparison: Musik (In-Process FFmpeg) vs Metrolist vs Spotify

Every app streamed/played continuous real audio for **66–67 seconds** across the foreground + background windows (`Musik: 66.8s`, `Metrolist: 66.1s`, `Spotify: 67.2s`, all verified `PLAYING` at start and end of both 25s measurement windows).

| Metric | **Musik (`v0.1.11` · FFmpeg)** | Metrolist (`v14.1.0`) | Spotify (`9.2.8.2987`) | Musik Advantage |
| :--- | :---: | :---: | :---: | :--- |
| **APK Size** | 15.06 MB | **13.36 MB** | 134.68 MB | **8.9× lighter** than Spotify *(+1.7 MB vs Metrolist due to bundled ARM64 NEON FFmpeg)* |
| **Cold Start (`TotalTime`)** | **168 ms** | 380 ms | 269 ms | **2.3× faster** than Metrolist · **1.6× faster** than Spotify |
| **RAM — Home Idle (`Total PSS`)** | **131.1 MB** *(Dalvik 6.8 MB)* | 171.8 MB *(Dalvik 23.8 MB)* | 393.8 MB *(Dalvik 69.2 MB)* | **−23.7%** vs Metrolist · **3.0× less** than Spotify |
| **RAM — FG Playing (`Total PSS`)** | **150.5 MB** *(Dalvik 13.2 MB, 1 proc)* | 290.6 MB *(Dalvik 45.0 MB, 2 procs)* | 426.7 MB *(Dalvik 89.3 MB, 1 proc)* | **1.9× less** than Metrolist · **2.8× less** than Spotify |
| **RAM — BG Playing (`Total PSS`)** | **91.6 MB** *(Dalvik 13.5 MB)* | 182.4 MB *(Dalvik 54.7 MB)* | 342.5 MB *(Dalvik 71.4 MB)* | **2.0× less** than Metrolist · **3.7× less** than Spotify |
| **RAM — Paused +70s (`Total PSS`)** | **83.4 MB** | 156.0 MB | 332.9 MB | **1.9× less** than Metrolist · **4.0× less** than Spotify |
| **FG Playing CPU (25s window)** | **3,250 ms** *(12.7% of 1 core)* | 9,350 ms *(36.6% of 1 core)* | 14,410 ms *(56.5% of 1 core)* | **2.9× less** than Metrolist · **4.4× less** than Spotify |
| **BG Playing CPU (25s continuous)** | **2,510 ms** *(9.8% of 1 core)* | 2,890 ms *(11.3% of 1 core)* | 3,080 ms *(12.1% of 1 core)* | **−13.1%** vs Metrolist · **−18.5%** vs Spotify *(beats native C++!)* |
| **Total Session CPU (`batterystats`)** | **10.9 s** (`0.144 mAh` CPU) | 36.8 s (`0.562 mAh` CPU) | 50.9 s (`0.833 mAh` CPU) | **3.9× less CPU energy** vs Metrolist · **5.8× less** vs Spotify |
| **Session Non-Screen Battery¹** | **0.615 mAh** | 1.063 mAh *(1.81 incl. screen)* | 1.558 mAh *(2.31 incl. screen)* | **−42.1%** vs Metrolist · **−60.5%** vs Spotify |
| **App Software Overhead Power²** | **0.150 mAh** | 0.604 mAh | 1.092 mAh | **4.0× lower** than Metrolist · **7.3× lower** than Spotify |
| **Session Wi-Fi Traffic (`RX / TX`)³** | **0.67 MB / 78 KB** *(1,226 pkt)* | 16.44 MB / 360 KB *(16,834 pkt)* | 29.29 MB / 776 KB *(28,246 pkt)* | Zero video ads, zero WebView PoToken bloat |
| **Full Wi-Fi Lock Held** | **0 ms** | 35.7 s *(22.3% of session)* | 0 ms | Zero high-power Wi-Fi wake locks |
| **Background Service at Paused +70s** | **Stopped (`ActiveSvc=False`, `FGS=False`)** | **Stuck active (`MusicService`, `FGS=True`)** | **Stuck active (`ForegroundKeeperService`, `FGS=True`)** | Only Musik releases FGS & enters `Cached` (`16.0s` vs `32 ms` / `31 ms`) |
| **Hidden Processes / Bloat** | **1 proc · 0 WebView · 0 sensors · 0 video · 0 jobs** | **3 procs** (`:potoken` + Chromium WebView) · Full Wi-Fi Lock | **2 procs** (Chromium WebView) · **2 sensors (`2m39s`)** · **`9.4s` video ad** · Firebase | Zero hidden background footprint |

> **¹ Non-Screen Battery (`CPU + Audio + Wi-Fi + Video + Sensors`):** Reported excluding OLED `screen` attribution so all three runs are compared on identical terms (Android attributed `~0.75 mAh` of display power to Metrolist and Spotify, while attributing display power outside `u0a416` during the Musik run). Hardware audio DAC cost (`audio`) was virtually identical across all three apps: `0.464 mAh` (Musik, `66.8s`), `0.459 mAh` (Metrolist, `66.1s`), and `0.466 mAh` (Spotify, `67.2s`).  
> **² App Software Overhead Power (`CPU + Wi-Fi + Video + Sensors`):** Isolates the controllable software energy cost by removing both OLED `screen` and unavoidable hardware DAC `audio`. Musik spends **75% of its non-screen energy on the hardware DAC itself** and only `0.150 mAh` on software — **4.0× less** than Metrolist (`0.604 mAh`) and **7.3× less** than Spotify (`1.092 mAh`).  
> **³ Network Traffic Note:** Musik's `0.67 MB` reflects its lightweight `96 kbps` AAC/Opus audio pipeline and local cache hits, whereas Metrolist (`16.44 MB`) downloads larger streams plus YouTube Music feeds and PoToken WebView assets, and Spotify (`29.29 MB`) loads high-bitrate streams, heavy home feeds, and `9.4s` of video ad content.

---

## 2. Engineering Breakthrough — Eliminating `MediaCodec` Binder IPC (Before vs After)

In the initial `v0.1.10` run against Spotify, Musik won **12 of 13 metrics**, losing only on pure background-playing CPU (`7,780 ms` vs Spotify's `3,080 ms` per 25s window).

Per-thread profiling (`top -H`) pinpointed the exact bottleneck:
- Default Android `Media3` / `MediaCodecAudioRenderer` ships every ~20 ms audio frame across **Binder IPC** to the out-of-process `media.swcodec` daemon (`MediaCodec_loop` + `ExoPlayer:MediaCodecAdapter` + `binder` threads consumed `~25–30%` of one small core).
- Replacing the default renderer pipeline in `MusikPlaybackService` with an **in-process native ARM64 NEON FFmpeg audio renderer** (`org.jellyfin.media3:media3-ffmpeg-decoder:1.6.1+2`) — plus a pure-audio `RenderersFactory` that drops unused `VideoRenderer`, `TextRenderer`, and `CameraMotionRenderer` — eliminated all Binder audio IPC while retaining automatic `MediaCodec` fallback.

| Metric | Musik `v0.1.10` *(MediaCodec IPC)* | Musik `v0.1.11` *(In-Process FFmpeg)* | Improvement |
| :--- | :---: | :---: | :--- |
| **BG Playing CPU (25s continuous)** | 7,780 ms *(30.4% of 1 core)* | **2,510 ms** *(9.8% of 1 core)* | **−67.7%** *(3.1× less CPU)* |
| **FG Playing CPU (25s active)** | 7,480 ms *(29.2% of 1 core)* | **3,250 ms** *(12.7% of 1 core)* | **−56.6%** *(2.3× less CPU)* |
| **Total Session CPU (`batterystats`)** | 15.9 s (`0.175 mAh` CPU, `45s` audio) | **10.9 s** (`0.144 mAh` CPU, `66.8s` audio) | **−31.4% CPU time** with **+48% more audio played** |
| **BG Playing RAM (`Total PSS`)** | 86.3 MB *(91.9 MB pre-settle)* | **91.6 MB** *(84.6 MB post-settle)* | Essentially identical |
| **Home Idle RAM (`Total PSS`)** | 132.1 MB | **131.1 MB** | **0 MB overhead** when idle |
| **Cold Start (`TotalTime`)** | 166 ms | **168 ms** | Within noise (`+2 ms`) |
| **APK Size** | 13.69 MB | **15.06 MB** | `+1.37 MB` (`libffmpegJNI.so` `arm64-v8a`) |

> **Why Musik even beats Metrolist in background CPU:** Metrolist delegates audio decoding to out-of-process `MediaCodec` (so part of Metrolist's decode CPU runs inside Android's `media.swcodec` UID, *outside* Metrolist's own UID accounting). Even while doing **100% of audio decoding in-process** inside `com.musik.app` (zero `media.swcodec` system load), Musik still consumes **less UID CPU** (`2,510 ms` vs `2,890 ms`) than Metrolist and **less CPU** than Spotify's native C++ engine (`3,080 ms`).

---

## 3. Why Metrolist Consumes More Resources Than Musik

Inspection of `dumpsys batterystats`, `dumpsys meminfo`, and `dumpsys activity` revealed four concrete architectural differences:
1. **Multi-process WebView PoToken overhead:** Playing a track in Metrolist launches a separate `:potoken` process plus an embedded **Chromium WebView sandbox (`SandboxedProcessService0`)**, pushing Foreground Playing RAM to **`290.6 MB`** (`2×` Musik's `150.5 MB`) and Dalvik heap to **`45–55 MB`** (`3.5–4×` Musik's `13.2 MB`).
2. **Foreground Service never stops after pause:** 70 seconds after pausing in background, `com.metrolist.android.playback.MusicService` remains stuck in `FGS` (`ActiveSvc=True, FGS=True`, only `32 ms` in `Cached`), keeping the process ineligible for Android's App Freezer. Musik automatically tears down `MusikPlaybackService` 60 seconds after pause (`ActiveSvc=False, FGS=False`), allowing Android to freeze the app cleanly overnight.
3. **High-power Wi-Fi Lock:** Metrolist held a **`Full Wifi Lock` for `35.7s`** (`22.3%` of the test session), compared to **`0 ms`** on Musik.
4. **Heavier Compose UI & Startup:** Metrolist cold-starts in **`380 ms`** (`2.3×` slower than Musik's `168 ms`) and consumes **`9,350 ms`** of foreground CPU over 25s (`2.9×` higher than Musik's `3,250 ms`).
