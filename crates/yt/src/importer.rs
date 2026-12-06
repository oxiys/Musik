//! External playlist & album link importer (Spotify public embed + YouTube / YouTube Music)
//! plus concurrent smart YouTube Music track matcher for CSV / M3U / Spotify imports.

use crate::{Catalog, YtClient};
use chrono::Utc;
use futures_util::stream::{self, StreamExt};
use glassmusic_core::{
    DirectLibraryImport, ExportedPlaylist, PendingPlaylistImport, PendingTrackQuery, SearchFilter,
    Track, TrackKind,
};
use serde_json::Value;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use url::Url;

const SPOTIFY_EMBED_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Debug, Clone)]
pub enum ExternalLinkTarget {
    YouTubePlaylist(String),
    Spotify { kind: SpotifyEntityKind, id: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpotifyEntityKind {
    Playlist,
    Album,
    Track,
}

impl SpotifyEntityKind {
    fn path_segment(self) -> &'static str {
        match self {
            Self::Playlist => "playlist",
            Self::Album => "album",
            Self::Track => "track",
        }
    }
}

#[derive(Debug, Clone)]
pub enum ExternalLinkImport {
    /// YouTube / YouTube Music playlist already carrying exact `videoId`s (instant, zero search).
    Direct(DirectLibraryImport),
    /// Spotify public playlist/album/track metadata ready to match against YouTube Music.
    Pending {
        source_label: String,
        playlist: PendingPlaylistImport,
    },
}

/// Parses a pasted Spotify or YouTube / YouTube Music link (or Spotify URI).
pub fn parse_external_link(raw: &str) -> Result<ExternalLinkTarget, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(String::from("Incolla un link Spotify o YouTube Music"));
    }

    // Support `spotify:playlist:<id>`, `spotify:album:<id>`, `spotify:track:<id>`
    if let Some(rest) = trimmed.strip_prefix("spotify:") {
        let mut parts = rest.split(':');
        let kind_str = parts.next().unwrap_or("");
        let id = parts.next().unwrap_or("").trim();
        if !id.is_empty() {
            let kind = match kind_str {
                "playlist" => Some(SpotifyEntityKind::Playlist),
                "album" => Some(SpotifyEntityKind::Album),
                "track" => Some(SpotifyEntityKind::Track),
                _ => None,
            };
            if let Some(kind) = kind {
                return Ok(ExternalLinkTarget::Spotify {
                    kind,
                    id: id.to_owned(),
                });
            }
        }
    }

    let normalized = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_owned()
    } else {
        format!("https://{trimmed}")
    };
    let parsed = Url::parse(&normalized)
        .map_err(|_| String::from("Link non valido (usa un URL Spotify o YouTube Music)"))?;
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();

    // Spotify (`open.spotify.com/playlist/...`, `open.spotify.com/intl-it/album/...`)
    if host.contains("spotify.com") {
        let segments: Vec<&str> = parsed
            .path_segments()
            .map(|it| it.filter(|s| !s.is_empty()).collect())
            .unwrap_or_default();
        for win in segments.windows(2) {
            let kind = match win[0] {
                "playlist" => Some(SpotifyEntityKind::Playlist),
                "album" => Some(SpotifyEntityKind::Album),
                "track" => Some(SpotifyEntityKind::Track),
                _ => None,
            };
            if let Some(kind) = kind {
                let id = win[1].split('?').next().unwrap_or("").trim();
                if !id.is_empty() {
                    return Ok(ExternalLinkTarget::Spotify {
                        kind,
                        id: id.to_owned(),
                    });
                }
            }
        }
        return Err(String::from(
            "Link Spotify non riconosciuto (usa il link di una playlist, album o brano)",
        ));
    }

    // YouTube / YouTube Music playlist (`list=...`)
    if host.contains("youtube.com") || host.contains("youtu.be") {
        for (k, v) in parsed.query_pairs() {
            if k == "list" && !v.trim().is_empty() {
                return Ok(ExternalLinkTarget::YouTubePlaylist(v.trim().to_owned()));
            }
        }
        return Err(String::from(
            "Link YouTube senza parametro playlist (`list=...`)",
        ));
    }

    Err(String::from(
        "Link non supportato. Incolla un link di una playlist Spotify o YouTube Music",
    ))
}

