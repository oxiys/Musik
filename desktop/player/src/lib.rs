mod ffi;

use crossbeam_channel::{Receiver, Sender, unbounded};
use ffi::{
    MPV_END_FILE_REASON_EOF, MPV_END_FILE_REASON_ERROR, MPV_EVENT_END_FILE, MPV_EVENT_FILE_LOADED,
    MPV_EVENT_LOG_MESSAGE, MPV_EVENT_NONE, MPV_EVENT_PLAYBACK_RESTART, MPV_EVENT_PROPERTY_CHANGE,
    MPV_EVENT_SHUTDOWN, MPV_EVENT_START_FILE, MPV_FORMAT_DOUBLE, MPV_FORMAT_FLAG,
    MPV_LOG_LEVEL_ERROR, MPV_LOG_LEVEL_FATAL, MPV_LOG_LEVEL_WARN, MpvFfiError, MpvLib, MpvWaker,
    mpv_event_end_file, mpv_event_log_message, mpv_event_property,
};
use glassmusic_core::PlayState;
use std::ffi::{CStr, c_int};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use thiserror::Error;
use tracing::{debug, error, info, warn};

const OBS_DURATION: u64 = 1;
const OBS_PAUSE: u64 = 2;
const OBS_IDLE_ACTIVE: u64 = 3;
const OBS_EOF_REACHED: u64 = 4;
const OBS_PAUSED_FOR_CACHE: u64 = 5;

const POSITION_EMIT_INTERVAL: Duration = Duration::from_millis(100); // 10 Hz for crisp ±50ms lyrics sync (SeekBar UI throttled to 4 Hz in AppController)
const PAUSE_TRIM_DELAY: Duration = Duration::from_secs(30);
const TRIM_COOLDOWN: Duration = Duration::from_secs(300); // max once every 5 min

#[derive(Debug, Error)]
pub enum PlayerError {
    #[error(transparent)]
    Ffi(#[from] MpvFfiError),
    #[error("Impossibile avviare il thread mpv: {0}")]
    Spawn(#[from] std::io::Error),
    #[error("Il thread player è stato terminato")]
    Disconnected,
}

#[derive(Debug, Clone)]
pub enum PlayerCmd {
    LoadUrl {
        url: String,
        user_agent: Option<String>,
        start_paused: bool,
        start_pos_s: Option<f64>,
    },
    SetPaused(bool),
    SeekAbsolute(f64),
    SetVolume(f32), // 0.0..=1.0 mapped to mpv software `volume` 0..=100
    SetReplayGain(bool),
    SetEqualizer([i8; 6]),
    Stop,
    Shutdown,
}

#[derive(Debug, Clone)]
pub enum PlayerEvent {
    StateChanged {
        state: PlayState,
        play_when_ready: bool,
    },
    Position {
        pos_ms: u64,
        dur_ms: u64,
    },
    TrackEnded,
    TrackError(String),
}

/// Thread-safe handle to the single dedicated libmpv thread.
/// All property writes and mpv calls execute exclusively on the MPV thread (preventing UAF).
pub struct MpvPlayer {
    cmd_tx: Sender<PlayerCmd>,
    waker: Arc<MpvWaker>,
    event_rx: Receiver<PlayerEvent>,
    exited_rx: Receiver<()>,
    thread: Option<JoinHandle<()>>,
}

impl MpvPlayer {
    pub fn spawn(dll_path: Option<PathBuf>) -> Result<Self, PlayerError> {
        let (cmd_tx, cmd_rx) = unbounded::<PlayerCmd>();
        let (event_tx, event_rx) = unbounded::<PlayerEvent>();
        let (init_tx, init_rx) = crossbeam_channel::bounded::<Result<(), PlayerError>>(1);
        let (exited_tx, exited_rx) = crossbeam_channel::bounded::<()>(1);
        let waker = Arc::new(MpvWaker::empty());
        let waker_bg = Arc::clone(&waker);

        let handle = thread::Builder::new()
            .name("glassmusic-mpv".into())
            .spawn(move || {
                run_mpv_thread(dll_path, cmd_rx, waker_bg, event_tx, init_tx);
                let _ = exited_tx.send(());
            })?;

        match init_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                cmd_tx,
                waker,
                event_rx,
                exited_rx,
                thread: Some(handle),
            }),
            Ok(Err(err)) => {
                let _ = handle.join();
                Err(err)
            }
            Err(_) => {
                let _ = handle.join();
                Err(PlayerError::Disconnected)
            }
        }
    }

    pub fn send(&self, cmd: PlayerCmd) -> Result<(), PlayerError> {
        self.cmd_tx
            .send(cmd)
            .map_err(|_| PlayerError::Disconnected)?;
        self.waker.wake();
        Ok(())
    }

    pub fn event_receiver(&self) -> Receiver<PlayerEvent> {
        self.event_rx.clone()
    }

    pub fn shutdown(&mut self) {
        let _ = self.cmd_tx.send(PlayerCmd::Stop);
        let _ = self.cmd_tx.send(PlayerCmd::Shutdown);
        self.waker.wake();
        if let Some(handle) = self.thread.take() {
            if self
                .exited_rx
                .recv_timeout(Duration::from_millis(1200))
                .is_ok()
            {
                let _ = handle.join();
            } else {
                warn!(
                    "libmpv shutdown timed out after 1.2s; detaching audio thread so process exits cleanly"
                );
            }
        }
    }
}

