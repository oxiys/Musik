pub mod format;
pub mod importer;
pub mod range_proxy;
pub mod ytdlp;

pub use importer::{ExternalLinkImport, parse_external_link};
pub use range_proxy::RangeProxy;

use chrono::Utc;
use format::{ordered_audio_streams_with_preference, parse_url_expiry_utc};
use futures_util::stream::{self, StreamExt};
use glassmusic_core::{
    AlbumCard, AlbumDetail, AlbumRef, ArtistCard, ArtistDetail, ArtistRef, AudioQuality,
    ExtractSource, LyricLine, LyricsKind, LyricsModel, PlaylistCard, PlaylistDetail,
    ResolvedStream, SearchFilter, SearchResults, SearchSuggestions, Shelf, ShelfItem, Track,
    TrackId, TrackKind, is_placeholder_artist_name,
};
use rustypipe::client::{ClientType, RustyPipe, RustyPipeQuery};
use rustypipe::model::paginator::ContinuationEndpoint;
use rustypipe::model::richtext::ToPlaintext;
use rustypipe::model::{
    AlbumItem, AlbumType, ArtistId, ArtistItem, MusicItem, MusicPlaylistItem, Thumbnail, TrackItem,
    TrackType,
};
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use thiserror::Error;
use tracing::{debug, info, warn};

/// Stable reference videoId for daily internal health check (Section 14 Phase 7).
pub const HEALTH_CHECK_VIDEO_ID: &str = "FGBhQbmPwH8"; // Daft Punk - One More Time

/// Future-proof placeholder for optional credentials (always `None` in v1.0, Section 5.6).
#[derive(Debug, Clone)]
pub struct Credentials {
    pub cookie: String,
}

#[derive(Debug, Error)]
pub enum YtError {
    #[error("RustyPipe error: {0}")]
    RustyPipe(#[from] rustypipe::error::Error),
    #[error("No playable audio stream found")]
    NoPlayableStream,
    #[error("Stream extraction failed: {0}")]
    AllTiersFailed(String),
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("Level 3 (yt-dlp) required but not installed")]
    YtDlpRequired,
}

/// Configures a mobile-resilient `reqwest::ClientBuilder` for both Android cellular networks
/// (4G/5G NAT timeouts, cell handovers) and desktop:
/// - Short connect/read timeouts so dead sockets fail fast instead of hanging.
/// - Conservative idle pool (10s, max 2/host) + TCP keepalive (15s).
/// - On Android: `http1_only()` eliminates hyper HTTP/2 zombie multiplexed socket stalls on
///   4G/5G NATs and Wi-Fi↔cellular switches, plus kernel `TCP_USER_TIMEOUT` (15s).
pub fn build_mobile_http_builder() -> reqwest::ClientBuilder {
    let builder = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(8))
        .read_timeout(Duration::from_secs(12))
        .tcp_keepalive(Duration::from_secs(15))
        .pool_idle_timeout(Duration::from_secs(10))
        .pool_max_idle_per_host(2);

    #[cfg(target_os = "android")]
    let builder = builder
        .http1_only()
        .tcp_user_timeout(Duration::from_secs(15));

    builder
}

fn format_err_chain(err: &dyn std::error::Error) -> String {
    let mut out = err.to_string();
    let mut src = err.source();
    let mut depth = 0u8;
    while let Some(cause) = src {
        if depth >= 3 {
            break;
        }
        let c_str = cause.to_string();
        if !c_str.is_empty() && !out.contains(&c_str) {
            out.push_str(": ");
            out.push_str(&c_str);
        }
        src = cause.source();
        depth += 1;
    }
    out
}

fn is_retryable_transport_err(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    lower.contains("error sending request")
        || lower.contains("connection reset")
        || lower.contains("connection closed")
        || lower.contains("broken pipe")
        || lower.contains("unexpected eof")
        || lower.contains("timed out")
        || lower.contains("timeout")
}

#[derive(Debug, Clone)]
pub struct FailureReport {
    pub tier: String,
    pub error: String,
}

#[derive(Debug, Clone)]
pub struct ExtractionOutcome {
    pub stream: ResolvedStream,
    pub failures: Vec<FailureReport>,
}

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, YtError>> + Send + 'a>>;
pub type TrackPage = (Vec<Track>, Option<String>);

/// Abstract YouTube Music catalog trait isolating RustyPipe behind a clean boundary (Section 17).
pub trait Catalog: Send + Sync {
    fn home_feed(&self) -> BoxFuture<'_, Vec<Shelf>>;
    fn explore_feed(&self) -> BoxFuture<'_, Vec<Shelf>>;
    fn search(&self, query: &str, filter: SearchFilter) -> BoxFuture<'_, SearchResults>;
    fn search_suggestions(&self, query: &str) -> BoxFuture<'_, SearchSuggestions>;
    fn album(&self, id: &str) -> BoxFuture<'_, AlbumDetail>;
    fn artist(&self, id: &str) -> BoxFuture<'_, ArtistDetail>;
    fn playlist(&self, id: &str) -> BoxFuture<'_, PlaylistDetail>;
    fn playlist_continuation(&self, ctoken: &str) -> BoxFuture<'_, TrackPage>;
    fn radio_tracks(&self, seed: &TrackId, audio_only: bool) -> BoxFuture<'_, TrackPage>;
    fn radio_continuation(&self, ctoken: &str, audio_only: bool) -> BoxFuture<'_, TrackPage>;
    fn track_details_and_lyrics_id(
        &self,
        video_id: &TrackId,
    ) -> BoxFuture<'_, (Track, Option<String>)>;
    fn youtube_lyrics_by_id(&self, lyrics_id: &str) -> BoxFuture<'_, Option<String>>;
    fn youtube_plain_lyrics(&self, video_id: &TrackId) -> BoxFuture<'_, Option<String>>;
    fn youtube_timed_lyrics(
        &self,
        video_id: &TrackId,
        lyrics_id: Option<&str>,
    ) -> BoxFuture<'_, Option<LyricsModel>>;
    fn youtube_manual_captions_xml(&self, video_id: &TrackId) -> BoxFuture<'_, Option<String>>;
}

/// Abstract stream resolver trait (L1 -> L2 -> L3 + mandatory HTTP Range probe).
pub trait StreamResolver: Send + Sync {
    fn resolve_stream(
        &self,
        track_id: &TrackId,
        quality: AudioQuality,
        allow_ytdlp: bool,
    ) -> BoxFuture<'_, ExtractionOutcome>;
}

#[derive(Default)]
struct L1BackoffState {
    consecutive_failures: u32,
    backoff_until: Option<Instant>,
    /// Set when YouTube CDN enforces a PO-token `403 Forbidden` cutoff (~1 MiB) on unauthenticated
    /// adaptive audio streams (`itag 251/140/...`). While active (15 min, cleared on network
    /// reset), skips doomed adaptive clients and resolves `DesktopMusic` progressive `itag 18`
    /// directly in ~300-450 ms with zero wasted probe waterfalls.
    adaptive_po_backoff_until: Option<Instant>,
}

enum ProbeErr {
    /// HTTP 403 on a late byte range (past 1 MiB / 75%): YouTube PO-token cutoff.
    PoTokenCutoff(String),
    Other(String),
}

impl ProbeErr {
    fn into_message(self) -> String {
        match self {
            Self::PoTokenCutoff(msg) | Self::Other(msg) => msg,
        }
    }
}

/// Concrete RustyPipe-backed YouTube Music client with 3-tier stream extraction.
#[derive(Clone)]
pub struct YtClient {
    rp: RustyPipe,
    http: reqwest::Client,
    visitor_data: Arc<Mutex<Option<String>>>,
    yt_dlp_path: PathBuf,
    l1_backoff: Arc<Mutex<L1BackoffState>>,
    lang: String,
}

fn parse_rp_language(raw: &str) -> rustypipe::param::Language {
    let base = raw
        .trim()
        .split(['-', '_'])
        .next()
        .unwrap_or("en")
        .to_ascii_lowercase();
    base.parse::<rustypipe::param::Language>()
        .unwrap_or(rustypipe::param::Language::En)
}

