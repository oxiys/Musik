//! Universal cross-platform library importer supporting:
//! - **SimpMusic** (`.backup` ZIP or raw Room SQLite DB)
//! - **Metrolist / InnerTune / OuterTune** (`.backup` ZIP or raw `song.db`)
//! - **ViMusic / RiMusic / Kreate** (`.db` SQLite DB)
//! - **Musik / GlassMusic** (native `.json` backup or `.db` SQLite DB)
//! - **Spotify Privacy Export JSON** (`YourLibrary.json`, `Playlist*.json`)
//! - **CSV** (Exportify, Spotify, TuneMyMusic, Soundiiz, generic `title,artist`)
//! - **M3U / M3U8** playlists

use chrono::Utc;
use flate2::read::DeflateDecoder;
use glassmusic_core::{
    AlbumRef, ArtistRef, DirectLibraryImport, ExportedPlaylist, LibraryExport,
    PendingPlaylistImport, PendingTrackQuery, SavedCollection, Track, TrackId, TrackKind,
};
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

const SQLITE_MAGIC: &[u8; 16] = b"SQLite format 3\0";

#[derive(Debug, Clone)]
pub enum ParsedImportSource {
    /// Offline direct import with YouTube `videoId`s already present.
    Direct(DirectLibraryImport),
    /// Track metadata requiring YouTube Music search resolution (Spotify CSV/JSON, M3U, etc.).
    NeedsSearch {
        source_label: String,
        playlists: Vec<PendingPlaylistImport>,
    },
}

/// Auto-detects the source format from raw file bytes and optional filename.
pub fn parse_import_bytes(
    bytes: &[u8],
    file_name: Option<&str>,
) -> Result<ParsedImportSource, String> {
    if bytes.is_empty() {
        return Err(String::from("File vuoto"));
    }

    // 1. ZIP archive (`.backup` from SimpMusic, Metrolist, InnerTune, OuterTune, etc.)
    if bytes.len() >= 4 && &bytes[..4] == b"PK\x03\x04" {
        let entries = extract_zip_entries(bytes)?;
        if let Some((entry_name, db_bytes)) = entries
            .iter()
            .find(|(_, data)| data.len() >= 16 && &data[..16] == SQLITE_MAGIC)
        {
            let direct = parse_sqlite_bytes(db_bytes, Some(entry_name))?;
            return Ok(ParsedImportSource::Direct(direct));
        }
        // Fallback: ZIP containing a JSON or CSV export
        if let Some((entry_name, text_bytes)) = entries.iter().find(|(name, _)| {
            let lower = name.to_ascii_lowercase();
            lower.ends_with(".json")
                || lower.ends_with(".csv")
                || lower.ends_with(".m3u")
                || lower.ends_with(".m3u8")
        }) {
            return parse_import_bytes(text_bytes, Some(entry_name));
        }
        return Err(String::from(
            "Archivio ZIP/backup senza database SQLite o playlist riconoscibile",
        ));
    }

    // 2. Raw SQLite 3 database (`.db`, `.sqlite`, RiMusic/ViMusic/SimpMusic/Metrolist/Musik)
    if bytes.len() >= 16 && &bytes[..16] == SQLITE_MAGIC {
        let direct = parse_sqlite_bytes(bytes, file_name)?;
        return Ok(ParsedImportSource::Direct(direct));
    }

    // 3. UTF-8 text formats (Musik JSON, Spotify JSON, CSV/Exportify, M3U/M3U8)
    let raw_text = String::from_utf8_lossy(bytes);
    let text = raw_text.trim_start_matches('\u{FEFF}').trim();
    if text.is_empty() {
        return Err(String::from("File di testo vuoto"));
    }

    let stem = file_name
        .and_then(|f| Path::new(f).file_stem())
        .and_then(|s| s.to_str())
        .unwrap_or("Imported Playlist")
        .replace(['_', '-'], " ")
        .trim()
        .to_owned();
    let default_name = if stem.is_empty() {
        String::from("Imported Playlist")
    } else {
        stem
    };
    let lower_name = file_name.unwrap_or("").to_ascii_lowercase();

    // 3a. JSON (Musik backup OR Spotify privacy export JSON)
    if text.starts_with('{') || text.starts_with('[') {
        if let Ok(export) = serde_json::from_str::<LibraryExport>(text)
            && (!export.tracks.is_empty()
                || !export.liked_ids.is_empty()
                || !export.playlists.is_empty()
                || !export.saved_collections.is_empty())
        {
            return Ok(ParsedImportSource::Direct(DirectLibraryImport {
                source_label: String::from("Musik JSON"),
                tracks: export.tracks,
                liked_ids: export.liked_ids,
                playlists: export.playlists,
                saved_collections: export.saved_collections,
            }));
        }
        if let Ok(val) = serde_json::from_str::<Value>(text)
            && let Some(parsed) = parse_external_json(&val, &default_name, &lower_name)
        {
            return Ok(parsed);
        }
        return Err(String::from(
            "File JSON non riconosciuto (usa un backup Musik o export Spotify JSON)",
        ));
    }

    // 3b. M3U / M3U8
    if lower_name.ends_with(".m3u")
        || lower_name.ends_with(".m3u8")
        || text.starts_with("#EXTM3U")
        || text.contains("#EXTINF:")
    {
        return parse_m3u(text, &default_name);
    }

    // 3c. CSV (Exportify, Spotify, TuneMyMusic, Soundiiz, generic title/artist)
    if let Some(parsed) = parse_csv(text, &default_name, &lower_name) {
        return Ok(parsed);
    }

    // 3d. Plain text list (`Artist - Title` one per line)
    let plain_queries = parse_plain_track_lines(text);
    if !plain_queries.is_empty() {
        return Ok(ParsedImportSource::NeedsSearch {
            source_label: String::from("Lista brani"),
            playlists: vec![PendingPlaylistImport {
                name: default_name,
                as_liked: looks_like_favorites_name(&lower_name),
                queries: plain_queries,
            }],
        });
    }

    Err(String::from(
        "Formato file non supportato. Usa SimpMusic/Metrolist (.backup), RiMusic (.db), Musik (.json), Spotify/Exportify (.csv) o .m3u",
    ))
}

fn looks_like_favorites_name(lower_name: &str) -> bool {
    lower_name.contains("liked")
        || lower_name.contains("favorite")
        || lower_name.contains("favourite")
        || lower_name.contains("preferit")
        || lower_name.contains("mi piace")
        || lower_name.contains("yourlibrary")
}

// =============================================================================
// Minimal, Central-Directory-Aware Pure-Rust ZIP Extractor (Android-safe!)
// =============================================================================

fn read_u16_le(buf: &[u8], off: usize) -> Option<u16> {
    let b: [u8; 2] = buf.get(off..off + 2)?.try_into().ok()?;
    Some(u16::from_le_bytes(b))
}

fn read_u32_le(buf: &[u8], off: usize) -> Option<u32> {
    let b: [u8; 4] = buf.get(off..off + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(b))
}

