use futures_util::StreamExt;
use glassmusic_core::ResolvedStream;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use tracing::{debug, warn};

const CHUNK_0_SIZE: u64 = 512 * 1024; // 512 KiB fast first-audio warm-up chunk
const CHUNK_SIZE: u64 = 2 * 1024 * 1024; // 2 MiB subsequent Range chunks (cuts LTE tail-energy wakes)
const MAX_REGISTERED_STREAMS: usize = 32;
/// Strictly cap active in-RAM Chunk-0 warm-up buffers (current + prefetched next = <= 1 MiB max).
const MAX_WARM_BUFFERS: usize = 2;

struct Chunk0State {
    bytes: Vec<u8>,
    done: bool,
    failed: bool,
}

struct Chunk0Prefetch {
    chunk_end: u64,
    state: Mutex<Chunk0State>,
    notify: Notify,
    task: Mutex<Option<JoinHandle<()>>>,
}

impl Chunk0Prefetch {
    fn new(chunk_end: u64) -> Arc<Self> {
        Arc::new(Self {
            chunk_end,
            state: Mutex::new(Chunk0State {
                bytes: Vec::with_capacity(64 * 1024),
                done: false,
                failed: false,
            }),
            notify: Notify::new(),
            task: Mutex::new(None),
        })
    }

    fn abort(&self) {
        if let Ok(mut guard) = self.task.lock()
            && let Some(handle) = guard.take()
        {
            handle.abort();
        }
    }
}

#[derive(Clone)]
struct StreamEntry {
    url: String,
    user_agent: Option<String>,
    content_length: Option<u64>,
    mime: String,
    rn_counter: Arc<AtomicU64>,
    chunk0: Arc<Mutex<Option<Arc<Chunk0Prefetch>>>>,
}

struct RegistryState {
    map: HashMap<String, StreamEntry>,
    order: VecDeque<String>,
    warm_order: VecDeque<String>,
}

/// Lightweight loopback (`127.0.0.1`) HTTP Range chunking proxy.
/// Translates player GET / open-ended Range requests into bounded 512 KiB
/// `Range: bytes=start-end` requests using our shared `reqwest::Client`.
#[derive(Clone)]
pub struct RangeProxy {
    port: u16,
    state: Arc<RwLock<RegistryState>>,
    http: Arc<RwLock<reqwest::Client>>,
}

impl RangeProxy {
    pub async fn start(http: reqwest::Client) -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        let state = Arc::new(RwLock::new(RegistryState {
            map: HashMap::new(),
            order: VecDeque::new(),
            warm_order: VecDeque::new(),
        }));
        let http_slot = Arc::new(RwLock::new(http));