impl Drop for MpvPlayer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct MpvInternalState {
    play_when_ready: bool,
    is_paused: bool,
    is_buffering: bool,
    is_loading: bool,
    is_idle: bool,
    duration_ms: u64,
    last_pos_ms: u64,
    last_emitted_state: PlayState,
    paused_since: Option<Instant>,
    last_heap_trim: Option<Instant>,
    pending_seek_s: Option<f64>,
}

impl MpvInternalState {
    fn new() -> Self {
        Self {
            play_when_ready: false,
            is_paused: true,
            is_buffering: false,
            is_loading: false,
            is_idle: true,
            duration_ms: 0,
            last_pos_ms: 0,
            last_emitted_state: PlayState::Idle,
            paused_since: None,
            last_heap_trim: None,
            pending_seek_s: None,
        }
    }

    fn compute_state(&self) -> PlayState {
        if self.is_idle && !self.is_loading {
            PlayState::Idle
        } else if self.is_loading {
            PlayState::Loading
        } else if self.is_buffering {
            PlayState::Buffering
        } else if self.is_paused {
            PlayState::Paused
        } else {
            PlayState::Playing
        }
    }

    fn publish_if_changed(&mut self, tx: &Sender<PlayerEvent>) {
        let next = self.compute_state();
        if next != self.last_emitted_state {
            self.last_emitted_state = next.clone();
            if next == PlayState::Paused {
                if self.paused_since.is_none() {
                    self.paused_since = Some(Instant::now());
                }
            } else {
                self.paused_since = None;
            }
            let _ = tx.send(PlayerEvent::StateChanged {
                state: next,
                play_when_ready: self.play_when_ready,
            });
        }
    }
}