/// Extracts all entries from a standard ZIP archive using the Central Directory (required for
/// Android `ZipOutputStream` archives where local headers store size = 0 with data descriptors).
fn extract_zip_entries(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    // Locate End of Central Directory (EOCD: 0x06054b50) within last 66 KiB
    let min_eocd = 22usize;
    if data.len() < min_eocd {
        return Err(String::from("Archivio ZIP troncato"));
    }
    let search_start = data.len().saturating_sub(65_535 + min_eocd);
    let mut eocd_pos = None;
    for pos in (search_start..=data.len() - min_eocd).rev() {
        if &data[pos..pos + 4] == b"PK\x05\x06" {
            eocd_pos = Some(pos);
            break;
        }
    }
    let eocd = eocd_pos.ok_or_else(|| String::from("ZIP non valido (EOCD mancante)"))?;
    let total_entries = read_u16_le(data, eocd + 10).unwrap_or(0) as usize;
    let cd_size = read_u32_le(data, eocd + 12).unwrap_or(0) as usize;
    let cd_offset = read_u32_le(data, eocd + 16).unwrap_or(0) as usize;

    let cd_end = cd_offset
        .checked_add(cd_size)
        .filter(|&end| end <= data.len())
        .ok_or_else(|| String::from("ZIP non valido (Central Directory fuori limiti)"))?;

    let mut out = Vec::with_capacity(total_entries.min(64));
    let mut cursor = cd_offset;
    const MAX_UNCOMPRESSED_ENTRY: usize = 128 * 1024 * 1024; // 128 MiB safety guard

    while cursor + 46 <= cd_end {
        if &data[cursor..cursor + 4] != b"PK\x01\x02" {
            break;
        }
        let method = read_u16_le(data, cursor + 10).unwrap_or(0);
        let comp_size = read_u32_le(data, cursor + 20).unwrap_or(0) as usize;
        let uncomp_size = read_u32_le(data, cursor + 24).unwrap_or(0) as usize;
        let name_len = read_u16_le(data, cursor + 28).unwrap_or(0) as usize;
        let extra_len = read_u16_le(data, cursor + 30).unwrap_or(0) as usize;
        let comment_len = read_u16_le(data, cursor + 32).unwrap_or(0) as usize;
        let local_offset = read_u32_le(data, cursor + 42).unwrap_or(0) as usize;

        let name_start = cursor + 46;
        let name_end = name_start.saturating_add(name_len);
        if name_end > cd_end {
            break;
        }
        let entry_name = String::from_utf8_lossy(&data[name_start..name_end]).into_owned();
        cursor = name_end
            .saturating_add(extra_len)
            .saturating_add(comment_len);

        if entry_name.ends_with('/') || uncomp_size > MAX_UNCOMPRESSED_ENTRY {
            continue;
        }
        if local_offset + 30 > data.len() || &data[local_offset..local_offset + 4] != b"PK\x03\x04"
        {
            continue;
        }
        let l_name_len = read_u16_le(data, local_offset + 26).unwrap_or(0) as usize;
        let l_extra_len = read_u16_le(data, local_offset + 28).unwrap_or(0) as usize;
        let data_start = local_offset + 30 + l_name_len + l_extra_len;
        let Some(data_end) = data_start.checked_add(comp_size) else {
            continue;
        };
        if data_end > data.len() {
            continue;
        }
        let raw = &data[data_start..data_end];
        let decoded = match method {
            0 => raw.to_vec(),
            8 => {
                let dec = DeflateDecoder::new(raw);
                let mut buf = Vec::with_capacity(uncomp_size.min(8 * 1024 * 1024));
                dec.take(MAX_UNCOMPRESSED_ENTRY as u64)
                    .read_to_end(&mut buf)
                    .map_err(|e| format!("Decompressione ZIP fallita ({entry_name}): {e}"))?;
                buf
            }
            _ => continue,
        };
        out.push((entry_name, decoded));
    }

    Ok(out)
}

// =============================================================================
// Multi-App SQLite Schema Auto-Detector (SimpMusic, Metrolist, InnerTune,
// OuterTune, ViMusic, RiMusic, Kreate, Musik)
// =============================================================================

struct TempDbGuard(std::path::PathBuf);

impl Drop for TempDbGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn parse_sqlite_bytes(
    db_bytes: &[u8],
    hint_name: Option<&str>,
) -> Result<DirectLibraryImport, String> {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path =
        std::env::temp_dir().join(format!("musik-import-{}-{seq}.db", std::process::id()));
    std::fs::write(&tmp_path, db_bytes)
        .map_err(|e| format!("Impossibile scrivere DB temporaneo: {e}"))?;
    let _guard = TempDbGuard(tmp_path.clone());

    let conn = Connection::open_with_flags(
        &tmp_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("Database SQLite non leggibile: {e}"))?;

    let tables: HashSet<String> = {
        let mut stmt = conn
            .prepare("SELECT name FROM sqlite_master WHERE type='table'")
            .map_err(|e| e.to_string())?;
        stmt.query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .map(|s| s.to_ascii_lowercase())
            .collect()
    };

    // 1. Musik / GlassMusic native SQLite DB
    if tables.contains("track") && tables.contains("liked") && tables.contains("playlist_track") {
        return import_musik_sqlite(&conn);
    }

    if tables.contains("song") {
        let song_cols = table_columns(&conn, "song");

        // 2. SimpMusic (`song.videoId`, `local_playlist`, `pair_song_local_playlist`)
        if song_cols.contains("videoid") {
            return import_simpmusic_sqlite(&conn, &tables, &song_cols);
        }

        // 3. ViMusic / RiMusic / Kreate (`Song.artistsText`, `Song.likedAt`, `SongPlaylistMap`)
        if song_cols.contains("artiststext") || tables.contains("songplaylistmap") {
            return import_vimusic_sqlite(&conn, &tables, &song_cols);
        }

        // 4. Metrolist / InnerTune / OuterTune (`song.id`, `song_artist_map`, `playlist_song_map`)
        if song_cols.contains("id")
            && (tables.contains("playlist_song_map")
                || tables.contains("song_artist_map")
                || song_cols.contains("liked"))
        {
            return import_metrolist_sqlite(&conn, &tables, &song_cols, hint_name);
        }
    }

    Err(String::from(
        "Schema database SQLite non riconosciuto (supportati: SimpMusic, Metrolist, InnerTune, OuterTune, RiMusic, ViMusic, Musik)",
    ))
}