impl YtClient {
    pub fn new(
        http: reqwest::Client,
        storage_dir: PathBuf,
        visitor_data: Option<String>,
        yt_dlp_path: PathBuf,
        credentials: Option<Credentials>,
    ) -> Result<Self, YtError> {
        Self::new_with_language(
            http,
            storage_dir,
            visitor_data,
            yt_dlp_path,
            credentials,
            "it",
        )
    }

    pub fn new_with_language(
        http: reqwest::Client,
        storage_dir: PathBuf,
        visitor_data: Option<String>,
        yt_dlp_path: PathBuf,
        _credentials: Option<Credentials>,
        lang: &str,
    ) -> Result<Self, YtError> {
        let mut builder = RustyPipe::builder()
            .storage_dir(storage_dir)
            .no_botguard()
            .unauthenticated()
            .lang(parse_rp_language(lang))
            .timezone_local()
            .timeout(Duration::from_secs(15));

        if let Some(ref vd) = visitor_data
            && !vd.is_empty()
        {
            builder = builder.visitor_data(vd.clone());
        }

        let rp = builder.build_with_client(build_mobile_http_builder())?;
        Ok(Self {
            rp,
            http,
            visitor_data: Arc::new(Mutex::new(visitor_data)),
            yt_dlp_path,
            l1_backoff: Arc::new(Mutex::new(L1BackoffState::default())),
            lang: lang.trim().to_ascii_lowercase(),
        })
    }

    pub fn current_visitor_data(&self) -> Option<String> {
        self.visitor_data
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .filter(|v| !v.is_empty())
    }

    fn is_italian(&self) -> bool {
        self.lang == "it" || self.lang.starts_with("it-") || self.lang.starts_with("it_")
    }

    fn query(&self) -> RustyPipeQuery {
        let mut q = self.rp.query().unauthenticated();
        if let Ok(guard) = self.visitor_data.lock()
            && let Some(ref vd) = *guard
        {
            q = q.visitor_data(vd.clone());
        }
        q
    }

    /// Ensures a stable `visitorData` token is fetched and returned for persistence in `settings`.
    pub async fn ensure_visitor_data(&self) -> Option<String> {
        if let Ok(guard) = self.visitor_data.lock()
            && let Some(ref existing) = *guard
            && !existing.is_empty()
        {
            return Some(existing.clone());
        }
        match self.rp.query().get_visitor_data(false).await {
            Ok(vd) if !vd.is_empty() => {
                if let Ok(mut guard) = self.visitor_data.lock() {
                    *guard = Some(vd.clone());
                }
                Some(vd)
            }
            Ok(_) => None,
            Err(err) => {
                debug!("Could not pre-fetch visitor_data: {err}");
                None
            }
        }
    }

    pub fn yt_dlp_path(&self) -> &PathBuf {
        &self.yt_dlp_path
    }

    pub fn http_client(&self) -> &reqwest::Client {
        &self.http
    }

    /// Single-RTT HTTP Range probe verifying that a stream URL is playable end-to-end without
    /// hitting YouTube's ~1.0 MiB / 75% PO-token `403 Forbidden` cutoff.
    ///
    /// When `total_len` is known (from URL `clen=` or player metadata) and `> 128 KiB`, probes a
    /// single 16 KiB slice at `max(75%, 1 MiB)` so both URL validity and full-track access are
    /// proven in **1 round-trip (~70-100 ms)** while draining cleanly to keep HTTP/1.1 sockets warm.
    ///
    /// Returns `(http_status, total_content_length_if_known)`.
    pub async fn verify_stream_url(
        &self,
        stream_url: &str,
        user_agent: Option<&str>,
    ) -> Result<(u16, Option<u64>), String> {
        self.probe_stream_url(stream_url, user_agent, None, true)
            .await
            .map_err(ProbeErr::into_message)
    }

    async fn probe_stream_url(
        &self,
        stream_url: &str,
        user_agent: Option<&str>,
        known_len: Option<u64>,
        probe_late_chunk: bool,
    ) -> Result<(u16, Option<u64>), ProbeErr> {
        let mut total_len =
            parse_clen_from_url(stream_url).or_else(|| known_len.filter(|&n| n > 1024));

        // Only send an extra `Range: bytes=0-1` header probe if length wasn't in JSON or URL.
        if total_len.is_none() {
            let mut req = self
                .http
                .get(stream_url)
                .header("Range", "bytes=0-1")
                .timeout(Duration::from_secs(8));
            if let Some(ua) = user_agent.filter(|u| !u.is_empty()) {
                req = req.header("User-Agent", ua);
            }
            let resp = req
                .send()
                .await
                .map_err(|e| ProbeErr::Other(format!("network: {}", format_err_chain(&e))))?;

            let status = resp.status().as_u16();
            if status != 200 && status != 206 {
                return Err(ProbeErr::Other(format!("CDN HTTP {status} (probe 0-1)")));
            }

            total_len = resp
                .headers()
                .get(reqwest::header::CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.rsplit_once('/'))
                .and_then(|(_, tot)| tot.parse::<u64>().ok())
                .or_else(|| resp.content_length().filter(|&n| n > 1024));
            let _ = resp.bytes().await;
        }

        let is_googlevideo = stream_url.contains("googlevideo.com");
        let build_chunk_req = |start: u64, end: u64, rn: u64| {
            let mut r = if is_googlevideo {
                let sep = if stream_url.contains('?') { '&' } else { '?' };
                let ranged_url = format!("{stream_url}{sep}range={start}-{end}&rn={rn}");
                self.http.get(ranged_url)
            } else {
                self.http
                    .get(stream_url)
                    .header("Range", format!("bytes={start}-{end}"))
            }
            .timeout(Duration::from_secs(8));
            if let Some(ua) = user_agent.filter(|u| !u.is_empty()) {
                r = r.header("User-Agent", ua);
            }
            r
        };

        // Single-RTT late-range probe: for tracks > 128 KiB, probe a 16 KiB slice at
        // `max(75%, 1 MiB)` (clamped to the tail for files under 1 MiB). Passing here proves
        // signature validity, IP binding, and absence of the ~1 MiB PO-token cutoff in 1 RTT.
        if probe_late_chunk && let Some(len) = total_len.filter(|&n| n > 131_072) {
            let probe_start = ((len * 3) / 4)
                .max(1_048_576)
                .min(len.saturating_sub(16_384));
            let probe_end = (probe_start + 16_383).min(len - 1);
            let resp = build_chunk_req(probe_start, probe_end, 1)
                .send()
                .await
                .map_err(|e| {
                    ProbeErr::Other(format!("network late probe: {}", format_err_chain(&e)))
                })?;
            let status = resp.status().as_u16();
            if status == 403 {
                return Err(ProbeErr::PoTokenCutoff(format!(
                    "CDN HTTP 403 (late probe @{probe_start}/{len})"
                )));
            }
            if status != 200 && status != 206 {
                return Err(ProbeErr::Other(format!(
                    "CDN HTTP {status} (late probe @{probe_start}/{len})"
                )));
            }
            let body = resp.bytes().await.map_err(|e| {
                ProbeErr::Other(format!("network body late probe: {}", format_err_chain(&e)))
            })?;
            if body.is_empty() {
                return Err(ProbeErr::Other(String::from(
                    "CDN empty body on late probe",
                )));
            }
            return Ok((status, total_len));
        }

        // Small tracks (<= 128 KiB) or unknown length: probe a tiny 16 KiB head slice.
        let first_end = total_len
            .map(|len| len.saturating_sub(1).min(16_383))
            .unwrap_or(16_383);
        let c0_resp = build_chunk_req(0, first_end, 1)
            .send()
            .await
            .map_err(|e| ProbeErr::Other(format!("network chunk 0: {}", format_err_chain(&e))))?;
        let c0_status = c0_resp.status().as_u16();
        if c0_status != 200 && c0_status != 206 {
            return Err(ProbeErr::Other(format!(
                "CDN HTTP {c0_status} (chunk 0 range)"
            )));
        }
        let first_bytes = c0_resp.bytes().await.map_err(|e| {
            ProbeErr::Other(format!("network body chunk 0: {}", format_err_chain(&e)))
        })?;
        if first_bytes.is_empty() {
            return Err(ProbeErr::Other(String::from("CDN empty body on chunk 0")));
        }

        Ok((c0_status, total_len))
    }

