use futures_util::StreamExt;
use glassmusic_core::ResolvedStream;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tracing::{debug, warn};

const CHUNK_SIZE: u64 = 512 * 1024; // 512 KiB bounded Range chunks

#[derive(Clone)]
struct StreamEntry {
    url: String,
    user_agent: Option<String>,
    content_length: u64,
    mime: String,
}

/// Lightweight loopback (`127.0.0.1`) HTTP Range chunking proxy.
/// Translates libmpv's unbounded GET / open-ended Range requests into bounded 512 KiB
/// `Range: bytes=start-end` requests using our shared `reqwest::Client`.
/// Solves:
/// 1. YouTube CDN HTTP 403 on unbounded GET / HEAD (required by AndroidVr & mobile clients)
/// 2. IPv4/IPv6 mismatch between RustyPipe and libmpv/libcurl on IP-bound signatures
/// 3. Single-request CDN throttling, while keeping instant byte-exact seeking in libmpv.
#[derive(Clone)]
pub struct RangeProxy {
    port: u16,
    entries: Arc<RwLock<HashMap<String, StreamEntry>>>,
}

impl RangeProxy {
    pub async fn start(http: reqwest::Client) -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        let entries: Arc<RwLock<HashMap<String, StreamEntry>>> =
            Arc::new(RwLock::new(HashMap::new()));

        let entries_bg = Arc::clone(&entries);
        tokio::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok((socket, _)) => {
                        let http_c = http.clone();
                        let entries_c = Arc::clone(&entries_bg);
                        tokio::spawn(async move {
                            if let Err(err) = handle_connection(socket, http_c, entries_c).await {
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
        Ok(Self { port, entries })
    }

    /// Registers a resolved stream and returns its local loopback URL for libmpv.
    pub fn register(&self, stream: &ResolvedStream) -> Option<String> {
        let content_length = stream.content_length.filter(|&len| len > 0)?;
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
        let entry = StreamEntry {
            url: stream.url.clone(),
            user_agent: stream.user_agent.clone(),
            content_length,
            mime: if clean_mime.is_empty() {
                String::from("audio/webm")
            } else {
                clean_mime.to_owned()
            },
        };
        if let Ok(mut map) = self.entries.write() {
            // Keep map small (only last 8 active/prefetched streams)
            if map.len() > 8 {
                map.clear();
            }
            map.insert(token.clone(), entry);
        }
        Some(format!("http://127.0.0.1:{}/stream/{token}", self.port))
    }
}

async fn handle_connection(
    socket: TcpStream,
    http: reqwest::Client,
    entries: Arc<RwLock<HashMap<String, StreamEntry>>>,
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

    let entry = entries.read().ok().and_then(|map| map.get(token).cloned());

    let Some(entry) = entry else {
        writer
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await?;
        return Ok(());
    };

    let total = entry.content_length;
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
    // (falling back once to HTTP `Range: bytes=...` if `&range=` is rejected). Defer sending
    // `200 OK` / `206` until the first upstream chunk succeeds so an upstream 403 returns
    // `502 Bad Gateway` cleanly instead of a misleading 0-byte `200 OK` ("unrecognized file format").
    let is_googlevideo = entry.url.contains("googlevideo.com");
    let mut headers_sent = false;
    let mut cursor = start;
    let mut rn: u64 = 1;
    while cursor <= end {
        let chunk_end = (cursor + CHUNK_SIZE - 1).min(end);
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
        rn += 1;

        let Some(resp) = resp else {
            if !headers_sent {
                writer
                    .write_all(
                        b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    )
                    .await?;
            }
            break;
        };

        if !headers_sent {
            writer.write_all(build_header().as_bytes()).await?;
            headers_sent = true;
        }

        let mut bytes_stream = resp.bytes_stream();
        while let Some(item) = bytes_stream.next().await {
            match item {
                Ok(chunk) => {
                    if writer.write_all(&chunk).await.is_err() {
                        // Client (mpv) closed connection on seek or stop — completely normal
                        return Ok(());
                    }
                    cursor = cursor.saturating_add(chunk.len() as u64);
                }
                Err(err) => {
                    debug!("Upstream stream read interrupted: {err}");
                    return Ok(());
                }
            }
        }

        if cursor <= chunk_end {
            // Upstream ended prematurely
            break;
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
) -> Option<reqwest::Response> {
    let apply_ua = |mut req: reqwest::RequestBuilder| {
        if let Some(ua) = user_agent.filter(|u| !u.is_empty()) {
            req = req.header("User-Agent", ua);
        }
        req
    };

    if is_googlevideo {
        let sep = if url.contains('?') { '&' } else { '?' };
        let ranged_url = format!("{url}{sep}range={cursor}-{chunk_end}&rn={rn}");
        match apply_ua(http.get(ranged_url)).send().await {
            Ok(r) if r.status().is_success() => return Some(r),
            Ok(r) => {
                debug!(status = %r.status(), cursor, chunk_end, "googlevideo &range= failed, retrying with HTTP Range header");
            }
            Err(err) => {
                warn!(error = %err, cursor, chunk_end, "Upstream chunk fetch error");
                return None;
            }
        }
    }

    match apply_ua(
        http.get(url)
            .header("Range", format!("bytes={cursor}-{chunk_end}")),
    )
    .send()
    .await
    {
        Ok(r) if r.status().is_success() => Some(r),
        Ok(r) => {
            warn!(status = %r.status(), cursor, chunk_end, "Upstream chunk HTTP error");
            None
        }
        Err(err) => {
            warn!(error = %err, cursor, chunk_end, "Upstream chunk fetch error");
            None
        }
    }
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