        let state_bg = Arc::clone(&state);
        let http_bg = Arc::clone(&http_slot);
        tokio::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok((socket, _)) => {
                        let http_c = Arc::clone(&http_bg);
                        let state_c = Arc::clone(&state_bg);
                        tokio::spawn(async move {
                            if let Err(err) = handle_connection(socket, http_c, state_c).await {
                                debug!("RangeProxy connection closed: {err}");
                            }
                        });
                    }
                    Err(err) => {
                        warn!("RangeProxy accept error: {err}");
                        break;
                    }
                }
            }
        });

        debug!(port, "Local RangeProxy listening on 127.0.0.1");
        Ok(Self {
            port,
            state,
            http: http_slot,
        })
    }

    /// Hot-swaps the upstream `reqwest::Client` (used on Android network transitions to drop stale sockets).
    pub fn replace_http(&self, http: reqwest::Client) {
        if let Ok(mut guard) = self.http.write() {
            *guard = http;
        }
    }

    /// Registers a resolved stream and returns its local loopback URL for the player.
    pub fn register(&self, stream: &ResolvedStream) -> Option<String> {
        self.register_with_warmup(stream, true)
    }

    /// Registers a resolved stream and optionally starts streaming Chunk 0 (first 512 KiB)
    /// into a bounded in-memory slot immediately so the HTTP/TLS fetch overlaps with player setup.
    /// At most `MAX_WARM_BUFFERS` (2 = <= 1 MiB) are ever kept in RAM, and each buffer is freed
    /// immediately once the player consumes Chunk 0.
    pub fn register_with_warmup(
        &self,
        stream: &ResolvedStream,
        warm_chunk0: bool,
    ) -> Option<String> {
        let content_length = stream.content_length.filter(|&len| len > 0);
        let token = format!("{}-{}", stream.track_id.as_str(), stream.itag);
        let clean_mime = stream
            .mime
            .split(';')
            .next()
            .unwrap_or("")
            .split(" (")
            .next()
            .unwrap_or("")
            .trim();

        // Reuse existing in-flight/completed Chunk-0 buffer if the exact same URL is already warmed
        let existing_chunk0 = self.state.read().ok().and_then(|reg| {
            reg.map
                .get(&token)
                .filter(|e| e.url == stream.url && e.content_length == content_length)
                .and_then(|e| e.chunk0.lock().ok().and_then(|g| g.clone()))
                .filter(|c0| c0.state.lock().map(|s| !s.failed).unwrap_or(false))
        });

        let chunk0_arc = if let Some(reused) = existing_chunk0 {
            Some(reused)
        } else if warm_chunk0 && let Some(total) = content_length {
            let chunk_end = (CHUNK_0_SIZE - 1).min(total.saturating_sub(1));
            let prefetch = Chunk0Prefetch::new(chunk_end);
            let p_bg = Arc::clone(&prefetch);
            let http = snapshot_http(&self.http);
            let url = stream.url.clone();
            let ua = stream.user_agent.clone();
            let is_googlevideo = url.contains("googlevideo.com");
            let handle = tokio::spawn(async move {
                run_chunk0_warmup(http, url, ua, is_googlevideo, chunk_end, p_bg).await;
            });
            if let Ok(mut guard) = prefetch.task.lock() {
                *guard = Some(handle);
            }
            Some(prefetch)
        } else {
            None
        };

        let entry = StreamEntry {
            url: stream.url.clone(),
            user_agent: stream.user_agent.clone(),
            content_length,
            mime: if clean_mime.is_empty() {
                String::from("audio/webm")
            } else {
                clean_mime.to_owned()
            },
            rn_counter: Arc::new(AtomicU64::new(if chunk0_arc.is_some() { 2 } else { 1 })),
            chunk0: Arc::new(Mutex::new(chunk0_arc.clone())),
        };

        if let Ok(mut reg) = self.state.write() {
            if let Some(old) = reg.map.get(&token)
                && let Ok(mut old_c0) = old.chunk0.lock()
                && let Some(prev) = old_c0.take()
                && !chunk0_arc.as_ref().is_some_and(|c| Arc::ptr_eq(c, &prev))
            {
                prev.abort();
            }
            reg.order.retain(|t| t != &token);
            reg.order.push_back(token.clone());
            reg.map.insert(token.clone(), entry);

            if chunk0_arc.is_some() {
                reg.warm_order.retain(|t| t != &token);
                reg.warm_order.push_back(token.clone());
                while reg.warm_order.len() > MAX_WARM_BUFFERS {
                    if let Some(old_tok) = reg.warm_order.pop_front()
                        && let Some(old_entry) = reg.map.get(&old_tok)
                        && let Ok(mut c0_guard) = old_entry.chunk0.lock()
                        && let Some(evicted_c0) = c0_guard.take()
                    {
                        evicted_c0.abort();
                    }
                }
            }

            while reg.order.len() > MAX_REGISTERED_STREAMS {
                if let Some(evicted) = reg.order.pop_front() {
                    reg.warm_order.retain(|t| t != &evicted);
                    if let Some(old_entry) = reg.map.remove(&evicted)
                        && let Ok(mut c0_guard) = old_entry.chunk0.lock()
                        && let Some(evicted_c0) = c0_guard.take()
                    {
                        evicted_c0.abort();
                    }
                }
            }
        }
        Some(format!("http://127.0.0.1:{}/stream/{token}", self.port))
    }

    /// Drops any cached Chunk-0 warm-up buffers immediately (called on memory trim / backgrounding).
    pub fn clear_warm_buffers(&self) {
        if let Ok(mut reg) = self.state.write() {
            reg.warm_order.clear();
            for entry in reg.map.values() {
                if let Ok(mut c0_guard) = entry.chunk0.lock()
                    && let Some(c0) = c0_guard.take()
                {
                    c0.abort();
                }
            }
        }
    }
}