fn table_columns(conn: &Connection, table: &str) -> HashSet<String> {
    let sql = format!("PRAGMA table_info(\"{table}\")");
    let Ok(mut stmt) = conn.prepare(&sql) else {
        return HashSet::new();
    };
    stmt.query_map([], |r| r.get::<_, String>(1))
        .ok()
        .map(|rows| {
            rows.filter_map(Result::ok)
                .map(|c| c.to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_default()
}

fn normalize_epoch_secs(raw: i64, fallback: i64) -> i64 {
    if raw > 10_000_000_000 {
        raw / 1000
    } else if raw > 0 {
        raw
    } else {
        fallback
    }
}

fn parse_json_string_list(raw: Option<String>) -> Vec<String> {
    let Some(text) = raw else {
        return Vec::new();
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if let Ok(arr) = serde_json::from_str::<Vec<Value>>(trimmed) {
        return arr
            .into_iter()
            .filter_map(|v| match v {
                Value::String(s) => {
                    let t = s.trim().to_owned();
                    (!t.is_empty()).then_some(t)
                }
                Value::Number(n) => Some(n.to_string()),
                _ => None,
            })
            .collect();
    }
    vec![trimmed.to_owned()]
}

fn parse_duration_text(raw: &str) -> u32 {
    let parts: Vec<u32> = raw
        .trim()
        .split(':')
        .filter_map(|p| p.trim().parse::<u32>().ok())
        .collect();
    match parts.as_slice() {
        [m, s] => m.saturating_mul(60).saturating_add(*s),
        [h, m, s] => h
            .saturating_mul(3600)
            .saturating_add(m.saturating_mul(60))
            .saturating_add(*s),
        _ => 0,
    }
}

fn map_video_type(raw: Option<String>) -> TrackKind {
    match raw
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "song" | "music_video_type_atv" => TrackKind::Song,
        "video" | "music_video_type_omv" => TrackKind::Video,
        "ugc" | "music_video_type_ugc" => TrackKind::Ugc,
        _ => TrackKind::Unknown,
    }
}

fn import_simpmusic_sqlite(
    conn: &Connection,
    tables: &HashSet<String>,
    song_cols: &HashSet<String>,
) -> Result<DirectLibraryImport, String> {
    let now = Utc::now().timestamp();
    let has_album_id = song_cols.contains("albumid");
    let has_album_name = song_cols.contains("albumname");
    let has_artist_id = song_cols.contains("artistid");
    let has_artist_name = song_cols.contains("artistname");
    let has_dur_sec = song_cols.contains("durationseconds");
    let has_dur_txt = song_cols.contains("duration");
    let has_thumb = song_cols.contains("thumbnails");
    let has_explicit = song_cols.contains("isexplicit");
    let has_vtype = song_cols.contains("videotype");
    let has_liked = song_cols.contains("liked");
    let has_fav_at = song_cols.contains("favoriteat");

    let sql = format!(
        "SELECT videoId, title, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {} FROM song WHERE videoId IS NOT NULL AND videoId != ''",
        if has_artist_id { "artistId" } else { "NULL" },
        if has_artist_name {
            "artistName"
        } else {
            "NULL"
        },
        if has_album_id { "albumId" } else { "NULL" },
        if has_album_name { "albumName" } else { "NULL" },
        if has_dur_sec { "durationSeconds" } else { "0" },
        if has_dur_txt { "duration" } else { "NULL" },
        if has_thumb { "thumbnails" } else { "''" },
        if has_explicit { "isExplicit" } else { "0" },
        if has_vtype { "videoType" } else { "NULL" },
        if has_liked { "liked" } else { "0" },
        if has_fav_at { "favoriteAt" } else { "0" },
    );

    let mut tracks_by_id: HashMap<String, Track> = HashMap::new();
    let mut liked_ids: Vec<(String, i64)> = Vec::new();

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            let vid: String = r.get(0)?;
            let title: Option<String> = r.get(1)?;
            let artist_id: Option<String> = r.get(2)?;
            let artist_name: Option<String> = r.get(3)?;
            let album_id: Option<String> = r.get(4)?;
            let album_name: Option<String> = r.get(5)?;
            let dur_s: Option<i64> = r.get(6)?;
            let dur_txt: Option<String> = r.get(7)?;
            let thumb: Option<String> = r.get(8)?;
            let explicit: Option<i64> = r.get(9)?;
            let vtype: Option<String> = r.get(10)?;
            let liked: Option<i64> = r.get(11)?;
            let fav_at: Option<i64> = r.get(12)?;
            Ok((
                vid,
                title,
                artist_id,
                artist_name,
                album_id,
                album_name,
                dur_s,
                dur_txt,
                thumb,
                explicit,
                vtype,
                liked,
                fav_at,
            ))
        })
        .map_err(|e| e.to_string())?;

    for row in rows.flatten() {
        let (
            vid,
            title,
            artist_id,
            artist_name,
            album_id,
            album_name,
            dur_s,
            dur_txt,
            thumb,
            explicit,
            vtype,
            liked,
            fav_at,
        ) = row;
        let tid = vid.trim().to_owned();
        if tid.is_empty() {
            continue;
        }
        let names = parse_json_string_list(artist_name);
        let ids = parse_json_string_list(artist_id);
        let artists: Vec<ArtistRef> = names
            .into_iter()
            .enumerate()
            .map(|(i, name)| ArtistRef {
                id: ids.get(i).filter(|s| !s.is_empty()).cloned(),
                name,
            })
            .collect();
        let album = album_name
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .map(|title| AlbumRef {
                id: album_id
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty()),
                title,
            });
        let duration_s = dur_s
            .filter(|&d| d > 0)
            .map(|d| d as u32)
            .unwrap_or_else(|| dur_txt.as_deref().map(parse_duration_text).unwrap_or(0));

        let track = Track {
            id: TrackId::new(tid.clone()),
            title: title
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| tid.clone()),
            artists,
            album,
            duration_s,
            thumb: thumb.unwrap_or_default().trim().to_owned(),
            explicit: explicit.unwrap_or(0) != 0,
            kind: map_video_type(vtype),
        };
        tracks_by_id.insert(tid.clone(), track);

        if liked.unwrap_or(0) != 0 {
            liked_ids.push((tid, normalize_epoch_secs(fav_at.unwrap_or(0), now)));
        }
    }

    let mut playlists: Vec<ExportedPlaylist> = Vec::new();
    let mut referenced_ids: HashSet<String> = liked_ids.iter().map(|(id, _)| id.clone()).collect();

    // Local playlists (`local_playlist` + `pair_song_local_playlist` and/or JSON `tracks`)
    if tables.contains("local_playlist") {
        let lp_cols = table_columns(conn, "local_playlist");
        let has_tracks_col = lp_cols.contains("tracks");
        let has_yt_id = lp_cols.contains("youtubeplaylistid");
        let has_in_lib = lp_cols.contains("inlibrary");

        let mut pair_map: HashMap<i64, Vec<String>> = HashMap::new();
        if tables.contains("pair_song_local_playlist")
            && let Ok(mut ps) = conn.prepare(
                "SELECT playlistId, songId FROM pair_song_local_playlist ORDER BY position ASC, id ASC",
            )
            && let Ok(prows) = ps.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        {
            for (pid, sid) in prows.flatten() {
                let s = sid.trim().to_owned();
                if !s.is_empty() {
                    pair_map.entry(pid).or_default().push(s);
                }
            }
        }

        let lp_sql = format!(
            "SELECT id, title, {}, {}, {} FROM local_playlist",
            if has_tracks_col { "tracks" } else { "NULL" },
            if has_yt_id {
                "youtubePlaylistId"
            } else {
                "NULL"
            },
            if has_in_lib { "inLibrary" } else { "0" },
        );
        if let Ok(mut stmt) = conn.prepare(&lp_sql)
            && let Ok(rows) = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<i64>>(4)?,
                ))
            })
        {
            for (pid, title_opt, json_tracks, yt_id, created_raw) in rows.flatten() {
                let name = title_opt.unwrap_or_default().trim().to_owned();
                if name.is_empty() {
                    continue;
                }
                let mut tids = pair_map.remove(&pid).unwrap_or_default();
                if tids.is_empty() {
                    tids = parse_json_string_list(json_tracks);
                }
                tids.retain(|id| tracks_by_id.contains_key(id));
                if tids.is_empty() {
                    continue;
                }
                for id in &tids {
                    referenced_ids.insert(id.clone());
                }
                playlists.push(ExportedPlaylist {
                    name,
                    created_at: normalize_epoch_secs(created_raw.unwrap_or(0), now),
                    yt_id: yt_id.filter(|s| !s.trim().is_empty()),
                    track_ids: tids,
                });
            }
        }
    }

    // Saved YouTube playlists & albums in SimpMusic
    let mut saved_collections: Vec<SavedCollection> = Vec::new();
    if tables.contains("playlist") {
        let p_cols = table_columns(conn, "playlist");
        if p_cols.contains("id") && p_cols.contains("title") {
            let p_sql = format!(
                "SELECT id, title, {}, {}, {}, {} FROM playlist WHERE {}",
                if p_cols.contains("author") {
                    "author"
                } else {
                    "''"
                },
                if p_cols.contains("thumbnails") {
                    "thumbnails"
                } else {
                    "''"
                },
                if p_cols.contains("tracks") {
                    "tracks"
                } else {
                    "NULL"
                },
                if p_cols.contains("favoriteat") {
                    "favoriteAt"
                } else {
                    "0"
                },
                if p_cols.contains("liked") {
                    "liked = 1"
                } else {
                    "1 = 1"
                },
            );
            if let Ok(mut stmt) = conn.prepare(&p_sql)
                && let Ok(rows) = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, Option<i64>>(5)?,
                    ))
                })
            {
                for (pid, title_opt, author, thumb, json_tracks, fav_at) in rows.flatten() {
                    let title = title_opt.unwrap_or_default().trim().to_owned();
                    if pid.trim().is_empty() || title.is_empty() {
                        continue;
                    }
                    let tids: Vec<String> = parse_json_string_list(json_tracks)
                        .into_iter()
                        .filter(|id| tracks_by_id.contains_key(id))
                        .collect();
                    if !tids.is_empty() {
                        for id in &tids {
                            referenced_ids.insert(id.clone());
                        }
                        playlists.push(ExportedPlaylist {
                            name: title.clone(),
                            created_at: normalize_epoch_secs(fav_at.unwrap_or(0), now),
                            yt_id: Some(pid.clone()),
                            track_ids: tids,
                        });
                    }
                    saved_collections.push(SavedCollection {
                        yt_id: pid,
                        kind: String::from("playlist"),
                        title,
                        subtitle: author.unwrap_or_default(),
                        thumb: thumb.unwrap_or_default(),
                        saved_at: normalize_epoch_secs(fav_at.unwrap_or(0), now),
                    });
                }
            }
        }
    }

    if tables.contains("album") {
        let a_cols = table_columns(conn, "album");
        if a_cols.contains("browseid") && a_cols.contains("title") && a_cols.contains("liked") {
            let a_sql = format!(
                "SELECT browseId, title, {}, {}, {} FROM album WHERE liked = 1",
                if a_cols.contains("artistname") {
                    "artistName"
                } else {
                    "''"
                },
                if a_cols.contains("thumbnails") {
                    "thumbnails"
                } else {
                    "''"
                },
                if a_cols.contains("favoriteat") {
                    "favoriteAt"
                } else {
                    "0"
                },
            );
            if let Ok(mut stmt) = conn.prepare(&a_sql)
                && let Ok(rows) = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<i64>>(4)?,
                    ))
                })
            {
                for (bid, title_opt, artist_raw, thumb, fav_at) in rows.flatten() {
                    let title = title_opt.unwrap_or_default().trim().to_owned();
                    if bid.trim().is_empty() || title.is_empty() {
                        continue;
                    }
                    let subtitle = parse_json_string_list(artist_raw).join(", ");
                    saved_collections.push(SavedCollection {
                        yt_id: bid,
                        kind: String::from("album"),
                        title,
                        subtitle,
                        thumb: thumb.unwrap_or_default(),
                        saved_at: normalize_epoch_secs(fav_at.unwrap_or(0), now),
                    });
                }
            }
        }
    }

    // Only keep tracks referenced by likes or playlists (don't pollute track table with random cached songs)
    let tracks: Vec<Track> = referenced_ids
        .into_iter()
        .filter_map(|id| tracks_by_id.remove(&id))
        .collect();

    Ok(DirectLibraryImport {
        source_label: String::from("SimpMusic"),
        tracks,
        liked_ids,
        playlists,
        saved_collections,
    })
}