fn run_mpv_thread(
    dll_path: Option<PathBuf>,
    cmd_rx: Receiver<PlayerCmd>,
    waker: Arc<MpvWaker>,
    event_tx: Sender<PlayerEvent>,
    init_tx: Sender<Result<(), PlayerError>>,
) {
    let lib = match MpvLib::load(dll_path.as_deref()) {
        Ok(l) => l,
        Err(err) => {
            let _ = init_tx.send(Err(err.into()));
            return;
        }
    };

    let ctx = match lib.create_handle() {
        Ok(h) => h,
        Err(err) => {
            let _ = init_tx.send(Err(err.into()));
            return;
        }
    };

    // Pure-audio in-process FFmpeg (libavcodec) + WASAPI initialization options:
    // - Zero video/subtitle/pitch-DSP pipelines
    // - Single audio decoder thread (stereo Opus/AAC decodes in <0.2% CPU without thread churn)
    // - Tight 150ms WASAPI ring buffer + bounded 4 MiB demuxer cache + auto-reconnect on drop
    let options: &[(&str, &str)] = &[
        ("vid", "no"),
        ("video", "no"),
        ("sub", "no"),
        ("sub-auto", "no"),
        ("audio-display", "no"),
        ("audio-pitch-correction", "no"),
        ("ad-lavc-threads", "1"),
        ("audio-buffer", "0.15"),
        ("hr-seek", "yes"),
        ("ytdl", "no"),
        ("cache", "yes"),
        ("cache-secs", "15"),
        ("demuxer-readahead-secs", "10"),
        ("demuxer-max-bytes", "4MiB"),
        ("demuxer-max-back-bytes", "1MiB"),
        (
            "stream-lavf-o",
            "reconnect=1,reconnect_streamed=1,reconnect_delay_max=2",
        ),
        ("ao", "wasapi"),
        ("audio-client-name", "Musik"),
        ("gapless-audio", "weak"),
        ("prefetch-playlist", "no"),
        ("volume-max", "100"),
        ("replaygain", "no"),
        ("terminal", "no"),
        ("msg-level", "all=warn"),
        ("config", "no"),
        ("load-scripts", "no"),
        ("osc", "no"),
        ("keep-open", "no"),
        ("idle", "yes"),
    ];

    for (k, v) in options {
        if let Err(err) = lib.set_option_str(ctx, k, v) {
            warn!(option = k, value = v, error = %err, "Failed to set mpv option");
        }
    }

    if let Err(err) = lib.initialize(ctx) {
        lib.terminate_destroy(ctx);
        let _ = init_tx.send(Err(err.into()));
        return;
    }

    // Forward mpv warn/error logs to tracing (Section 5.3 / Lesson 14)
    if let Err(err) = lib.request_log_messages(ctx, "warn") {
        warn!("mpv_request_log_messages failed: {err}");
    }

    // Observe properties (time-pos is polled at 4 Hz to avoid 20 Hz UI churn)
    let _ = lib.observe_property(ctx, OBS_DURATION, "duration", MPV_FORMAT_DOUBLE);
    let _ = lib.observe_property(ctx, OBS_PAUSE, "pause", MPV_FORMAT_FLAG);
    let _ = lib.observe_property(ctx, OBS_IDLE_ACTIVE, "idle-active", MPV_FORMAT_FLAG);
    let _ = lib.observe_property(ctx, OBS_EOF_REACHED, "eof-reached", MPV_FORMAT_FLAG);
    let _ = lib.observe_property(
        ctx,
        OBS_PAUSED_FOR_CACHE,
        "paused-for-cache",
        MPV_FORMAT_FLAG,
    );

    waker.arm(lib.wakeup_fn(), ctx);
    info!("Dedicated libmpv (in-process FFmpeg WASAPI) thread initialized");
    let _ = init_tx.send(Ok(()));

    let mut state = MpvInternalState::new();
    let mut last_pos_emit = Instant::now();
    let mut running = true;

    while running {
        // 1. Drain all queued commands on the mpv thread
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                PlayerCmd::LoadUrl {
                    url,
                    user_agent,
                    start_paused,
                    start_pos_s,
                } => {
                    state.play_when_ready = !start_paused;
                    state.is_loading = true;
                    state.is_buffering = false;
                    state.is_idle = false;
                    state.pending_seek_s = start_pos_s.filter(|&s| s > 0.5);
                    state.last_pos_ms = start_pos_s.map(|s| (s * 1000.0) as u64).unwrap_or(0);
                    if let Some(ua) = user_agent.as_deref().filter(|u| !u.is_empty()) {
                        let _ = lib.set_property_str(ctx, "user-agent", ua);
                    }
                    let _ = lib.set_property_flag(ctx, "pause", start_paused);
                    if let Err(err) = lib.command(ctx, &["loadfile", &url, "replace"]) {
                        error!(error = %err, "mpv loadfile failed");
                        state.is_loading = false;
                        let _ = event_tx.send(PlayerEvent::TrackError(err.to_string()));
                    }
                    state.publish_if_changed(&event_tx);
                }
                PlayerCmd::SetPaused(paused) => {
                    state.play_when_ready = !paused;
                    state.is_paused = paused;
                    if let Err(err) = lib.set_property_flag(ctx, "pause", paused) {
                        warn!(error = %err, "mpv set pause failed");
                    }
                    state.publish_if_changed(&event_tx);
                }
                PlayerCmd::SeekAbsolute(secs) => {
                    let s = format!("{:.3}", secs.max(0.0));
                    if let Err(err) = lib.command(ctx, &["seek", &s, "absolute"]) {
                        debug!(error = %err, "mpv seek failed");
                    } else {
                        state.last_pos_ms = (secs.max(0.0) * 1000.0) as u64;
                        let _ = event_tx.send(PlayerEvent::Position {
                            pos_ms: state.last_pos_ms,
                            dur_ms: state.duration_ms,
                        });
                    }
                }
                PlayerCmd::SetVolume(vol) => {
                    // Strictly software `volume`, NEVER `ao-volume` (Windows shared process bug)
                    let pct = (vol.clamp(0.0, 1.0) * 100.0) as f64;
                    if let Err(err) = lib.set_property_double(ctx, "volume", pct) {
                        warn!(error = %err, "mpv set volume failed");
                    }
                }
                PlayerCmd::SetReplayGain(enabled) => {
                    let mode = if enabled { "track" } else { "no" };
                    let _ = lib.set_property_str(ctx, "replaygain", mode);
                }
                PlayerCmd::SetEqualizer(bands) => {
                    let filter = build_mpv_eq_filter(bands);
                    if let Err(err) = lib.set_property_str(ctx, "af", &filter) {
                        warn!(filter = %filter, error = %err, "mpv set equalizer af failed");
                    } else {
                        debug!(?bands, filter = %filter, "Applied 6-band libmpv equalizer");
                    }
                }
                PlayerCmd::Stop => {
                    state.play_when_ready = false;
                    state.is_loading = false;
                    state.is_buffering = false;
                    state.is_idle = true;
                    state.duration_ms = 0;
                    state.last_pos_ms = 0;
                    let _ = lib.command(ctx, &["stop"]);
                    state.publish_if_changed(&event_tx);
                }
                PlayerCmd::Shutdown => {
                    running = false;
                    break;
                }
            }
        }
        if !running {
            break;
        }

        // 2. Wait for mpv events:
        //    When `mpv_wakeup` is armed, idle/paused sleeps deeply (2.0s) for ~0 wakeups/sec
        //    and still reacts in <0.5ms to any UI command; while playing, aligns cleanly to 100ms ticks.
        let wait_secs = if state.is_idle || state.is_paused {
            if waker.is_armed() { 2.0 } else { 0.08 }
        } else {
            0.05
        };

        let mut timeout = wait_secs;
        loop {
            let ev_ptr = lib.wait_event(ctx, timeout);
            if ev_ptr.is_null() {
                break;
            }
            let ev = unsafe { &*ev_ptr };
            if ev.event_id == MPV_EVENT_NONE {
                break;
            }
            timeout = 0.0; // Drain remaining queued events immediately

            match ev.event_id {
                MPV_EVENT_SHUTDOWN => {
                    running = false;
                    break;
                }
                MPV_EVENT_LOG_MESSAGE if !ev.data.is_null() => {
                    let msg = unsafe { &*(ev.data as *const mpv_event_log_message) };
                    let prefix = cstr_lossy(msg.prefix);
                    let text = cstr_lossy(msg.text).trim_end().to_owned();
                    if msg.log_level <= MPV_LOG_LEVEL_FATAL || msg.log_level <= MPV_LOG_LEVEL_ERROR
                    {
                        error!(target: "mpv", module = %prefix, "{text}");
                    } else if msg.log_level <= MPV_LOG_LEVEL_WARN {
                        warn!(target: "mpv", module = %prefix, "{text}");
                    } else {
                        debug!(target: "mpv", module = %prefix, "{text}");
                    }
                }
                MPV_EVENT_START_FILE => {
                    state.is_loading = true;
                    state.is_idle = false;
                    state.publish_if_changed(&event_tx);
                }
                MPV_EVENT_FILE_LOADED => {
                    state.is_loading = false;
                    if let Some(dur) = lib.get_property_double(ctx, "duration") {
                        state.duration_ms = (dur.max(0.0) * 1000.0) as u64;
                    }
                    if let Some(seek_s) = state.pending_seek_s.take() {
                        let s = format!("{seek_s:.3}");
                        let _ = lib.command(ctx, &["seek", &s, "absolute"]);
                    }
                    state.publish_if_changed(&event_tx);
                }
                MPV_EVENT_PLAYBACK_RESTART => {
                    state.is_loading = false;
                    state.is_buffering = false;
                    state.publish_if_changed(&event_tx);
                }
                MPV_EVENT_END_FILE if !ev.data.is_null() => {
                    let ef = unsafe { &*(ev.data as *const mpv_event_end_file) };
                    state.is_loading = false;
                    state.is_buffering = false;
                    match ef.reason {
                        MPV_END_FILE_REASON_EOF => {
                            let _ = event_tx.send(PlayerEvent::TrackEnded);
                        }
                        MPV_END_FILE_REASON_ERROR => {
                            let msg = lib.err_str(ef.error);
                            error!(error_code = ef.error, message = %msg, "mpv end-file error");
                            let _ = event_tx.send(PlayerEvent::TrackError(msg));
                        }
                        _ => {}
                    }
                    state.publish_if_changed(&event_tx);
                }
                MPV_EVENT_PROPERTY_CHANGE if !ev.data.is_null() => {
                    let prop = unsafe { &*(ev.data as *const mpv_event_property) };
                    match ev.reply_userdata {
                        OBS_DURATION
                            if prop.format == MPV_FORMAT_DOUBLE && !prop.data.is_null() =>
                        {
                            let d = unsafe { *(prop.data as *const f64) };
                            state.duration_ms = (d.max(0.0) * 1000.0) as u64;
                        }
                        OBS_PAUSE if prop.format == MPV_FORMAT_FLAG && !prop.data.is_null() => {
                            let flag = unsafe { *(prop.data as *const c_int) };
                            state.is_paused = flag != 0;
                            state.publish_if_changed(&event_tx);
                        }
                        OBS_IDLE_ACTIVE
                            if prop.format == MPV_FORMAT_FLAG && !prop.data.is_null() =>
                        {
                            let flag = unsafe { *(prop.data as *const c_int) };
                            state.is_idle = flag != 0;
                            state.publish_if_changed(&event_tx);
                        }
                        OBS_PAUSED_FOR_CACHE
                            if prop.format == MPV_FORMAT_FLAG && !prop.data.is_null() =>
                        {
                            let flag = unsafe { *(prop.data as *const c_int) };
                            state.is_buffering = flag != 0;
                            state.publish_if_changed(&event_tx);
                        }
                        OBS_EOF_REACHED => {}
                        _ => {}
                    }
                }
                _ => {}
            }
        }

        // 3. Poll `time-pos` at 4 Hz while playing
        if !state.is_idle && !state.is_paused && last_pos_emit.elapsed() >= POSITION_EMIT_INTERVAL {
            if let Some(pos) = lib.get_property_double(ctx, "time-pos") {
                let pos_ms = (pos.max(0.0) * 1000.0) as u64;
                state.last_pos_ms = pos_ms;
                let _ = event_tx.send(PlayerEvent::Position {
                    pos_ms,
                    dur_ms: state.duration_ms,
                });
            }
            last_pos_emit = Instant::now();
        }

        // 4. Native heap trim when paused > 30s and at most once every 5 minutes (never while playing)
        if let Some(since) = state.paused_since
            && since.elapsed() >= PAUSE_TRIM_DELAY
            && state
                .last_heap_trim
                .is_none_or(|last| last.elapsed() >= TRIM_COOLDOWN)
        {
            trim_native_heap();
            state.last_heap_trim = Some(Instant::now());
        }
    }

    info!("Shutting down libmpv handle");
    waker.disarm();
    lib.terminate_destroy(ctx);
}