async fn run_chunk0_warmup(
    http: reqwest::Client,
    url: String,
    user_agent: Option<String>,
    is_googlevideo: bool,
    chunk_end: u64,
    prefetch: Arc<Chunk0Prefetch>,
) {
    let expected = (chunk_end + 1) as usize;
    let Some((resp, _used_query_range)) = fetch_upstream_chunk(
        &http,
        &url,
        user_agent.as_deref(),
        is_googlevideo,
        0,
        chunk_end,
        1,
    )
    .await
    else {
        if let Ok(mut st) = prefetch.state.lock() {
            st.failed = true;
            st.done = true;
        }
        prefetch.notify.notify_waiters();
        return;
    };

    let mut stream = resp.bytes_stream();
    while let Some(item) = stream.next().await {
        match item {
            Ok(chunk) => {
                if chunk.is_empty() {
                    continue;
                }
                let reached_end = if let Ok(mut st) = prefetch.state.lock() {
                    let remaining = expected.saturating_sub(st.bytes.len());
                    if remaining > 0 {
                        let take = chunk.len().min(remaining);
                        st.bytes.extend_from_slice(&chunk[..take]);
                    }
                    st.bytes.len() >= expected
                } else {
                    true
                };
                prefetch.notify.notify_waiters();
                if reached_end {
                    break;
                }
            }
            Err(err) => {
                debug!("Chunk0 warm-up stream interrupted: {err}");
                break;
            }
        }
    }

    if let Ok(mut st) = prefetch.state.lock() {
        if st.bytes.is_empty() {
            st.failed = true;
        }
        st.done = true;
    }
    prefetch.notify.notify_waiters();
}

fn snapshot_http(http: &Arc<RwLock<reqwest::Client>>) -> reqwest::Client {
    http.read()
        .map(|g| g.clone())
        .unwrap_or_else(|e| e.into_inner().clone())
}