fn import_metrolist_sqlite(
    conn: &Connection,
    tables: &HashSet<String>,
    song_cols: &HashSet<String>,
    hint_name: Option<&str>,
) -> Result<DirectLibraryImport, String> {
    let now = Utc::now().timestamp();

    // Load artist map (`song_artist_map` + `artist`)
    let mut artist_names: HashMap<String, String> = HashMap::new();
    if tables.contains("artist")
        && let Ok(mut stmt) = conn.prepare("SELECT id, name FROM artist")
        && let Ok(rows) =
            stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
    {
        for (aid, name) in rows.flatten() {
            artist_names.insert(aid, name);
        }
    }

    let mut song_artists: HashMap<String, Vec<ArtistRef>> = HashMap::new();
    if tables.contains("song_artist_map")
        && let Ok(mut stmt) =
            conn.prepare("SELECT songId, artistId FROM song_artist_map ORDER BY position ASC")
        && let Ok(rows) =
            stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
    {
        for (sid, aid) in rows.flatten() {
            if let Some(name) = artist_names.get(&aid) {
                song_artists.entry(sid).or_default().push(ArtistRef {
                    id: Some(aid),
                    name: name.clone(),
                });
            }
        }
    }

    let sql = format!(
        "SELECT id, title, {}, {}, {}, {}, {}, {}, {} FROM song WHERE id IS NOT NULL AND id != ''",
        if song_cols.contains("duration") {
            "duration"
        } else {
            "0"
        },
        if song_cols.contains("thumbnailurl") {
            "thumbnailUrl"
        } else {
            "''"
        },
        if song_cols.contains("albumid") {
            "albumId"
        } else {
            "NULL"
        },
        if song_cols.contains("albumname") {
            "albumName"
        } else {
            "NULL"
        },
        if song_cols.contains("explicit") {
            "explicit"
        } else {
            "0"
        },
        if song_cols.contains("liked") {
            "liked"
        } else {
            "0"
        },
        if song_cols.contains("likeddate") {
            "likedDate"
        } else {
            "0"
        },
    );

    let mut tracks_by_id: HashMap<String, Track> = HashMap::new();
    let mut liked_ids: Vec<(String, i64)> = Vec::new();

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            let id: String = r.get(0)?;
            let title: Option<String> = r.get(1)?;
            let dur: Option<i64> = r.get(2)?;
            let thumb: Option<String> = r.get(3)?;
            let album_id: Option<String> = r.get(4)?;
            let album_name: Option<String> = r.get(5)?;
            let explicit: Option<i64> = r.get(6)?;
            let liked: Option<i64> = r.get(7)?;
            let liked_date: Option<i64> = r.get(8).ok().flatten();
            Ok((
                id, title, dur, thumb, album_id, album_name, explicit, liked, liked_date,
            ))
        })
        .map_err(|e| e.to_string())?;

    for row in rows.flatten() {
        let (id, title, dur, thumb, album_id, album_name, explicit, liked, liked_date) = row;
        let tid = id.trim().to_owned();
        if tid.is_empty() {
            continue;
        }
        let artists = song_artists.remove(&tid).unwrap_or_default();
        let album = album_name
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .map(|title| AlbumRef {
                id: album_id
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty()),
                title,
            });
        let track = Track {
            id: TrackId::new(tid.clone()),
            title: title
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| tid.clone()),
            artists,
            album,
            duration_s: dur.unwrap_or(0).max(0) as u32,
            thumb: thumb.unwrap_or_default().trim().to_owned(),
            explicit: explicit.unwrap_or(0) != 0,
            kind: TrackKind::Song,
        };
        tracks_by_id.insert(tid.clone(), track);
        if liked.unwrap_or(0) != 0 {
            liked_ids.push((tid, normalize_epoch_secs(liked_date.unwrap_or(0), now)));
        }
    }

    let mut playlists: Vec<ExportedPlaylist> = Vec::new();
    let mut referenced_ids: HashSet<String> = liked_ids.iter().map(|(id, _)| id.clone()).collect();

    if tables.contains("playlist") && tables.contains("playlist_song_map") {
        let p_cols = table_columns(conn, "playlist");
        let mut p_tracks: HashMap<String, Vec<String>> = HashMap::new();
        if let Ok(mut ps) =
            conn.prepare("SELECT playlistId, songId FROM playlist_song_map ORDER BY position ASC")
            && let Ok(prows) =
                ps.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        {
            for (pid, sid) in prows.flatten() {
                if tracks_by_id.contains_key(&sid) {
                    p_tracks.entry(pid).or_default().push(sid);
                }
            }
        }

        let p_sql = format!(
            "SELECT id, name, {}, {} FROM playlist",
            if p_cols.contains("browseid") {
                "browseId"
            } else {
                "NULL"
            },
            if p_cols.contains("createdat") {
                "createdAt"
            } else {
                "0"
            },
        );
        if let Ok(mut ps) = conn.prepare(&p_sql)
            && let Ok(prows) = ps.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<i64>>(3).ok().flatten(),
                ))
            })
        {
            for (pid, name_opt, browse_id, created_at) in prows.flatten() {
                let name = name_opt.unwrap_or_default().trim().to_owned();
                let tids = p_tracks.remove(&pid).unwrap_or_default();
                if name.is_empty() || tids.is_empty() {
                    continue;
                }
                for id in &tids {
                    referenced_ids.insert(id.clone());
                }
                playlists.push(ExportedPlaylist {
                    name,
                    created_at: normalize_epoch_secs(created_at.unwrap_or(0), now),
                    yt_id: browse_id.filter(|s| !s.trim().is_empty()),
                    track_ids: tids,
                });
            }
        }
    }

    let mut saved_collections = Vec::new();
    if tables.contains("album") {
        let a_cols = table_columns(conn, "album");
        if a_cols.contains("id") && a_cols.contains("title") && a_cols.contains("bookmarkedat") {
            let a_sql = format!(
                "SELECT id, title, {}, bookmarkedAt FROM album WHERE bookmarkedAt IS NOT NULL",
                if a_cols.contains("thumbnailurl") {
                    "thumbnailUrl"
                } else {
                    "''"
                },
            );
            if let Ok(mut stmt) = conn.prepare(&a_sql)
                && let Ok(rows) = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, Option<i64>>(3).ok().flatten(),
                    ))
                })
            {
                for (id, title_opt, thumb, bm_at) in rows.flatten() {
                    let title = title_opt.unwrap_or_default().trim().to_owned();
                    if !id.trim().is_empty() && !title.is_empty() {
                        saved_collections.push(SavedCollection {
                            yt_id: id,
                            kind: String::from("album"),
                            title,
                            subtitle: String::new(),
                            thumb: thumb.unwrap_or_default(),
                            saved_at: normalize_epoch_secs(bm_at.unwrap_or(0), now),
                        });
                    }
                }
            }
        }
    }

    let tracks: Vec<Track> = referenced_ids
        .into_iter()
        .filter_map(|id| tracks_by_id.remove(&id))
        .collect();

    let label = if hint_name.is_some_and(|n| n.to_ascii_lowercase().contains("outer")) {
        "OuterTune"
    } else {
        "Metrolist / InnerTune"
    };

    Ok(DirectLibraryImport {
        source_label: String::from(label),
        tracks,
        liked_ids,
        playlists,
        saved_collections,
    })
}

