use crate::assets;
use crate::protocol::{PROTOCOL_VERSION, RemoteCommand, RemoteState, map_remote_command};
use crate::qr::{constant_time_eq, detect_device_name, detect_lan_ipv4, render_qr_rgba};
use axum::Router;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{Html, IntoResponse, Json, Response};
use axum::routing::{get, post};
use futures_util::{SinkExt, StreamExt};
use glassmusic_core::{Command, SearchFilter};
use glassmusic_store::Store;
use glassmusic_yt::{Catalog, YtClient};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use tokio::net::TcpListener;
use tokio::sync::{broadcast, mpsc, oneshot};
use tracing::{debug, info, warn};

pub type ClientsChangedCb = Arc<dyn Fn(usize) + Send + Sync + 'static>;

struct SharedConnect {
    state: RwLock<RemoteState>,
    token: RwLock<String>,
    tx_broadcast: broadcast::Sender<Arc<String>>,
    cmd_tx: mpsc::UnboundedSender<Command>,
    yt: YtClient,
    store: Store,
    clients: AtomicUsize,
    on_clients_changed: ClientsChangedCb,
}

impl SharedConnect {
    fn check_auth(&self, headers: &HeaderMap, query_token: Option<&str>) -> bool {
        let Ok(expected) = self.token.read() else {
            return false;
        };
        if let Some(qt) = query_token
            && constant_time_eq(qt, &expected)
        {
            return true;
        }
        if let Some(auth) = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            && let Some(bearer) = auth.strip_prefix("Bearer ")
            && constant_time_eq(bearer.trim(), &expected)
        {
            return true;
        }
        false
    }

    fn current_state_envelope(&self) -> Option<String> {
        let guard = self.state.read().ok()?;
        serde_json::to_string(&ServerEvent::State { state: &guard }).ok()
    }

    fn broadcast_state(&self) {
        if let Some(json) = self.current_state_envelope() {
            let _ = self.tx_broadcast.send(Arc::new(json));
        }
    }

    fn dispatch(&self, rcmd: RemoteCommand) -> bool {
        let cur_id = self
            .state
            .read()
            .ok()
            .and_then(|s| s.now_playing.as_ref().map(|t| t.id.clone()));
        if let Some(cmd) = map_remote_command(rcmd, cur_id.as_deref()) {
            return self.cmd_tx.send(cmd).is_ok();
        }
        false
    }
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ServerEvent<'a> {
    State { state: &'a RemoteState },
    AuthRevoked,
}

struct ClientGuard {
    shared: Arc<SharedConnect>,
}

impl ClientGuard {
    fn enter(shared: Arc<SharedConnect>) -> Self {
        let count = shared.clients.fetch_add(1, Ordering::SeqCst) + 1;
        (shared.on_clients_changed)(count);
        Self { shared }
    }
}

impl Drop for ClientGuard {
    fn drop(&mut self) {
        let prev = self.shared.clients.fetch_sub(1, Ordering::SeqCst);
        let count = prev.saturating_sub(1);
        (self.shared.on_clients_changed)(count);
    }
}

/// Handle to a running Musik Connect local HTTP + WebSocket server.
#[derive(Clone)]
pub struct ConnectHandle {
    shared: Arc<SharedConnect>,
    port: u16,
    lan_ip: String,
    shutdown_tx: Arc<Mutex<Option<oneshot::Sender<()>>>>,
}

impl ConnectHandle {
    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn lan_ip(&self) -> &str {
        &self.lan_ip
    }

    pub fn display_addr(&self) -> String {
        format!("http://{}:{}", self.lan_ip, self.port)
    }

    pub fn pair_url(&self) -> String {
        let tok = self
            .shared
            .token
            .read()
            .map(|g| g.clone())
            .unwrap_or_default();
        format!("http://{}:{}/?token={}", self.lan_ip, self.port, tok)
    }

    pub fn render_pair_qr(&self, target_px: u32) -> (u32, Vec<u8>) {
        render_qr_rgba(&self.pair_url(), target_px).unwrap_or((0, Vec::new()))
    }

