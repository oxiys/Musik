use crate::i18n::UiLang;
use crate::updater;
use chrono::Utc;
use glassmusic_connect::{ConnectHandle, ConnectServer, RemoteTrack, generate_token};
use glassmusic_core::{
    AppSettings, AppUpdateInfo, Command, DirectLibraryImport, EnqueuePos, EqPreset,
    ExportedPlaylist, ExtractSource, HealthStatus, HomeArtistPill, HomePersonalization,
    ImportSummary, LyricsKind, LyricsModel, PageRef, PendingPlaylistImport, PlayState, PrevAction,
    QueueManager, QueueSource, ResolvedStream, SearchFilter, SleepTimerMode, ThemeMode, Track,
    TrackId, TrackInfo, UiPatch, extract_accent, format_duration_s, is_placeholder_artist_name,
};
use glassmusic_lyrics::{LyricsClient, find_active_line, parse_youtube_captions_xml};
use glassmusic_player::{MpvPlayer, PlayerCmd, PlayerEvent};
use glassmusic_store::{AppPaths, ImageCache, ParsedImportSource, Store, parse_import_bytes};
use glassmusic_yt::{
    Catalog, ExternalLinkImport, RangeProxy, StreamResolver, YtClient, YtError, ytdlp,
};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tracing::{debug, error, info, warn};

const HEALTH_CHECK_INTERVAL_SECS: i64 = 24 * 3600;
const UPDATE_CHECK_INTERVAL_SECS: i64 = 30 * 24 * 3600;
const FOR_YOU_CACHE_SECS: u64 = 30 * 60;
const PREFETCH_THRESHOLD_MS: u64 = 20_000;

pub type PatchSink = Arc<dyn Fn(UiPatch) + Send + Sync + 'static>;

enum InternalMsg {
    Player(PlayerEvent),
    StreamResolved {
        generation: u64,
        track: Track,
        start_paused: bool,
        start_pos_s: Option<f64>,
        result: Result<glassmusic_yt::ExtractionOutcome, YtError>,
    },
    CoverLoaded {
        track_id: TrackId,
        width: u32,
        height: u32,
        rgba: Arc<Vec<u8>>,
    },
    LyricsLoaded {
        track_id: TrackId,
        model: LyricsModel,
    },
    TrackMetadataEnriched(Track),
    RadioLoaded {
        tracks: Vec<Track>,
        continuation: Option<String>,
        append: bool,
    },
    HomeLoaded(Result<Vec<glassmusic_core::Shelf>, String>),
    ExploreLoaded(Result<Vec<glassmusic_core::Shelf>, String>),
    SearchLoaded {
        generation: u64,
        is_live: bool,
        result: Result<glassmusic_core::SearchResults, String>,
    },
    SearchSuggestionsLoaded {
        generation: u64,
        suggestions: glassmusic_core::SearchSuggestions,
    },
    LiveSearchDebounced {
        generation: u64,
        query: String,
        filter: SearchFilter,
    },
    AlbumLoaded(Result<(glassmusic_core::AlbumDetail, bool), String>),
    ArtistLoaded(Result<glassmusic_core::ArtistDetail, String>),
    PlaylistLoaded(Result<(glassmusic_core::PlaylistDetail, bool), String>),
    PlaylistAppended {
        playlist_id: String,
        tracks: Vec<Track>,
        continuation: Option<String>,
    },
    HealthCheckFinished(Result<ResolvedStream, String>),
    YtDlpDownloadFinished(Result<(), String>),
    RemoteClientsChanged(usize),
    RemoteCollectionLoaded {
        source: QueueSource,
        tracks: Vec<Track>,
        index: usize,
        shuffle: bool,
    },
    ImportFinished(Result<ImportSummary, String>),
    HomeForYouLoaded {
        seed_label: String,
        tracks: Vec<Track>,
    },
    UpdateCheckFinished {
        manual: bool,
        result: Result<Option<AppUpdateInfo>, String>,
    },
    UpdateDownloadFinished(Result<(), String>),
}

/// Core application state controller running on the 2-worker Tokio runtime.
/// Sole owner of domain state; emits granular `UiPatch` updates to the Slint UI thread.
pub struct AppController {
    paths: AppPaths,
    store: Store,
    images: ImageCache,
    yt: YtClient,
    proxy: RangeProxy,
    lyrics_client: LyricsClient,
    player: Option<MpvPlayer>,
    emit: PatchSink,
    cmd_tx: mpsc::UnboundedSender<Command>,
    cmd_rx: mpsc::UnboundedReceiver<Command>,
    int_tx: mpsc::UnboundedSender<InternalMsg>,
    int_rx: mpsc::UnboundedReceiver<InternalMsg>,
    connect_slot: Arc<std::sync::Mutex<Option<ConnectHandle>>>,

    settings: AppSettings,
    queue: QueueManager,
    liked_ids: HashSet<TrackId>,

    play_generation: u64,
    play_when_ready: bool,
    play_state: PlayState,
    pos_ms: u64,
    dur_ms: u64,
    last_pos_ui_emit: Instant,
    muted: bool,
    pre_mute_volume: f32,
    prefetched_track_id: Option<TrackId>,
    current_lyrics: LyricsModel,
    last_active_lyric: i32,
    last_extract_source: Option<String>,
    retried_error_track_id: Option<TrackId>,
    listened_ms_accum: u64,
    play_event_logged_for: Option<TrackId>,

    radio_ctoken: Option<String>,
    radio_fetching: bool,
    pending_ytdlp_track: Option<Track>,

    nav_history: Vec<PageRef>,
    nav_index: usize,
    search_generation: u64,
    suggestions_generation: u64,
    live_debounce_generation: u64,
    suggestions_task: Option<tokio::task::JoinHandle<()>>,
    live_search_task: Option<tokio::task::JoinHandle<()>>,
    active_search_task: Option<tokio::task::JoinHandle<()>>,
    last_search_query: String,
    last_search_filter: SearchFilter,
    home_loaded: bool,
    explore_loaded: bool,
    mini_visible: bool,
    main_visible: bool,
    hidden_since: Option<Instant>,
    hidden_trimmed: bool,
    dark_mode: bool,
    sleep_timer_mode: SleepTimerMode,
    sleep_deadline: Option<Instant>,
    pending_update: Option<AppUpdateInfo>,
    update_checking: bool,
    update_downloading: bool,
    last_for_you_fetch: Option<(Instant, String, Vec<Track>)>,
    last_home_personal: HomePersonalization,
    shutdown_ack: Option<std::sync::mpsc::SyncSender<()>>,
}

impl AppController {
    fn lang(&self) -> UiLang {
        UiLang::from_setting(&self.settings.language)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn spawn(
        paths: AppPaths,
        store: Store,
        images: ImageCache,
        yt: YtClient,
        proxy: RangeProxy,
        lyrics_client: LyricsClient,
        player: Option<MpvPlayer>,
        settings: AppSettings,
        dark_mode: bool,
        cmd_tx: mpsc::UnboundedSender<Command>,
        cmd_rx: mpsc::UnboundedReceiver<Command>,
        emit: PatchSink,
        shutdown_ack: std::sync::mpsc::SyncSender<()>,
    ) {
        let (int_tx, int_rx) = mpsc::unbounded_channel();

        // Mirror every emitted UiPatch into Musik Connect automatically when enabled.
        let connect_slot: Arc<std::sync::Mutex<Option<ConnectHandle>>> =
            Arc::new(std::sync::Mutex::new(None));
        let last_remote_pos: Arc<std::sync::Mutex<(Instant, u64)>> = Arc::new(
            std::sync::Mutex::new((Instant::now() - Duration::from_secs(5), 0)),
        );
        let mirror_slot = Arc::clone(&connect_slot);
        let mirror_pos = Arc::clone(&last_remote_pos);
        let wrapped_emit: PatchSink = Arc::new(move |patch: UiPatch| {
            if let Ok(guard) = mirror_slot.lock()
                && let Some(ref handle) = *guard
            {
                mirror_patch_to_connect(handle, &patch, &mirror_pos);
            }
            emit(patch);
        });

        // Forward blocking crossbeam PlayerEvents onto Tokio channel without blocking workers
        if let Some(ref mpv) = player {
            let rx = mpv.event_receiver();
            let tx = int_tx.clone();
            std::thread::Builder::new()
                .name("glassmusic-mpv-bridge".into())
                .spawn(move || {
                    while let Ok(ev) = rx.recv() {
                        if tx.send(InternalMsg::Player(ev)).is_err() {
                            break;
                        }
                    }
                })
                .ok();
        }

        let initial_vol = settings.volume.clamp(0.0, 1.0);
        if let Some(ref mpv) = player {
            let _ = mpv.send(PlayerCmd::SetVolume(initial_vol));
            let _ = mpv.send(PlayerCmd::SetReplayGain(settings.replaygain));
            let _ = mpv.send(PlayerCmd::SetEqualizer(settings.eq_bands));
        }

        let ctrl = Self {
            paths,
            store,
            images,
            yt,
            proxy,
            lyrics_client,
            player,
            emit: wrapped_emit,
            cmd_tx,
            cmd_rx,
            int_tx,
            int_rx,
            connect_slot,
            settings,
            queue: QueueManager::new(),
            liked_ids: HashSet::new(),
            play_generation: 0,
            play_when_ready: false,
            play_state: PlayState::Idle,
            pos_ms: 0,
            dur_ms: 0,
            last_pos_ui_emit: Instant::now() - Duration::from_secs(1),
            muted: false,
            pre_mute_volume: initial_vol,
            prefetched_track_id: None,
            current_lyrics: LyricsModel::default(),
            last_active_lyric: -1,
            last_extract_source: None,
            retried_error_track_id: None,
            listened_ms_accum: 0,
            play_event_logged_for: None,
            radio_ctoken: None,
            radio_fetching: false,
            pending_ytdlp_track: None,
            nav_history: vec![PageRef::Home],
            nav_index: 0,
            search_generation: 0,
            suggestions_generation: 0,
            live_debounce_generation: 0,
            suggestions_task: None,
            live_search_task: None,
            active_search_task: None,
            last_search_query: String::new(),
            last_search_filter: SearchFilter::All,
            home_loaded: false,
            explore_loaded: false,
            mini_visible: false,
            main_visible: true,
            hidden_since: None,
            hidden_trimmed: false,
            dark_mode,
            sleep_timer_mode: SleepTimerMode::Off,
            sleep_deadline: None,
            pending_update: None,
            update_checking: false,
            update_downloading: false,
            last_for_you_fetch: None,
            last_home_personal: HomePersonalization::default(),
            shutdown_ack: Some(shutdown_ack),
        };

        tokio::spawn(ctrl.run());
    }

    async fn run(mut self) {
        self.bootstrap_initial_state().await;

        let mut save_tick = tokio::time::interval(Duration::from_secs(10));
        let mut telemetry_tick = tokio::time::interval(Duration::from_secs(60));
        let mut sleep_tick = tokio::time::interval(Duration::from_secs(1));

        loop {
            tokio::select! {
                Some(cmd) = self.cmd_rx.recv() => {
                    if matches!(cmd, Command::Quit) {
                        self.handle_shutdown().await;
                        break;
                    }
                    self.handle_command(cmd).await;
                }
                Some(msg) = self.int_rx.recv() => {
                    self.handle_internal(msg).await;
                }
                _ = sleep_tick.tick(), if self.sleep_deadline.is_some() => {
                    self.tick_sleep_timer();
                }
                _ = save_tick.tick() => {
                    if self.play_state == PlayState::Playing {
                        self.persist_queue().await;
                    }
                    if !self.main_visible
                        && !self.hidden_trimmed
                        && let Some(since) = self.hidden_since
                        && since.elapsed() >= Duration::from_secs(30)
                    {
                        self.trim_hidden_memory().await;
                    }
                }
                _ = telemetry_tick.tick() => {
                    let ram_mb = glassmusic_win::get_private_working_set_mb();
                    debug!(
                        ram_private_mb = format!("{ram_mb:.1}"),
                        img_ram_kb = self.images.ram_used_bytes() / 1024,
                        main_visible = self.main_visible,
                        hidden_trimmed = self.hidden_trimmed,
                        "Periodic memory telemetry"
                    );
                }
            }
        }
    }

    async fn bootstrap_initial_state(&mut self) {
        if self.settings.remote_token.trim().is_empty() {
            self.settings.remote_token = generate_token();
            let _ = self.store.save_settings(self.settings.clone()).await;
        }
        (self.emit)(UiPatch::Settings(self.settings.clone()));
        (self.emit)(UiPatch::Volume {
            volume: self.settings.volume,
            muted: self.muted,
        });
        self.emit_storage_stats();
        self.sync_remote_server().await;

        if self.player.is_none() {
            (self.emit)(UiPatch::Toast(String::from(self.lang().pick(
                "libmpv-2.dll not found: run scripts\\fetch-mpv.ps1",
                "libmpv-2.dll non trovata: esegui scripts\\fetch-mpv.ps1",
            ))));
        }

        // Load liked set, local playlists, saved collections, search history
        if let Ok(liked) = self.store.list_liked().await {
            self.liked_ids = liked.iter().map(|t| t.id.clone()).collect();
            (self.emit)(UiPatch::LikedLoaded(liked));
        }
        if let Ok(recent) = self.store.list_recent(80).await {
            (self.emit)(UiPatch::RecentLoaded(recent));
        }
        if let Ok(playlists) = self.store.list_playlists().await {
            (self.emit)(UiPatch::LocalPlaylists(playlists));
        }
        if let Ok(saved) = self.store.list_saved_collections().await {
            (self.emit)(UiPatch::SavedCollections(saved));
        }
        if let Ok(history) = self.store.list_search_history(12).await {
            (self.emit)(UiPatch::SearchHistory(history));
        }

        // Restore crash-safe persisted queue (paused at last position)
        if let Ok(Some(persisted)) = self.store.load_queue_state().await {
            let resume_pos_ms = persisted.position_ms;
            self.queue.restore(persisted);
            (self.emit)(UiPatch::Queue(self.queue.snapshot()));
            if let Some(cur) = self.queue.current().cloned() {
                self.pos_ms = resume_pos_ms;
                self.dur_ms = u64::from(cur.duration_s) * 1000;
                let liked = self.liked_ids.contains(&cur.id);
                (self.emit)(UiPatch::NowPlaying {
                    track: Some(cur.clone()),
                    liked,
                });
                (self.emit)(UiPatch::Position {
                    pos_ms: self.pos_ms,
                    dur_ms: self.dur_ms,
                });
                self.load_cover_and_lyrics(cur);
            }
        }

        // Load Home feed immediately + zero-overhead local taste profiler
        self.rebuild_personalized_home(false).await;
        self.fetch_home();

        // Persist visitorData asynchronously so anonymous Home stays coherent across sessions
        let yt_vd = self.yt.clone();
        let store_vd = self.store.clone();
        let mut settings_vd = self.settings.clone();
        tokio::spawn(async move {
            if let Some(vd) = yt_vd.ensure_visitor_data().await
                && settings_vd.visitor_data.as_deref() != Some(vd.as_str())
            {
                settings_vd.visitor_data = Some(vd);
                let _ = store_vd.save_settings(settings_vd).await;
            }
        });

        // Daily internal health check (Section 14 Phase 7)
        let now = Utc::now().timestamp();
        if now - self.settings.last_health_check_utc >= HEALTH_CHECK_INTERVAL_SECS {
            self.spawn_health_check();
        }

        // Silent lazy GitHub Releases update check (at most once every 30 days on launch, 0 background drain)
        if now - self.settings.last_update_check_utc >= UPDATE_CHECK_INTERVAL_SECS {
            self.spawn_update_check(false);
        }

        // Weekly yt-dlp -U update if already installed
        let yt_dlp_bin = self.paths.yt_dlp_path();
        if yt_dlp_bin.exists() {
            let should_update = std::fs::metadata(&yt_dlp_bin)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age >= Duration::from_secs(7 * 24 * 3600));
            if should_update {
                tokio::spawn(async move {
                    ytdlp::update_yt_dlp(&yt_dlp_bin).await;
                });
            }
        }
    }