fn import_vimusic_sqlite(
    conn: &Connection,
    tables: &HashSet<String>,
    song_cols: &HashSet<String>,
) -> Result<DirectLibraryImport, String> {
    let now = Utc::now().timestamp();
    let sql = format!(
        "SELECT id, title, {}, {}, {}, {} FROM Song WHERE id IS NOT NULL AND id != ''",
        if song_cols.contains("artiststext") {
            "artistsText"
        } else {
            "NULL"
        },
        if song_cols.contains("durationtext") {
            "durationText"
        } else {
            "NULL"
        },
        if song_cols.contains("thumbnailurl") {
            "thumbnailUrl"
        } else {
            "''"
        },
        if song_cols.contains("likedat") {
            "likedAt"
        } else {
            "NULL"
        },
    );

    let mut tracks_by_id: HashMap<String, Track> = HashMap::new();
    let mut liked_ids: Vec<(String, i64)> = Vec::new();

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<i64>>(5).ok().flatten(),
            ))
        })
        .map_err(|e| e.to_string())?;

    for (id, title, artists_txt, dur_txt, thumb, liked_at) in rows.flatten() {
        let tid = id.trim().to_owned();
        if tid.is_empty() {
            continue;
        }
        let artists: Vec<ArtistRef> = artists_txt
            .unwrap_or_default()
            .split([',', '&', '•'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|name| ArtistRef {
                id: None,
                name: name.to_owned(),
            })
            .collect();
        let track = Track {
            id: TrackId::new(tid.clone()),
            title: title
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| tid.clone()),
            artists,
            album: None,
            duration_s: dur_txt.as_deref().map(parse_duration_text).unwrap_or(0),
            thumb: thumb.unwrap_or_default().trim().to_owned(),
            explicit: false,
            kind: TrackKind::Song,
        };
        tracks_by_id.insert(tid.clone(), track);
        if let Some(la) = liked_at
            && la > 0
        {
            liked_ids.push((tid, normalize_epoch_secs(la, now)));
        }
    }

    let mut playlists: Vec<ExportedPlaylist> = Vec::new();
    let mut referenced_ids: HashSet<String> = liked_ids.iter().map(|(id, _)| id.clone()).collect();

    if tables.contains("playlist") && tables.contains("songplaylistmap") {
        let mut map: HashMap<i64, Vec<String>> = HashMap::new();
        if let Ok(mut ps) =
            conn.prepare("SELECT playlistId, songId FROM SongPlaylistMap ORDER BY position ASC")
            && let Ok(prows) =
                ps.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        {
            for (pid, sid) in prows.flatten() {
                if tracks_by_id.contains_key(&sid) {
                    map.entry(pid).or_default().push(sid);
                }
            }
        }
        let p_cols = table_columns(conn, "Playlist");
        let p_sql = format!(
            "SELECT id, name, {} FROM Playlist",
            if p_cols.contains("browseid") {
                "browseId"
            } else {
                "NULL"
            },
        );
        if let Ok(mut ps) = conn.prepare(&p_sql)
            && let Ok(prows) = ps.query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            })
        {
            for (pid, name_opt, browse_id) in prows.flatten() {
                let name = name_opt.unwrap_or_default().trim().to_owned();
                let tids = map.remove(&pid).unwrap_or_default();
                if name.is_empty() || tids.is_empty() {
                    continue;
                }
                for id in &tids {
                    referenced_ids.insert(id.clone());
                }
                playlists.push(ExportedPlaylist {
                    name,
                    created_at: now,
                    yt_id: browse_id.filter(|s| !s.trim().is_empty()),
                    track_ids: tids,
                });
            }
        }
    }

    let tracks: Vec<Track> = referenced_ids
        .into_iter()
        .filter_map(|id| tracks_by_id.remove(&id))
        .collect();

    Ok(DirectLibraryImport {
        source_label: String::from("RiMusic / ViMusic"),
        tracks,
        liked_ids,
        playlists,
        saved_collections: Vec::new(),
    })
}

fn import_musik_sqlite(conn: &Connection) -> Result<DirectLibraryImport, String> {
    let mut tracks = Vec::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT id, title, artists_json, album_id, album_title, duration_s, thumb, kind, explicit FROM track",
    ) && let Ok(rows) = stmt.query_map([], |r| {
        let id: String = r.get(0)?;
        let title: String = r.get(1)?;
        let artists_json: String = r.get(2)?;
        let album_id: Option<String> = r.get(3)?;
        let album_title: Option<String> = r.get(4)?;
        let duration_s: i64 = r.get(5)?;
        let thumb: String = r.get(6)?;
        let kind: String = r.get(7)?;
        let explicit: i32 = r.get(8)?;
        Ok(Track {
            id: TrackId::new(id),
            title,
            artists: serde_json::from_str(&artists_json).unwrap_or_default(),
            album: album_title.map(|t| AlbumRef {
                id: album_id,
                title: t,
            }),
            duration_s: duration_s.max(0) as u32,
            thumb,
            explicit: explicit != 0,
            kind: TrackKind::parse(&kind),
        })
    }) {
        tracks.extend(rows.flatten());
    }

    let mut liked_ids = Vec::new();
    if let Ok(mut stmt) =
        conn.prepare("SELECT track_id, liked_at FROM liked ORDER BY liked_at DESC")
        && let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
    {
        liked_ids.extend(rows.flatten());
    }

    let mut playlists = Vec::new();
    if let Ok(mut stmt) =
        conn.prepare("SELECT id, name, created_at, yt_id FROM playlist ORDER BY created_at ASC")
        && let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })
    {
        for (pid, name, created_at, yt_id) in rows.flatten() {
            let track_ids: Vec<String> = conn
                .prepare(
                    "SELECT track_id FROM playlist_track WHERE playlist_id = ?1 ORDER BY pos ASC",
                )
                .ok()
                .and_then(|mut s| {
                    s.query_map([pid], |r| r.get::<_, String>(0))
                        .ok()
                        .map(|it| it.filter_map(Result::ok).collect())
                })
                .unwrap_or_default();
            playlists.push(ExportedPlaylist {
                name,
                created_at,
                yt_id,
                track_ids,
            });
        }
    }

    let mut saved_collections = Vec::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT yt_id, kind, title, subtitle, thumb, saved_at FROM saved_collection ORDER BY saved_at DESC",
    ) && let Ok(rows) = stmt.query_map([], |r| {
        Ok(SavedCollection {
            yt_id: r.get(0)?,
            kind: r.get(1)?,
            title: r.get(2)?,
            subtitle: r.get(3)?,
            thumb: r.get(4)?,
            saved_at: r.get(5)?,
        })
    }) {
        saved_collections.extend(rows.flatten());
    }

    Ok(DirectLibraryImport {
        source_label: String::from("Musik SQLite"),
        tracks,
        liked_ids,
        playlists,
        saved_collections,
    })
}