async fn handle_connection(
    socket: TcpStream,
    http_slot: Arc<RwLock<reqwest::Client>>,
    state: Arc<RwLock<RegistryState>>,
) -> std::io::Result<()> {
    let _ = socket.set_nodelay(true);
    let (reader, mut writer) = socket.into_split();
    let mut buf = BufReader::new(reader);

    let mut req_line = String::new();
    if buf.read_line(&mut req_line).await? == 0 {
        return Ok(());
    }
    let parts: Vec<&str> = req_line.split_whitespace().collect();
    if parts.len() < 2 {
        return Ok(());
    }
    let method = parts[0];
    let path = parts[1];

    let mut range_header: Option<String> = None;
    loop {
        let mut line = String::new();
        let n = buf.read_line(&mut line).await?;
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':')
            && k.eq_ignore_ascii_case("range")
        {
            range_header = Some(v.trim().to_owned());
        }
    }

    let Some(token) = path.strip_prefix("/stream/") else {
        writer
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await?;
        return Ok(());
    };

    let entry = state
        .read()
        .ok()
        .and_then(|reg| reg.map.get(token).cloned());

    let Some(entry) = entry else {
        writer
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await?;
        return Ok(());
    };

    let Some(total) = entry.content_length else {
        // Fallback streaming passthrough when upstream length is unknown
        let http = snapshot_http(&http_slot);
        let mut req = http.get(&entry.url);
        if let Some(ua) = entry.user_agent.as_deref().filter(|u| !u.is_empty()) {
            req = req.header("User-Agent", ua);
        }
        if let Some(rh) = range_header.as_deref() {
            req = req.header("Range", rh);
        }
        match req.send().await {
            Ok(resp) if resp.status().is_success() => {
                let status = resp.status();
                let clen_hdr = resp
                    .content_length()
                    .map(|l| format!("Content-Length: {l}\r\n"))
                    .unwrap_or_default();
                let crange_hdr = resp
                    .headers()
                    .get(reqwest::header::CONTENT_RANGE)
                    .and_then(|v| v.to_str().ok())
                    .map(|v| format!("Content-Range: {v}\r\n"))
                    .unwrap_or_default();
                let hdr = format!(
                    "HTTP/1.1 {} {}\r\nContent-Type: {}\r\n{clen_hdr}{crange_hdr}Accept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                    status.as_u16(),
                    status.canonical_reason().unwrap_or("OK"),
                    entry.mime
                );
                writer.write_all(hdr.as_bytes()).await?;
                if !method.eq_ignore_ascii_case("HEAD") {
                    let mut stream = resp.bytes_stream();
                    while let Some(Ok(chunk)) = stream.next().await {
                        if writer.write_all(&chunk).await.is_err() {
                            return Ok(());
                        }
                    }
                    let _ = writer.flush().await;
                }
            }
            _ => {
                writer
                    .write_all(
                        b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    )
                    .await?;
            }
        }
        return Ok(());
    };

    let (start, end, is_partial) = parse_range(range_header.as_deref(), total);
    if start >= total || start > end {
        let resp = format!(
            "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total}\r\nConnection: close\r\n\r\n"
        );
        writer.write_all(resp.as_bytes()).await?;
        return Ok(());
    }

    let content_len = end - start + 1;
    let build_header = || {
        if is_partial {
            format!(
                "HTTP/1.1 206 Partial Content\r\n\
                 Content-Type: {}\r\n\
                 Content-Length: {content_len}\r\n\
                 Content-Range: bytes {start}-{end}/{total}\r\n\
                 Accept-Ranges: bytes\r\n\
                 Connection: close\r\n\r\n",
                entry.mime
            )
        } else {
            format!(
                "HTTP/1.1 200 OK\r\n\
                 Content-Type: {}\r\n\
                 Content-Length: {content_len}\r\n\
                 Accept-Ranges: bytes\r\n\
                 Connection: close\r\n\r\n",
                entry.mime
            )
        }
    };

    if method.eq_ignore_ascii_case("HEAD") {
        writer.write_all(build_header().as_bytes()).await?;
        return Ok(());
    }

    // Stream upstream in bounded 512 KiB chunks using YouTube's native `&range=start-end&rn=N`
    // (falling back to HTTP `Range: bytes=...` with automatic transient retry).
    let is_googlevideo = entry.url.contains("googlevideo.com");
    let mut headers_sent = false;
    let mut cursor = start;

    // Fast-path: attach directly to the already in-flight (or completed) Chunk-0 warm-up buffer
    // whenever the player starts reading inside Chunk 0. Bytes stream out packet-by-packet as they
    // arrive, and the buffer is freed as soon as Chunk 0 finishes streaming.
    let maybe_chunk0 = entry.chunk0.lock().ok().and_then(|g| g.clone());
    if let Some(ref c0) = maybe_chunk0
        && cursor <= c0.chunk_end
    {
        let warm_limit = end.min(c0.chunk_end);
        let mut warm_failed = false;
        loop {
            let notified = c0.notify.notified();
            tokio::pin!(notified);
            // Register waiter BEFORE locking state so notify_waiters() can never race past us.
            notified.as_mut().enable();
            let (slice_copy, is_done, is_failed) = {
                let st = c0.state.lock().unwrap_or_else(|e| e.into_inner());
                let cur_idx = cursor as usize;
                let max_idx = (warm_limit as usize + 1).min(st.bytes.len());
                let slice = if cur_idx < max_idx {
                    Some(st.bytes[cur_idx..max_idx].to_vec())
                } else {
                    None
                };
                (slice, st.done, st.failed)
            };

            if let Some(data) = slice_copy {
                if !headers_sent {
                    writer.write_all(build_header().as_bytes()).await?;
                    headers_sent = true;
                }
                if writer.write_all(&data).await.is_err() {
                    return Ok(());
                }
                cursor = cursor.saturating_add(data.len() as u64);
                if cursor > warm_limit {
                    break;
                }
            } else if is_done {
                warm_failed = is_failed && !headers_sent;
                break;
            } else {
                notified.await;
            }
        }

        // Release Chunk-0 RAM immediately once we passed Chunk 0 (or if it failed)
        if (cursor > c0.chunk_end || warm_failed)
            && let Ok(mut guard) = entry.chunk0.lock()
            && guard.as_ref().is_some_and(|cur| Arc::ptr_eq(cur, c0))
        {
            *guard = None;
        }

        if warm_failed {
            writer
                .write_all(
                    b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .await?;
            return Ok(());
        }
    }

    let mut chunk_stalls: u8 = 0;
    while cursor <= end {
        let chunk_end = (cursor + CHUNK_SIZE - 1).min(end);
        let before_cursor = cursor;
        let rn = entry.rn_counter.fetch_add(1, Ordering::Relaxed);
        let http = snapshot_http(&http_slot);
        let resp = fetch_upstream_chunk(
            &http,
            &entry.url,
            entry.user_agent.as_deref(),
            is_googlevideo,
            cursor,
            chunk_end,
            rn,
        )
        .await;

        let Some((resp, used_query_range)) = resp else {
            if !headers_sent {
                writer
                    .write_all(
                        b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    )
                    .await?;
            }
            break;
        };

        // Never inject a full-file 200 OK body from offset 0 into a seeked 206 response.
        // CRITICAL: YouTube's `&range=start-end&rn=N` ALWAYS returns `200 OK` whose body
        // already starts at `cursor` (with `Content-Length == expected_chunk_len`). Only skip
        // bytes when we sent an HTTP `Range:` header (NOT `&range=`) AND upstream returned a
        // full-file `200 OK` larger than the requested chunk.
        let expected_chunk_len = chunk_end - cursor + 1;
        let mut skip_bytes = if !used_query_range
            && cursor > 0
            && resp.status() == reqwest::StatusCode::OK
            && resp
                .content_length()
                .is_none_or(|len| len > expected_chunk_len)
        {
            cursor
        } else {
            0
        };

        if !headers_sent {
            writer.write_all(build_header().as_bytes()).await?;
            headers_sent = true;
        }

        let mut bytes_stream = resp.bytes_stream();
        while let Some(item) = bytes_stream.next().await {
            match item {
                Ok(chunk) => {
                    let slice = if skip_bytes > 0 {
                        let clen = chunk.len() as u64;
                        if skip_bytes >= clen {
                            skip_bytes -= clen;
                            continue;
                        }
                        let off = skip_bytes as usize;
                        skip_bytes = 0;
                        &chunk[off..]
                    } else {
                        &chunk[..]
                    };
                    if slice.is_empty() {
                        continue;
                    }
                    let remaining = (end - cursor + 1) as usize;
                    let to_write = &slice[..slice.len().min(remaining)];
                    if to_write.is_empty() {
                        break;
                    }
                    if writer.write_all(to_write).await.is_err() {
                        // Client closed connection on seek or stop — normal
                        return Ok(());
                    }
                    cursor = cursor.saturating_add(to_write.len() as u64);
                    if cursor > end {
                        break;
                    }
                }
                Err(err) => {
                    debug!("Upstream stream read interrupted at cursor={cursor}: {err}");
                    break;
                }
            }
        }

        // If the upstream response closed early (transient CDN reset / mobile blip),
        // loop back cleanly from `cursor` with bounded retries instead of truncating the body.
        if cursor <= chunk_end {
            if cursor > before_cursor {
                chunk_stalls = 0;
                tokio::time::sleep(Duration::from_millis(80)).await;
            } else {
                chunk_stalls = chunk_stalls.saturating_add(1);
                if chunk_stalls >= 3 {
                    warn!(
                        cursor,
                        chunk_end, "Aborting stream after 3 stalled chunk retries"
                    );
                    break;
                }
                tokio::time::sleep(Duration::from_millis(150 * u64::from(chunk_stalls))).await;
            }
        } else {
            chunk_stalls = 0;
        }
    }

    let _ = writer.flush().await;
    Ok(())
}