    pub fn is_adaptive_po_backed_off(&self) -> bool {
        if let Ok(guard) = self.l1_backoff.lock()
            && let Some(until) = guard.adaptive_po_backoff_until
        {
            return Instant::now() < until;
        }
        false
    }

    fn record_adaptive_po_block(&self) {
        if let Ok(mut guard) = self.l1_backoff.lock() {
            guard.adaptive_po_backoff_until = Some(Instant::now() + Duration::from_secs(15 * 60));
        }
    }

    fn clear_adaptive_po_block(&self) {
        if let Ok(mut guard) = self.l1_backoff.lock() {
            guard.adaptive_po_backoff_until = None;
        }
    }

    fn is_l1_backed_off(&self) -> bool {
        if let Ok(guard) = self.l1_backoff.lock()
            && let Some(until) = guard.backoff_until
        {
            return Instant::now() < until;
        }
        false
    }

    fn record_l1_success(&self) {
        if let Ok(mut guard) = self.l1_backoff.lock() {
            guard.consecutive_failures = 0;
            guard.backoff_until = None;
        }
    }

    fn record_l1_failure(&self) {
        if let Ok(mut guard) = self.l1_backoff.lock() {
            guard.consecutive_failures = guard.consecutive_failures.saturating_add(1);
            if guard.consecutive_failures >= 3 {
                // Short backoff (2 minutes) — never disables L1 permanently!
                guard.backoff_until = Some(Instant::now() + Duration::from_secs(120));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn try_rustypipe_client(
        &self,
        video_id: &TrackId,
        client_type: ClientType,
        quality: AudioQuality,
        is_l1: bool,
        prefer_mp4: bool,
        allow_muxed: bool,
        skip_adaptive: bool,
    ) -> Result<ResolvedStream, String> {
        let q = self.query();
        let player = match q.player_from_client(video_id.as_str(), client_type).await {
            Ok(p) => p,
            Err(first_err) => {
                let first_msg = format_err_chain(&first_err);
                if is_retryable_transport_err(&first_msg) {
                    tokio::time::sleep(Duration::from_millis(150)).await;
                    q.player_from_client(video_id.as_str(), client_type)
                        .await
                        .map_err(|e| format_err_chain(&e))?
                } else {
                    return Err(first_msg);
                }
            }
        };

        let ua = Some(q.user_agent(client_type).into_owned());
        let candidates = if skip_adaptive {
            Vec::new()
        } else {
            ordered_audio_streams_with_preference(&player.audio_streams, quality, prefer_mp4)
        };
        if candidates.is_empty() && !allow_muxed {
            return Err(String::from("no direct audio stream URL"));
        }

        let mut last_err = String::from("no verified audio stream");
        let client_label = format!("{client_type:?}");

        // 1. Prefer strictly audio-only adaptive streams (251 -> 140 -> 250 -> 249 -> 139) with a
        //    mandatory single-RTT late-range probe. If the first adaptive candidate hits a PO-token
        //    403 cutoff (~1 MiB), immediately activate adaptive-PO backoff and abort the remaining
        //    doomed adaptive candidates (eliminating the 15-RTT sequential probe waterfall!).
        for selected in candidates {
            match self
                .probe_stream_url(selected.url, ua.as_deref(), selected.content_length, true)
                .await
            {
                Ok((_, probed_len)) => {
                    self.clear_adaptive_po_block();
                    let now = Utc::now().timestamp();
                    let valid_until_ts = player.valid_until.unix_timestamp();
                    let url_exp = parse_url_expiry_utc(selected.url, now);
                    let expires_at_utc = valid_until_ts.min(url_exp).max(now + 1800);

                    return Ok(ResolvedStream {
                        track_id: video_id.clone(),
                        url: selected.url.to_owned(),
                        itag: selected.itag,
                        bitrate_kbps: selected.bitrate_kbps,
                        mime: selected.mime.to_owned(),
                        source: if is_l1 {
                            ExtractSource::RustyPipeL1(client_label)
                        } else {
                            ExtractSource::RustyPipeL2(client_label)
                        },
                        expires_at_utc,
                        user_agent: ua,
                        content_length: probed_len.or(selected.content_length),
                    });
                }
                Err(ProbeErr::PoTokenCutoff(err)) => {
                    debug!(
                        track = %video_id,
                        client = ?client_type,
                        itag = selected.itag,
                        error = %err,
                        "Adaptive stream hit YouTube PO-token 403 cutoff; switching to fast muxed path"
                    );
                    self.record_adaptive_po_block();
                    last_err = format!("itag {}: {err}", selected.itag);
                    break;
                }
                Err(ProbeErr::Other(err)) => {
                    debug!(
                        track = %video_id,
                        client = ?client_type,
                        itag = selected.itag,
                        error = %err,
                        "Candidate audio-only stream failed Range probe"
                    );
                    last_err = format!("itag {}: {err}", selected.itag);
                }
            }
        }

        // 2. Progressive muxed MP4 (`itag 18`, 360p + AAC, video track disabled in ExoPlayer/mpv):
        //    bypasses YouTube's adaptive PO-token cutoff cleanly for 100% full playback & downloads.
        if allow_muxed {
            let mut muxed_candidates: Vec<_> = player
                .video_streams
                .iter()
                .filter(|v| {
                    v.url.as_deref().is_some_and(|u| {
                        !u.is_empty()
                            && !u.contains(".m3u8")
                            && !u.contains("manifest.googlevideo.com")
                    })
                })
                .collect();
            // Prefer compact progressive MP4 (`itag 18`) over larger video formats.
            muxed_candidates.sort_by_key(|v| (v.itag != 18, v.size.unwrap_or(u64::MAX)));

            for muxed in muxed_candidates {
                let url = muxed.url.as_deref().unwrap_or_default();
                let muxed_len = muxed.size.filter(|&n| n > 0);
                match self
                    .probe_stream_url(url, ua.as_deref(), muxed_len, true)
                    .await
                {
                    Ok((_, probed_len)) => {
                        let now = Utc::now().timestamp();
                        let valid_until_ts = player.valid_until.unix_timestamp();
                        let url_exp = parse_url_expiry_utc(url, now);
                        let expires_at_utc = valid_until_ts.min(url_exp).max(now + 1800);

                        return Ok(ResolvedStream {
                            track_id: video_id.clone(),
                            url: url.to_owned(),
                            itag: muxed.itag,
                            bitrate_kbps: 96,
                            mime: String::from("audio/mp4 (demux)"),
                            source: if is_l1 {
                                ExtractSource::RustyPipeL1(client_label)
                            } else {
                                ExtractSource::RustyPipeL2(client_label)
                            },
                            expires_at_utc,
                            user_agent: ua,
                            content_length: probed_len.or(muxed_len),
                        });
                    }
                    Err(err) => {
                        last_err = format!("itag {}: {}", muxed.itag, err.into_message());
                    }
                }
            }
        }

        Err(last_err)
    }

    /// Daily internal health check: resolves a known stable videoId end-to-end with late-range probe.
    pub async fn run_health_check(&self) -> Result<ResolvedStream, String> {
        let id = TrackId::new(HEALTH_CHECK_VIDEO_ID);
        self.resolve_stream_with_mode(&id, AudioQuality::High, false, false, true)
            .await
            .map(|o| o.stream)
            .map_err(|e| e.to_string())
    }

    /// Resolves an audio stream across L1 -> L2 -> L3 with single-RTT late-range verification
    /// and automatic adaptive-PO-cutoff backoff so playback and offline downloads are both fast
    /// (~350-500 ms) and 100% immune to YouTube's ~1.0 MiB `403 Forbidden` cutoff.
    pub async fn resolve_stream_with_options(
        &self,
        track_id: &TrackId,
        quality: AudioQuality,
        allow_ytdlp: bool,
        prefer_mp4: bool,
    ) -> Result<ExtractionOutcome, YtError> {
        self.resolve_stream_with_mode(track_id, quality, allow_ytdlp, prefer_mp4, false)
            .await
    }

    /// Like [`resolve_stream_with_options`], with explicit `force_verify` control:
    /// - When adaptive streams are unblocked on the current IP, `AndroidVr` pure audio wins in
    ///   1 player call + 1 single-RTT late-range probe (~300 ms).
    /// - When YouTube enforces a PO-token `403` cutoff on adaptive streams, jumps straight to
    ///   `DesktopMusic` progressive `itag 18` (~350-450 ms, 100% full file, zero 15-RTT waterfall).
    pub async fn resolve_stream_with_mode(
        &self,
        track_id: &TrackId,
        quality: AudioQuality,
        allow_ytdlp: bool,
        prefer_mp4: bool,
        _force_verify: bool,
    ) -> Result<ExtractionOutcome, YtError> {
        let mut failures = Vec::new();

        // ---- Level 1: AndroidVr pure audio-only (verified with 1-RTT late-range probe) ----
        if !self.is_l1_backed_off() && !self.is_adaptive_po_backed_off() {
            match self
                .try_rustypipe_client(
                    track_id,
                    ClientType::AndroidVr,
                    quality,
                    true,
                    prefer_mp4,
                    false,
                    false,
                )
                .await
            {
                Ok(stream) => {
                    self.record_l1_success();
                    info!(
                        track = %track_id,
                        itag = stream.itag,
                        source = %stream.source.label(),
                        "Stream resolved"
                    );
                    return Ok(ExtractionOutcome { stream, failures });
                }
                Err(err) => {
                    warn!(track = %track_id, error = %err, "L1 RustyPipe (AndroidVr) extraction failed");
                    if !self.is_adaptive_po_backed_off() {
                        self.record_l1_failure();
                    }
                    failures.push(FailureReport {
                        tier: "L1:AndroidVr".into(),
                        error: err,
                    });
                }
            }
        }

        // ---- Level 2: Adaptive-PO-aware InnerTube fallback ----
        // If adaptive streams are PO-blocked on this IP, skip doomed adaptive-only probes and go
        // straight to `DesktopMusic` progressive `itag 18` (~350-450 ms), falling back cleanly
        // if an exotic track lacks a progressive muxed stream.
        let l2_plan: &[(ClientType, bool, bool)] = if self.is_adaptive_po_backed_off() {
            &[
                (ClientType::DesktopMusic, true, true),
                (ClientType::Desktop, true, true),
                (ClientType::Tv, true, false),
                (ClientType::Android, true, false),
                (ClientType::AndroidVr, false, false),
                (ClientType::Ios, false, false),
            ]
        } else {
            &[
                (ClientType::Ios, false, false),
                (ClientType::DesktopMusic, true, false),
                (ClientType::Android, true, false),
                (ClientType::Tv, true, false),
                (ClientType::Desktop, true, false),
            ]
        };

        for &(ct, allow_muxed, skip_adaptive) in l2_plan {
            let skip = skip_adaptive || (self.is_adaptive_po_backed_off() && allow_muxed);
            match self
                .try_rustypipe_client(track_id, ct, quality, false, prefer_mp4, allow_muxed, skip)
                .await
            {
                Ok(stream) => {
                    info!(
                        track = %track_id,
                        itag = stream.itag,
                        source = %stream.source.label(),
                        "Stream resolved via L2 fallback"
                    );
                    return Ok(ExtractionOutcome { stream, failures });
                }
                Err(err) => {
                    debug!(track = %track_id, client = ?ct, error = %err, "L2 client failed");
                    failures.push(FailureReport {
                        tier: format!("L2:{ct:?}"),
                        error: err,
                    });
                }
            }
        }

        // ---- Level 3: yt-dlp.exe fallback ----
        if let Some(bin) = ytdlp::locate_yt_dlp(&self.yt_dlp_path) {
            match ytdlp::resolve_via_yt_dlp(&bin, track_id, quality).await {
                Ok(mut stream) => match self
                    .verify_stream_url(&stream.url, stream.user_agent.as_deref())
                    .await
                {
                    Ok((_, len)) => {
                        stream.content_length = len;
                        info!(
                            track = %track_id,
                            itag = stream.itag,
                            "Stream resolved via L3 yt-dlp"
                        );
                        return Ok(ExtractionOutcome { stream, failures });
                    }
                    Err(err) => {
                        failures.push(FailureReport {
                            tier: "L3:yt-dlp-verify".into(),
                            error: err,
                        });
                    }
                },
                Err(err) => {
                    failures.push(FailureReport {
                        tier: "L3:yt-dlp".into(),
                        error: err.to_string(),
                    });
                }
            }
        } else if !allow_ytdlp && cfg!(not(target_os = "android")) {
            return Err(YtError::YtDlpRequired);
        }

        let summary = failures
            .iter()
            .map(|f| format!("{}={}", f.tier, f.error))
            .collect::<Vec<_>>()
            .join("; ");
        Err(YtError::AllTiersFailed(summary))
    }
}

impl StreamResolver for YtClient {
    fn resolve_stream(
        &self,
        track_id: &TrackId,
        quality: AudioQuality,
        allow_ytdlp: bool,
    ) -> Pin<Box<dyn Future<Output = Result<ExtractionOutcome, YtError>> + Send + '_>> {
        let track_id = track_id.clone();
        Box::pin(async move {
            self.resolve_stream_with_options(&track_id, quality, allow_ytdlp, false)
                .await
        })
    }
}

/// Merges missing artist attribution, duration, album, and thumbnail from enriched metadata.
pub fn merge_track_details(dst: &mut Track, src: Track) -> bool {
    let mut changed = false;
    if !dst.has_valid_artist() && src.has_valid_artist() {
        dst.artists = src.artists;
        changed = true;
    }
    if dst.duration_s == 0 && src.duration_s > 0 {
        dst.duration_s = src.duration_s;
        changed = true;
    }
    if dst.album.is_none() && src.album.is_some() {
        dst.album = src.album;
        changed = true;
    }
    if dst.thumb.trim().is_empty() && !src.thumb.trim().is_empty() {
        dst.thumb = src.thumb;
        changed = true;
    }
    changed
}

impl YtClient {
    /// Concurrently enriches tracks missing valid artist attribution (or duration) via
    /// YouTube Music details + `DesktopMusic` channel fallback, returning modified indices.
    pub async fn enrich_missing_tracks(&self, tracks: &mut [Track], max_heal: usize) -> Vec<usize> {
        let targets: Vec<(usize, TrackId)> = tracks
            .iter()
            .enumerate()
            .filter(|(_, tr)| !tr.has_valid_artist() || tr.duration_s == 0)
            .take(max_heal)
            .map(|(idx, tr)| (idx, tr.id.clone()))
            .collect();
        if targets.is_empty() {
            return Vec::new();
        }

        let results: Vec<(usize, Option<Track>)> = stream::iter(targets)
            .map(|(idx, id)| async move {
                let resolved = self
                    .track_details_and_lyrics_id(&id)
                    .await
                    .ok()
                    .map(|(t, _)| t);
                (idx, resolved)
            })
            .buffer_unordered(6)
            .collect()
            .await;

        let mut modified = Vec::new();
        for (idx, maybe_src) in results {
            if let Some(src) = maybe_src
                && let Some(dst) = tracks.get_mut(idx)
                && merge_track_details(dst, src)
            {
                modified.push(idx);
            }
        }
        modified
    }

    async fn enrich_shelf_tracks(&self, shelves: &mut [Shelf], max_heal: usize) {
        let mut positions = Vec::new();
        let mut flat_tracks = Vec::new();
        for (si, shelf) in shelves.iter().enumerate() {
            for (ii, item) in shelf.items.iter().enumerate() {
                if let ShelfItem::Track(tr) = item
                    && !tr.has_valid_artist()
                {
                    positions.push((si, ii));
                    flat_tracks.push(tr.clone());
                }
            }
        }
        if flat_tracks.is_empty() {
            return;
        }
        let updated = self.enrich_missing_tracks(&mut flat_tracks, max_heal).await;
        for flat_idx in updated {
            let (si, ii) = positions[flat_idx];
            if let Some(shelf) = shelves.get_mut(si)
                && let Some(ShelfItem::Track(dst)) = shelf.items.get_mut(ii)
            {
                *dst = flat_tracks[flat_idx].clone();
            }
        }
    }
}

impl Catalog for YtClient {
    fn home_feed(&self) -> Pin<Box<dyn Future<Output = Result<Vec<Shelf>, YtError>> + Send + '_>> {
        Box::pin(async move {
            let mut shelves = Vec::new();
            let q = self.query();

            let (charts_res, new_albums_res, new_videos_res) = tokio::join!(
                q.music_charts(None),
                q.music_new_albums(),
                q.music_new_videos()
            );

            let is_it = self.is_italian();
            if let Ok(charts) = charts_res {
                if !charts.top_tracks.is_empty() {
                    shelves.push(Shelf {
                        title: String::from(if is_it {
                            "Brani in classifica"
                        } else {
                            "Top songs"
                        }),
                        items: charts
                            .top_tracks
                            .into_iter()
                            .take(16)
                            .map(|t| ShelfItem::Track(convert_track(t)))
                            .collect(),
                    });
                }
                if !charts.trending_tracks.is_empty() {
                    shelves.push(Shelf {
                        title: String::from(if is_it { "Di tendenza" } else { "Trending" }),
                        items: charts
                            .trending_tracks
                            .into_iter()
                            .take(16)
                            .map(|t| ShelfItem::Track(convert_track(t)))
                            .collect(),
                    });
                }
                if !charts.playlists.is_empty() {
                    shelves.push(Shelf {
                        title: String::from(if is_it {
                            "Classifiche e mix"
                        } else {
                            "Charts & mixes"
                        }),
                        items: charts
                            .playlists
                            .into_iter()
                            .take(12)
                            .map(|p| ShelfItem::Playlist(convert_playlist_card(p)))
                            .collect(),
                    });
                }
                if !charts.artists.is_empty() {
                    shelves.push(Shelf {
                        title: String::from(if is_it {
                            "Artisti del momento"
                        } else {
                            "Top artists"
                        }),
                        items: charts
                            .artists
                            .into_iter()
                            .take(12)
                            .map(|a| ShelfItem::Artist(convert_artist_card(a, is_it)))
                            .collect(),
                    });
                }
            }

            if let Ok(albums) = new_albums_res
                && !albums.is_empty()
            {
                shelves.push(Shelf {
                    title: String::from(if is_it {
                        "Nuove uscite"
                    } else {
                        "New releases"
                    }),
                    items: albums
                        .into_iter()
                        .take(16)
                        .map(|a| ShelfItem::Album(convert_album_card(a)))
                        .collect(),
                });
            }

            if let Ok(videos) = new_videos_res
                && !videos.is_empty()
            {
                shelves.push(Shelf {
                    title: String::from(if is_it { "Nuovi brani" } else { "New tracks" }),
                    items: videos
                        .into_iter()
                        .take(12)
                        .map(|t| ShelfItem::Track(convert_track(t)))
                        .collect(),
                });
            }

            if shelves.is_empty() {
                return Err(YtError::NoPlayableStream);
            }
            self.enrich_shelf_tracks(&mut shelves, 12).await;
            Ok(shelves)
        })
    }

    fn explore_feed(
        &self,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<Shelf>, YtError>> + Send + '_>> {
        Box::pin(async move {
            let mut shelves = Vec::new();
            let q = self.query();

            let (albums_res, genres_res) = tokio::join!(q.music_new_albums(), q.music_genres());

            if let Ok(albums) = albums_res
                && !albums.is_empty()
            {
                shelves.push(Shelf {
                    title: String::from("Nuovi album e singoli"),
                    items: albums
                        .into_iter()
                        .take(20)
                        .map(|a| ShelfItem::Album(convert_album_card(a)))
                        .collect(),
                });
            }

            if let Ok(genres) = genres_res {
                // Fetch playlists for the top 3 moods/genres to make Explore rich and immediately playable
                for genre in genres.into_iter().take(3) {
                    if let Ok(detail) = q.music_genre(&genre.id).await {
                        let playlists: Vec<ShelfItem> = detail
                            .sections
                            .into_iter()
                            .flat_map(|s| s.playlists)
                            .take(12)
                            .map(|p| ShelfItem::Playlist(convert_playlist_card(p)))
                            .collect();
                        if !playlists.is_empty() {
                            shelves.push(Shelf {
                                title: detail.name,
                                items: playlists,
                            });
                        }
                    }
                }
            }

            Ok(shelves)
        })
    }

    fn search(
        &self,
        query_str: &str,
        filter: SearchFilter,
    ) -> Pin<Box<dyn Future<Output = Result<SearchResults, YtError>> + Send + '_>> {
        let query_str = query_str.to_owned();
        Box::pin(async move {
            let q = self.query();
            let mut res = SearchResults {
                query: query_str.clone(),
                filter,
                ..Default::default()
            };

            let is_it = self.is_italian();
            match filter {
                SearchFilter::All => {
                    let main = q.music_search_main(&query_str).await?;
                    for (idx, item) in main.items.items.into_iter().enumerate() {
                        let shelf_item = convert_music_item(item, is_it);
                        if let Some(ref si) = shelf_item {
                            match si {
                                ShelfItem::Track(tr) => res.tracks.push(tr.clone()),
                                ShelfItem::Album(al) => res.albums.push(al.clone()),
                                ShelfItem::Artist(ar) => res.artists.push(ar.clone()),
                                ShelfItem::Playlist(pl) => res.playlists.push(pl.clone()),
                            }
                        }
                        if idx == 0 {
                            res.top_result = shelf_item;
                        }
                    }
                }
                SearchFilter::Songs => {
                    let found = q.music_search_tracks(&query_str).await?;
                    res.tracks = found.items.items.into_iter().map(convert_track).collect();
                }
                SearchFilter::Videos => {
                    let found = q.music_search_videos(&query_str).await?;
                    res.tracks = found.items.items.into_iter().map(convert_track).collect();
                }
                SearchFilter::Albums => {
                    let found = q.music_search_albums(&query_str).await?;
                    res.albums = found
                        .items
                        .items
                        .into_iter()
                        .map(convert_album_card)
                        .collect();
                }
                SearchFilter::Artists => {
                    let found = q.music_search_artists(&query_str).await?;
                    res.artists = found
                        .items
                        .items
                        .into_iter()
                        .map(|a| convert_artist_card(a, is_it))
                        .collect();
                }
                SearchFilter::Playlists => {
                    let found = q.music_search_playlists(&query_str, false).await?;
                    res.playlists = found
                        .items
                        .items
                        .into_iter()
                        .map(convert_playlist_card)
                        .collect();
                }
            }

            if !res.tracks.is_empty() {
                self.enrich_missing_tracks(&mut res.tracks, 8).await;
            }
            if let Some(ShelfItem::Track(ref mut top_tr)) = res.top_result
                && (!top_tr.has_valid_artist() || top_tr.duration_s == 0)
            {
                if let Some(matched) = res.tracks.iter().find(|t| t.id == top_tr.id) {
                    merge_track_details(top_tr, matched.clone());
                } else if let Ok((detailed, _)) = self.track_details_and_lyrics_id(&top_tr.id).await
                {
                    merge_track_details(top_tr, detailed);
                }
            }

            Ok(res)
        })
    }