    pub fn client_count(&self) -> usize {
        self.shared.clients.load(Ordering::SeqCst)
    }

    /// Mutates the shared `RemoteState` and broadcasts the update to all connected remotes.
    pub fn update_state(&self, f: impl FnOnce(&mut RemoteState)) {
        if let Ok(mut st) = self.shared.state.write() {
            f(&mut st);
            st.touch();
        }
        self.shared.broadcast_state();
    }

    /// Mutates `RemoteState` and broadcasts only when at least one remote client is connected.
    pub fn update_state_if_connected(&self, f: impl FnOnce(&mut RemoteState)) {
        if let Ok(mut st) = self.shared.state.write() {
            f(&mut st);
            st.touch();
        }
        if self.client_count() > 0 {
            self.shared.broadcast_state();
        }
    }

    /// Rotates the pairing token and revokes any currently connected remote sockets.
    pub fn set_token(&self, new_token: String) {
        if let Ok(mut guard) = self.shared.token.write() {
            *guard = new_token;
        }
        if let Ok(msg) = serde_json::to_string(&ServerEvent::AuthRevoked) {
            let _ = self.shared.tx_broadcast.send(Arc::new(msg));
        }
    }

    /// Gracefully stops the TCP listener and drops active server tasks.
    pub fn shutdown(&self) {
        if let Ok(mut guard) = self.shutdown_tx.lock()
            && let Some(tx) = guard.take()
        {
            let _ = tx.send(());
        }
    }
}

pub struct ConnectServer;

impl ConnectServer {
    /// Starts the local LAN Musik Connect HTTP + WebSocket server.
    /// If `preferred_port` is occupied, falls back automatically to an OS-assigned port.
    pub async fn start(
        preferred_port: u16,
        token: String,
        cmd_tx: mpsc::UnboundedSender<Command>,
        yt: YtClient,
        store: Store,
        on_clients_changed: ClientsChangedCb,
    ) -> Result<ConnectHandle, String> {
        let listener = match TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], preferred_port)))
            .await
        {
            Ok(l) => l,
            Err(err) => {
                warn!(
                    "Musik Connect port {preferred_port} unavailable ({err}); binding fallback port"
                );
                TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], 0)))
                    .await
                    .map_err(|e| format!("Impossibile avviare Musik Connect: {e}"))?
            }
        };

        let actual_port = listener
            .local_addr()
            .map_err(|e| format!("local_addr failed: {e}"))?
            .port();
        let lan_ip = detect_lan_ipv4();
        let device_name = detect_device_name();

        let (tx_broadcast, _) = broadcast::channel::<Arc<String>>(64);
        let shared = Arc::new(SharedConnect {
            state: RwLock::new(RemoteState::new(device_name)),
            token: RwLock::new(token),
            tx_broadcast,
            cmd_tx,
            yt,
            store,
            clients: AtomicUsize::new(0),
            on_clients_changed,
        });

        let router = Router::new()
            .route("/", get(serve_index))
            .route("/styles.css", get(serve_css))
            .route("/app.js", get(serve_js))
            .route("/manifest.webmanifest", get(serve_manifest))
            .route("/icon-192.png", get(serve_icon))
            .route("/api/info", get(api_info))
            .route("/api/state", get(api_state))
            .route("/api/search", get(api_search))
            .route("/api/collection", get(api_collection))
            .route("/api/library", get(api_library))
            .route("/api/local-playlist", get(api_local_playlist))
            .route("/api/command", post(api_command))
            .route("/ws", get(ws_handler))
            .with_state(Arc::clone(&shared));

        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
        tokio::spawn(async move {
            let server = axum::serve(listener, router).with_graceful_shutdown(async move {
                let _ = shutdown_rx.await;
            });
            if let Err(err) = server.await {
                warn!("Musik Connect server exited with error: {err}");
            }
        });

        info!(
            addr = %format!("http://{lan_ip}:{actual_port}"),
            "Musik Connect server listening on LAN"
        );

        Ok(ConnectHandle {
            shared,
            port: actual_port,
            lan_ip,
            shutdown_tx: Arc::new(Mutex::new(Some(shutdown_tx))),
        })
    }
}