/// Extracts playlist/album title and tracks from Spotify's public embed HTML (`__NEXT_DATA__`).
pub fn parse_spotify_embed_html(
    html: &str,
    kind: SpotifyEntityKind,
) -> Result<PendingPlaylistImport, String> {
    let marker = r#"<script id="__NEXT_DATA__" type="application/json">"#;
    let start = html.find(marker).ok_or_else(|| {
        String::from("Playlist Spotify non leggibile (verifica che sia pubblica)")
    })? + marker.len();
    let rest = &html[start..];
    let end = rest
        .find("</script>")
        .ok_or_else(|| String::from("Dati embed Spotify incompleti"))?;
    let json_str = &rest[..end];

    let root: Value =
        serde_json::from_str(json_str).map_err(|e| format!("Parsing dati Spotify fallito: {e}"))?;
    let entity = root
        .pointer("/props/pageProps/state/data/entity")
        .ok_or_else(|| {
            String::from(
                "Contenuto Spotify non disponibile (verifica che la playlist sia pubblica)",
            )
        })?;

    let name = entity
        .get("name")
        .or_else(|| entity.get("title"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Spotify Import")
        .to_owned();

    let mut queries = Vec::new();
    if kind == SpotifyEntityKind::Track {
        let artist = entity
            .get("artists")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|a| a.get("name").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .filter(|s| !s.is_empty())
            .or_else(|| {
                entity
                    .get("subtitle")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .unwrap_or_default();
        let dur_s = entity
            .get("duration")
            .and_then(Value::as_u64)
            .map(|ms| (ms / 1000) as u32)
            .filter(|&s| s > 0);
        queries.push(PendingTrackQuery {
            title: name.clone(),
            artist,
            duration_s: dur_s,
        });
    } else if let Some(track_list) = entity.get("trackList").and_then(Value::as_array) {
        for item in track_list {
            let title = item
                .get("title")
                .or_else(|| item.get("name"))
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("");
            if title.is_empty() {
                continue;
            }
            let artist = item
                .get("subtitle")
                .and_then(Value::as_str)
                .map(|s| s.replace('\u{00A0}', " ").trim().to_owned())
                .unwrap_or_default();
            let dur_s = item
                .get("duration")
                .and_then(Value::as_u64)
                .map(|ms| (ms / 1000) as u32)
                .filter(|&s| s > 0);
            queries.push(PendingTrackQuery {
                title: title.to_owned(),
                artist,
                duration_s: dur_s,
            });
        }
    }

    if queries.is_empty() {
        return Err(String::from(
            "Nessun brano trovato nel link Spotify (la playlist potrebbe essere privata o vuota)",
        ));
    }

    Ok(PendingPlaylistImport {
        name,
        as_liked: false,
        queries,
    })
}

fn normalize_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = true;
    for ch in s.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_alphanumeric() {
            out.push(lower);
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    out.trim().to_owned()
}

fn token_overlap(a: &str, b: &str) -> f32 {
    let ta: HashSet<&str> = a.split_whitespace().filter(|w| w.len() >= 2).collect();
    let tb: HashSet<&str> = b.split_whitespace().filter(|w| w.len() >= 2).collect();
    if ta.is_empty() || tb.is_empty() {
        return 0.0;
    }
    let inter = ta.intersection(&tb).count() as f32;
    inter / (ta.len().min(tb.len()) as f32)
}

fn primary_artist(raw: &str) -> &str {
    raw.split([',', ';', '&', '•'])
        .next()
        .map(str::trim)
        .unwrap_or(raw.trim())
}

/// Scores a YouTube Music search candidate against an imported track query.
pub fn score_candidate_match(query: &PendingTrackQuery, candidate: &Track) -> i32 {
    let q_title = normalize_text(&query.title);
    let c_title = normalize_text(&candidate.title);
    let q_artist = normalize_text(&query.artist);
    let c_artist = normalize_text(&candidate.artist_display());

    let mut score = 0i32;

    if !q_title.is_empty() && q_title == c_title {
        score += 65;
    } else if !q_title.is_empty() && (c_title.contains(&q_title) || q_title.contains(&c_title)) {
        score += 42;
    } else {
        score += (token_overlap(&q_title, &c_title) * 40.0) as i32;
    }

    if !q_artist.is_empty() && !c_artist.is_empty() {
        let p_artist = normalize_text(primary_artist(&query.artist));
        if c_artist.contains(&p_artist) || p_artist.contains(&c_artist) {
            score += 35;
        } else {
            score += (token_overlap(&q_artist, &c_artist) * 32.0) as i32;
        }
    }

    if candidate.kind == TrackKind::Song {
        score += 12;
    }

    if let Some(q_dur) = query.duration_s
        && candidate.duration_s > 0
    {
        let diff = q_dur.abs_diff(candidate.duration_s);
        if diff <= 6 {
            score += 20;
        } else if diff <= 15 {
            score += 10;
        } else if diff > 45 {
            score -= 22;
        }
    }

    // Penalize covers/karaoke/slowed versions unless explicitly requested in the query title
    let c_lower = candidate.title.to_ascii_lowercase();
    let q_lower = query.title.to_ascii_lowercase();
    for noisy in [
        "karaoke",
        "instrumental",
        "slowed",
        "nightcore",
        "8d audio",
        "sped up",
    ] {
        if c_lower.contains(noisy) && !q_lower.contains(noisy) {
            score -= 30;
        }
    }

    score
}

impl YtClient {
    /// Fetches a Spotify or YouTube Music link and prepares it for library import.
    pub async fn fetch_external_link(
        &self,
        raw_url: &str,
        into_favorites: bool,
    ) -> Result<ExternalLinkImport, String> {
        match parse_external_link(raw_url)? {
            ExternalLinkTarget::YouTubePlaylist(playlist_id) => {
                let detail = self
                    .playlist(&playlist_id)
                    .await
                    .map_err(|e| format!("Playlist YouTube non trovata: {e}"))?;
                let mut tracks = detail.tracks;
                let mut ctoken = detail.continuation;
                // Follow up to 5 continuation pages (~500 tracks max)
                for _ in 0..5 {
                    let Some(tok) = ctoken.take() else {
                        break;
                    };
                    match self.playlist_continuation(&tok).await {
                        Ok((more, next)) => {
                            if more.is_empty() {
                                break;
                            }
                            tracks.extend(more);
                            ctoken = next;
                        }
                        Err(_) => break,
                    }
                }
                if tracks.is_empty() {
                    return Err(String::from("La playlist YouTube Music è vuota"));
                }
                let now = Utc::now().timestamp();
                let track_ids: Vec<String> =
                    tracks.iter().map(|t| t.id.as_str().to_owned()).collect();
                let (liked_ids, playlists) = if into_favorites {
                    (
                        track_ids.into_iter().map(|id| (id, now)).collect(),
                        Vec::new(),
                    )
                } else {
                    (
                        Vec::new(),
                        vec![ExportedPlaylist {
                            name: detail.title.trim().to_owned(),
                            created_at: now,
                            yt_id: Some(detail.id),
                            track_ids,
                        }],
                    )
                };
                Ok(ExternalLinkImport::Direct(DirectLibraryImport {
                    source_label: String::from("YouTube Music"),
                    tracks,
                    liked_ids,
                    playlists,
                    saved_collections: Vec::new(),
                }))
            }
            ExternalLinkTarget::Spotify { kind, id } => {
                let embed_url = format!(
                    "https://open.spotify.com/embed/{}/{id}",
                    kind.path_segment()
                );
                let resp = self
                    .http
                    .get(&embed_url)
                    .header("User-Agent", SPOTIFY_EMBED_UA)
                    .timeout(Duration::from_secs(12))
                    .send()
                    .await
                    .map_err(|e| format!("Errore rete Spotify: {e}"))?;
                if !resp.status().is_success() {
                    return Err(format!(
                        "Spotify ha risposto HTTP {} (verifica che il link sia pubblico)",
                        resp.status().as_u16()
                    ));
                }
                let html = resp
                    .text()
                    .await
                    .map_err(|e| format!("Errore lettura risposta Spotify: {e}"))?;
                let mut pl = parse_spotify_embed_html(&html, kind)?;
                pl.as_liked = into_favorites;
                Ok(ExternalLinkImport::Pending {
                    source_label: String::from("Spotify"),
                    playlist: pl,
                })
            }
        }
    }

    /// Resolves a list of track metadata queries (`title`, `artist`, `duration_s`) against
    /// YouTube Music using bounded concurrency (4 in-flight searches) and smart match scoring.
    pub async fn resolve_pending_tracks<F>(
        &self,
        queries: &[PendingTrackQuery],
        on_progress: F,
    ) -> (Vec<Track>, usize)
    where
        F: Fn(usize, usize, &str) + Send + Sync + 'static,
    {
        let total = queries.len();
        if total == 0 {
            return (Vec::new(), 0);
        }
        let done_counter = Arc::new(AtomicUsize::new(0));
        let progress_cb = Arc::new(on_progress);

        let indexed: Vec<(usize, PendingTrackQuery)> =
            queries.iter().cloned().enumerate().collect();

        let mut resolved: Vec<(usize, Option<Track>)> = stream::iter(indexed)
            .map(|(idx, q)| {
                let yt = self.clone();
                let done_counter = Arc::clone(&done_counter);
                let progress_cb = Arc::clone(&progress_cb);
                async move {
                    let matched = yt.match_single_track(&q).await;
                    let done = done_counter.fetch_add(1, Ordering::Relaxed) + 1;
                    progress_cb(done, total, &q.title);
                    (idx, matched)
                }
            })
            .buffer_unordered(4)
            .collect()
            .await;

        // Preserve original playlist order and deduplicate TrackIds
        resolved.sort_by_key(|(idx, _)| *idx);
        let mut seen = HashSet::with_capacity(total);
        let mut tracks = Vec::with_capacity(total);
        let mut unresolved = 0usize;
        for (_, maybe_track) in resolved {
            if let Some(tr) = maybe_track {
                if seen.insert(tr.id.as_str().to_owned()) {
                    tracks.push(tr);
                }
            } else {
                unresolved += 1;
            }
        }
        (tracks, unresolved)
    }

    async fn match_single_track(&self, q: &PendingTrackQuery) -> Option<Track> {
        let primary = primary_artist(&q.artist);
        let search_str = if primary.is_empty() {
            q.title.clone()
        } else {
            format!("{} {}", q.title, primary)
        };

        let mut candidates = Vec::new();
        if let Ok(res) = self.search(&search_str, SearchFilter::Songs).await {
            candidates.extend(res.tracks.into_iter().take(6));
        }
        if candidates.is_empty()
            && let Ok(res) = self.search(&search_str, SearchFilter::All).await
        {
            candidates.extend(res.tracks.into_iter().take(6));
        }
        if candidates.is_empty() {
            return None;
        }

        candidates
            .into_iter()
            .max_by_key(|c| score_candidate_match(q, c))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glassmusic_core::{ArtistRef, TrackId};

    #[test]
    fn test_parse_external_links() {
        match parse_external_link(
            "https://open.spotify.com/intl-it/playlist/37i9dQZF1DXcBWIGoYBM5M?si=abc",
        )
        .unwrap()
        {
            ExternalLinkTarget::Spotify { kind, id } => {
                assert_eq!(kind, SpotifyEntityKind::Playlist);
                assert_eq!(id, "37i9dQZF1DXcBWIGoYBM5M");
            }
            _ => panic!("Expected Spotify playlist"),
        }

        match parse_external_link("spotify:album:2noRn2Aes5aoNVsU6iWThc").unwrap() {
            ExternalLinkTarget::Spotify { kind, id } => {
                assert_eq!(kind, SpotifyEntityKind::Album);
                assert_eq!(id, "2noRn2Aes5aoNVsU6iWThc");
            }
            _ => panic!("Expected Spotify album"),
        }

        match parse_external_link("https://music.youtube.com/playlist?list=PL1234567890&si=xyz")
            .unwrap()
        {
            ExternalLinkTarget::YouTubePlaylist(id) => assert_eq!(id, "PL1234567890"),
            _ => panic!("Expected YouTube playlist"),
        }
    }

    #[test]
    fn test_parse_spotify_embed_html() {
        let html = r#"<html><body><script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":{"type":"playlist","name":"Today's Top Hits","trackList":[{"title":"DtMF","subtitle":"Bad Bunny","duration":237117},{"title":"One More Time","subtitle":"Daft Punk","duration":320000}]}}}}}}</script></body></html>"#;
        let pl = parse_spotify_embed_html(html, SpotifyEntityKind::Playlist).unwrap();
        assert_eq!(pl.name, "Today's Top Hits");
        assert_eq!(pl.queries.len(), 2);
        assert_eq!(pl.queries[0].title, "DtMF");
        assert_eq!(pl.queries[0].artist, "Bad Bunny");
        assert_eq!(pl.queries[0].duration_s, Some(237));
    }

    #[test]
    fn test_score_candidate_prefers_official_song_over_slowed() {
        let q = PendingTrackQuery {
            title: String::from("One More Time"),
            artist: String::from("Daft Punk"),
            duration_s: Some(320),
        };
        let official = Track {
            id: TrackId::new("FGBhQbmPwH8"),
            title: String::from("One More Time"),
            artists: vec![ArtistRef {
                id: None,
                name: String::from("Daft Punk"),
            }],
            album: None,
            duration_s: 321,
            thumb: String::new(),
            explicit: false,
            kind: TrackKind::Song,
        };
        let slowed = Track {
            id: TrackId::new("slowed123"),
            title: String::from("One More Time (Slowed + Reverb)"),
            artists: vec![ArtistRef {
                id: None,
                name: String::from("Random Channel"),
            }],
            album: None,
            duration_s: 390,
            thumb: String::new(),
            explicit: false,
            kind: TrackKind::Ugc,
        };
        assert!(score_candidate_match(&q, &official) > score_candidate_match(&q, &slowed));
    }
}