// =============================================================================
// External JSON (Spotify Privacy Data: YourLibrary.json / Playlist1.json)
// =============================================================================

fn parse_external_json(
    val: &Value,
    default_name: &str,
    lower_name: &str,
) -> Option<ParsedImportSource> {
    // 1. Spotify Account Data `Playlist1.json`: `{ "playlists": [ { "name": "...", "items": [ { "track": { "trackName", "artistName" } } ] } ] }`
    if let Some(pls) = val.get("playlists").and_then(Value::as_array) {
        let mut pending = Vec::new();
        for pl in pls {
            let name = pl
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(default_name)
                .to_owned();
            let mut queries = Vec::new();
            if let Some(items) = pl.get("items").and_then(Value::as_array) {
                for item in items {
                    let node = item.get("track").unwrap_or(item);
                    if let Some(q) = extract_query_from_json_obj(node) {
                        queries.push(q);
                    }
                }
            } else if let Some(tracks) = pl.get("tracks").and_then(Value::as_array) {
                for item in tracks {
                    let node = item.get("track").unwrap_or(item);
                    if let Some(q) = extract_query_from_json_obj(node) {
                        queries.push(q);
                    }
                }
            }
            if !queries.is_empty() {
                pending.push(PendingPlaylistImport {
                    name,
                    as_liked: false,
                    queries,
                });
            }
        }
        if !pending.is_empty() {
            return Some(ParsedImportSource::NeedsSearch {
                source_label: String::from("Spotify JSON"),
                playlists: pending,
            });
        }
    }

    // 2. Spotify Account Data `YourLibrary.json`: `{ "tracks": [ { "artist", "album", "track" } ] }`
    if let Some(arr) = val
        .get("tracks")
        .or_else(|| val.get("items"))
        .and_then(Value::as_array)
        .or_else(|| val.as_array())
    {
        let queries: Vec<PendingTrackQuery> = arr
            .iter()
            .filter_map(|item| extract_query_from_json_obj(item.get("track").unwrap_or(item)))
            .collect();
        if !queries.is_empty() {
            let pl_name = val
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(default_name)
                .to_owned();
            return Some(ParsedImportSource::NeedsSearch {
                source_label: String::from("Spotify / JSON"),
                playlists: vec![PendingPlaylistImport {
                    name: pl_name,
                    as_liked: looks_like_favorites_name(lower_name)
                        || val.get("tracks").is_some() && val.get("name").is_none(),
                    queries,
                }],
            });
        }
    }
    None
}

fn extract_query_from_json_obj(obj: &Value) -> Option<PendingTrackQuery> {
    let title = obj
        .get("trackName")
        .or_else(|| obj.get("track"))
        .or_else(|| obj.get("title"))
        .or_else(|| obj.get("name"))
        .and_then(Value::as_str)?
        .trim()
        .to_owned();
    if title.is_empty() {
        return None;
    }
    let artist = obj
        .get("artistName")
        .or_else(|| obj.get("artist"))
        .or_else(|| obj.get("subtitle"))
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_owned();
    let duration_s = obj
        .get("duration_ms")
        .or_else(|| obj.get("durationMs"))
        .and_then(Value::as_u64)
        .map(|ms| (ms / 1000) as u32)
        .or_else(|| {
            obj.get("duration_s")
                .or_else(|| obj.get("duration"))
                .and_then(Value::as_u64)
                .map(|v| {
                    if v > 36_000 {
                        (v / 1000) as u32
                    } else {
                        v as u32
                    }
                })
        });
    Some(PendingTrackQuery {
        title,
        artist,
        duration_s,
    })
}

// =============================================================================
// RFC-4180 CSV Parser (Exportify, Spotify, TuneMyMusic, Soundiiz)
// =============================================================================

fn parse_csv_rows(text: &str, delim: char) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else if c == '"' && field.is_empty() {
            in_quotes = true;
        } else if c == delim {
            row.push(std::mem::take(&mut field));
        } else if c == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(std::mem::take(&mut field));
            if row.iter().any(|cell| !cell.trim().is_empty()) {
                rows.push(std::mem::take(&mut row));
            } else {
                row.clear();
            }
        } else if c == '\n' {
            row.push(std::mem::take(&mut field));
            if row.iter().any(|cell| !cell.trim().is_empty()) {
                rows.push(std::mem::take(&mut row));
            } else {
                row.clear();
            }
        } else {
            field.push(c);
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        if row.iter().any(|cell| !cell.trim().is_empty()) {
            rows.push(row);
        }
    }
    rows
}

fn parse_csv(text: &str, default_name: &str, lower_name: &str) -> Option<ParsedImportSource> {
    let first_line = text.lines().next()?;
    let commas = first_line.matches(',').count();
    let semis = first_line.matches(';').count();
    let delim = if semis > commas { ';' } else { ',' };
    if commas == 0 && semis == 0 {
        return None;
    }

    let rows = parse_csv_rows(text, delim);
    if rows.len() < 2 {
        return None;
    }
    let headers: Vec<String> = rows[0]
        .iter()
        .map(|h| h.trim().trim_matches('"').to_ascii_lowercase())
        .collect();

    let find_col = |patterns: &[&str]| -> Option<usize> {
        patterns
            .iter()
            .find_map(|pat| headers.iter().position(|h| h == pat || h.contains(pat)))
    };

    let title_idx = find_col(&["track name", "song name", "title", "track", "song", "name"])?;
    let artist_idx = find_col(&[
        "artist name(s)",
        "artist name",
        "artists",
        "artist",
        "author",
    ]);
    let dur_idx = find_col(&["duration (ms)", "duration_ms", "duration", "length"]);
    let pl_idx = find_col(&["playlist name", "playlist"]);

    let mut grouped: HashMap<String, Vec<PendingTrackQuery>> = HashMap::new();
    let mut order: Vec<String> = Vec::new();

    for row in &rows[1..] {
        let title = row.get(title_idx).map(|s| s.trim()).unwrap_or("");
        if title.is_empty() {
            continue;
        }
        let artist = artist_idx
            .and_then(|i| row.get(i))
            .map(|s| s.trim().replace(';', ", "))
            .unwrap_or_default();
        let duration_s = dur_idx.and_then(|i| row.get(i)).and_then(|raw| {
            let trimmed = raw.trim();
            if trimmed.contains(':') {
                let s = parse_duration_text(trimmed);
                (s > 0).then_some(s)
            } else if let Ok(n) = trimmed.parse::<u64>() {
                if n == 0 {
                    None
                } else if n > 10_000 {
                    Some((n / 1000) as u32)
                } else {
                    Some(n as u32)
                }
            } else {
                None
            }
        });
        let pl_name = pl_idx
            .and_then(|i| row.get(i))
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or(default_name)
            .to_owned();

        if !grouped.contains_key(&pl_name) {
            order.push(pl_name.clone());
        }
        grouped.entry(pl_name).or_default().push(PendingTrackQuery {
            title: title.to_owned(),
            artist,
            duration_s,
        });
    }

    if order.is_empty() {
        return None;
    }

    let playlists: Vec<PendingPlaylistImport> = order
        .into_iter()
        .filter_map(|name| {
            let queries = grouped.remove(&name)?;
            let as_liked = pl_idx.is_none() && looks_like_favorites_name(lower_name);
            Some(PendingPlaylistImport {
                name,
                as_liked,
                queries,
            })
        })
        .collect();

    Some(ParsedImportSource::NeedsSearch {
        source_label: String::from("Spotify / CSV"),
        playlists,
    })
}