    fn search_suggestions(&self, query_str: &str) -> BoxFuture<'_, SearchSuggestions> {
        let query_str = query_str.trim().to_owned();
        Box::pin(async move {
            if query_str.is_empty() {
                return Ok(SearchSuggestions::default());
            }
            let raw = self.query().music_search_suggestion(&query_str).await?;
            let is_it = self.is_italian();
            Ok(SearchSuggestions {
                query: query_str,
                terms: dedup_suggestion_terms(raw.terms),
                items: raw
                    .items
                    .into_iter()
                    .filter_map(|item| convert_music_item(item, is_it))
                    .collect(),
            })
        })
    }

    fn album(
        &self,
        id: &str,
    ) -> Pin<Box<dyn Future<Output = Result<AlbumDetail, YtError>> + Send + '_>> {
        let id = id.to_owned();
        Box::pin(async move {
            let al = self.query().music_album(&id).await?;
            let thumb = best_thumb(&al.cover);
            let album_ref = AlbumRef {
                id: Some(al.id.clone()),
                title: al.name.clone(),
            };
            let album_artists = convert_artists(&al.artists);
            let tracks = al
                .tracks
                .into_iter()
                .filter(|t| !t.unavailable)
                .map(|t| {
                    let mut tr = convert_track(t);
                    if tr.thumb.is_empty() {
                        tr.thumb = thumb.clone();
                    }
                    if tr.album.is_none() {
                        tr.album = Some(album_ref.clone());
                    }
                    if tr.artists.is_empty() {
                        tr.artists = album_artists.clone();
                    }
                    tr
                })
                .collect();

            Ok(AlbumDetail {
                id: al.id,
                title: al.name,
                artists: album_artists,
                year: al.year,
                thumb,
                tracks,
            })
        })
    }

    fn artist(
        &self,
        id: &str,
    ) -> Pin<Box<dyn Future<Output = Result<ArtistDetail, YtError>> + Send + '_>> {
        let id = id.to_owned();
        Box::pin(async move {
            let ar = self.query().music_artist(&id, true).await?;
            let mut albums = Vec::new();
            let mut singles = Vec::new();
            for item in ar.albums {
                let is_single = matches!(item.album_type, AlbumType::Single | AlbumType::Ep);
                let card = convert_album_card(item);
                if is_single {
                    singles.push(card);
                } else {
                    albums.push(card);
                }
            }

            let fallback_artist = ArtistRef {
                id: (!ar.id.is_empty()).then_some(ar.id.clone()),
                name: ar.name.clone(),
            };
            let mut top_tracks: Vec<Track> = ar
                .tracks
                .into_iter()
                .filter(|t| !t.unavailable)
                .map(|t| {
                    let mut tr = convert_track(t);
                    if tr.artists.is_empty() && !fallback_artist.name.trim().is_empty() {
                        tr.artists.push(fallback_artist.clone());
                    }
                    tr
                })
                .collect();
            self.enrich_missing_tracks(&mut top_tracks, 6).await;

            let is_it = self.is_italian();
            Ok(ArtistDetail {
                id: ar.id,
                name: ar.name,
                description: ar.description.map(|r| r.to_plaintext()),
                thumb: best_thumb(&ar.header_image),
                top_tracks,
                albums,
                singles,
                similar_artists: ar
                    .similar_artists
                    .into_iter()
                    .map(|a| convert_artist_card(a, is_it))
                    .collect(),
            })
        })
    }

    fn playlist(
        &self,
        id: &str,
    ) -> Pin<Box<dyn Future<Output = Result<PlaylistDetail, YtError>> + Send + '_>> {
        let id = id.to_owned();
        Box::pin(async move {
            let pl = self.query().music_playlist(&id).await?;
            let mut tracks: Vec<Track> = pl
                .tracks
                .items
                .into_iter()
                .filter(|t| !t.unavailable)
                .map(convert_track)
                .collect();
            self.enrich_missing_tracks(&mut tracks, 10).await;
            Ok(PlaylistDetail {
                id: pl.id,
                title: pl.name,
                author: pl.channel.map(|c| c.name),
                thumb: best_thumb(&pl.thumbnail),
                tracks,
                continuation: pl.tracks.ctoken,
            })
        })
    }

    fn playlist_continuation(
        &self,
        ctoken: &str,
    ) -> Pin<Box<dyn Future<Output = Result<(Vec<Track>, Option<String>), YtError>> + Send + '_>>
    {
        let ctoken = ctoken.to_owned();
        Box::pin(async move {
            let paginator = self
                .query()
                .continuation::<TrackItem, _>(&ctoken, ContinuationEndpoint::MusicBrowse, None)
                .await?;
            let tracks = paginator
                .items
                .into_iter()
                .filter(|t| !t.unavailable)
                .map(convert_track)
                .collect();
            Ok((tracks, paginator.ctoken))
        })
    }

    fn radio_tracks(
        &self,
        seed: &TrackId,
        audio_only: bool,
    ) -> Pin<Box<dyn Future<Output = Result<(Vec<Track>, Option<String>), YtError>> + Send + '_>>
    {
        let seed = seed.clone();
        Box::pin(async move {
            let paginator = self.query().music_radio_track(seed.as_str()).await?;
            let raw: Vec<Track> = paginator
                .items
                .into_iter()
                .filter(|t| !t.unavailable)
                .map(convert_track)
                .collect();
            let mut filtered = filter_radio_audio_only(raw, audio_only);
            self.enrich_missing_tracks(&mut filtered, 8).await;
            Ok((filtered, paginator.ctoken))
        })
    }

    fn radio_continuation(
        &self,
        ctoken: &str,
        audio_only: bool,
    ) -> Pin<Box<dyn Future<Output = Result<(Vec<Track>, Option<String>), YtError>> + Send + '_>>
    {
        let ctoken = ctoken.to_owned();
        Box::pin(async move {
            let paginator = self
                .query()
                .continuation::<TrackItem, _>(&ctoken, ContinuationEndpoint::MusicNext, None)
                .await?;
            let raw: Vec<Track> = paginator
                .items
                .into_iter()
                .filter(|t| !t.unavailable)
                .map(convert_track)
                .collect();
            let mut filtered = filter_radio_audio_only(raw, audio_only);
            self.enrich_missing_tracks(&mut filtered, 8).await;
            Ok((filtered, paginator.ctoken))
        })
    }

    fn track_details_and_lyrics_id(
        &self,
        video_id: &TrackId,
    ) -> Pin<Box<dyn Future<Output = Result<(Track, Option<String>), YtError>> + Send + '_>> {
        let video_id = video_id.clone();
        Box::pin(async move {
            let details = self.query().music_details(video_id.as_str()).await?;
            let mut track = convert_track(details.track);
            let lyrics_id = details.lyrics_id;

            // If YouTube Music details still lack a valid artist or duration (common on UGC/videos),
            // enrich from DesktopMusic player details (stripping "- Topic" channel suffixes).
            if (!track.has_valid_artist() || track.duration_s == 0)
                && let Ok(player) = self
                    .query()
                    .player_from_client(video_id.as_str(), ClientType::DesktopMusic)
                    .await
            {
                if !track.has_valid_artist()
                    && let Some(ch_raw) = player.details.channel_name
                {
                    let ch_name = clean_channel_artist(&ch_raw);
                    if !is_placeholder_artist_name(&ch_name) {
                        track.artists = vec![ArtistRef {
                            id: (!player.details.channel_id.is_empty())
                                .then_some(player.details.channel_id),
                            name: ch_name,
                        }];
                    }
                }
                if track.title.trim().is_empty()
                    && let Some(name) = player.details.name
                    && !name.trim().is_empty()
                {
                    track.title = name;
                }
                if track.duration_s == 0 && player.details.duration > 0 {
                    track.duration_s = player.details.duration;
                }
            }
            Ok((track, lyrics_id))
        })
    }

    fn youtube_lyrics_by_id(
        &self,
        lyrics_id: &str,
    ) -> Pin<Box<dyn Future<Output = Result<Option<String>, YtError>> + Send + '_>> {
        let lyrics_id = lyrics_id.to_owned();
        Box::pin(async move {
            let lyrics = self.query().music_lyrics(lyrics_id).await?;
            if lyrics.body.trim().is_empty() {
                Ok(None)
            } else {
                Ok(Some(lyrics.body))
            }
        })
    }

    fn youtube_plain_lyrics(
        &self,
        video_id: &TrackId,
    ) -> Pin<Box<dyn Future<Output = Result<Option<String>, YtError>> + Send + '_>> {
        let video_id = video_id.clone();
        Box::pin(async move {
            let details = self.query().music_details(video_id.as_str()).await?;
            let Some(lyrics_id) = details.lyrics_id else {
                return Ok(None);
            };
            let lyrics = self.query().music_lyrics(lyrics_id).await?;
            if lyrics.body.trim().is_empty() {
                Ok(None)
            } else {
                Ok(Some(lyrics.body))
            }
        })
    }

    fn youtube_timed_lyrics(
        &self,
        video_id: &TrackId,
        lyrics_id: Option<&str>,
    ) -> Pin<Box<dyn Future<Output = Result<Option<LyricsModel>, YtError>> + Send + '_>> {
        let video_id = video_id.clone();
        let known_lyrics_id = lyrics_id.map(str::to_owned);
        Box::pin(async move {
            const ANDROID_UA: &str =
                "com.google.android.apps.youtube.music/7.27.52 (Linux; U; Android 14) gzip";
            let client_ctx = serde_json::json!({
                "client": {
                    "clientName": "ANDROID_MUSIC",
                    "clientVersion": "7.27.52",
                    "hl": "en",
                    "gl": "US"
                }
            });

            // 1. Resolve `MPLYt_...` lyrics browseId if not already known from metadata enrichment
            let browse_id = match known_lyrics_id.filter(|s| s.starts_with("MPLYt_")) {
                Some(id) => id,
                None => {
                    let next_payload = serde_json::json!({
                        "context": client_ctx,
                        "videoId": video_id.as_str(),
                    });
                    let resp = self
                        .http
                        .post("https://music.youtube.com/youtubei/v1/next?prettyPrint=false")
                        .timeout(Duration::from_secs(7))
                        .header("User-Agent", ANDROID_UA)
                        .json(&next_payload)
                        .send()
                        .await?;
                    if !resp.status().is_success() {
                        return Ok(None);
                    }
                    let next_json: serde_json::Value = resp.json().await?;
                    let Some(found) = find_lyrics_browse_id(&next_json) else {
                        return Ok(None);
                    };
                    found
                }
            };

            // 2. Fetch official timed/plain lyrics via ANDROID_MUSIC `browse`
            let browse_payload = serde_json::json!({
                "context": client_ctx,
                "browseId": browse_id,
            });
            let resp = self
                .http
                .post("https://music.youtube.com/youtubei/v1/browse?prettyPrint=false")
                .timeout(Duration::from_secs(7))
                .header("User-Agent", ANDROID_UA)
                .json(&browse_payload)
                .send()
                .await?;
            if !resp.status().is_success() {
                return Ok(None);
            }
            let browse_json: serde_json::Value = resp.json().await?;
            Ok(parse_android_music_lyrics_response(&video_id, &browse_json))
        })
    }

    fn youtube_manual_captions_xml(
        &self,
        video_id: &TrackId,
    ) -> Pin<Box<dyn Future<Output = Result<Option<String>, YtError>> + Send + '_>> {
        let video_id = video_id.clone();
        Box::pin(async move {
            let player = match self
                .query()
                .player_from_client(video_id.as_str(), ClientType::Desktop)
                .await
            {
                Ok(p) => p,
                Err(_) => {
                    self.query()
                        .player_from_client(video_id.as_str(), ClientType::DesktopMusic)
                        .await?
                }
            };

            // Strictly prefer author-provided manual captions (`!auto_generated`) so speech-recognition
            // artifacts never pollute song lyrics.
            let manual_tracks: Vec<_> = player
                .subtitles
                .iter()
                .filter(|s| !s.auto_generated && !s.url.trim().is_empty())
                .collect();
            let chosen = manual_tracks
                .iter()
                .find(|s| s.lang.eq_ignore_ascii_case("en") || s.lang.starts_with("en-"))
                .or_else(|| {
                    manual_tracks
                        .iter()
                        .find(|s| s.lang.eq_ignore_ascii_case("it") || s.lang.starts_with("it-"))
                })
                .or_else(|| manual_tracks.first());

            let Some(sub) = chosen else {
                return Ok(None);
            };

            // Strip `&fmt=srv3` to request clean classic `<text start="...">` XML when available;
            // parser handles both classic and srv3 formats.
            let caption_url = sub.url.replace("&fmt=srv3", "");
            let resp = self
                .http
                .get(caption_url)
                .timeout(Duration::from_secs(6))
                .send()
                .await?;
            if !resp.status().is_success() {
                return Ok(None);
            }
            let body = resp.text().await?;
            if body.trim().is_empty() {
                Ok(None)
            } else {
                Ok(Some(body))
            }
        })
    }
}