async fn fetch_upstream_chunk(
    http: &reqwest::Client,
    url: &str,
    user_agent: Option<&str>,
    is_googlevideo: bool,
    cursor: u64,
    chunk_end: u64,
    rn: u64,
) -> Option<(reqwest::Response, bool)> {
    let apply_ua = |mut req: reqwest::RequestBuilder| {
        if let Some(ua) = user_agent.filter(|u| !u.is_empty()) {
            req = req.header("User-Agent", ua);
        }
        req
    };

    // Prefer YouTube's unthrottled `&range=start-end&rn=N` with transient retries on fresh sockets
    // before ever falling back to HTTP `Range:` header (which YouTube CDN often throttles).
    if is_googlevideo {
        let sep = if url.contains('?') { '&' } else { '?' };
        for attempt in 0..3u8 {
            if attempt > 0 {
                tokio::time::sleep(Duration::from_millis(120 * u64::from(attempt))).await;
            }
            let ranged_url = format!(
                "{url}{sep}range={cursor}-{chunk_end}&rn={}",
                rn + u64::from(attempt)
            );
            match apply_ua(http.get(ranged_url)).send().await {
                Ok(r) if r.status().is_success() => return Some((r, true)),
                Ok(r) => {
                    let status = r.status();
                    debug!(status = %status, cursor, chunk_end, attempt, "googlevideo &range= failed");
                    // Hard HTTP 403/404/410 won't succeed on immediate retry with the same URL
                    if status.as_u16() == 403 || status.as_u16() == 404 || status.as_u16() == 410 {
                        break;
                    }
                }
                Err(err) => {
                    warn!(error = %err, cursor, chunk_end, attempt, "Upstream &range= fetch error");
                }
            }
        }
    }

    for attempt in 0..2u8 {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
        match apply_ua(
            http.get(url)
                .header("Range", format!("bytes={cursor}-{chunk_end}")),
        )
        .send()
        .await
        {
            Ok(r) if r.status().is_success() => return Some((r, false)),
            Ok(r) => {
                warn!(status = %r.status(), cursor, chunk_end, attempt, "Upstream chunk HTTP error");
            }
            Err(err) => {
                warn!(error = %err, cursor, chunk_end, attempt, "Upstream chunk fetch error");
            }
        }
    }
    None
}