fn cstr_lossy(ptr: *const std::ffi::c_char) -> String {
    if ptr.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned()
    }
}

#[cfg(windows)]
fn trim_native_heap() {
    use windows::Win32::System::Memory::{HeapOptimizeResources, HeapSetInformation};
    unsafe {
        let _ = HeapSetInformation(None, HeapOptimizeResources, None, 0);
    }
    debug!("Trimmed native heap via HeapOptimizeResources (paused > 30s)");
}

#[cfg(not(windows))]
fn trim_native_heap() {}

/// Center frequencies (Hz) for the 6-band ISO equalizer.
const EQ_FREQS_HZ: [u32; 6] = [60, 170, 400, 1000, 3500, 10_000];

/// Builds a lightweight libmpv `lavfi` equalizer filter graph for the 6 ISO bands (`-12..=12` dB).
/// Returns an empty string when all bands are flat (0 dB) so libmpv bypasses DSP completely.
pub fn build_mpv_eq_filter(bands: [i8; 6]) -> String {
    let parts: Vec<String> = bands
        .into_iter()
        .zip(EQ_FREQS_HZ)
        .filter_map(|(gain, freq)| {
            let clamped = gain.clamp(-12, 12);
            if clamped == 0 {
                None
            } else {
                Some(format!("equalizer=f={freq}:t=q:w=1.2:g={clamped}"))
            }
        })
        .collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!("lavfi=[{}]", parts.join(","))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mpv_state_intent_vs_actual() {
        let mut s = MpvInternalState::new();
        assert_eq!(s.compute_state(), PlayState::Idle);
        s.play_when_ready = true;
        s.is_idle = false;
        s.is_loading = true;
        assert_eq!(s.compute_state(), PlayState::Loading);

        s.is_loading = false;
        s.is_buffering = true;
        // Intent is still play_when_ready=true, actual state is Buffering
        assert!(s.play_when_ready);
        assert_eq!(s.compute_state(), PlayState::Buffering);

        s.is_buffering = false;
        s.is_paused = false;
        assert_eq!(s.compute_state(), PlayState::Playing);
    }

    #[test]
    fn test_build_mpv_eq_filter() {
        assert_eq!(build_mpv_eq_filter([0, 0, 0, 0, 0, 0]), "");
        assert_eq!(
            build_mpv_eq_filter([6, 0, -2, 4, 0, 20]),
            "lavfi=[equalizer=f=60:t=q:w=1.2:g=6,equalizer=f=400:t=q:w=1.2:g=-2,equalizer=f=1000:t=q:w=1.2:g=4,equalizer=f=10000:t=q:w=1.2:g=12]"
        );
    }
}