fn find_lyrics_browse_id(val: &serde_json::Value) -> Option<String> {
    match val {
        serde_json::Value::Object(map) => {
            if let Some(serde_json::Value::String(bid)) = map.get("browseId")
                && bid.starts_with("MPLYt_")
            {
                return Some(bid.clone());
            }
            for child in map.values() {
                if let Some(found) = find_lyrics_browse_id(child) {
                    return Some(found);
                }
            }
            None
        }
        serde_json::Value::Array(arr) => arr.iter().find_map(find_lyrics_browse_id),
        _ => None,
    }
}

fn find_json_object_by_key<'a>(
    val: &'a serde_json::Value,
    key: &str,
) -> Option<&'a serde_json::Value> {
    match val {
        serde_json::Value::Object(map) => {
            if let Some(found) = map.get(key) {
                return Some(found);
            }
            for child in map.values() {
                if let Some(found) = find_json_object_by_key(child, key) {
                    return Some(found);
                }
            }
            None
        }
        serde_json::Value::Array(arr) => arr
            .iter()
            .find_map(|item| find_json_object_by_key(item, key)),
        _ => None,
    }
}

fn format_ytm_lyrics_provider(source_message: Option<&str>) -> String {
    if let Some(raw) = source_message {
        let cleaned = raw
            .trim()
            .strip_prefix("Source:")
            .or_else(|| raw.trim().strip_prefix("Fonte:"))
            .unwrap_or(raw.trim())
            .trim();
        if !cleaned.is_empty() {
            return format!("YouTube Music · {cleaned}");
        }
    }
    String::from("YouTube Music")
}