fn parse_range(header: Option<&str>, total: u64) -> (u64, u64, bool) {
    let Some(h) = header else {
        return (0, total.saturating_sub(1), false);
    };
    let Some(spec) = h.strip_prefix("bytes=") else {
        return (0, total.saturating_sub(1), false);
    };
    let first = spec.split(',').next().unwrap_or("").trim();
    let Some((s_str, e_str)) = first.split_once('-') else {
        return (0, total.saturating_sub(1), false);
    };
    if s_str.is_empty() {
        // Suffix range: bytes=-N
        if let Ok(n) = e_str.parse::<u64>() {
            let start = total.saturating_sub(n);
            return (start, total.saturating_sub(1), true);
        }
        return (0, total.saturating_sub(1), false);
    }
    let start = s_str.parse::<u64>().unwrap_or(0);
    let end = if e_str.is_empty() {
        total.saturating_sub(1)
    } else {
        e_str
            .parse::<u64>()
            .unwrap_or_else(|_| total.saturating_sub(1))
            .min(total.saturating_sub(1))
    };
    (start, end, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glassmusic_core::{ExtractSource, TrackId};

    fn dummy_resolved(id: &str, clen: Option<u64>) -> ResolvedStream {
        ResolvedStream {
            track_id: TrackId::new(id),
            url: format!("https://rr1.googlevideo.com/videoplayback?id={id}"),
            itag: 251,
            bitrate_kbps: 160,
            mime: String::from("audio/webm; codecs=\"opus\""),
            source: ExtractSource::RustyPipeL1(String::from("DesktopMusic")),
            expires_at_utc: 1_900_000_000,
            user_agent: Some(String::from("TestAgent/1.0")),
            content_length: clen,
        }
    }

    #[test]
    fn test_parse_range_cases() {
        assert_eq!(parse_range(None, 1000), (0, 999, false));
        assert_eq!(parse_range(Some("bytes=0-"), 1000), (0, 999, true));
        assert_eq!(parse_range(Some("bytes=500-9999"), 1000), (500, 999, true));
        assert_eq!(parse_range(Some("bytes=-128"), 1000), (872, 999, true));
    }

    #[tokio::test]
    async fn test_range_proxy_fifo_eviction_and_unknown_clen_registration() {
        let proxy = RangeProxy::start(reqwest::Client::new()).await.unwrap();
        // Registers even when content_length is None
        let unknown_url = proxy.register(&dummy_resolved("unk", None));
        assert!(unknown_url.is_some());

        // Registering > 8 entries keeps recent ones instead of wiping all (without network warm-up)
        for i in 0..35 {
            proxy.register_with_warmup(&dummy_resolved(&format!("t{i}"), Some(1024)), false);
        }
        let guard = proxy.state.read().unwrap();
        assert_eq!(guard.map.len(), MAX_REGISTERED_STREAMS);
        assert!(!guard.map.contains_key("unk-251"));
        assert!(!guard.map.contains_key("t2-251"));
        assert!(guard.map.contains_key("t34-251"));
        assert!(guard.map.contains_key("t3-251"));
    }

    #[tokio::test]
    async fn test_range_proxy_streams_multi_chunk_200_ok_without_truncation() {
        // Simulates YouTube `googlevideo.com` which returns `HTTP 200 OK` with ONLY the
        // requested chunk bytes for every `&range=start-end&rn=N` request.
        let payload: Vec<u8> = (0..(CHUNK_SIZE as usize * 2 + 12_345))
            .map(|i| (i % 251) as u8)
            .collect();
        let payload_arc = Arc::new(payload.clone());

        let upstream = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let up_port = upstream.local_addr().unwrap().port();
        let payload_srv = Arc::clone(&payload_arc);
        tokio::spawn(async move {
            while let Ok((mut sock, _)) = upstream.accept().await {
                let data = Arc::clone(&payload_srv);
                tokio::spawn(async move {
                    let (rd, mut wr) = sock.split();
                    let mut br = BufReader::new(rd);
                    let mut req_line = String::new();
                    if br.read_line(&mut req_line).await.unwrap_or(0) == 0 {
                        return;
                    }
                    loop {
                        let mut h = String::new();
                        let n = br.read_line(&mut h).await.unwrap_or(0);
                        if n == 0 || h == "\r\n" || h == "\n" {
                            break;
                        }
                    }
                    let path = req_line.split_whitespace().nth(1).unwrap_or("");
                    let range_pair = path
                        .split('?')
                        .nth(1)
                        .and_then(|q| q.split('&').find_map(|kv| kv.strip_prefix("range=")))
                        .and_then(|r| r.split_once('-'));
                    let (s, e) = if let Some((a, b)) = range_pair {
                        (
                            a.parse::<usize>().unwrap_or(0),
                            b.parse::<usize>().unwrap_or(data.len() - 1),
                        )
                    } else {
                        (0, data.len() - 1)
                    };
                    let slice = &data[s..=e.min(data.len() - 1)];
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        slice.len()
                    );
                    let _ = wr.write_all(hdr.as_bytes()).await;
                    let _ = wr.write_all(slice).await;
                });
            }
        });

        let http = reqwest::Client::new();
        let proxy = RangeProxy::start(http.clone()).await.unwrap();
        let stream = ResolvedStream {
            track_id: TrackId::new("multi"),
            url: format!("http://127.0.0.1:{up_port}/videoplayback?host=googlevideo.com"),
            itag: 251,
            bitrate_kbps: 160,
            mime: String::from("audio/webm"),
            source: ExtractSource::RustyPipeL2(String::from("AndroidVr")),
            expires_at_utc: 1_900_000_000,
            user_agent: None,
            content_length: Some(payload.len() as u64),
        };
        let local_url = proxy.register(&stream).unwrap();
        let body = http
            .get(local_url)
            .send()
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap();
        assert_eq!(body.len(), payload.len());
        assert_eq!(&body[..], &payload[..]);
    }

    #[tokio::test]
    async fn test_range_proxy_chunk0_warmup_fetches_once_and_frees_ram() {
        let payload: Vec<u8> = (0..(CHUNK_SIZE as usize + 8_192))
            .map(|i| ((i * 7) % 251) as u8)
            .collect();
        let payload_arc = Arc::new(payload.clone());
        let chunk0_hits = Arc::new(AtomicU64::new(0));

        let upstream = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let up_port = upstream.local_addr().unwrap().port();
        let payload_srv = Arc::clone(&payload_arc);
        let hits_srv = Arc::clone(&chunk0_hits);
        tokio::spawn(async move {
            while let Ok((mut sock, _)) = upstream.accept().await {
                let data = Arc::clone(&payload_srv);
                let hits = Arc::clone(&hits_srv);
                tokio::spawn(async move {
                    let (rd, mut wr) = sock.split();
                    let mut br = BufReader::new(rd);
                    let mut req_line = String::new();
                    if br.read_line(&mut req_line).await.unwrap_or(0) == 0 {
                        return;
                    }
                    loop {
                        let mut h = String::new();
                        let n = br.read_line(&mut h).await.unwrap_or(0);
                        if n == 0 || h == "\r\n" || h == "\n" {
                            break;
                        }
                    }
                    let path = req_line.split_whitespace().nth(1).unwrap_or("");
                    let range_pair = path
                        .split('?')
                        .nth(1)
                        .and_then(|q| q.split('&').find_map(|kv| kv.strip_prefix("range=")))
                        .and_then(|r| r.split_once('-'));
                    let (s, e) = if let Some((a, b)) = range_pair {
                        (
                            a.parse::<usize>().unwrap_or(0),
                            b.parse::<usize>().unwrap_or(data.len() - 1),
                        )
                    } else {
                        (0, data.len() - 1)
                    };
                    if s == 0 {
                        hits.fetch_add(1, Ordering::Relaxed);
                    }
                    let slice = &data[s..=e.min(data.len() - 1)];
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        slice.len()
                    );
                    let _ = wr.write_all(hdr.as_bytes()).await;
                    let _ = wr.write_all(slice).await;
                });
            }
        });

        let http = reqwest::Client::new();
        let proxy = RangeProxy::start(http.clone()).await.unwrap();
        let stream = ResolvedStream {
            track_id: TrackId::new("warm"),
            url: format!("http://127.0.0.1:{up_port}/videoplayback?host=googlevideo.com"),
            itag: 251,
            bitrate_kbps: 160,
            mime: String::from("audio/webm"),
            source: ExtractSource::RustyPipeL1(String::from("AndroidVr")),
            expires_at_utc: 1_900_000_000,
            user_agent: None,
            content_length: Some(payload.len() as u64),
        };
        let local_url = proxy.register_with_warmup(&stream, true).unwrap();
        let body = http
            .get(local_url)
            .send()
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap();
        assert_eq!(body.len(), payload.len());
        assert_eq!(&body[..], &payload[..]);
        // Chunk 0 was fetched ONCE by warm-up and streamed straight to the client without re-fetching!
        assert_eq!(chunk0_hits.load(Ordering::Relaxed), 1);
        // Chunk-0 RAM buffer was released once consumed
        let reg = proxy.state.read().unwrap();
        assert!(reg.map["warm-251"].chunk0.lock().unwrap().is_none());
    }
}
