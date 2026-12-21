use chrono::Utc;
use glassmusic_core::{
    AudioQuality, DirectLibraryImport, ExportedPlaylist, ExtractSource, ImportSummary, LyricsKind,
    LyricsModel, PendingPlaylistImport, SavedCollection, SearchFilter, Track, TrackId,
};
use glassmusic_lyrics::{LyricsClient, parse_youtube_captions_xml};
use glassmusic_store::{ParsedImportSource, Store, parse_import_bytes};
use glassmusic_yt::{Catalog, ExternalLinkImport, RangeProxy, YtClient, build_mobile_http_builder};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::Duration;
use tokio::runtime::Runtime;
use tracing::{info, warn};

/// Global singleton holding the mobile Rust engine:
/// 2 Tokio worker threads + 16 idle-expiring blocking threads (for parallel Android DNS lookups)
/// + 1 SQLite thread + local loopback RangeProxy with hot-swappable HTTP pool.
static ENGINE: OnceLock<Arc<MusikAndroidEngine>> = OnceLock::new();

struct NetworkClients {
    yt: YtClient,
    lyrics: LyricsClient,
}

#[derive(Debug, Clone, Default, Serialize)]
struct ImportProgressState {
    active: bool,
    done: usize,
    total: usize,
    label: String,
}

pub struct MusikAndroidEngine {
    rt: Runtime,
    store: Store,
    net: RwLock<NetworkClients>,
    proxy: RangeProxy,
    rp_dir: PathBuf,
    lang: String,
    import_progress: Arc<RwLock<ImportProgressState>>,
}

fn build_android_http_client() -> Result<reqwest::Client, String> {
    // Rely on connect_timeout(8s) + read_timeout(12s) + TCP_USER_TIMEOUT(15s) from
    // `build_mobile_http_builder()` instead of a hard total-body `.timeout(18s)`, so slow-but-
    // active 4G/5G audio chunks and offline downloads are never aborted mid-body!
    build_mobile_http_builder()
        .user_agent(concat!("Musik/", env!("CARGO_PKG_VERSION"), " (Android)"))
        .build()
        .map_err(|e| format!("HTTP client init failed: {e}"))
}

fn is_transport_error(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    lower.contains("error sending request")
        || lower.contains("connection reset")
        || lower.contains("connection closed")
        || lower.contains("broken pipe")
        || lower.contains("unexpected eof")
        || lower.contains("timed out")
        || lower.contains("timeout")
        || lower.contains("http error")
        || lower.contains("network:")
}