// ---- Static Mobile PWA Assets ----

async fn serve_index() -> Response {
    (
        [(header::CACHE_CONTROL, "no-store")],
        Html(assets::INDEX_HTML),
    )
        .into_response()
}

async fn serve_css() -> Response {
    (
        [
            (header::CONTENT_TYPE, "text/css; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        assets::STYLES_CSS,
    )
        .into_response()
}

async fn serve_js() -> Response {
    (
        [
            (
                header::CONTENT_TYPE,
                "application/javascript; charset=utf-8",
            ),
            (header::CACHE_CONTROL, "no-store"),
        ],
        assets::APP_JS,
    )
        .into_response()
}

async fn serve_manifest() -> Response {
    (
        [
            (
                header::CONTENT_TYPE,
                "application/manifest+json; charset=utf-8",
            ),
            (header::CACHE_CONTROL, "no-store"),
        ],
        assets::MANIFEST_JSON,
    )
        .into_response()
}

async fn serve_icon() -> Response {
    (
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        assets::ICON_PNG,
    )
        .into_response()
}

// ---- REST & Discovery API ----

#[derive(Deserialize)]
struct TokenQuery {
    token: Option<String>,
}

#[derive(Deserialize)]
struct SearchQuery {
    q: Option<String>,
    filter: Option<String>,
    token: Option<String>,
}

#[derive(Deserialize)]
struct CollectionQuery {
    kind: Option<String>,
    id: Option<String>,
    token: Option<String>,
}

#[derive(Deserialize)]
struct LocalPlaylistQuery {
    id: Option<i64>,
    token: Option<String>,
}

async fn api_info(State(shared): State<Arc<SharedConnect>>) -> impl IntoResponse {
    let device = shared
        .state
        .read()
        .map(|s| s.device_name.clone())
        .unwrap_or_else(|_| String::from("Musik Desktop"));
    Json(serde_json::json!({
        "app": "Musik",
        "protocol": PROTOCOL_VERSION,
        "device": device,
    }))
}

async fn api_state(
    State(shared): State<Arc<SharedConnect>>,
    headers: HeaderMap,
    Query(q): Query<TokenQuery>,
) -> Response {
    if !shared.check_auth(&headers, q.token.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match shared.state.read() {
        Ok(st) => Json(st.clone()).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn api_search(
    State(shared): State<Arc<SharedConnect>>,
    headers: HeaderMap,
    Query(q): Query<SearchQuery>,
) -> Response {
    if !shared.check_auth(&headers, q.token.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let query = q.q.unwrap_or_default();
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Json(serde_json::json!({
            "query": "",
            "tracks": [],
            "albums": [],
            "artists": [],
            "playlists": [],
        }))
        .into_response();
    }
    let filter = match q.filter.as_deref() {
        Some("songs") => SearchFilter::Songs,
        Some("albums") => SearchFilter::Albums,
        Some("artists") => SearchFilter::Artists,
        Some("playlists") => SearchFilter::Playlists,
        Some("videos") => SearchFilter::Videos,
        _ => SearchFilter::All,
    };
    match shared.yt.search(trimmed, filter).await {
        Ok(res) => Json(res).into_response(),
        Err(err) => (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn api_collection(
    State(shared): State<Arc<SharedConnect>>,
    headers: HeaderMap,
    Query(q): Query<CollectionQuery>,
) -> Response {
    if !shared.check_auth(&headers, q.token.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let kind = q.kind.unwrap_or_default();
    let id = q.id.unwrap_or_default();
    if id.trim().is_empty() {
        return StatusCode::BAD_REQUEST.into_response();
    }
    match kind.as_str() {
        "album" => match shared.yt.album(&id).await {
            Ok(alb) => {
                let subtitle = alb
                    .artists
                    .iter()
                    .map(|a| a.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                Json(serde_json::json!({
                    "kind": "album",
                    "id": alb.id,
                    "title": alb.title,
                    "subtitle": subtitle,
                    "thumb": alb.thumb,
                    "tracks": alb.tracks,
                }))
                .into_response()
            }
            Err(err) => (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({ "error": err.to_string() })),
            )
                .into_response(),
        },
        "playlist" => match shared.yt.playlist(&id).await {
            Ok(pl) => Json(serde_json::json!({
                "kind": "playlist",
                "id": pl.id,
                "title": pl.title,
                "subtitle": pl.author.unwrap_or_default(),
                "thumb": pl.thumb,
                "tracks": pl.tracks,
            }))
            .into_response(),
            Err(err) => (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({ "error": err.to_string() })),
            )
                .into_response(),
        },
        _ => StatusCode::BAD_REQUEST.into_response(),
    }
}

async fn api_library(
    State(shared): State<Arc<SharedConnect>>,
    headers: HeaderMap,
    Query(q): Query<TokenQuery>,
) -> Response {
    if !shared.check_auth(&headers, q.token.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let (liked, recent, playlists) = tokio::join!(
        shared.store.list_liked(),
        shared.store.list_recent(40),
        shared.store.list_playlists(),
    );
    Json(serde_json::json!({
        "liked": liked.unwrap_or_default(),
        "recent": recent.unwrap_or_default(),
        "playlists": playlists.unwrap_or_default(),
    }))
    .into_response()
}

async fn api_local_playlist(
    State(shared): State<Arc<SharedConnect>>,
    headers: HeaderMap,
    Query(q): Query<LocalPlaylistQuery>,
) -> Response {
    if !shared.check_auth(&headers, q.token.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let Some(id) = q.id else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    match shared.store.get_playlist_tracks(id).await {
        Ok(tracks) => Json(serde_json::json!({ "id": id, "tracks": tracks })).into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn api_command(
    State(shared): State<Arc<SharedConnect>>,
    headers: HeaderMap,
    Query(q): Query<TokenQuery>,
    Json(cmd): Json<RemoteCommand>,
) -> Response {
    if !shared.check_auth(&headers, q.token.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let ok = shared.dispatch(cmd);
    Json(serde_json::json!({ "ok": ok })).into_response()
}

// ---- WebSocket live sync ----

async fn ws_handler(
    ws: WebSocketUpgrade,
    State(shared): State<Arc<SharedConnect>>,
    headers: HeaderMap,
    Query(q): Query<TokenQuery>,
) -> Response {
    if !shared.check_auth(&headers, q.token.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    ws.on_upgrade(move |socket| handle_ws(socket, shared))
}

async fn handle_ws(socket: WebSocket, shared: Arc<SharedConnect>) {
    let _guard = ClientGuard::enter(Arc::clone(&shared));
    let mut rx = shared.tx_broadcast.subscribe();
    let (mut sender, mut receiver) = socket.split();

    if let Some(initial) = shared.current_state_envelope()
        && sender.send(Message::Text(initial.into())).await.is_err()
    {
        return;
    }

    loop {
        tokio::select! {
            recv = rx.recv() => {
                match recv {
                    Ok(msg) => {
                        let revoked = msg.contains("\"auth_revoked\"");
                        if sender.send(Message::Text((*msg).clone().into())).await.is_err() {
                            break;
                        }
                        if revoked {
                            let _ = sender.send(Message::Close(None)).await;
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        if let Some(fresh) = shared.current_state_envelope()
                            && sender.send(Message::Text(fresh.into())).await.is_err()
                        {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
            incoming = receiver.next() => {
                match incoming {
                    Some(Ok(Message::Text(txt))) => {
                        match serde_json::from_str::<RemoteCommand>(&txt) {
                            Ok(rcmd) => {
                                shared.dispatch(rcmd);
                            }
                            Err(err) => {
                                debug!("Ignoring invalid Musik Connect WS command: {err}");
                            }
                        }
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        if sender.send(Message::Pong(payload)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => {}
                    Some(Err(_)) => break,
                }
            }
        }
    }
}