    async fn handle_command(&mut self, cmd: Command) {
        match cmd {
            Command::PlayTracks {
                tracks,
                index,
                source,
            } => {
                if let Some(track) = self.queue.play_list(tracks, index, source).cloned() {
                    self.radio_ctoken = None;
                    (self.emit)(UiPatch::Queue(self.queue.snapshot()));
                    self.start_track(track, false, None).await;
                }
            }
            Command::PlayQueueIndex(idx) => {
                if let Some(track) = self.queue.jump_to(idx).cloned() {
                    (self.emit)(UiPatch::Queue(self.queue.snapshot()));
                    self.start_track(track, false, None).await;
                }
            }
            Command::PlayPause => {
                if self.play_state == PlayState::Idle {
                    if let Some(cur) = self.queue.current().cloned() {
                        let start_s = (self.pos_ms > 500).then_some(self.pos_ms as f64 / 1000.0);
                        self.start_track(cur, false, start_s).await;
                    }
                } else {
                    let next_paused = self.play_when_ready;
                    self.set_paused(next_paused).await;
                }
            }
            Command::Pause => self.set_paused(true).await,
            Command::Play => {
                if self.play_state == PlayState::Idle {
                    if let Some(cur) = self.queue.current().cloned() {
                        let start_s = (self.pos_ms > 500).then_some(self.pos_ms as f64 / 1000.0);
                        self.start_track(cur, false, start_s).await;
                    }
                } else {
                    self.set_paused(false).await;
                }
            }
            Command::Next => {
                self.advance_track(false).await;
            }
            Command::Previous => {
                let (action, maybe_track) = self.queue.previous(self.pos_ms);
                match (action, maybe_track.cloned()) {
                    (PrevAction::RestartTrack, Some(_)) => {
                        self.seek_to_ms(0);
                    }
                    (PrevAction::GoToPrevious, Some(track)) => {
                        (self.emit)(UiPatch::Queue(self.queue.snapshot()));
                        self.start_track(track, false, None).await;
                    }
                    _ => {}
                }
            }
            Command::Seek(dur) => {
                self.seek_to_ms(dur.as_millis() as u64);
            }
            Command::SeekRelative(delta_s) => {
                let next_ms =
                    (self.pos_ms as i64 + delta_s * 1000).clamp(0, self.dur_ms as i64) as u64;
                self.seek_to_ms(next_ms);
            }
            Command::SetVolume(vol) => {
                let clamped = vol.clamp(0.0, 1.0);
                self.muted = false;
                self.settings.volume = clamped;
                if clamped > 0.01 {
                    self.pre_mute_volume = clamped;
                }
                if let Some(ref mpv) = self.player {
                    let _ = mpv.send(PlayerCmd::SetVolume(clamped));
                }
                (self.emit)(UiPatch::Volume {
                    volume: clamped,
                    muted: false,
                });
                let _ = self.store.save_settings(self.settings.clone()).await;
            }
            Command::AdjustVolume(delta) => {
                let base = if self.muted {
                    self.pre_mute_volume
                } else {
                    self.settings.volume
                };
                let clamped = (base + delta).clamp(0.0, 1.0);
                self.muted = false;
                self.settings.volume = clamped;
                if clamped > 0.01 {
                    self.pre_mute_volume = clamped;
                }
                if let Some(ref mpv) = self.player {
                    let _ = mpv.send(PlayerCmd::SetVolume(clamped));
                }
                (self.emit)(UiPatch::Volume {
                    volume: clamped,
                    muted: false,
                });
                let _ = self.store.save_settings(self.settings.clone()).await;
            }
            Command::ToggleMute => {
                self.muted = !self.muted;
                let effective = if self.muted {
                    if self.settings.volume > 0.01 {
                        self.pre_mute_volume = self.settings.volume;
                    }
                    0.0
                } else {
                    self.settings.volume = self.pre_mute_volume.max(0.05);
                    self.settings.volume
                };
                if let Some(ref mpv) = self.player {
                    let _ = mpv.send(PlayerCmd::SetVolume(effective));
                }
                (self.emit)(UiPatch::Volume {
                    volume: self.settings.volume,
                    muted: self.muted,
                });
            }
            Command::ToggleShuffle => {
                self.queue.toggle_shuffle();
                (self.emit)(UiPatch::Queue(self.queue.snapshot()));
                self.persist_queue().await;
            }
            Command::CycleRepeat => {
                self.queue.cycle_repeat();
                (self.emit)(UiPatch::Queue(self.queue.snapshot()));
                self.persist_queue().await;
            }
            Command::ToggleLike(track_id) => {
                let maybe_track = self
                    .queue
                    .items()
                    .iter()
                    .find(|t| t.id == track_id)
                    .cloned()
                    .or_else(|| self.queue.current().filter(|t| t.id == track_id).cloned());
                if let Some(track) = maybe_track {
                    self.toggle_like_track_obj(track).await;
                } else if let Ok(liked_list) = self.store.list_liked().await
                    && let Some(t) = liked_list.into_iter().find(|t| t.id == track_id)
                {
                    self.toggle_like_track_obj(t).await;
                }
            }
            Command::ToggleLikeTrack(track) => {
                self.toggle_like_track_obj(track).await;
            }
            Command::StartRadio(seed) => {
                (self.emit)(UiPatch::Toast(match self.lang() {
                    UiLang::En => format!("Starting radio from \"{}\"…", seed.title),
                    UiLang::It => format!("Avvio radio da «{}»…", seed.title),
                }));
                self.queue
                    .play_list(vec![seed.clone()], 0, QueueSource::Radio(seed.id.clone()));
                self.radio_ctoken = None;
                self.radio_fetching = true;
                (self.emit)(UiPatch::Queue(self.queue.snapshot()));
                self.start_track(seed.clone(), false, None).await;

                let yt = self.yt.clone();
                let tx = self.int_tx.clone();
                let audio_only = self.settings.audio_only_radio;
                tokio::spawn(async move {
                    match yt.radio_tracks(&seed.id, audio_only).await {
                        Ok((tracks, ctoken)) => {
                            let _ = tx.send(InternalMsg::RadioLoaded {
                                tracks,
                                continuation: ctoken,
                                append: true,
                            });
                        }
                        Err(err) => warn!("Failed to load radio tracks: {err}"),
                    }
                });
            }
            Command::Enqueue { tracks, pos } => {
                let count = tracks.len();
                self.queue.enqueue(tracks, pos);
                (self.emit)(UiPatch::Queue(self.queue.snapshot()));
                let msg = match pos {
                    EnqueuePos::Next => match self.lang() {
                        UiLang::En => format!("Playing next ({count})"),
                        UiLang::It => format!("In coda come prossimo ({count})"),
                    },
                    EnqueuePos::End => match self.lang() {
                        UiLang::En => format!("Added to queue ({count})"),
                        UiLang::It => format!("Aggiunto in fondo alla coda ({count})"),
                    },
                };
                (self.emit)(UiPatch::Toast(msg));
                self.persist_queue().await;
            }
            Command::MoveQueueItem { from, to } => {
                if self.queue.move_item(from, to) {
                    (self.emit)(UiPatch::Queue(self.queue.snapshot()));
                    self.persist_queue().await;
                }
            }
            Command::RemoveQueueItem(idx) => {
                if self.queue.remove_item(idx) {
                    (self.emit)(UiPatch::Queue(self.queue.snapshot()));
                    self.persist_queue().await;
                }
            }
            Command::ClearQueue => {
                self.queue.clear();
                if let Some(ref mpv) = self.player {
                    let _ = mpv.send(PlayerCmd::Stop);
                }
                (self.emit)(UiPatch::Queue(self.queue.snapshot()));
                (self.emit)(UiPatch::NowPlaying {
                    track: None,
                    liked: false,
                });
                self.persist_queue().await;
            }
            Command::Navigate(page) => {
                self.navigate_to(page, true).await;
            }
            Command::NavigateBack => {
                if self.nav_index > 0 {
                    self.nav_index -= 1;
                    let page = self.nav_history[self.nav_index].clone();
                    self.navigate_to(page, false).await;
                }
            }
            Command::NavigateForward => {
                if self.nav_index + 1 < self.nav_history.len() {
                    self.nav_index += 1;
                    let page = self.nav_history[self.nav_index].clone();
                    self.navigate_to(page, false).await;
                }
            }
            Command::OpenSearch => {
                let query = self.last_search_query.clone();
                let filter = self.last_search_filter;
                self.ensure_search_page_active(query, filter);
                self.refresh_search_idle_lists().await;
            }
            Command::Search { query, filter } => {
                self.cancel_search_debounces();
                self.cancel_active_search();
                let trimmed = query.trim().to_owned();
                self.last_search_query = trimmed.clone();
                self.last_search_filter = filter;
                if trimmed.is_empty() {
                    self.ensure_search_page_active(String::new(), filter);
                    (self.emit)(UiPatch::SearchLoading(false));
                    self.refresh_search_idle_lists().await;
                } else {
                    self.navigate_to(
                        PageRef::Search {
                            query: trimmed.clone(),
                            filter,
                        },
                        true,
                    )
                    .await;
                    let _ = self.store.add_search_history(trimmed.clone()).await;
                    if let Ok(hist) = self.store.list_search_history(12).await {
                        (self.emit)(UiPatch::SearchHistory(hist));
                    }
                    self.fetch_search(trimmed, filter, false);
                }
            }
            Command::SearchQueryEdited { query, filter } => {
                self.cancel_search_debounces();
                let trimmed = query.trim().to_owned();
                self.last_search_query = trimmed.clone();
                self.last_search_filter = filter;
                self.ensure_search_page_active(trimmed.clone(), filter);

                if trimmed.is_empty() {
                    self.cancel_active_search();
                    (self.emit)(UiPatch::SearchLoading(false));
                    self.refresh_search_idle_lists().await;
                    return;
                }

                // 120ms debounced YouTube Music autocomplete suggestions (matches Android MusikViewModel)
                let sug_gen = self.suggestions_generation;
                let yt_sug = self.yt.clone();
                let tx_sug = self.int_tx.clone();
                let sug_q = trimmed.clone();
                self.suggestions_task = Some(tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(120)).await;
                    if let Ok(suggestions) = yt_sug.search_suggestions(&sug_q).await {
                        let _ = tx_sug.send(InternalMsg::SearchSuggestionsLoaded {
                            generation: sug_gen,
                            suggestions,
                        });
                    }
                }));