#[derive(Debug, Serialize)]
struct RpcResponse<T: Serialize> {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn ok_json<T: Serialize>(data: T) -> String {
    serde_json::to_string(&RpcResponse {
        ok: true,
        data: Some(data),
        error: None,
    })
    .unwrap_or_else(|e| err_json(format!("JSON encode failed: {e}")))
}

fn err_json(msg: impl Into<String>) -> String {
    serde_json::to_string(&RpcResponse::<Value> {
        ok: false,
        data: None,
        error: Some(msg.into()),
    })
    .unwrap_or_else(|_| String::from(r#"{"ok":false,"error":"serialization error"}"#))
}

impl MusikAndroidEngine {
    /// Initializes the shared Rust engine inside `data_dir` (e.g. Android `context.filesDir`).
    /// Configured for mobile RAM, battery, and 4G/5G network resilience:
    /// - 2 Tokio worker threads so CPU-bound deobfuscation never stalls local RangeProxy streaming
    /// - Up to 16 blocking threads (idle-exiting after 10s) so slow mobile DNS lookups on external
    ///   lyrics providers can never starve YouTube stream extraction or RangeProxy
    /// - SQLite WAL with 2 MB page cache + `PRAGMA shrink_memory`
    /// - Hot-swappable HTTP/1.1 mobile sockets reset automatically on Android network changes
    pub fn open(data_dir: impl AsRef<Path>, lang: &str) -> Result<Self, String> {
        let root = data_dir.as_ref().to_path_buf();
        let db_dir = root.join("data");
        let rp_dir = root.join("rustypipe");
        let _ = std::fs::create_dir_all(&db_dir);
        let _ = std::fs::create_dir_all(&rp_dir);

        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .max_blocking_threads(16)
            .thread_keep_alive(Duration::from_secs(10))
            .thread_name("musik-core")
            .enable_all()
            .build()
            .map_err(|e| format!("Tokio runtime init failed: {e}"))?;

        let store =
            Store::open(db_dir.join("musik.db")).map_err(|e| format!("SQLite init failed: {e}"))?;

        let http = build_android_http_client()?;

        let settings = rt.block_on(store.load_settings()).unwrap_or_default();
        let yt = YtClient::new_with_language(
            http.clone(),
            rp_dir.clone(),
            settings.visitor_data.clone(),
            PathBuf::new(),
            None,
            lang,
        )
        .map_err(|e| format!("YouTube client init failed: {e}"))?;

        let proxy = rt
            .block_on(RangeProxy::start(http.clone()))
            .map_err(|e| format!("RangeProxy start failed: {e}"))?;
        let lyrics = LyricsClient::new(http);

        // Pre-warm visitorData quietly in background if absent
        let yt_bg = yt.clone();
        let store_bg = store.clone();
        rt.spawn(async move {
            if let Some(vd) = yt_bg.ensure_visitor_data().await
                && let Ok(mut s) = store_bg.load_settings().await
                && s.visitor_data.as_deref() != Some(vd.as_str())
            {
                s.visitor_data = Some(vd);
                let _ = store_bg.save_settings(s).await;
            }
        });

        Ok(Self {
            rt,
            store,
            net: RwLock::new(NetworkClients { yt, lyrics }),
            proxy,
            rp_dir,
            lang: lang.to_owned(),
            import_progress: Arc::new(RwLock::new(ImportProgressState::default())),
        })
    }

    fn yt(&self) -> YtClient {
        self.net
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .yt
            .clone()
    }

    fn lyrics_client(&self) -> LyricsClient {
        self.net
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .lyrics
            .clone()
    }

    /// Rebuilds fresh HTTP/RustyPipe/Lyrics/RangeProxy clients to drop zombie sockets after
    /// Android Wi-Fi↔cellular handovers, carrier NAT drops, or transient transport errors.
    pub fn reset_network(&self) -> Result<(), String> {
        let visitor_data = self.yt().current_visitor_data();
        let http = build_android_http_client()?;
        let new_yt = YtClient::new_with_language(
            http.clone(),
            self.rp_dir.clone(),
            visitor_data,
            PathBuf::new(),
            None,
            &self.lang,
        )
        .map_err(|e| format!("YouTube client rebuild failed: {e}"))?;
        let new_lyrics = LyricsClient::new(http.clone());
        {
            let mut guard = self.net.write().unwrap_or_else(|e| e.into_inner());
            guard.yt = new_yt;
            guard.lyrics = new_lyrics;
        }
        self.proxy.replace_http(http);
        // GoogleVideo URLs are IP-bound; drop ephemeral stream_cache rows asynchronously on reset
        let store = self.store.clone();
        self.rt.spawn(async move {
            let _ = store.clear_stream_cache().await;
        });
        info!("Reset Rust HTTP/RustyPipe/RangeProxy sockets");
        Ok(())
    }

    /// Synchronous JSON-RPC dispatcher meant to be invoked from Kotlin on `Dispatchers.IO`.
    pub fn dispatch(&self, method: &str, payload: &str) -> String {
        let parsed: Value = if payload.trim().is_empty() {
            Value::Object(Default::default())
        } else {
            match serde_json::from_str(payload) {
                Ok(v) => v,
                Err(e) => return err_json(format!("Invalid JSON payload: {e}")),
            }
        };

        self.rt.block_on(self.dispatch_async(method, parsed))
    }

    async fn dispatch_async(&self, method: &str, args: Value) -> String {
        match method {
            "reset_network" => match self.reset_network() {
                Ok(()) => ok_json(true),
                Err(e) => err_json(e),
            },
            "home" => match self.yt().home_feed().await {
                Ok(shelves) => ok_json(shelves),
                Err(e) if is_transport_error(&e.to_string()) => {
                    let _ = self.reset_network();
                    match self.yt().home_feed().await {
                        Ok(shelves) => ok_json(shelves),
                        Err(e2) => err_json(e2.to_string()),
                    }
                }
                Err(e) => err_json(e.to_string()),
            },
            "explore" => match self.yt().explore_feed().await {
                Ok(shelves) => ok_json(shelves),
                Err(e) if is_transport_error(&e.to_string()) => {
                    let _ = self.reset_network();
                    match self.yt().explore_feed().await {
                        Ok(shelves) => ok_json(shelves),
                        Err(e2) => err_json(e2.to_string()),
                    }
                }
                Err(e) => err_json(e.to_string()),
            },
            "search" => {
                fn default_true() -> bool {
                    true
                }
                #[derive(Deserialize)]
                struct Args {
                    query: String,
                    #[serde(default)]
                    filter: String,
                    #[serde(default = "default_true")]
                    record_history: bool,
                }
                let Ok(a) = serde_json::from_value::<Args>(args) else {
                    return err_json("Missing search query");
                };
                let filter = parse_search_filter(&a.filter);
                let trimmed = a.query.trim().to_owned();
                if trimmed.is_empty() {
                    return err_json("Empty query");
                }
                if a.record_history {
                    let _ = self.store.add_search_history(trimmed.clone()).await;
                }
                match self.yt().search(&trimmed, filter).await {
                    Ok(res) => ok_json(res),
                    Err(e) if is_transport_error(&e.to_string()) => {
                        let _ = self.reset_network();
                        match self.yt().search(&trimmed, filter).await {
                            Ok(res) => ok_json(res),
                            Err(e2) => err_json(e2.to_string()),
                        }
                    }
                    Err(e) => err_json(e.to_string()),
                }
            }
            "search_suggestions" => {
                let query = args
                    .get("query")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_owned();
                if query.is_empty() {
                    return ok_json(glassmusic_core::SearchSuggestions::default());
                }
                match self.yt().search_suggestions(&query).await {
                    Ok(res) => ok_json(res),
                    Err(e) => err_json(e.to_string()),
                }
            }
            "search_history" => match self.store.list_search_history(12).await {
                Ok(items) => ok_json(items),
                Err(e) => err_json(e.to_string()),
            },
            "clear_search_history" => match self.store.clear_search_history().await {
                Ok(()) => ok_json(true),
                Err(e) => err_json(e.to_string()),
            },
            "album" => {
                let id = args.get("id").and_then(Value::as_str).unwrap_or("");
                if id.is_empty() {
                    return err_json("Missing album id");
                }
                let saved = self
                    .store
                    .is_collection_saved(id.to_owned())
                    .await
                    .unwrap_or(false);
                match self.yt().album(id).await {
                    Ok(album) => ok_json(json!({ "album": album, "saved": saved })),
                    Err(e) if is_transport_error(&e.to_string()) => {
                        let _ = self.reset_network();
                        match self.yt().album(id).await {
                            Ok(album) => ok_json(json!({ "album": album, "saved": saved })),
                            Err(e2) => err_json(e2.to_string()),
                        }
                    }
                    Err(e) => err_json(e.to_string()),
                }
            }
            "playlist" => {
                let id = args.get("id").and_then(Value::as_str).unwrap_or("");
                if id.is_empty() {
                    return err_json("Missing playlist id");
                }
                let saved = self
                    .store
                    .is_collection_saved(id.to_owned())
                    .await
                    .unwrap_or(false);
                match self.yt().playlist(id).await {
                    Ok(playlist) => ok_json(json!({ "playlist": playlist, "saved": saved })),
                    Err(e) if is_transport_error(&e.to_string()) => {
                        let _ = self.reset_network();
                        match self.yt().playlist(id).await {
                            Ok(playlist) => {
                                ok_json(json!({ "playlist": playlist, "saved": saved }))
                            }
                            Err(e2) => err_json(e2.to_string()),
                        }
                    }
                    Err(e) => err_json(e.to_string()),
                }
            }
            "artist" => {
                let id = args.get("id").and_then(Value::as_str).unwrap_or("");
                if id.is_empty() {
                    return err_json("Missing artist id");
                }
                match self.yt().artist(id).await {
                    Ok(artist) => ok_json(artist),
                    Err(e) if is_transport_error(&e.to_string()) => {
                        let _ = self.reset_network();
                        match self.yt().artist(id).await {
                            Ok(artist) => ok_json(artist),
                            Err(e2) => err_json(e2.to_string()),
                        }
                    }
                    Err(e) => err_json(e.to_string()),
                }
            }
            "radio" => {
                let id = args.get("track_id").and_then(Value::as_str).unwrap_or("");
                let audio_only = args
                    .get("audio_only")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                if id.is_empty() {
                    return err_json("Missing track_id");
                }
                match self.yt().radio_tracks(&TrackId::new(id), audio_only).await {
                    Ok((tracks, continuation)) => {
                        ok_json(json!({ "tracks": tracks, "continuation": continuation }))
                    }
                    Err(e) => err_json(e.to_string()),
                }
            }
            "resolve_stream" => {
                let id = args.get("track_id").and_then(Value::as_str).unwrap_or("");
                let data_saver = args
                    .get("data_saver")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let bypass_cache = args
                    .get("bypass_cache")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let prefer_mp4 = args
                    .get("prefer_mp4")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let warm_chunk0 = args
                    .get("warm_chunk0")
                    .and_then(Value::as_bool)
                    .unwrap_or(!prefer_mp4);
                if id.is_empty() {
                    return err_json("Missing track_id");
                }
                let track_id = TrackId::new(id);
                if bypass_cache {
                    let _ = self.store.invalidate_cached_stream(track_id.clone()).await;
                }
                let quality = if data_saver {
                    AudioQuality::DataSaver
                } else {
                    AudioQuality::High
                };

                let cached_ok = if !bypass_cache
                    && let Ok(Some(cached)) = self.store.get_cached_stream(track_id.clone()).await
                {
                    let adaptive_blocked =
                        self.yt().is_adaptive_po_backed_off() && !cached.mime.contains("(demux)");
                    if adaptive_blocked {
                        None
                    } else if !prefer_mp4
                        || cached.mime.contains("mp4")
                        || cached.mime.contains("m4a")
                    {
                        Some(cached)
                    } else {
                        None
                    }
                } else {
                    None
                };

                let stream = if let Some(cached) = cached_ok {
                    cached
                } else {
                    let first = self
                        .yt()
                        .resolve_stream_with_mode(
                            &track_id,
                            quality,
                            false,
                            prefer_mp4,
                            bypass_cache,
                        )
                        .await;
                    let resolved = match first {
                        Ok(outcome) => Ok(outcome),
                        Err(e) if is_transport_error(&e.to_string()) => {
                            warn!(
                                track = %track_id,
                                error = %e,
                                "Transport error during resolve_stream; resetting Rust network pool and retrying once"
                            );
                            let _ = self.reset_network();
                            self.yt()
                                .resolve_stream_with_mode(
                                    &track_id,
                                    quality,
                                    false,
                                    prefer_mp4,
                                    bypass_cache,
                                )
                                .await
                        }
                        Err(e) => Err(e),
                    };
                    match resolved {
                        Ok(outcome) => {
                            if !prefer_mp4 {
                                let _ = self.store.put_cached_stream(outcome.stream.clone()).await;
                            }
                            outcome.stream
                        }
                        Err(e) => return err_json(e.to_string()),
                    }
                };

                let play_url = self
                    .proxy
                    .register_with_warmup(&stream, warm_chunk0)
                    .unwrap_or_else(|| stream.url.clone());

                // Only schedule an off-critical-path Scudo heap purge if L2 JS deobfuscation ran
                if matches!(stream.source, ExtractSource::RustyPipeL2(_)) {
                    self.rt.spawn(async {
                        tokio::time::sleep(Duration::from_millis(1500)).await;
                        purge_native_heap();
                    });
                }

                ok_json(json!({
                    "play_url": play_url,
                    "direct_url": stream.url,
                    "mime": stream.mime,
                    "itag": stream.itag,
                    "bitrate_kbps": stream.bitrate_kbps,
                    "source": stream.source.label(),
                }))
            }
            "lyrics" => {
                let Ok(mut track) = serde_json::from_value::<Track>(
                    args.get("track").cloned().unwrap_or(Value::Null),
                ) else {
                    return err_json("Missing track object");
                };
                let bypass_cache = args
                    .get("bypass_cache")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                ok_json(self.resolve_lyrics(&mut track, bypass_cache).await)
            }
            "liked_list" => match self.store.list_liked().await {
                Ok(mut tracks) => {
                    self.heal_and_persist_tracks(&mut tracks, 30).await;
                    ok_json(tracks)
                }
                Err(e) => err_json(e.to_string()),
            },
            "toggle_like" => {
                let Ok(track) = serde_json::from_value::<Track>(
                    args.get("track").cloned().unwrap_or(Value::Null),
                ) else {
                    return err_json("Missing track object");
                };
                match self.store.toggle_like(track).await {
                    Ok(liked) => {
                        let ids: Vec<String> = self
                            .store
                            .list_liked()
                            .await
                            .unwrap_or_default()
                            .into_iter()
                            .map(|t| t.id.as_str().to_owned())
                            .collect();
                        ok_json(json!({ "liked": liked, "liked_ids": ids }))
                    }
                    Err(e) => err_json(e.to_string()),
                }
            }
            "recent_list" => match self.store.list_recent(60).await {
                Ok(mut tracks) => {
                    self.heal_and_persist_tracks(&mut tracks, 30).await;
                    ok_json(tracks)
                }
                Err(e) => err_json(e.to_string()),
            },
            "most_played_list" => match self.store.list_most_played(50).await {
                Ok(mut tracks) => {
                    self.heal_and_persist_tracks(&mut tracks, 30).await;
                    ok_json(tracks)
                }
                Err(e) => err_json(e.to_string()),
            },
            "remove_recent_track" => {
                let id = args.get("track_id").and_then(Value::as_str).unwrap_or("");
                if id.is_empty() {
                    return err_json("Missing track_id");
                }
                match self.store.remove_recent_track(TrackId::new(id)).await {
                    Ok(()) => ok_json(true),
                    Err(e) => err_json(e.to_string()),
                }
            }
            "track_details" => {
                let id = args.get("track_id").and_then(Value::as_str).unwrap_or("");
                if id.is_empty() {
                    return err_json("Missing track_id");
                }
                match self
                    .yt()
                    .track_details_and_lyrics_id(&TrackId::new(id))
                    .await
                {
                    Ok((track, _)) => {
                        if track.has_valid_artist() || track.duration_s > 0 {
                            let _ = self.store.upsert_track(track.clone()).await;
                        }
                        ok_json(track)
                    }
                    Err(e) => err_json(e.to_string()),
                }
            }
            "record_play" => {
                #[derive(Deserialize)]
                struct Args {
                    track: Track,
                    #[serde(default)]
                    listened_s: u32,
                }
                let Ok(mut a) = serde_json::from_value::<Args>(args) else {
                    return err_json("Missing record_play payload");
                };
                self.enrich_track_metadata(&mut a.track).await;
                match self.store.record_play_event(a.track, a.listened_s).await {
                    Ok(()) => ok_json(true),
                    Err(e) => err_json(e.to_string()),
                }
            }
            "playlists_list" => match self.store.list_playlists().await {
                Ok(pls) => ok_json(pls),
                Err(e) => err_json(e.to_string()),
            },
            "create_playlist" => {
                let name = args
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                if name.is_empty() {
                    return err_json("Playlist name cannot be empty");
                }
                match self.store.create_playlist(name.to_owned(), None).await {
                    Ok(pl) => ok_json(pl),
                    Err(e) => err_json(e.to_string()),
                }
            }
            "delete_playlist" => {
                let Some(id) = args.get("id").and_then(Value::as_i64) else {
                    return err_json("Missing playlist id");
                };
                match self.store.delete_playlist(id).await {
                    Ok(()) => ok_json(true),
                    Err(e) => err_json(e.to_string()),
                }
            }
            "playlist_tracks" => {
                let Some(id) = args.get("id").and_then(Value::as_i64) else {
                    return err_json("Missing playlist id");
                };
                match self.store.get_playlist_tracks(id).await {
                    Ok((playlist, mut tracks)) => {
                        self.heal_and_persist_tracks(&mut tracks, 30).await;
                        ok_json(json!({ "playlist": playlist, "tracks": tracks }))
                    }
                    Err(e) => err_json(e.to_string()),
                }
            }
            "playlist_remove_track" => {
                #[derive(Deserialize)]
                struct Args {
                    playlist_id: i64,
                    pos: usize,
                }
                let Ok(a) = serde_json::from_value::<Args>(args) else {
                    return err_json("Missing playlist_id or pos");
                };
                match self
                    .store
                    .remove_track_from_playlist(a.playlist_id, a.pos)
                    .await
                {
                    Ok(()) => ok_json(true),
                    Err(e) => err_json(e.to_string()),
                }
            }
            "add_to_playlist" => {
                #[derive(Deserialize)]
                struct Args {
                    playlist_id: i64,
                    track: Track,
                }
                let Ok(a) = serde_json::from_value::<Args>(args) else {
                    return err_json("Missing playlist_id or track");
                };
                match self
                    .store
                    .add_track_to_playlist(a.playlist_id, a.track)
                    .await
                {
                    Ok(()) => ok_json(true),
                    Err(e) => err_json(e.to_string()),
                }
            }
            "saved_collections" => match self.store.list_saved_collections().await {
                Ok(cols) => ok_json(cols),
                Err(e) => err_json(e.to_string()),
            },
            "toggle_save_collection" => {
                let Ok(col) = serde_json::from_value::<SavedCollection>(
                    args.get("collection").cloned().unwrap_or(Value::Null),
                ) else {
                    return err_json("Missing collection");
                };
                match self.store.toggle_saved_collection(col).await {
                    Ok(saved) => ok_json(saved),
                    Err(e) => err_json(e.to_string()),
                }
            }
            "trim_memory" => {
                self.proxy.clear_warm_buffers();
                let _ = self.store.shrink_memory().await;
                purge_native_heap();
                ok_json(true)
            }
            "clear_stream_cache" => match self.store.clear_stream_cache().await {
                Ok(()) => ok_json(true),
                Err(e) => err_json(e.to_string()),
            },
            "export_library" => match self.store.export_library_json().await {
                Ok(json_str) => ok_json(json_str),
                Err(e) => err_json(e.to_string()),
            },
            "import_progress" => {
                let snap = self
                    .import_progress
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone();
                ok_json(snap)
            }
            "import_file" => {
                #[derive(Deserialize)]
                struct Args {
                    path: String,
                    #[serde(default)]
                    file_name: String,
                    #[serde(default)]
                    into_favorites: bool,
                }
                let Ok(a) = serde_json::from_value::<Args>(args) else {
                    return err_json("Missing file path");
                };
                self.set_import_progress(true, 0, 0, format!("Reading {}…", a.file_name));
                let res = self
                    .run_import_file(&a.path, &a.file_name, a.into_favorites)
                    .await;
                self.set_import_progress(false, 0, 0, String::new());
                match res {
                    Ok(summary) => ok_json(summary),
                    Err(e) => err_json(e),
                }
            }
            "import_url" => {
                #[derive(Deserialize)]
                struct Args {
                    url: String,
                    #[serde(default)]
                    into_favorites: bool,
                }
                let Ok(a) = serde_json::from_value::<Args>(args) else {
                    return err_json("Missing url");
                };
                self.set_import_progress(true, 0, 0, String::from("Loading link…"));
                let res = self.run_import_url(&a.url, a.into_favorites).await;
                self.set_import_progress(false, 0, 0, String::new());
                match res {
                    Ok(summary) => ok_json(summary),
                    Err(e) => err_json(e),
                }
            }
            _ => err_json(format!("Unknown method: {method}")),
        }
    }

    fn set_import_progress(&self, active: bool, done: usize, total: usize, label: String) {
        if let Ok(mut g) = self.import_progress.write() {
            g.active = active;
            g.done = done;
            g.total = total;
            g.label = label;
        }
    }

    async fn run_import_file(
        &self,
        path: &str,
        file_name: &str,
        into_favorites: bool,
    ) -> Result<ImportSummary, String> {
        let bytes = tokio::fs::read(path)
            .await
            .map_err(|e| format!("Cannot read file: {e}"))?;
        let fname = (!file_name.trim().is_empty()).then(|| file_name.to_owned());
        let parsed =
            tokio::task::spawn_blocking(move || parse_import_bytes(&bytes, fname.as_deref()))
                .await
                .map_err(|e| e.to_string())??;

        match parsed {
            ParsedImportSource::Direct(direct) => self
                .store
                .apply_direct_import(direct)
                .await
                .map_err(|e| e.to_string()),
            ParsedImportSource::NeedsSearch {
                source_label,
                playlists,
            } => {
                self.import_pending_playlists(source_label, playlists, into_favorites)
                    .await
            }
        }
    }

    async fn run_import_url(
        &self,
        raw_url: &str,
        into_favorites: bool,
    ) -> Result<ImportSummary, String> {
        let yt = self.yt();
        let fetched = yt.fetch_external_link(raw_url, into_favorites).await?;
        match fetched {
            ExternalLinkImport::Direct(direct) => self
                .store
                .apply_direct_import(direct)
                .await
                .map_err(|e| e.to_string()),
            ExternalLinkImport::Pending {
                source_label,
                playlist,
            } => {
                self.import_pending_playlists(source_label, vec![playlist], into_favorites)
                    .await
            }
        }
    }

    async fn import_pending_playlists(
        &self,
        source_label: String,
        playlists: Vec<PendingPlaylistImport>,
        force_favorites: bool,
    ) -> Result<ImportSummary, String> {
        let total_queries: usize = playlists.iter().map(|p| p.queries.len()).sum();
        if total_queries == 0 {
            return Err(String::from("No tracks found to import"));
        }

        let yt = self.yt();
        let now = Utc::now().timestamp();
        let mut direct = DirectLibraryImport {
            source_label,
            ..Default::default()
        };
        let mut total_unresolved = 0usize;
        let mut completed_before = 0usize;

        for pl in playlists {
            let progress_ref = Arc::clone(&self.import_progress);
            let pl_name = pl.name.clone();
            let (matched, unresolved) = yt
                .resolve_pending_tracks(&pl.queries, move |done, _sub_total, title| {
                    let overall = completed_before + done;
                    if let Ok(mut g) = progress_ref.write() {
                        g.active = true;
                        g.done = overall;
                        g.total = total_queries;
                        g.label = format!("{pl_name} ({overall}/{total_queries}): {title}");
                    }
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

        let mut summary = self
            .store
            .apply_direct_import(direct)
            .await
            .map_err(|e| e.to_string())?;
        summary.unresolved_count = total_unresolved;
        Ok(summary)
    }

    async fn resolve_lyrics(&self, track: &mut Track, bypass_cache: bool) -> LyricsModel {
        if !bypass_cache
            && let Ok(Some(cached)) = self.store.get_cached_lyrics(track.id.clone()).await
        {
            return cached;
        }

        let yt = self.yt();
        let lyrics = self.lyrics_client();
        let mut had_network_error = false;
        let mut yt_lyrics_id: Option<String> = None;

        if !track.has_valid_artist() || track.duration_s == 0 {
            match yt.track_details_and_lyrics_id(&track.id).await {
                Ok((details, lid)) => {
                    yt_lyrics_id = lid;
                    if !track.has_valid_artist() && details.has_valid_artist() {
                        track.artists = details.artists;
                    }
                    if track.duration_s == 0 && details.duration_s > 0 {
                        track.duration_s = details.duration_s;
                    }
                }
                Err(_) => {
                    had_network_error = true;
                }
            }
        }

        let mut plain_fallback: Option<LyricsModel> = None;
        let (yt_timed, simp) = tokio::join!(
            yt.youtube_timed_lyrics(&track.id, yt_lyrics_id.as_deref()),
            lyrics.fetch_simpmusic(track),
        );

        match yt_timed {
            Ok(Some(m)) => {
                if m.kind == LyricsKind::Synced {
                    let _ = self.store.put_cached_lyrics(m.clone()).await;
                    return m;
                }
                if m.kind == LyricsKind::Plain {
                    plain_fallback = Some(m);
                }
            }
            Ok(None) => {}
            Err(_) => {
                had_network_error = true;
            }
        }
        match simp {
            Ok(Some(m)) => {
                if m.kind == LyricsKind::Synced {
                    let _ = self.store.put_cached_lyrics(m.clone()).await;
                    return m;
                }
                if m.kind == LyricsKind::Plain && plain_fallback.is_none() {
                    plain_fallback = Some(m);
                }
            }
            Ok(None) => {}
            Err(_) => {
                had_network_error = true;
            }
        }

        let (better, lrc) = tokio::join!(
            lyrics.fetch_better_lyrics(track),
            lyrics.fetch_lrclib(track),
        );
        match better {
            Ok(Some(m)) if m.kind == LyricsKind::Synced => {
                let _ = self.store.put_cached_lyrics(m.clone()).await;
                return m;
            }
            Ok(_) => {}
            Err(_) => {
                had_network_error = true;
            }
        }
        match lrc {
            Ok(Some(m)) => {
                if m.kind == LyricsKind::Synced {
                    let _ = self.store.put_cached_lyrics(m.clone()).await;
                    return m;
                }
                if m.kind == LyricsKind::Plain && plain_fallback.is_none() {
                    plain_fallback = Some(m);
                }
            }
            Ok(None) => {}
            Err(_) => {
                had_network_error = true;
            }
        }

        match yt.youtube_manual_captions_xml(&track.id).await {
            Ok(Some(xml)) => {
                let lines = parse_youtube_captions_xml(&xml);
                if lines.len() >= 4 {
                    let model = LyricsModel {
                        track_id: Some(track.id.clone()),
                        kind: LyricsKind::Synced,
                        lines,
                        plain: String::new(),
                        provider: String::from("YouTube Captions"),
                    };
                    let _ = self.store.put_cached_lyrics(model.clone()).await;
                    return model;
                }
            }
            Ok(None) => {}
            Err(_) => {
                had_network_error = true;
            }
        }

        let final_model = if let Some(p) = plain_fallback {
            p
        } else {
            match yt.youtube_plain_lyrics(&track.id).await {
                Ok(Some(plain)) => LyricsModel {
                    track_id: Some(track.id.clone()),
                    kind: LyricsKind::Plain,
                    lines: Vec::new(),
                    plain,
                    provider: String::from("YouTube Music"),
                },
                Ok(None) => LyricsModel {
                    track_id: Some(track.id.clone()),
                    kind: LyricsKind::None,
                    lines: Vec::new(),
                    plain: String::new(),
                    provider: String::new(),
                },
                Err(_) => {
                    had_network_error = true;
                    LyricsModel {
                        track_id: Some(track.id.clone()),
                        kind: LyricsKind::None,
                        lines: Vec::new(),
                        plain: String::new(),
                        provider: String::new(),
                    }
                }
            }
        };

        // Never poison SQLite lyrics_cache with `LyricsKind::None` when any provider failed due
        // to transient mobile network errors/timeouts!
        if final_model.kind != LyricsKind::None || !had_network_error {
            let _ = self.store.put_cached_lyrics(final_model.clone()).await;
        }
        final_model
    }

    async fn heal_and_persist_tracks(&self, tracks: &mut [Track], max_heal: usize) {
        let updated = self.yt().enrich_missing_tracks(tracks, max_heal).await;
        for idx in updated {
            let _ = self.store.upsert_track(tracks[idx].clone()).await;
        }
    }

    async fn enrich_track_metadata(&self, track: &mut Track) -> bool {
        if track.has_valid_artist() && track.duration_s > 0 {
            return false;
        }
        let Ok((detailed, _)) = self.yt().track_details_and_lyrics_id(&track.id).await else {
            return false;
        };
        glassmusic_yt::merge_track_details(track, detailed)
    }
}

fn parse_search_filter(raw: &str) -> SearchFilter {
    match raw.trim().to_ascii_lowercase().as_str() {
        "songs" | "brani" => SearchFilter::Songs,
        "albums" | "album" => SearchFilter::Albums,
        "artists" | "artisti" => SearchFilter::Artists,
        "playlists" | "playlist" => SearchFilter::Playlists,
        "videos" | "video" => SearchFilter::Videos,
        _ => SearchFilter::All,
    }
}

/// Immediately returns unused native heap pages (e.g. after OXC/QuickJS `base.js` parsing or when
/// the app enters background) back to Android's Bionic Scudo allocator.
fn purge_native_heap() {
    #[cfg(target_os = "android")]
    {
        unsafe extern "C" {
            fn mallopt(option: i32, value: i32) -> i32;
        }
        const M_PURGE: i32 = -101;
        const M_PURGE_ALL: i32 = -104;
        // Try M_PURGE_ALL first (Android 14+ Scudo aggressive purge), fall back to M_PURGE.
        unsafe {
            if mallopt(M_PURGE_ALL, 0) == 0 {
                let _ = mallopt(M_PURGE, 0);
            }
        }
    }
}

pub fn init_global_engine(data_dir: &str, lang: &str) -> String {
    if ENGINE.get().is_some() {
        return ok_json(true);
    }
    match MusikAndroidEngine::open(data_dir, lang) {
        Ok(engine) => {
            let _ = ENGINE.set(Arc::new(engine));
            ok_json(true)
        }
        Err(err) => {
            warn!("MusikAndroidEngine::open failed: {err}");
            err_json(err)
        }
    }
}

pub fn call_global_engine(method: &str, payload: &str) -> String {
    let Some(engine) = ENGINE.get() else {
        return err_json("Musik native engine not initialized");
    };
    engine.dispatch(method, payload)
}

#[cfg(target_os = "android")]
mod jni_bridge {
    use super::{call_global_engine, err_json, init_global_engine};
    use jni::EnvUnowned;
    use jni::objects::{JClass, JObject, JString};
    use jni::sys::jstring;

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_musik_app_core_MusikNative_nativeInit<'local>(
        mut unowned_env: EnvUnowned<'local>,
        _class: JClass<'local>,
        context: JObject<'local>,
        data_dir: JString<'local>,
        lang: JString<'local>,
    ) -> jstring {
        let outcome = unowned_env.with_env(|env| -> jni::errors::Result<jstring> {
            // Initialize Android system TLS certificate verifier once before any reqwest/RustyPipe call
            let _ = rustls_platform_verifier::android::init_with_env(env, context);
            let dir = data_dir.to_string();
            let language = lang.to_string();
            let resp = init_global_engine(&dir, &language);
            Ok(env.new_string(resp)?.into_raw())
        });
        match outcome.into_outcome() {
            jni::Outcome::Ok(s) => s,
            jni::Outcome::Err(err) => {
                tracing::error!("nativeInit JNI error: {err}");
                std::ptr::null_mut()
            }
            jni::Outcome::Panic(_) => std::ptr::null_mut(),
        }
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_musik_app_core_MusikNative_nativeCall<'local>(
        mut unowned_env: EnvUnowned<'local>,
        _class: JClass<'local>,
        method: JString<'local>,
        payload_json: JString<'local>,
    ) -> jstring {
        let outcome = unowned_env.with_env(|env| -> jni::errors::Result<jstring> {
            let m = method.to_string();
            let p = payload_json.to_string();
            let resp = call_global_engine(&m, &p);
            Ok(env.new_string(resp)?.into_raw())
        });
        match outcome.into_outcome() {
            jni::Outcome::Ok(s) => s,
            jni::Outcome::Err(err) => {
                tracing::error!("nativeCall JNI error: {err}");
                std::ptr::null_mut()
            }
            jni::Outcome::Panic(_) => {
                let _ = err_json("panic");
                std::ptr::null_mut()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_search_filter_and_envelope() {
        assert_eq!(parse_search_filter("songs"), SearchFilter::Songs);
        assert_eq!(parse_search_filter("albums"), SearchFilter::Albums);
        assert_eq!(parse_search_filter("artists"), SearchFilter::Artists);
        assert_eq!(parse_search_filter("playlists"), SearchFilter::Playlists);
        assert_eq!(parse_search_filter("all"), SearchFilter::All);

        let ok = ok_json(json!({"count": 3}));
        assert!(ok.contains(r#""ok":true"#));
        assert!(ok.contains(r#""count":3"#));

        let err = err_json("boom");
        assert!(err.contains(r#""ok":false"#));
        assert!(err.contains(r#""error":"boom""#));
    }
}