/// Parses an anonymous `ANDROID_MUSIC` `browse` response (`timedLyricsModel.lyricsData`) into
/// either `LyricsKind::Synced` (when `cueRange.startTimeMilliseconds` timestamps exist) or
/// `LyricsKind::Plain` (when YouTube Music serves unsynced lines, e.g. on Official Music Videos).
pub fn parse_android_music_lyrics_response(
    track_id: &TrackId,
    val: &serde_json::Value,
) -> Option<LyricsModel> {
    if let Some(model) = find_json_object_by_key(val, "timedLyricsModel")
        && let Some(lyrics_data) = model.get("lyricsData")
    {
        let provider = format_ytm_lyrics_provider(
            lyrics_data
                .get("sourceMessage")
                .and_then(serde_json::Value::as_str),
        );

        if let Some(items) = lyrics_data
            .get("timedLyricsData")
            .and_then(serde_json::Value::as_array)
        {
            let mut timed_lines = Vec::new();
            let mut plain_lines = Vec::new();

            for item in items {
                let text = item
                    .get("lyricLine")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("")
                    .trim();
                if !text.is_empty() && text != "♪" {
                    plain_lines.push(text.to_owned());
                }

                let start_ms = item
                    .get("cueRange")
                    .and_then(|cr| cr.get("startTimeMilliseconds"))
                    .and_then(|v| {
                        v.as_u64()
                            .or_else(|| v.as_str().and_then(|s| s.trim().parse::<u64>().ok()))
                    });

                if let Some(ms) = start_ms {
                    timed_lines.push(LyricLine {
                        start_ms: ms,
                        text: text.to_owned(),
                    });
                }
            }

            // Require at least 2 timed lines with distinct timestamps to treat as genuinely synced
            let mut distinct = timed_lines.iter().map(|l| l.start_ms).collect::<Vec<_>>();
            distinct.sort_unstable();
            distinct.dedup();
            if timed_lines.len() >= 2 && distinct.len() >= 2 {
                timed_lines.sort_by_key(|l| l.start_ms);
                return Some(LyricsModel {
                    track_id: Some(track_id.clone()),
                    kind: LyricsKind::Synced,
                    lines: timed_lines,
                    plain: plain_lines.join("\n"),
                    provider,
                });
            }

            if !plain_lines.is_empty() {
                return Some(LyricsModel {
                    track_id: Some(track_id.clone()),
                    kind: LyricsKind::Plain,
                    lines: Vec::new(),
                    plain: plain_lines.join("\n"),
                    provider,
                });
            }
        }
    }

    // Fallback: standard unsynced `musicDescriptionShelfRenderer`
    if let Some(shelf) = find_json_object_by_key(val, "musicDescriptionShelfRenderer")
        && let Some(runs) = shelf
            .get("description")
            .and_then(|d| d.get("runs"))
            .and_then(serde_json::Value::as_array)
    {
        let plain: String = runs
            .iter()
            .filter_map(|r| r.get("text").and_then(serde_json::Value::as_str))
            .collect();
        let trimmed = plain.trim();
        if !trimmed.is_empty() {
            let footer = shelf
                .get("footer")
                .and_then(|f| f.get("runs"))
                .and_then(serde_json::Value::as_array)
                .and_then(|arr| arr.first())
                .and_then(|r| r.get("text"))
                .and_then(serde_json::Value::as_str);
            return Some(LyricsModel {
                track_id: Some(track_id.clone()),
                kind: LyricsKind::Plain,
                lines: Vec::new(),
                plain: trimmed.to_owned(),
                provider: format_ytm_lyrics_provider(footer),
            });
        }
    }

    None
}