                // 260ms debounced live full search ONLY when >= 2 chars (matches Android MusikViewModel)
                if trimmed.chars().count() >= 2 {
                    let deb_gen = self.live_debounce_generation;
                    let tx_live = self.int_tx.clone();
                    self.live_search_task = Some(tokio::spawn(async move {
                        tokio::time::sleep(Duration::from_millis(260)).await;
                        let _ = tx_live.send(InternalMsg::LiveSearchDebounced {
                            generation: deb_gen,
                            query: trimmed,
                            filter,
                        });
                    }));
                } else {
                    self.cancel_active_search();
                    (self.emit)(UiPatch::SearchLoading(false));
                }
            }
            Command::RemoveSearchHistoryItem(query) => {
                let _ = self.store.remove_search_history_item(query).await;
                if let Ok(hist) = self.store.list_search_history(12).await {
                    (self.emit)(UiPatch::SearchHistory(hist));
                }
            }
            Command::ClearSearchHistory => {
                let _ = self.store.clear_search_history().await;
                (self.emit)(UiPatch::SearchHistory(Vec::new()));
            }
            Command::RemoveRecentTrack(track_id) => {
                let _ = self.store.remove_recent_track(track_id).await;
                if let Ok(recent) = self.store.list_recent(80).await {
                    (self.emit)(UiPatch::RecentLoaded(recent));
                }
            }
            Command::LoadPlaylistContinuation(ctoken) => {
                let current_pl_id = match self.nav_history.get(self.nav_index) {
                    Some(PageRef::Playlist(id)) => id.clone(),
                    _ => String::new(),
                };
                let yt = self.yt.clone();
                let tx = self.int_tx.clone();
                tokio::spawn(async move {
                    if let Ok((tracks, next)) = yt.playlist_continuation(&ctoken).await {
                        let _ = tx.send(InternalMsg::PlaylistAppended {
                            playlist_id: current_pl_id,
                            tracks,
                            continuation: next,
                        });
                    }
                });
            }
            Command::CreatePlaylist(name) => {
                if let Ok(pl) = self
                    .store
                    .create_playlist(name.trim().to_owned(), None)
                    .await
                {
                    if let Ok(all) = self.store.list_playlists().await {
                        (self.emit)(UiPatch::LocalPlaylists(all));
                    }
                    (self.emit)(UiPatch::Toast(format!("Playlist «{}» creata", pl.name)));
                }
            }
            Command::RenamePlaylist { id, name } => {
                let trimmed = name.trim().to_owned();
                if !trimmed.is_empty() {
                    let _ = self.store.rename_playlist(id, trimmed.clone()).await;
                    if let Ok(all) = self.store.list_playlists().await {
                        (self.emit)(UiPatch::LocalPlaylists(all));
                    }
                    if matches!(
                        self.nav_history.get(self.nav_index),
                        Some(PageRef::LocalPlaylist(cur)) if *cur == id
                    ) && let Ok((Some(pl), tracks)) = self.store.get_playlist_tracks(id).await
                    {
                        (self.emit)(UiPatch::LocalPlaylistTracks {
                            playlist: pl,
                            tracks,
                        });
                    }
                    (self.emit)(UiPatch::Toast(match self.lang() {
                        UiLang::En => format!("Playlist renamed to \"{trimmed}\""),
                        UiLang::It => format!("Playlist rinominata in «{trimmed}»"),
                    }));
                }
            }
            Command::DeletePlaylist(id) => {
                let _ = self.store.delete_playlist(id).await;
                if let Ok(all) = self.store.list_playlists().await {
                    (self.emit)(UiPatch::LocalPlaylists(all));
                }
                (self.emit)(UiPatch::Toast(String::from(
                    self.lang().pick("Playlist deleted", "Playlist eliminata"),
                )));
                self.navigate_to(PageRef::Home, true).await;
            }
            Command::AddTrackToPlaylist { playlist_id, track } => {
                if self
                    .store
                    .add_track_to_playlist(playlist_id, track.clone())
                    .await
                    .is_ok()
                {
                    if let Ok(all) = self.store.list_playlists().await {
                        (self.emit)(UiPatch::LocalPlaylists(all));
                    }
                    (self.emit)(UiPatch::Toast(match self.lang() {
                        UiLang::En => format!("\"{}\" added to playlist", track.title),
                        UiLang::It => format!("«{}» aggiunto alla playlist", track.title),
                    }));
                }
            }
            Command::OpenPlaylistPicker(track) => {
                let member_playlist_ids = self
                    .store
                    .playlist_ids_for_track(track.id.clone())
                    .await
                    .unwrap_or_default();
                if let Ok(all) = self.store.list_playlists().await {
                    (self.emit)(UiPatch::LocalPlaylists(all));
                }
                (self.emit)(UiPatch::PlaylistPickerLoaded {
                    track,
                    member_playlist_ids,
                });
            }
            Command::ToggleTrackInPlaylist { playlist_id, track } => {
                if let Ok(added) = self
                    .store
                    .toggle_track_in_playlist(playlist_id, track.clone())
                    .await
                {
                    if let Ok(all) = self.store.list_playlists().await {
                        (self.emit)(UiPatch::LocalPlaylists(all));
                    }
                    let member_playlist_ids = self
                        .store
                        .playlist_ids_for_track(track.id.clone())
                        .await
                        .unwrap_or_default();
                    (self.emit)(UiPatch::PlaylistPickerLoaded {
                        track: track.clone(),
                        member_playlist_ids,
                    });
                    if self.nav_history.get(self.nav_index)
                        == Some(&PageRef::LocalPlaylist(playlist_id))
                        && let Ok((Some(pl), tracks)) =
                            self.store.get_playlist_tracks(playlist_id).await
                    {
                        (self.emit)(UiPatch::LocalPlaylistTracks {
                            playlist: pl,
                            tracks,
                        });
                    }
                    (self.emit)(UiPatch::Toast(if added {
                        match self.lang() {
                            UiLang::En => format!("\"{}\" added to playlist", track.title),
                            UiLang::It => format!("«{}» aggiunto alla playlist", track.title),
                        }
                    } else {
                        match self.lang() {
                            UiLang::En => format!("\"{}\" removed from playlist", track.title),
                            UiLang::It => format!("«{}» rimosso dalla playlist", track.title),
                        }
                    }));
                }
            }
            Command::CreatePlaylistAndAddTrack { name, track } => {
                let clean = name.trim().to_owned();
                if !clean.is_empty()
                    && let Ok(pl) = self.store.create_playlist(clean, None).await
                {
                    let _ = self.store.add_track_to_playlist(pl.id, track.clone()).await;
                    if let Ok(all) = self.store.list_playlists().await {
                        (self.emit)(UiPatch::LocalPlaylists(all));
                    }
                    let member_playlist_ids = self
                        .store
                        .playlist_ids_for_track(track.id.clone())
                        .await
                        .unwrap_or_default();
                    (self.emit)(UiPatch::PlaylistPickerLoaded {
                        track: track.clone(),
                        member_playlist_ids,
                    });
                    (self.emit)(UiPatch::Toast(match self.lang() {
                        UiLang::En => format!("Playlist \"{}\" created and track saved", pl.name),
                        UiLang::It => format!("Playlist «{}» creata e brano salvato", pl.name),
                    }));
                }
            }
            Command::MoveTrackInPlaylist {
                playlist_id,
                from,
                to,
            } => {
                if self
                    .store
                    .move_track_in_playlist(playlist_id, from, to)
                    .await
                    .is_ok()
                    && let Ok((Some(pl), tracks)) =
                        self.store.get_playlist_tracks(playlist_id).await
                {
                    (self.emit)(UiPatch::LocalPlaylistTracks {
                        playlist: pl,
                        tracks,
                    });
                }
            }
            Command::RemoveTrackFromPlaylist { playlist_id, pos } => {
                if self
                    .store
                    .remove_track_from_playlist(playlist_id, pos)
                    .await
                    .is_ok()
                {
                    if let Ok((Some(pl), tracks)) =
                        self.store.get_playlist_tracks(playlist_id).await
                    {
                        (self.emit)(UiPatch::LocalPlaylistTracks {
                            playlist: pl,
                            tracks,
                        });
                    }
                    if let Ok(all) = self.store.list_playlists().await {
                        (self.emit)(UiPatch::LocalPlaylists(all));
                    }
                }
            }
            Command::ToggleSaveCollection(col) => {
                if let Ok(saved) = self.store.toggle_saved_collection(col).await {
                    if let Ok(all) = self.store.list_saved_collections().await {
                        (self.emit)(UiPatch::SavedCollections(all));
                    }
                    (self.emit)(UiPatch::Toast(if saved {
                        String::from(
                            self.lang()
                                .pick("Saved to local library", "Salvato nella libreria locale"),
                        )
                    } else {
                        String::from(self.lang().pick(
                            "Removed from local library",
                            "Rimosso dalla libreria locale",
                        ))
                    }));
                }
            }
            Command::ExportLibrary(path_override) => {
                let store = self.store.clone();
                let emit = Arc::clone(&self.emit);
                tokio::spawn(async move {
                    let target = if path_override.is_empty() {
                        match tokio::task::spawn_blocking(glassmusic_win::pick_export_json_file)
                            .await
                            .ok()
                            .flatten()
                        {
                            Some(p) => p,
                            None => return,
                        }
                    } else {
                        std::path::PathBuf::from(path_override)
                    };
                    match store.export_library_json().await {
                        Ok(json) => match tokio::fs::write(&target, json).await {
                            Ok(()) => (emit)(UiPatch::Toast(format!(
                                "Backup saved to {}",
                                target.display()
                            ))),
                            Err(e) => (emit)(UiPatch::Toast(format!("Export error: {e}"))),
                        },
                        Err(e) => (emit)(UiPatch::Toast(format!("Export error: {e}"))),
                    }
                });
            }
            Command::ImportLibrary(path_override) => {
                self.spawn_file_import(path_override, false);
            }
            Command::ImportFromFile {
                path,
                into_favorites,
            } => {
                self.spawn_file_import(path, into_favorites);
            }
            Command::ImportFromUrl {
                url,
                into_favorites,
            } => {
                self.spawn_url_import(url, into_favorites);
            }
            Command::UpdateSettings(mut new_settings) => {
                let replaygain_changed = new_settings.replaygain != self.settings.replaygain;
                let eq_changed = new_settings.eq_bands != self.settings.eq_bands;
                let auto_start_changed = new_settings.auto_start != self.settings.auto_start;
                let remote_changed = new_settings.remote_enabled != self.settings.remote_enabled
                    || new_settings.remote_port != self.settings.remote_port;
                if new_settings.remote_token.trim().is_empty() {
                    new_settings.remote_token = if self.settings.remote_token.trim().is_empty() {
                        generate_token()
                    } else {
                        self.settings.remote_token.clone()
                    };
                }
                self.settings = new_settings;
                self.dark_mode = match self.settings.theme {
                    ThemeMode::System => glassmusic_win::is_system_dark_mode(),
                    ThemeMode::Dark => true,
                    ThemeMode::Light => false,
                };
                if replaygain_changed && let Some(ref mpv) = self.player {
                    let _ = mpv.send(PlayerCmd::SetReplayGain(self.settings.replaygain));
                }
                if eq_changed && let Some(ref mpv) = self.player {
                    let _ = mpv.send(PlayerCmd::SetEqualizer(self.settings.eq_bands));
                }
                if auto_start_changed
                    && let Err(err) = glassmusic_win::set_auto_start(self.settings.auto_start)
                {
                    warn!("set_auto_start failed: {err}");
                }
                let _ = self.store.save_settings(self.settings.clone()).await;
                (self.emit)(UiPatch::Settings(self.settings.clone()));
                if remote_changed {
                    self.sync_remote_server().await;
                }
            }
            Command::AdjustLyricsOffset(delta_ms) => {
                self.settings.lyrics_offset_ms =
                    (self.settings.lyrics_offset_ms + delta_ms).clamp(-10_000, 10_000);
                let _ = self.store.save_settings(self.settings.clone()).await;
                (self.emit)(UiPatch::Settings(self.settings.clone()));
                self.update_active_lyric_line();
            }
            Command::SetSleepTimer(mode) => {
                self.set_sleep_timer(mode);
            }
            Command::SetEqPreset(preset) => {
                self.settings.eq_preset = preset;
                if preset != EqPreset::Custom {
                    self.settings.eq_bands = preset.gains();
                }
                if let Some(ref mpv) = self.player {
                    let _ = mpv.send(PlayerCmd::SetEqualizer(self.settings.eq_bands));
                }
                let _ = self.store.save_settings(self.settings.clone()).await;
                (self.emit)(UiPatch::Settings(self.settings.clone()));
            }
            Command::RegenerateRemoteToken => {
                let new_tok = generate_token();
                self.settings.remote_token = new_tok.clone();
                let _ = self.store.save_settings(self.settings.clone()).await;
                if let Ok(guard) = self.connect_slot.lock()
                    && let Some(ref h) = *guard
                {
                    h.set_token(new_tok);
                }
                self.emit_remote_status(None);
                (self.emit)(UiPatch::Toast(String::from(self.lang().pick(
                    "New Musik Connect QR code generated",
                    "Nuovo codice QR Musik Connect generato",
                ))));
            }
            Command::PlayLikedIndex(idx) => {
                if let Ok(tracks) = self.store.list_liked().await
                    && !tracks.is_empty()
                {
                    let clamped = idx.min(tracks.len() - 1);
                    let cur = tracks[clamped].clone();
                    self.queue.play_list(tracks, clamped, QueueSource::Liked);
                    self.radio_ctoken = None;
                    (self.emit)(UiPatch::Queue(self.queue.snapshot()));
                    self.start_track(cur, false, None).await;
                }
            }
            Command::PlayRecentIndex(idx) => {
                if let Ok(tracks) = self.store.list_recent(80).await
                    && !tracks.is_empty()
                {
                    let clamped = idx.min(tracks.len() - 1);
                    let cur = tracks[clamped].clone();
                    self.queue.play_list(tracks, clamped, QueueSource::Recent);
                    self.radio_ctoken = None;
                    (self.emit)(UiPatch::Queue(self.queue.snapshot()));
                    self.start_track(cur, false, None).await;
                }
            }
            Command::PlayLocalPlaylist {
                playlist_id,
                index,
                shuffle,
            } => {
                if let Ok((_, tracks)) = self.store.get_playlist_tracks(playlist_id).await
                    && !tracks.is_empty()
                {
                    self.play_remote_track_list(
                        tracks,
                        index,
                        shuffle,
                        QueueSource::LocalPlaylist(playlist_id),
                    )
                    .await;
                }
            }
            Command::PlayRemoteCollection {
                kind,
                id,
                index,
                shuffle,
            } => {
                let yt = self.yt.clone();
                let tx = self.int_tx.clone();
                tokio::spawn(async move {
                    let loaded = if kind == "album" {
                        yt.album(&id)
                            .await
                            .ok()
                            .map(|a| (QueueSource::Album(id), a.tracks))
                    } else {
                        yt.playlist(&id)
                            .await
                            .ok()
                            .map(|p| (QueueSource::Playlist(id), p.tracks))
                    };
                    if let Some((source, tracks)) = loaded {
                        let _ = tx.send(InternalMsg::RemoteCollectionLoaded {
                            source,
                            tracks,
                            index,
                            shuffle,
                        });
                    }
                });
            }
            Command::ClearImageCache => {
                let _ = self.images.clear_disk_cache();
                self.emit_storage_stats();
                (self.emit)(UiPatch::Toast(String::from(
                    self.lang()
                        .pick("Image cache cleared", "Cache immagini svuotata"),
                )));
            }
            Command::VacuumDatabase => {
                if self.store.vacuum().await.is_ok() {
                    self.emit_storage_stats();
                    (self.emit)(UiPatch::Toast(String::from(
                        self.lang()
                            .pick("SQLite database optimized", "Database SQLite ottimizzato"),
                    )));
                }
            }
            Command::RunHealthCheck => {
                (self.emit)(UiPatch::Toast(String::from(
                    self.lang()
                        .pick("Checking extraction…", "Verifica estrazione in corso…"),
                )));
                self.spawn_health_check();
            }
            Command::CheckForUpdates { manual } => {
                self.spawn_update_check(manual);
            }
            Command::DownloadAndInstallUpdate => {
                self.spawn_update_download();
            }
            Command::ConfirmYtDlpDownload(confirmed) => {
                if confirmed {
                    self.settings.ytdlp_confirmed = true;
                    let _ = self.store.save_settings(self.settings.clone()).await;
                    (self.emit)(UiPatch::Toast(String::from(self.lang().pick(
                        "Downloading yt-dlp.exe…",
                        "Download di yt-dlp.exe in corso…",
                    ))));
                    let http = self.yt.http_client().clone();
                    let dest = self.paths.yt_dlp_path();
                    let tx = self.int_tx.clone();
                    tokio::spawn(async move {
                        let res = ytdlp::download_yt_dlp(&http, &dest)
                            .await
                            .map(|_| ())
                            .map_err(|e| e.to_string());
                        let _ = tx.send(InternalMsg::YtDlpDownloadFinished(res));
                    });
                } else {
                    self.pending_ytdlp_track = None;
                }
            }
            Command::OpenLogsFolder => {
                glassmusic_win::open_folder_in_explorer(&self.paths.logs_dir);
            }
            Command::ToggleMiniPlayer => {
                self.mini_visible = !self.mini_visible;
                (self.emit)(UiPatch::MiniPlayerVisible(self.mini_visible));
            }
            Command::SetMiniPlayerSize(size) => {
                self.settings.mini_size = size;
                let _ = self.store.save_settings(self.settings.clone()).await;
                (self.emit)(UiPatch::Settings(self.settings.clone()));
            }
            Command::SetMiniPlayerPinned(pinned) => {
                self.settings.mini_pinned = pinned;
                let _ = self.store.save_settings(self.settings.clone()).await;
                (self.emit)(UiPatch::Settings(self.settings.clone()));
            }
            Command::SaveMiniPlayerPosition { x, y, size } => {
                self.settings.mini_x = Some(x);
                self.settings.mini_y = Some(y);
                self.settings.mini_size = size;
                let _ = self.store.save_settings(self.settings.clone()).await;
            }
            Command::MainWindowVisibilityChanged(visible) => {
                if visible {
                    self.on_main_window_shown().await;
                } else {
                    self.main_visible = false;
                    self.hidden_since = Some(Instant::now());
                    self.hidden_trimmed = false;
                }
            }
            Command::ShowMainWindow => {
                (self.emit)(UiPatch::ShowMainWindow);
                self.on_main_window_shown().await;
            }
            Command::HandleExternalArg(arg) => {
                (self.emit)(UiPatch::ShowMainWindow);
                self.on_main_window_shown().await;
                if let Some(video_id) = parse_video_id_from_arg(&arg) {
                    let track = Track {
                        id: TrackId::new(video_id),
                        title: String::from("Brano da link"),
                        artists: vec![],
                        album: None,
                        duration_s: 0,
                        thumb: String::new(),
                        explicit: false,
                        kind: glassmusic_core::TrackKind::Unknown,
                    };
                    self.queue
                        .play_list(vec![track.clone()], 0, QueueSource::Search(arg));
                    (self.emit)(UiPatch::Queue(self.queue.snapshot()));
                    self.start_track(track, false, None).await;
                }
            }
            Command::Quit => {}
        }
    }

    async fn handle_internal(&mut self, msg: InternalMsg) {
        match msg {
            InternalMsg::Player(ev) => match ev {
                PlayerEvent::StateChanged {
                    state,
                    play_when_ready,
                } => {
                    self.play_state = state.clone();
                    self.play_when_ready = play_when_ready;
                    (self.emit)(UiPatch::PlayState {
                        state: state.clone(),
                        play_when_ready,
                    });
                    if state == PlayState::Paused {
                        self.persist_queue().await;
                    }
                }
                PlayerEvent::Position { pos_ms, dur_ms } => {
                    let delta = pos_ms.saturating_sub(self.pos_ms);
                    if delta > 0 && delta < 2_000 {
                        self.listened_ms_accum += delta;
                    }
                    let dur_changed = dur_ms > 0 && dur_ms != self.dur_ms;
                    self.pos_ms = pos_ms;
                    if dur_ms > 0 {
                        self.dur_ms = dur_ms;
                    }
                    // Evaluate synced lyrics at full 10 Hz (±50ms accuracy); emit UI SeekBar
                    // position updates at 4 Hz (250ms) to keep software-renderer CPU minimal.
                    self.update_active_lyric_line();
                    if dur_changed || self.last_pos_ui_emit.elapsed() >= Duration::from_millis(240)
                    {
                        self.last_pos_ui_emit = Instant::now();
                        (self.emit)(UiPatch::Position {
                            pos_ms: self.pos_ms,
                            dur_ms: self.dur_ms,
                        });
                    }

                    // Record play event after 10 seconds of genuine listening (UTC + local tz offset)
                    if self.listened_ms_accum >= 10_000
                        && let Some(cur) = self.queue.current().cloned()
                        && self.play_event_logged_for.as_ref() != Some(&cur.id)
                    {
                        self.play_event_logged_for = Some(cur.id.clone());
                        let secs = (self.listened_ms_accum / 1000) as u32;
                        let _ = self.store.record_play_event(cur, secs).await;
                        if let Ok(recent) = self.store.list_recent(80).await {
                            (self.emit)(UiPatch::RecentLoaded(recent));
                        }
                    }

                    // Prefetch next track URL 20s before end (Section 5.4: no second mpv handle!)
                    if self.dur_ms > PREFETCH_THRESHOLD_MS
                        && self.dur_ms.saturating_sub(self.pos_ms) <= PREFETCH_THRESHOLD_MS
                    {
                        self.maybe_prefetch_next();
                    }
                }
                PlayerEvent::TrackEnded => {
                    if self.sleep_timer_mode == SleepTimerMode::EndOfTrack {
                        self.sleep_timer_mode = SleepTimerMode::Off;
                        self.sleep_deadline = None;
                        self.play_when_ready = false;
                        if let Some(ref mpv) = self.player {
                            let _ = mpv.send(PlayerCmd::SetPaused(true));
                        }
                        (self.emit)(UiPatch::SleepTimer {
                            active: false,
                            label: String::new(),
                            mode_index: 0,
                        });
                        (self.emit)(UiPatch::Toast(String::from(self.lang().pick(
                            "Sleep timer: paused at end of track",
                            "Sleep timer: riproduzione messa in pausa a fine brano",
                        ))));
                    } else {
                        self.advance_track(true).await;
                    }
                }
                PlayerEvent::TrackError(err) => {
                    warn!(error = %err, "Player track error");
                    if let Some(cur) = self.queue.current().cloned() {
                        let _ = self.store.invalidate_cached_stream(cur.id.clone()).await;
                        // Retry fresh extraction once (e.g. stale cached URL after sleep or transient 403)
                        if self.retried_error_track_id.as_ref() != Some(&cur.id) {
                            self.retried_error_track_id = Some(cur.id.clone());
                            let resume_s =
                                (self.pos_ms > 500).then_some(self.pos_ms as f64 / 1000.0);
                            info!(track = %cur.id, "Retrying fresh stream extraction after player error");
                            self.start_track(cur, false, resume_s).await;
                            return;
                        }
                    }
                    self.retried_error_track_id = None;
                    (self.emit)(UiPatch::Toast(match self.lang() {
                        UiLang::En => format!("Audio error: {err}"),
                        UiLang::It => format!("Errore audio: {err}"),
                    }));
                    self.advance_track(true).await;
                }
            },
            InternalMsg::StreamResolved {
                generation,
                track,
                start_paused,
                start_pos_s,
                result,
            } => {
                if generation != self.play_generation {
                    return; // Stale extraction superseded by a newer track click
                }
                match result {
                    Ok(outcome) => {
                        for fail in outcome.failures {
                            let _ = self
                                .store
                                .log_extract_failure(track.id.clone(), fail.tier, fail.error)
                                .await;
                        }
                        let stream = outcome.stream;
                        if stream.source != ExtractSource::Cache {
                            let _ = self.store.put_cached_stream(stream.clone()).await;
                        }
                        self.last_extract_source = Some(stream.source.label());
                        (self.emit)(UiPatch::TrackInfo(Some(TrackInfo {
                            track_id: track.id.clone(),
                            itag: stream.itag,
                            mime: stream.mime.clone(),
                            bitrate_kbps: stream.bitrate_kbps,
                            source: stream.source.clone(),
                        })));

                        // Route through RangeProxy with Chunk-0 warm-up so libmpv receives the
                        // first 512 KiB immediately while guaranteeing HTTP 206 seeking.
                        let play_url = self
                            .proxy
                            .register_with_warmup(&stream, true)
                            .unwrap_or_else(|| stream.url.clone());

                        if let Some(ref mpv) = self.player {
                            let _ = mpv.send(PlayerCmd::LoadUrl {
                                url: play_url,
                                user_agent: stream.user_agent,
                                start_paused,
                                start_pos_s,
                            });
                        }
                    }
                    Err(YtError::YtDlpRequired) => {
                        self.pending_ytdlp_track = Some(track);
                        (self.emit)(UiPatch::PromptYtDlp);
                    }
                    Err(err) => {
                        error!(track = %track.id, error = %err, "All extraction tiers failed");
                        let _ = self
                            .store
                            .log_extract_failure(track.id.clone(), "all".into(), err.to_string())
                            .await;
                        (self.emit)(UiPatch::Toast(match self.lang() {
                            UiLang::En => {
                                format!("Couldn't play \"{}\", skipping to next", track.title)
                            }
                            UiLang::It => format!(
                                "Impossibile riprodurre «{}», passo al successivo",
                                track.title
                            ),
                        }));
                        self.advance_track(true).await;
                    }
                }
            }
            InternalMsg::CoverLoaded {
                track_id,
                width,
                height,
                rgba,
            } => {
                if self.queue.current().map(|t| &t.id) != Some(&track_id) {
                    return;
                }
                (self.emit)(UiPatch::CoverArt {
                    width,
                    height,
                    rgba: (*rgba).clone(),
                });
                // OKLCH accent extracted once per track; single-layer backdrop is pre-composited in UiBridge
                if let Some(accent) = extract_accent(&rgba, width, height, self.dark_mode) {
                    // Only updates accent if extraction returned a valid vivid color (zero black flash!)
                    (self.emit)(UiPatch::Accent(accent));
                }
            }
            InternalMsg::LyricsLoaded { track_id, model } => {
                let _ = self.store.put_cached_lyrics(model.clone()).await;
                if self.queue.current().map(|t| &t.id) != Some(&track_id) {
                    return;
                }
                self.current_lyrics = model.clone();
                self.last_active_lyric = -1;
                (self.emit)(UiPatch::Lyrics(model));
                self.update_active_lyric_line();
            }
            InternalMsg::TrackMetadataEnriched(enriched) => {
                let _ = self.store.upsert_track(enriched.clone()).await;
                if self.queue.update_track(&enriched) {
                    (self.emit)(UiPatch::Queue(self.queue.snapshot()));
                    self.persist_queue().await;
                }
                if self.queue.current().map(|t| &t.id) == Some(&enriched.id) {
                    let liked = self.liked_ids.contains(&enriched.id);
                    if self.dur_ms == 0 && enriched.duration_s > 0 {
                        self.dur_ms = u64::from(enriched.duration_s) * 1000;
                        (self.emit)(UiPatch::Position {
                            pos_ms: self.pos_ms,
                            dur_ms: self.dur_ms,
                        });
                    }
                    (self.emit)(UiPatch::NowPlaying {
                        track: Some(enriched),
                        liked,
                    });
                }
            }
            InternalMsg::RadioLoaded {
                tracks,
                continuation,
                append,
            } => {
                self.radio_fetching = false;
                self.radio_ctoken = continuation;
                if append {
                    let added = self.queue.append_radio_tracks(tracks);
                    if added > 0 {
                        (self.emit)(UiPatch::Queue(self.queue.snapshot()));
                        self.persist_queue().await;
                    }
                }
            }
            InternalMsg::HomeLoaded(res) => {
                self.home_loaded = res.is_ok();
                (self.emit)(UiPatch::HomeLoaded(res));
            }
            InternalMsg::ExploreLoaded(res) => {
                self.explore_loaded = res.is_ok();
                (self.emit)(UiPatch::ExploreLoaded(res));
            }
            InternalMsg::SearchLoaded {
                generation,
                is_live,
                result,
            } => {
                if generation == self.search_generation {
                    self.active_search_task = None;
                    (self.emit)(UiPatch::SearchLoaded { result, is_live });
                }
            }
            InternalMsg::SearchSuggestionsLoaded {
                generation,
                suggestions,
            } => {
                if generation == self.suggestions_generation {
                    self.suggestions_task = None;
                    (self.emit)(UiPatch::SearchSuggestionsLoaded(suggestions));
                }
            }
            InternalMsg::LiveSearchDebounced {
                generation,
                query,
                filter,
            } => {
                if generation == self.live_debounce_generation {
                    self.live_search_task = None;
                    self.ensure_search_page_active(query.clone(), filter);
                    (self.emit)(UiPatch::SearchLoading(true));
                    self.fetch_search(query, filter, true);
                }
            }
            InternalMsg::AlbumLoaded(res) => (self.emit)(UiPatch::AlbumLoaded(res)),
            InternalMsg::ArtistLoaded(res) => (self.emit)(UiPatch::ArtistLoaded(res)),
            InternalMsg::PlaylistLoaded(res) => (self.emit)(UiPatch::PlaylistLoaded(res)),
            InternalMsg::PlaylistAppended {
                playlist_id,
                tracks,
                continuation,
            } => (self.emit)(UiPatch::PlaylistAppended {
                playlist_id,
                tracks,
                continuation,
            }),
            InternalMsg::HealthCheckFinished(res) => {
                let now = Utc::now().timestamp();
                self.settings.last_health_check_utc = now;
                let _ = self.store.save_settings(self.settings.clone()).await;
                match res {
                    Ok(s) => {
                        info!(itag = s.itag, source = %s.source.label(), "Daily health check OK");
                        (self.emit)(UiPatch::HealthBanner(None));
                    }
                    Err(err) => {
                        warn!(error = %err, "Daily health check failed");
                        (self.emit)(UiPatch::HealthBanner(Some(HealthStatus {
                            ok: false,
                            message: format!(
                                "Avviso estrazione L1: {err}. Se la riproduzione fallisce, aggiorna RustyPipe o attiva yt-dlp."
                            ),
                            checked_at_utc: now,
                            last_extract_source: self.last_extract_source.clone(),
                        })));
                    }
                }
            }
            InternalMsg::YtDlpDownloadFinished(res) => match res {
                Ok(()) => {
                    (self.emit)(UiPatch::Toast(String::from(
                        "yt-dlp.exe pronto (Livello 3)",
                    )));
                    if let Some(track) = self.pending_ytdlp_track.take() {
                        self.start_track(track, false, None).await;
                    }
                }
                Err(err) => {
                    (self.emit)(UiPatch::Toast(format!("Download yt-dlp fallito: {err}")));
                    self.pending_ytdlp_track = None;
                }
            },
            InternalMsg::RemoteClientsChanged(_count) => {
                self.emit_remote_status(None);
            }
            InternalMsg::RemoteCollectionLoaded {
                source,
                tracks,
                index,
                shuffle,
            } => {
                if !tracks.is_empty() {
                    self.play_remote_track_list(tracks, index, shuffle, source)
                        .await;
                }
            }
            InternalMsg::ImportFinished(res) => {
                let succeeded = res.is_ok();
                (self.emit)(UiPatch::ImportProgress {
                    active: false,
                    done: usize::from(succeeded),
                    total: 1,
                    label: String::new(),
                });
                match res {
                    Ok(summary) => {
                        if let Ok(liked) = self.store.list_liked().await {
                            self.liked_ids = liked.iter().map(|t| t.id.clone()).collect();
                            (self.emit)(UiPatch::LikedLoaded(liked));
                        }
                        if let Ok(pls) = self.store.list_playlists().await {
                            (self.emit)(UiPatch::LocalPlaylists(pls));
                        }
                        if let Ok(saved) = self.store.list_saved_collections().await {
                            (self.emit)(UiPatch::SavedCollections(saved));
                        }
                        self.rebuild_personalized_home(false).await;
                        (self.emit)(UiPatch::Toast(format_import_summary(&summary)));
                    }
                    Err(err) => {
                        (self.emit)(UiPatch::Toast(format!("Importazione fallita: {err}")));
                    }
                }
            }
            InternalMsg::HomeForYouLoaded { seed_label, tracks } => {
                self.last_for_you_fetch =
                    Some((Instant::now(), seed_label.clone(), tracks.clone()));
                self.last_home_personal.for_you_seed = seed_label;
                self.last_home_personal.for_you_tracks = tracks;
                (self.emit)(UiPatch::HomePersonalized(self.last_home_personal.clone()));
            }
            InternalMsg::UpdateCheckFinished { manual, result } => {
                self.update_checking = false;
                self.settings.last_update_check_utc = Utc::now().timestamp();
                let _ = self.store.save_settings(self.settings.clone()).await;
                match result {
                    Ok(Some(info)) => {
                        let ver = info.version.clone();
                        self.pending_update = Some(info.clone());
                        (self.emit)(UiPatch::UpdateAvailable(Some(info)));
                        (self.emit)(UiPatch::UpdateStatus {
                            checking: false,
                            downloading: false,
                            progress_pct: 0,
                            status_text: match self.lang() {
                                UiLang::En => format!("New version v{ver} available on GitHub."),
                                UiLang::It => {
                                    format!("Nuova versione v{ver} disponibile su GitHub.")
                                }
                            },
                        });
                        if manual {
                            (self.emit)(UiPatch::Toast(match self.lang() {
                                UiLang::En => format!("Musik v{ver} available!"),
                                UiLang::It => format!("Disponibile Musik v{ver}!"),
                            }));
                        }
                    }
                    Ok(None) => {
                        self.pending_update = None;
                        (self.emit)(UiPatch::UpdateAvailable(None));
                        (self.emit)(UiPatch::UpdateStatus {
                            checking: false,
                            downloading: false,
                            progress_pct: 0,
                            status_text: match self.lang() {
                                UiLang::En => format!(
                                    "You're already on the latest version (v{}).",
                                    env!("CARGO_PKG_VERSION")
                                ),
                                UiLang::It => format!(
                                    "Sei già sull'ultima versione (v{}).",
                                    env!("CARGO_PKG_VERSION")
                                ),
                            },
                        });
                        if manual {
                            (self.emit)(UiPatch::Toast(match self.lang() {
                                UiLang::En => {
                                    format!("Musik v{} is up to date", env!("CARGO_PKG_VERSION"))
                                }
                                UiLang::It => {
                                    format!("Musik v{} è già aggiornata", env!("CARGO_PKG_VERSION"))
                                }
                            }));
                        }
                    }
                    Err(err) => {
                        (self.emit)(UiPatch::UpdateStatus {
                            checking: false,
                            downloading: false,
                            progress_pct: 0,
                            status_text: if manual {
                                format!("Controllo non riuscito: {err}")
                            } else {
                                String::new()
                            },
                        });
                        if manual {
                            (self.emit)(UiPatch::Toast(match self.lang() {
                                UiLang::En => format!("Couldn't check for updates: {err}"),
                                UiLang::It => {
                                    format!("Impossibile verificare aggiornamenti: {err}")
                                }
                            }));
                        }
                    }
                }
            }
            InternalMsg::UpdateDownloadFinished(res) => {
                self.update_downloading = false;
                match res {
                    Ok(()) => {
                        (self.emit)(UiPatch::UpdateStatus {
                            checking: false,
                            downloading: false,
                            progress_pct: 100,
                            status_text: String::from(self.lang().pick(
                                "Update ready, restarting…",
                                "Aggiornamento pronto, riavvio in corso…",
                            )),
                        });
                        let _ = self.cmd_tx.send(Command::Quit);
                    }
                    Err(err) => {
                        (self.emit)(UiPatch::UpdateStatus {
                            checking: false,
                            downloading: false,
                            progress_pct: 0,
                            status_text: match self.lang() {
                                UiLang::En => format!("Update failed: {err}"),
                                UiLang::It => format!("Aggiornamento non riuscito: {err}"),
                            },
                        });
                        (self.emit)(UiPatch::Toast(match self.lang() {
                            UiLang::En => format!("Update download failed: {err}"),
                            UiLang::It => format!("Download aggiornamento fallito: {err}"),
                        }));
                    }
                }
            }
        }
    }

    /// Zero-overhead local taste profiler (1:1 Android v0.1.8 parity):
    /// Computes weighted Top Artists & Heavy Rotation synchronously from SQLite (<0.2ms, 0 network),
    /// plus at most 1 cached radio RPC (30-min TTL) for "Scelti per te".
    async fn rebuild_personalized_home(&mut self, force_refresh_for_you: bool) {
        let recent = self.store.list_recent(25).await.unwrap_or_default();
        let most_played = self.store.list_most_played(25).await.unwrap_or_default();
        let liked = self.store.list_liked().await.unwrap_or_default();

        // 1. Weighted Top Artists from local listening history (most_played: +3, recent: +2, liked: +2)
        struct ArtistAcc {
            name: String,
            artist_id: Option<String>,
            thumb: String,
            seed_track: Option<Track>,
            score: u32,
        }
        let mut by_key: std::collections::HashMap<String, ArtistAcc> =
            std::collections::HashMap::new();
        let mut ingest = |tracks: &[Track], weight: u32| {
            for (rank, tr) in tracks.iter().enumerate() {
                let rank_bonus = (12usize.saturating_sub(rank) as u32) / 3;
                for art in &tr.artists {
                    let clean = art.name.trim();
                    if clean.is_empty() || is_placeholder_artist_name(clean) {
                        continue;
                    }
                    let key = clean.to_lowercase();
                    let entry = by_key.entry(key).or_insert_with(|| ArtistAcc {
                        name: clean.to_owned(),
                        artist_id: art.id.clone(),
                        thumb: tr.thumb.clone(),
                        seed_track: Some(tr.clone()),
                        score: 0,
                    });
                    entry.score += weight + rank_bonus;
                    if entry.artist_id.is_none() && art.id.is_some() {
                        entry.artist_id = art.id.clone();
                    }
                    if entry.thumb.is_empty() && !tr.thumb.is_empty() {
                        entry.thumb = tr.thumb.clone();
                    }
                }
            }
        };
        ingest(&most_played, 3);
        ingest(&recent, 2);
        ingest(&liked, 2);

        let mut ranked_artists: Vec<ArtistAcc> = by_key.into_values().collect();
        ranked_artists.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.name.cmp(&b.name)));
        let top_artists: Vec<HomeArtistPill> = ranked_artists
            .into_iter()
            .take(8)
            .map(|a| HomeArtistPill {
                name: a.name,
                artist_id: a.artist_id,
                thumb: a.thumb,
                seed_track: a.seed_track,
            })
            .collect();

        // 2. Heavy Rotation (up to 12 most played tracks)
        let heavy_rotation: Vec<Track> = most_played.iter().take(12).cloned().collect();

        // 3. Cached "Scelti per te" radio shelf (strictly capped at 1 RPC per 30 min)
        let cached_valid = !force_refresh_for_you
            && self
                .last_for_you_fetch
                .as_ref()
                .is_some_and(|(ts, _, _)| ts.elapsed().as_secs() < FOR_YOU_CACHE_SECS);

        let (for_you_seed, for_you_tracks) = if cached_valid {
            if let Some((_, seed, tracks)) = &self.last_for_you_fetch {
                (seed.clone(), tracks.clone())
            } else {
                (String::new(), Vec::new())
            }
        } else {
            (
                self.last_home_personal.for_you_seed.clone(),
                self.last_home_personal.for_you_tracks.clone(),
            )
        };

        self.last_home_personal = HomePersonalization {
            top_artists,
            heavy_rotation,
            for_you_seed,
            for_you_tracks,
        };
        (self.emit)(UiPatch::HomePersonalized(self.last_home_personal.clone()));

        if !cached_valid {
            let seed = most_played
                .first()
                .or_else(|| recent.first())
                .or_else(|| liked.first())
                .cloned();
            if let Some(seed_track) = seed {
                let seed_label = if !seed_track.artist_display().is_empty()
                    && !is_placeholder_artist_name(&seed_track.artist_display())
                {
                    seed_track.artist_display()
                } else {
                    seed_track.title.clone()
                };
                let yt = self.yt.clone();
                let tx = self.int_tx.clone();
                let audio_only = self.settings.audio_only_radio;
                let seed_id = seed_track.id.clone();
                tokio::spawn(async move {
                    if let Ok((tracks, _)) = yt.radio_tracks(&seed_id, audio_only).await {
                        let mut seen = HashSet::new();
                        seen.insert(seed_id.clone());
                        let fresh: Vec<Track> = tracks
                            .into_iter()
                            .filter(|t| seen.insert(t.id.clone()))
                            .take(14)
                            .collect();
                        if !fresh.is_empty() {
                            let _ = tx.send(InternalMsg::HomeForYouLoaded {
                                seed_label,
                                tracks: fresh,
                            });
                        }
                    }
                });
            }
        }
    }

    fn spawn_update_check(&mut self, manual: bool) {
        if self.update_checking {
            return;
        }
        self.update_checking = true;
        if manual {
            (self.emit)(UiPatch::UpdateStatus {
                checking: true,
                downloading: false,
                progress_pct: 0,
                status_text: String::from(self.lang().pick(
                    "Checking GitHub for updates…",
                    "Controllo aggiornamenti su GitHub…",
                )),
            });
        }
        let http = self.yt.http_client().clone();
        let tx = self.int_tx.clone();
        let current = env!("CARGO_PKG_VERSION").to_owned();
        tokio::spawn(async move {
            let result = updater::check_latest_release(&http, &current).await;
            let _ = tx.send(InternalMsg::UpdateCheckFinished { manual, result });
        });
    }

    fn spawn_update_download(&mut self) {
        if self.update_downloading {
            return;
        }
        let Some(info) = self.pending_update.clone() else {
            return;
        };
        if info.download_url.is_none() {
            glassmusic_win::open_url_in_browser(&info.html_url);
            return;
        }
        self.update_downloading = true;
        (self.emit)(UiPatch::UpdateStatus {
            checking: false,
            downloading: true,
            progress_pct: 2,
            status_text: match self.lang() {
                UiLang::En => format!("Downloading {}…", info.asset_name),
                UiLang::It => format!("Download di {} in corso…", info.asset_name),
            },
        });
        let http = self.yt.http_client().clone();
        let emit = Arc::clone(&self.emit);
        let tx = self.int_tx.clone();
        let current = env!("CARGO_PKG_VERSION").to_owned();
        let asset_name = info.asset_name.clone();
        tokio::spawn(async move {
            let res = updater::download_and_launch_windows_update(&http, &current, &info, |pct| {
                (emit)(UiPatch::UpdateStatus {
                    checking: false,
                    downloading: true,
                    progress_pct: pct,
                    status_text: format!("{asset_name}… {pct}%"),
                });
            })
            .await;
            let _ = tx.send(InternalMsg::UpdateDownloadFinished(res));
        });
    }

    fn spawn_file_import(&self, path_override: String, into_favorites: bool) {
        let store = self.store.clone();
        let yt = self.yt.clone();
        let emit = Arc::clone(&self.emit);
        let tx = self.int_tx.clone();
        tokio::spawn(async move {
            let target = if path_override.is_empty() {
                match tokio::task::spawn_blocking(glassmusic_win::pick_import_file)
                    .await
                    .ok()
                    .flatten()
                {
                    Some(p) => p,
                    None => return,
                }
            } else {
                std::path::PathBuf::from(path_override)
            };

            let file_name = target
                .file_name()
                .and_then(|s| s.to_str())
                .map(str::to_owned);
            (emit)(UiPatch::ImportProgress {
                active: true,
                done: 0,
                total: 0,
                label: format!("Lettura {}…", file_name.as_deref().unwrap_or("file")),
            });

            let bytes = match tokio::fs::read(&target).await {
                Ok(b) => b,
                Err(e) => {
                    let _ = tx.send(InternalMsg::ImportFinished(Err(format!(
                        "Could not read file: {e}"
                    ))));
                    return;
                }
            };

            let parsed = match tokio::task::spawn_blocking(move || {
                parse_import_bytes(&bytes, file_name.as_deref())
            })
            .await
            {
                Ok(Ok(p)) => p,
                Ok(Err(e)) => {
                    let _ = tx.send(InternalMsg::ImportFinished(Err(e)));
                    return;
                }
                Err(e) => {
                    let _ = tx.send(InternalMsg::ImportFinished(Err(e.to_string())));
                    return;
                }
            };

            let result = match parsed {
                ParsedImportSource::Direct(direct) => store
                    .apply_direct_import(direct)
                    .await
                    .map_err(|e| e.to_string()),
                ParsedImportSource::NeedsSearch {
                    source_label,
                    playlists,
                } => {
                    import_pending_playlists(
                        &store,
                        &yt,
                        source_label,
                        playlists,
                        into_favorites,
                        &emit,
                    )
                    .await
                }
            };
            let _ = tx.send(InternalMsg::ImportFinished(result));
        });
    }

    fn spawn_url_import(&self, raw_url: String, into_favorites: bool) {
        let store = self.store.clone();
        let yt = self.yt.clone();
        let emit = Arc::clone(&self.emit);
        let tx = self.int_tx.clone();
        tokio::spawn(async move {
            (emit)(UiPatch::ImportProgress {
                active: true,
                done: 0,
                total: 0,
                label: String::from("Lettura playlist dal link…"),
            });

            let fetched = match yt.fetch_external_link(&raw_url, into_favorites).await {
                Ok(f) => f,
                Err(e) => {
                    let _ = tx.send(InternalMsg::ImportFinished(Err(e)));
                    return;
                }
            };

            let result = match fetched {
                ExternalLinkImport::Direct(direct) => store
                    .apply_direct_import(direct)
                    .await
                    .map_err(|e| e.to_string()),
                ExternalLinkImport::Pending {
                    source_label,
                    playlist,
                } => {
                    import_pending_playlists(
                        &store,
                        &yt,
                        source_label,
                        vec![playlist],
                        into_favorites,
                        &emit,
                    )
                    .await
                }
            };
            let _ = tx.send(InternalMsg::ImportFinished(result));
        });
    }

    async fn start_track(&mut self, track: Track, start_paused: bool, start_pos_s: Option<f64>) {
        self.play_generation = self.play_generation.wrapping_add(1);
        let play_gen = self.play_generation;

        self.play_when_ready = !start_paused;
        self.play_state = PlayState::Loading;
        self.pos_ms = start_pos_s.map(|s| (s * 1000.0) as u64).unwrap_or(0);
        self.dur_ms = u64::from(track.duration_s) * 1000;
        if self.retried_error_track_id.as_ref() != Some(&track.id) {
            self.retried_error_track_id = None;
        }
        self.prefetched_track_id = None;
        self.listened_ms_accum = 0;
        self.play_event_logged_for = None;

        let _ = self.store.upsert_track(track.clone()).await;
        let liked = self.liked_ids.contains(&track.id);
        (self.emit)(UiPatch::NowPlaying {
            track: Some(track.clone()),
            liked,
        });
        (self.emit)(UiPatch::PlayState {
            state: PlayState::Loading,
            play_when_ready: self.play_when_ready,
        });
        (self.emit)(UiPatch::Position {
            pos_ms: self.pos_ms,
            dur_ms: self.dur_ms,
        });
        (self.emit)(UiPatch::TrackInfo(None));

        self.load_cover_and_lyrics(track.clone());
        self.maybe_extend_radio();
        self.persist_queue().await;

        // Check stream_cache first (10-min safety margin)
        let is_retry = self.retried_error_track_id.as_ref() == Some(&track.id);
        let store = self.store.clone();
        let yt = self.yt.clone();
        let quality = self.settings.audio_quality;
        let allow_ytdlp = self.settings.ytdlp_confirmed || self.paths.yt_dlp_path().exists();
        let tx = self.int_tx.clone();

        tokio::spawn(async move {
            let cached_ok = if !is_retry
                && let Ok(Some(cached)) = store.get_cached_stream(track.id.clone()).await
            {
                let adaptive_blocked =
                    yt.is_adaptive_po_backed_off() && !cached.mime.contains("(demux)");
                (!adaptive_blocked).then_some(cached)
            } else {
                None
            };
            let result = if let Some(cached) = cached_ok {
                Ok(glassmusic_yt::ExtractionOutcome {
                    stream: cached,
                    failures: Vec::new(),
                })
            } else {
                yt.resolve_stream_with_mode(&track.id, quality, allow_ytdlp, false, is_retry)
                    .await
            };
            let _ = tx.send(InternalMsg::StreamResolved {
                generation: play_gen,
                track,
                start_paused,
                start_pos_s,
                result,
            });
        });
    }

    async fn advance_track(&mut self, natural_eof: bool) {
        if let Some(next) = self.queue.advance(natural_eof).cloned() {
            (self.emit)(UiPatch::Queue(self.queue.snapshot()));
            self.start_track(next, false, None).await;
        } else {
            self.play_when_ready = false;
            self.play_state = PlayState::Ended;
            (self.emit)(UiPatch::PlayState {
                state: PlayState::Ended,
                play_when_ready: false,
            });
        }
    }

    async fn set_paused(&mut self, paused: bool) {
        self.play_when_ready = !paused;
        if let Some(ref mpv) = self.player {
            let _ = mpv.send(PlayerCmd::SetPaused(paused));
        }
        if paused {
            self.persist_queue().await;
        }
    }

    fn seek_to_ms(&mut self, ms: u64) {
        self.pos_ms = ms;
        if let Some(ref mpv) = self.player {
            let _ = mpv.send(PlayerCmd::SeekAbsolute(ms as f64 / 1000.0));
        }
        (self.emit)(UiPatch::Position {
            pos_ms: self.pos_ms,
            dur_ms: self.dur_ms,
        });
        self.update_active_lyric_line();
    }

    fn load_cover_and_lyrics(&mut self, track: Track) {
        // 1. Cover art (256px) -> blurred 96x96 backdrop + OKLCH accent
        if !track.thumb.is_empty() {
            let images = self.images.clone();
            let tx = self.int_tx.clone();
            let track_id = track.id.clone();
            let url = track.thumb.clone();
            tokio::spawn(async move {
                if let Some(img) = images.load(&url, 256).await {
                    let _ = tx.send(InternalMsg::CoverLoaded {
                        track_id,
                        width: img.width,
                        height: img.height,
                        rgba: img.rgba,
                    });
                }
            });
        }

        // 2. Enrich missing/placeholder metadata (e.g. "Song" artist or 0s duration from Search)
        //    BEFORE checking LRCLIB so lyrics matching always uses the true artist + duration,
        //    and reuse the returned `lyrics_id` for official YouTube Music lyrics fallback.
        self.current_lyrics = LyricsModel::default();
        self.last_active_lyric = -1;
        (self.emit)(UiPatch::Lyrics(LyricsModel::default()));

        let store = self.store.clone();
        let lyrics_client = self.lyrics_client.clone();
        let yt = self.yt.clone();
        let tx = self.int_tx.clone();
        tokio::spawn(async move {
            let mut track = track;
            let needs_enrichment = !track.has_valid_artist()
                || track.duration_s == 0
                || track.title == "Brano da link";
            let mut yt_lyrics_id: Option<String> = None;

            if needs_enrichment
                && let Ok((details, lid)) = yt.track_details_and_lyrics_id(&track.id).await
            {
                yt_lyrics_id = lid;
                let mut changed = false;
                if !track.has_valid_artist() && details.has_valid_artist() {
                    track.artists = details.artists;
                    changed = true;
                }
                if track.duration_s == 0 && details.duration_s > 0 {
                    track.duration_s = details.duration_s;
                    changed = true;
                }
                if track.album.is_none() && details.album.is_some() {
                    track.album = details.album;
                    changed = true;
                }
                if (track.title.is_empty() || track.title == "Brano da link")
                    && !details.title.is_empty()
                {
                    track.title = details.title;
                    changed = true;
                }
                if track.thumb.is_empty() && !details.thumb.is_empty() {
                    track.thumb = details.thumb;
                    changed = true;
                }
                if changed {
                    let _ = tx.send(InternalMsg::TrackMetadataEnriched(track.clone()));
                }
            }

            if let Ok(Some(cached)) = store.get_cached_lyrics(track.id.clone()).await {
                let _ = tx.send(InternalMsg::LyricsLoaded {
                    track_id: track.id,
                    model: cached,
                });
                return;
            }

            // 1. Run YouTube Music official timed lyrics (ANDROID_MUSIC LyricFind/Musixmatch) and
            //    SimpMusic Lyrics API concurrently — both are keyed directly by exact `videoId`!
            let mut plain_fallback: Option<LyricsModel> = None;
            let (yt_timed_res, simp_res) = tokio::join!(
                yt.youtube_timed_lyrics(&track.id, yt_lyrics_id.as_deref()),
                lyrics_client.fetch_simpmusic(&track),
            );

            if let Ok(Some(ytm)) = yt_timed_res {
                if ytm.kind == LyricsKind::Synced {
                    let _ = tx.send(InternalMsg::LyricsLoaded {
                        track_id: track.id,
                        model: ytm,
                    });
                    return;
                }
                if ytm.kind == LyricsKind::Plain {
                    plain_fallback = Some(ytm);
                }
            }

            if let Ok(Some(simp)) = simp_res {
                if simp.kind == LyricsKind::Synced {
                    let _ = tx.send(InternalMsg::LyricsLoaded {
                        track_id: track.id,
                        model: simp,
                    });
                    return;
                }
                if simp.kind == LyricsKind::Plain && plain_fallback.is_none() {
                    plain_fallback = Some(simp);
                }
            }

            // 2. Concurrent BetterLyrics (Apple Music TTML) + LRCLIB (strict verified)
            let (better_res, lrclib_res) = tokio::join!(
                lyrics_client.fetch_better_lyrics(&track),
                lyrics_client.fetch_lrclib(&track),
            );
            if let Ok(Some(better)) = better_res
                && better.kind == LyricsKind::Synced
            {
                let _ = tx.send(InternalMsg::LyricsLoaded {
                    track_id: track.id,
                    model: better,
                });
                return;
            }
            if let Ok(Some(lrc)) = lrclib_res {
                if lrc.kind == LyricsKind::Synced {
                    let _ = tx.send(InternalMsg::LyricsLoaded {
                        track_id: track.id,
                        model: lrc,
                    });
                    return;
                }
                if lrc.kind == LyricsKind::Plain && plain_fallback.is_none() {
                    plain_fallback = Some(lrc);
                }
            }

            // 3. YouTube manual (author-provided) timed captions -> line-synced karaoke
            if let Ok(Some(xml)) = yt.youtube_manual_captions_xml(&track.id).await {
                let lines = parse_youtube_captions_xml(&xml);
                if lines.len() >= 4 {
                    let _ = tx.send(InternalMsg::LyricsLoaded {
                        track_id: track.id.clone(),
                        model: LyricsModel {
                            track_id: Some(track.id),
                            kind: LyricsKind::Synced,
                            lines,
                            plain: String::new(),
                            provider: String::from("YouTube Captions"),
                        },
                    });
                    return;
                }
            }

            // 4. Verified plain lyrics fallback (YouTube Music / SimpMusic / LRCLIB)
            if let Some(plain_model) = plain_fallback {
                let _ = tx.send(InternalMsg::LyricsLoaded {
                    track_id: track.id,
                    model: plain_model,
                });
                return;
            }

            // 5. Fallback: desktop YouTube Music plain lyrics tied directly to this exact video_id
            let yt_plain = if let Some(lid) = yt_lyrics_id {
                yt.youtube_lyrics_by_id(&lid).await.ok().flatten()
            } else {
                yt.youtube_plain_lyrics(&track.id).await.ok().flatten()
            };
            if let Some(plain) = yt_plain {
                let _ = tx.send(InternalMsg::LyricsLoaded {
                    track_id: track.id.clone(),
                    model: LyricsModel {
                        track_id: Some(track.id),
                        kind: LyricsKind::Plain,
                        lines: Vec::new(),
                        plain,
                        provider: String::from("YouTube Music"),
                    },
                });
                return;
            }
            // Cache "none" with 7-day TTL so we don't spam providers on repeat listens
            let _ = tx.send(InternalMsg::LyricsLoaded {
                track_id: track.id.clone(),
                model: LyricsModel {
                    track_id: Some(track.id),
                    kind: LyricsKind::None,
                    lines: Vec::new(),
                    plain: String::new(),
                    provider: String::new(),
                },
            });
        });
    }

    fn update_active_lyric_line(&mut self) {
        if self.current_lyrics.kind != LyricsKind::Synced {
            return;
        }
        let next_idx = find_active_line(
            &self.current_lyrics.lines,
            self.pos_ms,
            self.settings.lyrics_offset_ms,
        )
        .map(|i| i as i32)
        .unwrap_or(-1);
        if next_idx != self.last_active_lyric {
            self.last_active_lyric = next_idx;
            (self.emit)(UiPatch::LyricsActiveLine(next_idx));
        }
    }

    fn maybe_prefetch_next(&mut self) {
        let Some(next_track) = self.queue.peek_next().cloned() else {
            return;
        };
        if self.prefetched_track_id.as_ref() == Some(&next_track.id) {
            return;
        }
        self.prefetched_track_id = Some(next_track.id.clone());

        let store = self.store.clone();
        let yt = self.yt.clone();
        let proxy = self.proxy.clone();
        let quality = self.settings.audio_quality;
        let allow_ytdlp = self.settings.ytdlp_confirmed || self.paths.yt_dlp_path().exists();
        tokio::spawn(async move {
            let cached_ok = store
                .get_cached_stream(next_track.id.clone())
                .await
                .ok()
                .flatten()
                .filter(|c| !(yt.is_adaptive_po_backed_off() && !c.mime.contains("(demux)")));
            if let Some(cached) = cached_ok {
                let _ = proxy.register_with_warmup(&cached, true);
                return;
            }
            if let Ok(outcome) = yt
                .resolve_stream(&next_track.id, quality, allow_ytdlp)
                .await
            {
                let _ = proxy.register_with_warmup(&outcome.stream, true);
                let _ = store.put_cached_stream(outcome.stream).await;
                debug!(track = %next_track.id, "Prefetched next track URL + Chunk-0 warm-up");
            }
        });
    }

    fn maybe_extend_radio(&mut self) {
        if self.radio_fetching || !self.queue.needs_radio_continuation() {
            return;
        }
        let Some(ctoken) = self.radio_ctoken.clone() else {
            return;
        };
        self.radio_fetching = true;
        let yt = self.yt.clone();
        let tx = self.int_tx.clone();
        let audio_only = self.settings.audio_only_radio;
        tokio::spawn(async move {
            match yt.radio_continuation(&ctoken, audio_only).await {
                Ok((tracks, next)) => {
                    let _ = tx.send(InternalMsg::RadioLoaded {
                        tracks,
                        continuation: next,
                        append: true,
                    });
                }
                Err(err) => warn!("Radio continuation failed: {err}"),
            }
        });
    }

    async fn toggle_like_track_obj(&mut self, track: Track) {
        if let Ok(liked) = self.store.toggle_like(track.clone()).await {
            if liked {
                self.liked_ids.insert(track.id.clone());
            } else {
                self.liked_ids.remove(&track.id);
            }
            if self.queue.current().map(|t| &t.id) == Some(&track.id) {
                (self.emit)(UiPatch::NowPlaying {
                    track: Some(track.clone()),
                    liked,
                });
            }
            if let Ok(all) = self.store.list_liked().await {
                (self.emit)(UiPatch::LikedLoaded(all));
            }
            (self.emit)(UiPatch::Toast(if liked {
                match self.lang() {
                    UiLang::En => format!("Added to Liked: {}", track.title),
                    UiLang::It => format!("Aggiunto ai Mi piace: {}", track.title),
                }
            } else {
                match self.lang() {
                    UiLang::En => format!("Removed from Liked: {}", track.title),
                    UiLang::It => format!("Rimosso dai Mi piace: {}", track.title),
                }
            }));
        }
    }

    async fn navigate_to(&mut self, page: PageRef, push_history: bool) {
        if !matches!(page, PageRef::Search { .. }) {
            self.cancel_search_debounces();
            self.cancel_active_search();
        }
        if push_history && self.nav_history.get(self.nav_index) != Some(&page) {
            self.nav_history.truncate(self.nav_index + 1);
            self.nav_history.push(page.clone());
            self.nav_index = self.nav_history.len() - 1;
        }
        (self.emit)(UiPatch::PageChanged {
            page: page.clone(),
            can_back: self.nav_index > 0,
            can_forward: self.nav_index + 1 < self.nav_history.len(),
        });

        match page {
            PageRef::Home => {
                if !self.home_loaded {
                    self.fetch_home();
                }
            }
            PageRef::Explore => {
                if !self.explore_loaded {
                    self.fetch_explore();
                }
            }
            PageRef::Album(id) => self.fetch_album(id),
            PageRef::Artist(id) => self.fetch_artist(id),
            PageRef::Playlist(id) => self.fetch_playlist(id),
            PageRef::Liked => {
                if let Ok(liked) = self.store.list_liked().await {
                    (self.emit)(UiPatch::LikedLoaded(liked));
                }
                if let Ok(saved) = self.store.list_saved_collections().await {
                    (self.emit)(UiPatch::SavedCollections(saved));
                }
            }
            PageRef::Recent => {
                if let Ok(recent) = self.store.list_recent(80).await {
                    (self.emit)(UiPatch::RecentLoaded(recent));
                }
            }
            PageRef::LocalPlaylist(id) => {
                if let Ok((Some(pl), tracks)) = self.store.get_playlist_tracks(id).await {
                    (self.emit)(UiPatch::LocalPlaylistTracks {
                        playlist: pl,
                        tracks,
                    });
                }
            }
            PageRef::Settings => {
                self.emit_storage_stats();
            }
            PageRef::Search { query, filter } => {
                self.last_search_query = query.clone();
                self.last_search_filter = filter;
                if query.is_empty() {
                    self.refresh_search_idle_lists().await;
                } else if !push_history {
                    self.fetch_search(query, filter, false);
                }
            }
            PageRef::NowPlaying => {}
        }
    }

    async fn trim_hidden_memory(&mut self) {
        self.hidden_trimmed = true;
        self.images.clear_ram_cache();
        let _ = self.store.shrink_memory().await;
        self.home_loaded = false;
        self.explore_loaded = false;
        // UiBridge drops off-screen Slint image models first, then trims the Windows working set.
        (self.emit)(UiPatch::ReleaseHiddenUiMemory);
        debug!("Released hidden tray caches and triggered UI memory trim");
    }

    async fn on_main_window_shown(&mut self) {
        self.main_visible = true;
        self.hidden_since = None;
        let was_trimmed = std::mem::replace(&mut self.hidden_trimmed, false);
        if was_trimmed {
            (self.emit)(UiPatch::RestoreHiddenUiThumbs);
        }
        let Some(active) = self.nav_history.get(self.nav_index).cloned() else {
            return;
        };
        match active {
            PageRef::Home => {
                if !self.home_loaded {
                    self.fetch_home();
                }
            }
            PageRef::Explore => {
                if !self.explore_loaded {
                    self.fetch_explore();
                }
            }
            PageRef::Album(id) if was_trimmed => self.fetch_album(id),
            PageRef::Artist(id) if was_trimmed => self.fetch_artist(id),
            PageRef::Playlist(id) if was_trimmed => self.fetch_playlist(id),
            PageRef::LocalPlaylist(id) if was_trimmed => {
                if let Ok((Some(pl), tracks)) = self.store.get_playlist_tracks(id).await {
                    (self.emit)(UiPatch::LocalPlaylistTracks {
                        playlist: pl,
                        tracks,
                    });
                }
            }
            PageRef::Search { query, filter } if was_trimmed && !query.is_empty() => {
                self.fetch_search(query, filter, false);
            }
            PageRef::Liked if was_trimmed => {
                if let Ok(liked) = self.store.list_liked().await {
                    (self.emit)(UiPatch::LikedLoaded(liked));
                }
                if let Ok(saved) = self.store.list_saved_collections().await {
                    (self.emit)(UiPatch::SavedCollections(saved));
                }
            }
            PageRef::Recent if was_trimmed => {
                if let Ok(recent) = self.store.list_recent(80).await {
                    (self.emit)(UiPatch::RecentLoaded(recent));
                }
            }
            _ => {}
        }
    }

    fn fetch_home(&self) {
        let yt = self.yt.clone();
        let tx = self.int_tx.clone();
        tokio::spawn(async move {
            let res = yt.home_feed().await.map_err(|e| e.to_string());
            let _ = tx.send(InternalMsg::HomeLoaded(res));
        });
    }

    fn fetch_explore(&self) {
        let yt = self.yt.clone();
        let tx = self.int_tx.clone();
        tokio::spawn(async move {
            let res = yt.explore_feed().await.map_err(|e| e.to_string());
            let _ = tx.send(InternalMsg::ExploreLoaded(res));
        });
    }

    fn cancel_search_debounces(&mut self) {
        self.suggestions_generation = self.suggestions_generation.wrapping_add(1);
        self.live_debounce_generation = self.live_debounce_generation.wrapping_add(1);
        if let Some(handle) = self.suggestions_task.take() {
            handle.abort();
        }
        if let Some(handle) = self.live_search_task.take() {
            handle.abort();
        }
    }

    fn cancel_active_search(&mut self) {
        self.search_generation = self.search_generation.wrapping_add(1);
        if let Some(handle) = self.active_search_task.take() {
            handle.abort();
        }
    }

    fn ensure_search_page_active(&mut self, query: String, filter: SearchFilter) {
        let page = PageRef::Search { query, filter };
        if matches!(
            self.nav_history.get(self.nav_index),
            Some(PageRef::Search { .. })
        ) {
            self.nav_history[self.nav_index] = page;
        } else {
            self.nav_history.truncate(self.nav_index + 1);
            self.nav_history.push(page);
            self.nav_index = self.nav_history.len() - 1;
            (self.emit)(UiPatch::SearchPageActivated {
                can_back: self.nav_index > 0,
                can_forward: false,
            });
        }
    }

    async fn refresh_search_idle_lists(&self) {
        if let Ok(hist) = self.store.list_search_history(12).await {
            (self.emit)(UiPatch::SearchHistory(hist));
        }
        if let Ok(recent) = self.store.list_recent(80).await {
            (self.emit)(UiPatch::RecentLoaded(recent));
        }
    }

    fn fetch_search(&mut self, query: String, filter: SearchFilter, is_live: bool) {
        self.cancel_active_search();
        let generation = self.search_generation;
        let yt = self.yt.clone();
        let tx = self.int_tx.clone();
        self.active_search_task = Some(tokio::spawn(async move {
            let res = yt.search(&query, filter).await.map_err(|e| e.to_string());
            let _ = tx.send(InternalMsg::SearchLoaded {
                generation,
                is_live,
                result: res,
            });
        }));
    }

    fn fetch_album(&self, id: String) {
        let yt = self.yt.clone();
        let store = self.store.clone();
        let tx = self.int_tx.clone();
        tokio::spawn(async move {
            let saved = store.is_collection_saved(id.clone()).await.unwrap_or(false);
            let res = yt
                .album(&id)
                .await
                .map(|a| (a, saved))
                .map_err(|e| e.to_string());
            let _ = tx.send(InternalMsg::AlbumLoaded(res));
        });
    }

    fn fetch_artist(&self, id: String) {
        let yt = self.yt.clone();
        let tx = self.int_tx.clone();
        tokio::spawn(async move {
            let res = yt.artist(&id).await.map_err(|e| e.to_string());
            let _ = tx.send(InternalMsg::ArtistLoaded(res));
        });
    }

    fn fetch_playlist(&self, id: String) {
        let yt = self.yt.clone();
        let store = self.store.clone();
        let tx = self.int_tx.clone();
        tokio::spawn(async move {
            let saved = store.is_collection_saved(id.clone()).await.unwrap_or(false);
            let res = yt
                .playlist(&id)
                .await
                .map(|p| (p, saved))
                .map_err(|e| e.to_string());
            let _ = tx.send(InternalMsg::PlaylistLoaded(res));
        });
    }

    fn spawn_health_check(&self) {
        let yt = self.yt.clone();
        let tx = self.int_tx.clone();
        tokio::spawn(async move {
            let res = yt.run_health_check().await;
            let _ = tx.send(InternalMsg::HealthCheckFinished(res));
        });
    }

    fn emit_storage_stats(&self) {
        (self.emit)(UiPatch::StorageStats {
            img_cache_bytes: self.images.disk_used_bytes(),
            db_bytes: self.store.db_size_bytes(),
        });
    }

    async fn persist_queue(&self) {
        let persisted = self.queue.to_persisted(self.pos_ms);
        let _ = self.store.save_queue_state(persisted).await;
    }

    fn set_sleep_timer(&mut self, mode: SleepTimerMode) {
        self.sleep_timer_mode = mode;
        match mode {
            SleepTimerMode::Off => {
                self.sleep_deadline = None;
                (self.emit)(UiPatch::SleepTimer {
                    active: false,
                    label: String::new(),
                    mode_index: 0,
                });
                (self.emit)(UiPatch::Toast(String::from(
                    self.lang()
                        .pick("Sleep timer off", "Sleep timer disattivato"),
                )));
            }
            SleepTimerMode::EndOfTrack => {
                self.sleep_deadline = None;
                (self.emit)(UiPatch::SleepTimer {
                    active: true,
                    label: String::from(self.lang().pick("End of track", "Fine brano")),
                    mode_index: mode.to_index(),
                });
                (self.emit)(UiPatch::Toast(String::from(self.lang().pick(
                    "Sleep timer active: pause at end of track",
                    "Sleep timer attivo: pausa a fine brano",
                ))));
            }
            SleepTimerMode::Minutes(mins) => {
                let secs = u64::from(mins.max(1)) * 60;
                self.sleep_deadline = Some(Instant::now() + Duration::from_secs(secs));
                (self.emit)(UiPatch::SleepTimer {
                    active: true,
                    label: format_duration_s(secs as u32),
                    mode_index: mode.to_index(),
                });
                (self.emit)(UiPatch::Toast(match self.lang() {
                    UiLang::En => format!("Sleep timer set to {mins} min"),
                    UiLang::It => format!("Sleep timer impostato a {mins} min"),
                }));
            }
        }
    }

    fn tick_sleep_timer(&mut self) {
        let Some(deadline) = self.sleep_deadline else {
            return;
        };
        let now = Instant::now();
        if now >= deadline {
            self.sleep_deadline = None;
            self.sleep_timer_mode = SleepTimerMode::Off;
            self.play_when_ready = false;
            if let Some(ref mpv) = self.player {
                let _ = mpv.send(PlayerCmd::SetPaused(true));
            }
            (self.emit)(UiPatch::SleepTimer {
                active: false,
                label: String::new(),
                mode_index: 0,
            });
            (self.emit)(UiPatch::Toast(String::from(self.lang().pick(
                "Sleep timer expired — playback paused",
                "Sleep timer scaduto — riproduzione in pausa",
            ))));
        } else {
            let rem_s = deadline.duration_since(now).as_secs().max(1) as u32;
            (self.emit)(UiPatch::SleepTimer {
                active: true,
                label: format_duration_s(rem_s),
                mode_index: self.sleep_timer_mode.to_index(),
            });
        }
    }

    async fn play_remote_track_list(
        &mut self,
        tracks: Vec<Track>,
        index: usize,
        shuffle: bool,
        source: QueueSource,
    ) {
        if tracks.is_empty() {
            return;
        }
        let clamped = index.min(tracks.len() - 1);
        self.queue.play_list(tracks, clamped, source);
        if shuffle && !self.queue.snapshot().shuffle {
            self.queue.toggle_shuffle();
        }
        self.radio_ctoken = None;
        (self.emit)(UiPatch::Queue(self.queue.snapshot()));
        if let Some(cur) = self.queue.current().cloned() {
            self.start_track(cur, false, None).await;
        }
    }

    async fn sync_remote_server(&mut self) {
        // Stop any existing server first
        let prev = self.connect_slot.lock().ok().and_then(|mut g| g.take());
        if let Some(old) = prev {
            old.shutdown();
        }

        if !self.settings.remote_enabled {
            self.emit_remote_status(None);
            return;
        }

        if self.settings.remote_token.trim().is_empty() {
            self.settings.remote_token = generate_token();
            let _ = self.store.save_settings(self.settings.clone()).await;
        }

        let tx_clients = self.int_tx.clone();
        let on_clients = Arc::new(move |count: usize| {
            let _ = tx_clients.send(InternalMsg::RemoteClientsChanged(count));
        });

        match ConnectServer::start(
            self.settings.remote_port,
            self.settings.remote_token.clone(),
            self.cmd_tx.clone(),
            self.yt.clone(),
            self.store.clone(),
            on_clients,
        )
        .await
        {
            Ok(handle) => {
                self.populate_remote_state(&handle);
                if let Ok(mut guard) = self.connect_slot.lock() {
                    *guard = Some(handle);
                }
                self.emit_remote_status(None);
            }
            Err(err) => {
                warn!("Musik Connect failed to start: {err}");
                self.emit_remote_status(Some(err));
            }
        }
    }

    fn populate_remote_state(&self, handle: &ConnectHandle) {
        let q = self.queue.snapshot();
        let cur = self.queue.current().cloned();
        let liked = cur.as_ref().is_some_and(|t| self.liked_ids.contains(&t.id));
        handle.update_state(|st| {
            st.now_playing = cur.as_ref().map(RemoteTrack::from_track);
            st.liked = liked;
            st.set_play_state(&self.play_state, self.play_when_ready);
            st.pos_ms = self.pos_ms;
            st.dur_ms = self.dur_ms;
            st.volume = self.settings.volume;
            st.muted = self.muted;
            st.shuffle = q.shuffle;
            st.set_repeat(q.repeat);
            st.eq_preset = self.settings.eq_preset.to_index();
            st.queue = q.items.iter().map(RemoteTrack::from_track).collect();
            st.queue_index = q.current_index;
            st.lyrics_kind = self.current_lyrics.kind.as_str().to_owned();
            st.lyrics_provider = self.current_lyrics.provider.clone();
            st.lyrics_lines = self.current_lyrics.lines.clone();
            st.lyrics_plain = self.current_lyrics.plain.clone();
            st.lyrics_active_index = self.last_active_lyric;
        });
    }

    fn emit_remote_status(&self, error: Option<String>) {
        let handle = self.connect_slot.lock().ok().and_then(|g| g.clone());
        match handle {
            Some(h) if self.settings.remote_enabled => {
                let (qr_size, qr_rgba) = h.render_pair_qr(220);
                (self.emit)(UiPatch::RemoteStatus {
                    enabled: true,
                    listening: true,
                    pair_url: h.pair_url(),
                    display_addr: h.display_addr(),
                    clients_count: h.client_count(),
                    qr_rgba,
                    qr_size,
                    error,
                });
            }
            _ => {
                (self.emit)(UiPatch::RemoteStatus {
                    enabled: self.settings.remote_enabled,
                    listening: false,
                    pair_url: String::new(),
                    display_addr: String::new(),
                    clients_count: 0,
                    qr_rgba: Vec::new(),
                    qr_size: 0,
                    error,
                });
            }
        }
    }

    async fn handle_shutdown(&mut self) {
        info!("AppController shutting down cleanly");
        if let Ok(mut guard) = self.connect_slot.lock()
            && let Some(h) = guard.take()
        {
            h.shutdown();
        }
        (self.emit)(UiPatch::QuitApp);
        self.persist_queue().await;
        let _ = self.store.save_settings(self.settings.clone()).await;
        if let Some(mut mpv) = self.player.take() {
            mpv.shutdown();
        }
        self.store.shutdown().await;
        if let Some(ack) = self.shutdown_ack.take() {
            let _ = ack.try_send(());
        }
    }
}