// =============================================================================
// M3U / M3U8 & Plain-Text Line Parsers
// =============================================================================

fn split_artist_title(raw: &str) -> (String, String) {
    let cleaned = raw.trim();
    if let Some((left, right)) = cleaned.split_once(" - ") {
        let artist = left.trim();
        let title = right.trim();
        if !artist.is_empty() && !title.is_empty() {
            return (title.to_owned(), artist.to_owned());
        }
    }
    if let Some((left, right)) = cleaned.split_once(" – ") {
        let artist = left.trim();
        let title = right.trim();
        if !artist.is_empty() && !title.is_empty() {
            return (title.to_owned(), artist.to_owned());
        }
    }
    (cleaned.to_owned(), String::new())
}

fn parse_m3u(text: &str, default_name: &str) -> Result<ParsedImportSource, String> {
    let mut queries = Vec::new();
    let mut pending_extinf: Option<(Option<u32>, String)> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("#EXTM3U") {
            continue;
        }
        if let Some(rest) = line.strip_prefix("#EXTINF:") {
            let (dur_part, label_part) = rest.split_once(',').unwrap_or((rest, ""));
            let dur = dur_part
                .trim()
                .parse::<i64>()
                .ok()
                .filter(|&d| d > 0)
                .map(|d| d as u32);
            let label = label_part.trim().to_owned();
            if !label.is_empty() {
                pending_extinf = Some((dur, label));
            }
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        if let Some((dur, label)) = pending_extinf.take() {
            let (title, artist) = split_artist_title(&label);
            if !title.is_empty() {
                queries.push(PendingTrackQuery {
                    title,
                    artist,
                    duration_s: dur,
                });
            }
        } else {
            let stem = Path::new(line)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(line);
            let (title, artist) = split_artist_title(stem);
            if !title.is_empty() {
                queries.push(PendingTrackQuery {
                    title,
                    artist,
                    duration_s: None,
                });
            }
        }
    }

    if let Some((dur, label)) = pending_extinf {
        let (title, artist) = split_artist_title(&label);
        if !title.is_empty() {
            queries.push(PendingTrackQuery {
                title,
                artist,
                duration_s: dur,
            });
        }
    }

    if queries.is_empty() {
        return Err(String::from("Playlist M3U vuota"));
    }

    Ok(ParsedImportSource::NeedsSearch {
        source_label: String::from("Playlist M3U"),
        playlists: vec![PendingPlaylistImport {
            name: default_name.to_owned(),
            as_liked: false,
            queries,
        }],
    })
}