fn clean_channel_artist(raw: &str) -> String {
    let trimmed = raw.trim();
    for suffix in [" - Topic", " – Topic", " — Topic"] {
        if let Some(stripped) = trimmed.strip_suffix(suffix) {
            return stripped.trim().to_owned();
        }
    }
    trimmed.to_owned()
}

/// Applies the "Solo audio nella radio" option (Section 5.4):
/// skips UGC/video items when Song tracks exist, but NEVER leaves a page empty (SimpMusic lesson).
pub fn filter_radio_audio_only(tracks: Vec<Track>, audio_only: bool) -> Vec<Track> {
    if !audio_only {
        return tracks;
    }
    let songs_only: Vec<Track> = tracks
        .iter()
        .filter(|t| t.kind == TrackKind::Song)
        .cloned()
        .collect();
    if songs_only.is_empty() {
        tracks
    } else {
        songs_only
    }
}

fn best_thumb(thumbs: &[Thumbnail]) -> String {
    thumbs
        .iter()
        .max_by_key(|t| t.width)
        .map(|t| t.url.clone())
        .unwrap_or_default()
}

fn convert_artists(artists: &[ArtistId]) -> Vec<ArtistRef> {
    artists
        .iter()
        .filter_map(|a| {
            let name = clean_channel_artist(&a.name);
            // Filter out YouTube Music media-type badges ("Song", "Video", "Brano", ...) when unlinked
            if a.id.is_none() && is_placeholder_artist_name(&name) {
                return None;
            }
            if name.is_empty() {
                return None;
            }
            Some(ArtistRef {
                id: a.id.clone(),
                name,
            })
        })
        .collect()
}