fn mirror_patch_to_connect(
    handle: &ConnectHandle,
    patch: &UiPatch,
    last_pos: &Arc<std::sync::Mutex<(Instant, u64)>>,
) {
    match patch {
        UiPatch::NowPlaying { track, liked } => {
            handle.update_state_if_connected(|st| {
                st.now_playing = track.as_ref().map(RemoteTrack::from_track);
                st.liked = *liked;
            });
        }
        UiPatch::PlayState {
            state,
            play_when_ready,
        } => {
            handle.update_state_if_connected(|st| {
                st.set_play_state(state, *play_when_ready);
            });
        }
        UiPatch::Position { pos_ms, dur_ms } => {
            let should_broadcast = if let Ok(mut g) = last_pos.lock() {
                let elapsed = g.0.elapsed();
                let jump = pos_ms.abs_diff(g.1) > 1_200;
                if jump || elapsed >= Duration::from_millis(1_000) {
                    *g = (Instant::now(), *pos_ms);
                    true
                } else {
                    false
                }
            } else {
                true
            };
            if should_broadcast {
                handle.update_state_if_connected(|st| {
                    st.pos_ms = *pos_ms;
                    st.dur_ms = *dur_ms;
                });
            }
        }
        UiPatch::Volume { volume, muted } => {
            handle.update_state_if_connected(|st| {
                st.volume = *volume;
                st.muted = *muted;
            });
        }
        UiPatch::TrackInfo(info) => {
            let badge = info
                .as_ref()
                .map(|ti| {
                    let codec = if ti.mime.contains("opus") || ti.itag == 251 || ti.itag == 250 {
                        "OPUS"
                    } else {
                        "AAC"
                    };
                    if ti.bitrate_kbps > 0 {
                        format!("{codec} {}k", ti.bitrate_kbps)
                    } else {
                        codec.to_owned()
                    }
                })
                .unwrap_or_default();
            handle.update_state_if_connected(|st| {
                st.codec_badge = badge;
            });
        }
        UiPatch::Queue(q) => {
            handle.update_state_if_connected(|st| {
                st.queue = q.items.iter().map(RemoteTrack::from_track).collect();
                st.queue_index = q.current_index;
                st.shuffle = q.shuffle;
                st.set_repeat(q.repeat);
            });
        }
        UiPatch::Accent(rgb) => {
            handle.update_state_if_connected(|st| {
                st.accent = [rgb.r, rgb.g, rgb.b];
            });
        }
        UiPatch::Lyrics(model) => {
            handle.update_state_if_connected(|st| {
                st.lyrics_kind = model.kind.as_str().to_owned();
                st.lyrics_provider = model.provider.clone();
                st.lyrics_lines = model.lines.clone();
                st.lyrics_plain = model.plain.clone();
                st.lyrics_active_index = -1;
            });
        }
        UiPatch::LyricsActiveLine(idx) => {
            handle.update_state_if_connected(|st| {
                st.lyrics_active_index = *idx;
            });
        }
        UiPatch::SleepTimer {
            active,
            label,
            mode_index,
        } => {
            handle.update_state_if_connected(|st| {
                st.sleep_timer_active = *active;
                st.sleep_timer_label = label.clone();
                st.sleep_timer_mode = *mode_index;
            });
        }
        UiPatch::Settings(s) => {
            handle.update_state_if_connected(|st| {
                st.eq_preset = s.eq_preset.to_index();
            });
        }
        _ => {}
    }
}