fn parse_plain_track_lines(text: &str) -> Vec<PendingTrackQuery> {
    text.lines()
        .map(str::trim)
        .filter(|l| {
            !l.is_empty() && !l.starts_with('#') && (l.contains(" - ") || l.contains(" – "))
        })
        .map(|l| {
            let (title, artist) = split_artist_title(l);
            PendingTrackQuery {
                title,
                artist,
                duration_s: None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;
    use flate2::Compression;
    use flate2::write::DeflateEncoder;
    use std::io::Write;

    /// Builds a valid minimal ZIP archive with Deflate compression and Data Descriptor
    /// (mimicking Android `ZipOutputStream` behavior!).
    fn build_test_zip(entry_name: &str, payload: &[u8]) -> Vec<u8> {
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(payload).unwrap();
        let compressed = encoder.finish().unwrap();

        let mut zip = Vec::new();
        let name_bytes = entry_name.as_bytes();
        // Local file header (with size=0 like Android ZipOutputStream!)
        zip.extend_from_slice(b"PK\x03\x04");
        zip.extend_from_slice(&20u16.to_le_bytes()); // version
        zip.extend_from_slice(&8u16.to_le_bytes()); // flag: data descriptor
        zip.extend_from_slice(&8u16.to_le_bytes()); // method: deflate
        zip.extend_from_slice(&0u32.to_le_bytes()); // time/date
        zip.extend_from_slice(&0u32.to_le_bytes()); // crc=0 in local header
        zip.extend_from_slice(&0u32.to_le_bytes()); // comp=0 in local header
        zip.extend_from_slice(&0u32.to_le_bytes()); // uncomp=0 in local header
        zip.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(name_bytes);
        zip.extend_from_slice(&compressed);

        let cd_offset = zip.len() as u32;
        // Central directory header (real sizes!)
        zip.extend_from_slice(b"PK\x01\x02");
        zip.extend_from_slice(&20u16.to_le_bytes());
        zip.extend_from_slice(&20u16.to_le_bytes());
        zip.extend_from_slice(&8u16.to_le_bytes());
        zip.extend_from_slice(&8u16.to_le_bytes());
        zip.extend_from_slice(&0u32.to_le_bytes());
        zip.extend_from_slice(&0u32.to_le_bytes());
        zip.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u32.to_le_bytes());
        zip.extend_from_slice(&0u32.to_le_bytes()); // local header offset 0
        zip.extend_from_slice(name_bytes);
        let cd_size = (zip.len() as u32) - cd_offset;

        // EOCD
        zip.extend_from_slice(b"PK\x05\x06");
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&1u16.to_le_bytes());
        zip.extend_from_slice(&1u16.to_le_bytes());
        zip.extend_from_slice(&cd_size.to_le_bytes());
        zip.extend_from_slice(&cd_offset.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip
    }

    #[tokio::test]
    async fn test_simpmusic_zip_backup_and_dedup_merge() {
        let tmp = std::env::temp_dir().join(format!("test-simp-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&tmp);
        {
            let con = Connection::open(&tmp).unwrap();
            con.execute_batch(
                "CREATE TABLE song (videoId TEXT PRIMARY KEY, title TEXT, artistId TEXT, artistName TEXT, albumId TEXT, albumName TEXT, durationSeconds INTEGER, thumbnails TEXT, isExplicit INTEGER, videoType TEXT, liked INTEGER, favoriteAt INTEGER);
                 CREATE TABLE local_playlist (id INTEGER PRIMARY KEY, title TEXT, inLibrary INTEGER, youtubePlaylistId TEXT, tracks TEXT);
                 CREATE TABLE pair_song_local_playlist (id INTEGER PRIMARY KEY, playlistId INTEGER, songId TEXT, position INTEGER);
                 INSERT INTO song VALUES ('FGBhQbmPwH8', 'One More Time', '[\"UC1\"]', '[\"Daft Punk\"]', 'MPRE1', 'Discovery', 320, 'https://img', 0, 'MUSIC_VIDEO_TYPE_ATV', 1, 1780000000000);
                 INSERT INTO song VALUES ('5NV6Rdv1a3I', 'Get Lucky', '[\"UC1\"]', '[\"Daft Punk\"]', 'MPRE2', 'RAM', 248, 'https://img2', 0, 'Song', 0, 0);
                 INSERT INTO local_playlist VALUES (1, 'French House', 1780000000000, NULL, NULL);
                 INSERT INTO pair_song_local_playlist VALUES (1, 1, 'FGBhQbmPwH8', 0);
                 INSERT INTO pair_song_local_playlist VALUES (2, 1, '5NV6Rdv1a3I', 1);",
            )
            .unwrap();
        }
        let db_bytes = std::fs::read(&tmp).unwrap();
        let _ = std::fs::remove_file(&tmp);

        let zip_bytes = build_test_zip("Music Database", &db_bytes);
        let ParsedImportSource::Direct(direct) =
            parse_import_bytes(&zip_bytes, Some("SimpMusic.backup")).unwrap()
        else {
            panic!("Expected Direct import for SimpMusic backup");
        };
        assert_eq!(direct.source_label, "SimpMusic");
        assert_eq!(direct.liked_ids.len(), 1);
        assert_eq!(direct.playlists.len(), 1);
        assert_eq!(direct.playlists[0].name, "French House");
        assert_eq!(direct.playlists[0].track_ids.len(), 2);

        let store = Store::open_in_memory().unwrap();
        let s1 = store.apply_direct_import(direct.clone()).await.unwrap();
        assert_eq!(s1.liked_added, 1);
        assert_eq!(s1.playlists_added, 1);
        assert_eq!(s1.playlist_tracks_added, 2);

        // Re-importing the exact same backup must not create duplicates!
        let s2 = store.apply_direct_import(direct).await.unwrap();
        assert_eq!(s2.liked_added, 0);
        assert_eq!(s2.playlists_added, 0);
        assert_eq!(s2.playlist_tracks_added, 0);
    }

    #[test]
    fn test_metrolist_and_vimusic_sqlite_schemas() {
        // Metrolist / InnerTune
        let tmp_m = std::env::temp_dir().join(format!("test-metro-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&tmp_m);
        {
            let con = Connection::open(&tmp_m).unwrap();
            con.execute_batch(
                "CREATE TABLE song (id TEXT PRIMARY KEY, title TEXT, duration INTEGER, thumbnailUrl TEXT, albumId TEXT, albumName TEXT, explicit INTEGER, liked INTEGER, likedDate INTEGER);
                 CREATE TABLE artist (id TEXT PRIMARY KEY, name TEXT);
                 CREATE TABLE song_artist_map (songId TEXT, artistId TEXT, position INTEGER);
                 CREATE TABLE playlist (id TEXT PRIMARY KEY, name TEXT, browseId TEXT, createdAt INTEGER);
                 CREATE TABLE playlist_song_map (playlistId TEXT, songId TEXT, position INTEGER);
                 INSERT INTO artist VALUES ('UC1', 'Geolier');
                 INSERT INTO song VALUES ('3S8ppIHWDew', 'LEGGENDA', 327, 'https://t', NULL, NULL, 1, 1, 1780000000000);
                 INSERT INTO song_artist_map VALUES ('3S8ppIHWDew', 'UC1', 0);
                 INSERT INTO playlist VALUES ('pl1', 'Napoli', NULL, 1780000000000);
                 INSERT INTO playlist_song_map VALUES ('pl1', '3S8ppIHWDew', 0);",
            )
            .unwrap();
        }
        let m_bytes = std::fs::read(&tmp_m).unwrap();
        let _ = std::fs::remove_file(&tmp_m);
        let ParsedImportSource::Direct(m_direct) =
            parse_import_bytes(&m_bytes, Some("song.db")).unwrap()
        else {
            panic!("Expected Direct for Metrolist");
        };
        assert_eq!(m_direct.source_label, "Metrolist / InnerTune");
        assert_eq!(m_direct.liked_ids.len(), 1);
        assert_eq!(m_direct.tracks[0].artists[0].name, "Geolier");
        assert_eq!(m_direct.playlists[0].name, "Napoli");

        // ViMusic / RiMusic
        let tmp_v = std::env::temp_dir().join(format!("test-vi-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&tmp_v);
        {
            let con = Connection::open(&tmp_v).unwrap();
            con.execute_batch(
                "CREATE TABLE Song (id TEXT PRIMARY KEY, title TEXT, artistsText TEXT, durationText TEXT, thumbnailUrl TEXT, likedAt INTEGER);
                 CREATE TABLE Playlist (id INTEGER PRIMARY KEY, name TEXT, browseId TEXT);
                 CREATE TABLE SongPlaylistMap (songId TEXT, playlistId INTEGER, position INTEGER);
                 INSERT INTO Song VALUES ('rwNFmGQ-fE8', 'Or Sum', 'VonOff1700', '3:06', 'https://t', 1780000000000);
                 INSERT INTO Playlist VALUES (1, 'Gym', NULL);
                 INSERT INTO SongPlaylistMap VALUES ('rwNFmGQ-fE8', 1, 0);",
            )
            .unwrap();
        }
        let v_bytes = std::fs::read(&tmp_v).unwrap();
        let _ = std::fs::remove_file(&tmp_v);
        let ParsedImportSource::Direct(v_direct) =
            parse_import_bytes(&v_bytes, Some("rimusic.db")).unwrap()
        else {
            panic!("Expected Direct for RiMusic");
        };
        assert_eq!(v_direct.source_label, "RiMusic / ViMusic");
        assert_eq!(v_direct.tracks[0].duration_s, 186);
        assert_eq!(v_direct.liked_ids.len(), 1);
        assert_eq!(v_direct.playlists[0].name, "Gym");
    }

    #[test]
    fn test_exportify_csv_spotify_json_and_m3u() {
        let csv = "\u{FEFF}Track URI,Track Name,Artist Name(s),Album Name,Duration (ms)\n\
                   spotify:track:1,\"One More Time, Radio Edit\",\"Daft Punk; Romanthony\",Discovery,320000\n\
                   spotify:track:2,Get Lucky,\"Daft Punk, Pharrell Williams\",RAM,248000\n";
        let ParsedImportSource::NeedsSearch { playlists, .. } =
            parse_import_bytes(csv.as_bytes(), Some("Liked_Songs.csv")).unwrap()
        else {
            panic!("Expected NeedsSearch for CSV");
        };
        assert_eq!(playlists.len(), 1);
        assert!(playlists[0].as_liked);
        assert_eq!(playlists[0].queries.len(), 2);
        assert_eq!(playlists[0].queries[0].title, "One More Time, Radio Edit");
        assert_eq!(playlists[0].queries[0].duration_s, Some(320));

        let m3u = "#EXTM3U\n#EXTINF:248,Daft Punk - Get Lucky\nC:\\Music\\get_lucky.mp3\n";
        let ParsedImportSource::NeedsSearch { playlists: mpl, .. } =
            parse_import_bytes(m3u.as_bytes(), Some("Chill.m3u8")).unwrap()
        else {
            panic!("Expected NeedsSearch for M3U");
        };
        assert_eq!(mpl[0].name, "Chill");
        assert_eq!(mpl[0].queries[0].title, "Get Lucky");
        assert_eq!(mpl[0].queries[0].artist, "Daft Punk");
        assert_eq!(mpl[0].queries[0].duration_s, Some(248));

        let spot_json = r#"{"playlists":[{"name":"Roadtrip","items":[{"track":{"trackName":"DtMF","artistName":"Bad Bunny"}}]}]}"#;
        let ParsedImportSource::NeedsSearch { playlists: spl, .. } =
            parse_import_bytes(spot_json.as_bytes(), Some("Playlist1.json")).unwrap()
        else {
            panic!("Expected NeedsSearch for Spotify JSON");
        };
        assert_eq!(spl[0].name, "Roadtrip");
        assert_eq!(spl[0].queries[0].title, "DtMF");
        assert_eq!(spl[0].queries[0].artist, "Bad Bunny");
    }
}