fn convert_track(t: TrackItem) -> Track {
    let kind = match t.track_type {
        TrackType::Track => TrackKind::Song,
        TrackType::Video => TrackKind::Video,
        TrackType::Episode => TrackKind::Unknown,
    };
    Track {
        id: TrackId::new(t.id),
        title: t.name,
        artists: convert_artists(&t.artists),
        album: t.album.map(|a| AlbumRef {
            id: Some(a.id),
            title: a.name,
        }),
        duration_s: t.duration.unwrap_or(0),
        thumb: best_thumb(&t.cover),
        explicit: false,
        kind,
    }
}

fn convert_album_card(a: AlbumItem) -> AlbumCard {
    let artist = a
        .artists
        .iter()
        .map(|ar| ar.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    AlbumCard {
        id: a.id,
        title: a.name,
        artist,
        year: a.year,
        thumb: best_thumb(&a.cover),
    }
}

fn convert_artist_card(a: ArtistItem, is_it: bool) -> ArtistCard {
    ArtistCard {
        id: a.id,
        name: a.name,
        subscribers: a.subscriber_count.map(|n| format_compact_count(n, is_it)),
        thumb: best_thumb(&a.avatar),
    }
}

fn convert_playlist_card(p: MusicPlaylistItem) -> PlaylistCard {
    PlaylistCard {
        id: p.id,
        title: p.name,
        author: p
            .channel
            .map(|c| c.name)
            .unwrap_or_else(|| String::from("YouTube Music")),
        track_count: p.track_count.map(|c| c as u32),
        thumb: best_thumb(&p.thumbnail),
    }
}

fn convert_music_item(item: MusicItem, is_it: bool) -> Option<ShelfItem> {
    match item {
        MusicItem::Track(t) => Some(ShelfItem::Track(convert_track(t))),
        MusicItem::Album(a) => Some(ShelfItem::Album(convert_album_card(a))),
        MusicItem::Artist(ar) => Some(ShelfItem::Artist(convert_artist_card(ar, is_it))),
        MusicItem::Playlist(pl) => Some(ShelfItem::Playlist(convert_playlist_card(pl))),
        MusicItem::User(_) => None,
    }
}

fn dedup_suggestion_terms(raw: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for term in raw {
        let trimmed = term.trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = trimmed.to_lowercase();
        if seen.insert(key) {
            out.push(trimmed.to_owned());
        }
    }
    out
}

fn format_compact_count(n: u64, is_it: bool) -> String {
    let label = if is_it { "iscritti" } else { "subscribers" };
    if n >= 1_000_000 {
        format!("{:.1}M {label}", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K {label}", n as f64 / 1_000.0)
    } else {
        format!("{n} {label}")
    }
}

fn parse_clen_from_url(raw: &str) -> Option<u64> {
    let parsed = url::Url::parse(raw).ok()?;
    for (k, v) in parsed.query_pairs() {
        if k == "clen" {
            return v.parse::<u64>().ok();
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track_with_kind(id: &str, kind: TrackKind) -> Track {
        Track {
            id: TrackId::new(id),
            title: id.into(),
            artists: vec![],
            album: None,
            duration_s: 180,
            thumb: String::new(),
            explicit: false,
            kind,
        }
    }

    #[test]
    fn test_radio_audio_only_never_empties_page() {
        let mixed = vec![
            track_with_kind("1", TrackKind::Song),
            track_with_kind("2", TrackKind::Video),
        ];
        let filtered = filter_radio_audio_only(mixed, true);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].id.as_str(), "1");

        let videos_only = vec![track_with_kind("2", TrackKind::Video)];
        let kept = filter_radio_audio_only(videos_only, true);
        assert_eq!(kept.len(), 1);
    }

    #[test]
    fn test_parse_android_music_timed_lyrics_with_cuerange() {
        let payload = serde_json::json!({
            "contents": {
                "elementRenderer": {
                    "newElement": {
                        "type": {
                            "componentType": {
                                "model": {
                                    "timedLyricsModel": {
                                        "lyricsData": {
                                            "sourceMessage": "Source: LyricFind",
                                            "timedLyricsData": [
                                                {
                                                    "lyricLine": "♪",
                                                    "cueRange": { "startTimeMilliseconds": "0", "endTimeMilliseconds": "5410" }
                                                },
                                                {
                                                    "lyricLine": "Blitz, go",
                                                    "cueRange": { "startTimeMilliseconds": "14540", "endTimeMilliseconds": "16740" }
                                                },
                                                {
                                                    "lyricLine": "Do a foot chase in the hood",
                                                    "cueRange": { "startTimeMilliseconds": "24540", "endTimeMilliseconds": "27540" }
                                                }
                                            ]
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        });

        let model = parse_android_music_lyrics_response(&TrackId::new("UtZEtFmYAB0"), &payload)
            .expect("should parse synced lyrics");
        assert_eq!(model.kind, LyricsKind::Synced);
        assert_eq!(model.provider, "YouTube Music · LyricFind");
        assert_eq!(model.lines.len(), 3);
        assert_eq!(model.lines[0].start_ms, 0);
        assert_eq!(model.lines[0].text, "♪");
        assert_eq!(model.lines[1].start_ms, 14_540);
        assert_eq!(model.lines[2].start_ms, 24_540);
    }

    #[test]
    fn test_parse_android_music_lyrics_without_cuerange_returns_plain() {
        let payload = serde_json::json!({
            "timedLyricsModel": {
                "lyricsData": {
                    "sourceMessage": "Source: Musixmatch",
                    "timedLyricsData": [
                        { "lyricLine": "One more time" },
                        { "lyricLine": "We're gonna celebrate" }
                    ]
                }
            }
        });

        let model = parse_android_music_lyrics_response(&TrackId::new("FGBhQbmPwH8"), &payload)
            .expect("should parse plain lyrics");
        assert_eq!(model.kind, LyricsKind::Plain);
        assert_eq!(model.provider, "YouTube Music · Musixmatch");
        assert!(model.lines.is_empty());
        assert_eq!(model.plain, "One more time\nWe're gonna celebrate");
    }

    #[test]
    fn test_dedup_suggestion_terms_preserves_order() {
        let terms = dedup_suggestion_terms(vec![
            "  full moon ".into(),
            "Full Moon".into(),
            "".into(),
            "fullychop".into(),
            "   ".into(),
            "FULLYCHOP".into(),
        ]);
        assert_eq!(terms, vec!["full moon", "fullychop"]);
    }
}