fn parse_video_id_from_arg(arg: &str) -> Option<String> {
    if arg == "SHOW" || arg.trim().is_empty() {
        return None;
    }
    if let Some(id) = arg
        .strip_prefix("musik://watch/")
        .or_else(|| arg.strip_prefix("glassmusic://watch/"))
    {
        return Some(id.trim().to_owned());
    }
    if let Ok(parsed) = url::Url::parse(arg) {
        for (k, v) in parsed.query_pairs() {
            if k == "v" && !v.is_empty() {
                return Some(v.into_owned());
            }
        }
    }
    None
}

pub fn format_total_duration(tracks: &[Track]) -> String {
    let total_s: u32 = tracks.iter().map(|t| t.duration_s).sum();
    format!("{} · {}", tracks.len(), format_duration_s(total_s))
}

async fn import_pending_playlists(
    store: &Store,
    yt: &YtClient,
    source_label: String,
    playlists: Vec<PendingPlaylistImport>,
    force_favorites: bool,
    emit: &PatchSink,
) -> Result<ImportSummary, String> {
    let total_queries: usize = playlists.iter().map(|p| p.queries.len()).sum();
    if total_queries == 0 {
        return Err(String::from("No tracks found to import"));
    }

    let now = Utc::now().timestamp();
    let mut direct = DirectLibraryImport {
        source_label: source_label.clone(),
        ..Default::default()
    };
    let mut total_unresolved = 0usize;
    let mut completed_before = 0usize;

    for pl in playlists {
        let emit_cb = Arc::clone(emit);
        let pl_name = pl.name.clone();
        let (matched, unresolved) = yt
            .resolve_pending_tracks(&pl.queries, move |done, _sub_total, title| {
                let overall = completed_before + done;
                (emit_cb)(UiPatch::ImportProgress {
                    active: true,
                    done: overall,
                    total: total_queries,
                    label: format!("{pl_name} ({overall}/{total_queries}): {title}"),
                });
            })
            .await;
        completed_before += pl.queries.len();
        total_unresolved += unresolved;

        let tids: Vec<String> = matched.iter().map(|t| t.id.as_str().to_owned()).collect();
        direct.tracks.extend(matched);

        if force_favorites || pl.as_liked {
            for id in tids {
                direct.liked_ids.push((id, now));
            }
        } else if !tids.is_empty() {
            direct.playlists.push(ExportedPlaylist {
                name: pl.name,
                created_at: now,
                yt_id: None,
                track_ids: tids,
            });
        }
    }

    let mut summary = store
        .apply_direct_import(direct)
        .await
        .map_err(|e| e.to_string())?;
    summary.unresolved_count = total_unresolved;
    Ok(summary)
}

fn format_import_summary(s: &ImportSummary) -> String {
    let mut parts = Vec::new();
    if s.liked_added > 0 {
        parts.push(format!("{} liked", s.liked_added));
    }
    if s.playlists_added > 0 {
        parts.push(format!("{} playlist", s.playlists_added));
    }
    if s.playlist_tracks_added > 0 {
        parts.push(format!("{} playlist tracks", s.playlist_tracks_added));
    }
    if s.saved_collections_added > 0 {
        parts.push(format!("{} saved collections", s.saved_collections_added));
    }
    let body = if parts.is_empty() {
        String::from("no new items (all already present)")
    } else {
        parts.join(", ")
    };
    if s.unresolved_count > 0 {
        format!(
            "Imported from {}: {} ({} not matched)",
            s.source_label, body, s.unresolved_count
        )
    } else {
        format!("Imported from {}: {}", s.source_label, body)
    }
}
