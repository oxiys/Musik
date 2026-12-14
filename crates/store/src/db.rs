use crate::migrations::migrations;
use chrono::{Local, Utc};
use glassmusic_core::queue::PersistedQueue;
use glassmusic_core::{
    AlbumRef, AppSettings, ArtistRef, DirectLibraryImport, ExportedPlaylist, ExtractSource,
    ImportSummary, LibraryExport, LocalPlaylist, LyricLine, LyricsKind, LyricsModel,
    ResolvedStream, SavedCollection, Track, TrackId, TrackKind,
};
use rusqlite::{Connection, OptionalExtension, params};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use thiserror::Error;
use tokio::sync::oneshot;
use tracing::{error, info, warn};

const STREAM_SAFETY_MARGIN_SECS: i64 = 600; // 10 minutes
const LYRICS_NONE_TTL_SECS: i64 = 15 * 60; // 15 minutes (never permanently lock out lyrics after outages)

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("SQLite error: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("Migration error: {0}")]
    Migration(#[from] rusqlite_migration::Error),
    #[error("Serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Database worker thread shut down")]
    ChannelClosed,
}

pub type StoreResult<T> = Result<T, StoreError>;

type DbJob = Box<dyn FnOnce(&mut Connection) + Send + 'static>;

enum DbMessage {
    Job(DbJob),
    Shutdown(oneshot::Sender<()>),
}

/// Asynchronous handle to the SQLite database running on a single dedicated OS thread.
#[derive(Clone)]
pub struct Store {
    tx: mpsc::Sender<DbMessage>,
    db_path: PathBuf,
}

impl Store {
    pub fn open(db_path: impl AsRef<Path>) -> StoreResult<Self> {
        let db_path = db_path.as_ref().to_path_buf();
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let mut conn = Connection::open(&db_path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "temp_store", "MEMORY")?;
        conn.pragma_update(None, "cache_size", -2000)?; // ~2 MB page cache cap

        migrations().to_latest(&mut conn)?;

        let (tx, rx) = mpsc::channel::<DbMessage>();
        thread::Builder::new()
            .name("glassmusic-db".into())
            .spawn(move || {
                while let Ok(msg) = rx.recv() {
                    match msg {
                        DbMessage::Job(job) => job(&mut conn),
                        DbMessage::Shutdown(ack) => {
                            if let Err(err) = conn.execute_batch("PRAGMA optimize;") {
                                warn!("PRAGMA optimize failed at shutdown: {err}");
                            }
                            let _ = ack.send(());
                            break;
                        }
                    }
                }
            })?;

        info!(path = %db_path.display(), "SQLite store initialized (WAL)");
        Ok(Self { tx, db_path })
    }

    pub fn open_in_memory() -> StoreResult<Self> {
        let mut conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        migrations().to_latest(&mut conn)?;

        let (tx, rx) = mpsc::channel::<DbMessage>();
        thread::Builder::new()
            .name("glassmusic-db-mem".into())
            .spawn(move || {
                while let Ok(msg) = rx.recv() {
                    match msg {
                        DbMessage::Job(job) => job(&mut conn),
                        DbMessage::Shutdown(ack) => {
                            let _ = conn.execute_batch("PRAGMA optimize;");
                            let _ = ack.send(());
                            break;
                        }
                    }
                }
            })?;

        Ok(Self {
            tx,
            db_path: PathBuf::from(":memory:"),
        })
    }

    async fn exec<T, F>(&self, f: F) -> StoreResult<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> StoreResult<T> + Send + 'static,
    {
        let (reply_tx, reply_rx) = oneshot::channel();
        let job: DbJob = Box::new(move |conn| {
            let res = f(conn);
            let _ = reply_tx.send(res);
        });
        self.tx
            .send(DbMessage::Job(job))
            .map_err(|_| StoreError::ChannelClosed)?;
        reply_rx.await.map_err(|_| StoreError::ChannelClosed)?
    }

    pub async fn shutdown(&self) {
        let (ack_tx, ack_rx) = oneshot::channel();
        if self.tx.send(DbMessage::Shutdown(ack_tx)).is_ok() {
            let _ = ack_rx.await;
        }
    }

    pub fn db_size_bytes(&self) -> u64 {
        std::fs::metadata(&self.db_path)
            .map(|m| m.len())
            .unwrap_or(0)
    }

    pub async fn vacuum(&self) -> StoreResult<()> {
        self.exec(|conn| {
            conn.execute_batch("VACUUM; PRAGMA optimize;")?;
            Ok(())
        })
        .await
    }

    /// Asks SQLite to release as much cached page memory as possible back to the allocator.
    pub async fn shrink_memory(&self) -> StoreResult<()> {
        self.exec(|conn| {
            conn.execute_batch("PRAGMA shrink_memory;")?;
            Ok(())
        })
        .await
    }

    // ---- Tracks & Likes ----

    pub async fn upsert_track(&self, track: Track) -> StoreResult<()> {
        self.exec(move |conn| upsert_track_sync(conn, &track)).await
    }

    pub async fn toggle_like(&self, track: Track) -> StoreResult<bool> {
        self.exec(move |conn| {
            upsert_track_sync(conn, &track)?;
            let exists: Option<i64> = conn
                .query_row(
                    "SELECT liked_at FROM liked WHERE track_id = ?1",
                    params![track.id.as_str()],
                    |row| row.get(0),
                )
                .optional()?;
            if exists.is_some() {
                conn.execute(
                    "DELETE FROM liked WHERE track_id = ?1",
                    params![track.id.as_str()],
                )?;
                Ok(false)
            } else {
                let now = Utc::now().timestamp();
                conn.execute(
                    "INSERT INTO liked (track_id, liked_at) VALUES (?1, ?2)",
                    params![track.id.as_str(), now],
                )?;
                Ok(true)
            }
        })
        .await
    }

    pub async fn is_liked(&self, track_id: TrackId) -> StoreResult<bool> {
        self.exec(move |conn| {
            let exists: Option<i64> = conn
                .query_row(
                    "SELECT 1 FROM liked WHERE track_id = ?1",
                    params![track_id.as_str()],
                    |row| row.get(0),
                )
                .optional()?;
            Ok(exists.is_some())
        })
        .await
    }

    pub async fn list_liked(&self) -> StoreResult<Vec<Track>> {
        self.exec(|conn| {
            let mut stmt = conn.prepare(
                "SELECT t.id, t.title, t.artists_json, t.album_id, t.album_title,
                        t.duration_s, t.thumb, t.kind, t.explicit
                 FROM liked l
                 JOIN track t ON t.id = l.track_id
                 ORDER BY l.liked_at DESC",
            )?;
            let rows = stmt.query_map([], row_to_track)?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(StoreError::from)
        })
        .await
    }

    // ---- Play History (UTC + timezone offset) ----

    pub async fn record_play_event(&self, track: Track, listened_s: u32) -> StoreResult<()> {
        let started_at_utc = Utc::now().timestamp();
        let tz_offset_min = Local::now().offset().local_minus_utc() / 60;
        self.exec(move |conn| {
            upsert_track_sync(conn, &track)?;
            conn.execute(
                "INSERT INTO play_event (track_id, started_at_utc, tz_offset_min, listened_s)
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    track.id.as_str(),
                    started_at_utc,
                    tz_offset_min,
                    i64::from(listened_s)
                ],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn list_recent(&self, limit: usize) -> StoreResult<Vec<Track>> {
        self.exec(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT t.id, t.title, t.artists_json, t.album_id, t.album_title,
                        t.duration_s, t.thumb, t.kind, t.explicit
                 FROM (
                     SELECT track_id, MAX(started_at_utc) AS last_played
                     FROM play_event
                     GROUP BY track_id
                     ORDER BY last_played DESC
                     LIMIT ?1
                 ) r
                 JOIN track t ON t.id = r.track_id
                 ORDER BY r.last_played DESC",
            )?;
            let rows = stmt.query_map(params![limit as i64], row_to_track)?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(StoreError::from)
        })
        .await
    }

    pub async fn remove_recent_track(&self, track_id: TrackId) -> StoreResult<()> {
        self.exec(move |conn| {
            conn.execute(
                "DELETE FROM play_event WHERE track_id = ?1",
                params![track_id.as_str()],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn list_most_played(&self, limit: usize) -> StoreResult<Vec<Track>> {
        self.exec(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT t.id, t.title, t.artists_json, t.album_id, t.album_title,
                        t.duration_s, t.thumb, t.kind, t.explicit
                 FROM (
                     SELECT track_id, COUNT(*) AS play_count, SUM(listened_s) AS total_s
                     FROM play_event
                     GROUP BY track_id
                     ORDER BY play_count DESC, total_s DESC
                     LIMIT ?1
                 ) m
                 JOIN track t ON t.id = m.track_id
                 ORDER BY m.play_count DESC, m.total_s DESC",
            )?;
            let rows = stmt.query_map(params![limit as i64], row_to_track)?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(StoreError::from)
        })
        .await
    }

    // ---- Local Playlists ----

    pub async fn create_playlist(
        &self,
        name: String,
        yt_id: Option<String>,
    ) -> StoreResult<LocalPlaylist> {
        let now = Utc::now().timestamp();
        self.exec(move |conn| {
            conn.execute(
                "INSERT INTO playlist (name, created_at, yt_id) VALUES (?1, ?2, ?3)",
                params![name, now, yt_id],
            )?;
            let id = conn.last_insert_rowid();
            Ok(LocalPlaylist {
                id,
                name,
                created_at: now,
                yt_id,
                track_count: 0,
                cover_thumb: None,
            })
        })
        .await
    }

    pub async fn rename_playlist(&self, id: i64, name: String) -> StoreResult<()> {
        self.exec(move |conn| {
            conn.execute(
                "UPDATE playlist SET name = ?1 WHERE id = ?2",
                params![name, id],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn delete_playlist(&self, id: i64) -> StoreResult<()> {
        self.exec(move |conn| {
            conn.execute("DELETE FROM playlist WHERE id = ?1", params![id])?;
            Ok(())
        })
        .await
    }

    pub async fn list_playlists(&self) -> StoreResult<Vec<LocalPlaylist>> {
        self.exec(|conn| {
            let mut stmt = conn.prepare(
                "SELECT p.id, p.name, p.created_at, p.yt_id,
                        (SELECT COUNT(*) FROM playlist_track pt WHERE pt.playlist_id = p.id),
                        (SELECT t.thumb FROM playlist_track pt
                         JOIN track t ON t.id = pt.track_id
                         WHERE pt.playlist_id = p.id AND t.thumb != ''
                         ORDER BY pt.pos ASC LIMIT 1)
                 FROM playlist p
                 ORDER BY p.created_at DESC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(LocalPlaylist {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    created_at: row.get(2)?,
                    yt_id: row.get(3)?,
                    track_count: row.get::<_, i64>(4)?.max(0) as usize,
                    cover_thumb: row.get::<_, Option<String>>(5)?.filter(|s| !s.is_empty()),
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(StoreError::from)
        })
        .await
    }

    pub async fn get_playlist_tracks(
        &self,
        playlist_id: i64,
    ) -> StoreResult<(Option<LocalPlaylist>, Vec<Track>)> {
        self.exec(move |conn| {
            let pl: Option<LocalPlaylist> = conn
                .query_row(
                    "SELECT p.id, p.name, p.created_at, p.yt_id,
                            (SELECT COUNT(*) FROM playlist_track pt WHERE pt.playlist_id = p.id),
                            (SELECT t.thumb FROM playlist_track pt
                             JOIN track t ON t.id = pt.track_id
                             WHERE pt.playlist_id = p.id AND t.thumb != ''
                             ORDER BY pt.pos ASC LIMIT 1)
                     FROM playlist p WHERE p.id = ?1",
                    params![playlist_id],
                    |row| {
                        Ok(LocalPlaylist {
                            id: row.get(0)?,
                            name: row.get(1)?,
                            created_at: row.get(2)?,
                            yt_id: row.get(3)?,
                            track_count: row.get::<_, i64>(4)?.max(0) as usize,
                            cover_thumb: row.get::<_, Option<String>>(5)?.filter(|s| !s.is_empty()),
                        })
                    },
                )
                .optional()?;

            let mut stmt = conn.prepare(
                "SELECT t.id, t.title, t.artists_json, t.album_id, t.album_title,
                        t.duration_s, t.thumb, t.kind, t.explicit
                 FROM playlist_track pt
                 JOIN track t ON t.id = pt.track_id
                 WHERE pt.playlist_id = ?1
                 ORDER BY pt.pos ASC",
            )?;
            let tracks = stmt
                .query_map(params![playlist_id], row_to_track)?
                .collect::<Result<Vec<_>, _>>()?;
            Ok((pl, tracks))
        })
        .await
    }

    pub async fn add_track_to_playlist(&self, playlist_id: i64, track: Track) -> StoreResult<()> {
        self.exec(move |conn| {
            upsert_track_sync(conn, &track)?;
            let next_pos: i64 = conn.query_row(
                "SELECT COALESCE(MAX(pos) + 1, 0) FROM playlist_track WHERE playlist_id = ?1",
                params![playlist_id],
                |row| row.get(0),
            )?;
            conn.execute(
                "INSERT INTO playlist_track (playlist_id, pos, track_id) VALUES (?1, ?2, ?3)",
                params![playlist_id, next_pos, track.id.as_str()],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn playlist_ids_for_track(&self, track_id: TrackId) -> StoreResult<Vec<i64>> {
        self.exec(move |conn| {
            let mut stmt = conn
                .prepare("SELECT DISTINCT playlist_id FROM playlist_track WHERE track_id = ?1")?;
            let rows = stmt.query_map(params![track_id.as_str()], |row| row.get(0))?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(StoreError::from)
        })
        .await
    }

    /// Toggles membership of `track` inside `playlist_id`. Returns `true` if now added, `false` if removed.
    pub async fn toggle_track_in_playlist(
        &self,
        playlist_id: i64,
        track: Track,
    ) -> StoreResult<bool> {
        self.exec(move |conn| {
            let tx = conn.transaction()?;
            let exists: Option<i64> = tx
                .query_row(
                    "SELECT 1 FROM playlist_track WHERE playlist_id = ?1 AND track_id = ?2 LIMIT 1",
                    params![playlist_id, track.id.as_str()],
                    |row| row.get(0),
                )
                .optional()?;
            if exists.is_some() {
                tx.execute(
                    "DELETE FROM playlist_track WHERE playlist_id = ?1 AND track_id = ?2",
                    params![playlist_id, track.id.as_str()],
                )?;
                let mut stmt = tx.prepare(
                    "SELECT track_id FROM playlist_track WHERE playlist_id = ?1 ORDER BY pos ASC",
                )?;
                let ids: Vec<String> = stmt
                    .query_map(params![playlist_id], |row| row.get(0))?
                    .collect::<Result<Vec<_>, _>>()?;
                drop(stmt);
                tx.execute(
                    "DELETE FROM playlist_track WHERE playlist_id = ?1",
                    params![playlist_id],
                )?;
                for (idx, tid) in ids.into_iter().enumerate() {
                    tx.execute(
                        "INSERT INTO playlist_track (playlist_id, pos, track_id) VALUES (?1, ?2, ?3)",
                        params![playlist_id, idx as i64, tid],
                    )?;
                }
                tx.commit()?;
                Ok(false)
            } else {
                upsert_track_sync(&tx, &track)?;
                let next_pos: i64 = tx.query_row(
                    "SELECT COALESCE(MAX(pos) + 1, 0) FROM playlist_track WHERE playlist_id = ?1",
                    params![playlist_id],
                    |row| row.get(0),
                )?;
                tx.execute(
                    "INSERT INTO playlist_track (playlist_id, pos, track_id) VALUES (?1, ?2, ?3)",
                    params![playlist_id, next_pos, track.id.as_str()],
                )?;
                tx.commit()?;
                Ok(true)
            }
        })
        .await
    }

    pub async fn move_track_in_playlist(
        &self,
        playlist_id: i64,
        from: usize,
        to: usize,
    ) -> StoreResult<()> {
        self.exec(move |conn| {
            let tx = conn.transaction()?;
            let mut stmt = tx.prepare(
                "SELECT track_id FROM playlist_track WHERE playlist_id = ?1 ORDER BY pos ASC",
            )?;
            let mut ids: Vec<String> = stmt
                .query_map(params![playlist_id], |row| row.get(0))?
                .collect::<Result<Vec<_>, _>>()?;
            drop(stmt);

            if from < ids.len() && to < ids.len() && from != to {
                let item = ids.remove(from);
                ids.insert(to, item);
                tx.execute(
                    "DELETE FROM playlist_track WHERE playlist_id = ?1",
                    params![playlist_id],
                )?;
                for (idx, tid) in ids.into_iter().enumerate() {
                    tx.execute(
                        "INSERT INTO playlist_track (playlist_id, pos, track_id) VALUES (?1, ?2, ?3)",
                        params![playlist_id, idx as i64, tid],
                    )?;
                }
            }
            tx.commit()?;
            Ok(())
        })
        .await
    }

    pub async fn remove_track_from_playlist(
        &self,
        playlist_id: i64,
        pos: usize,
    ) -> StoreResult<()> {
        self.exec(move |conn| {
            let tx = conn.transaction()?;
            let mut stmt = tx.prepare(
                "SELECT track_id FROM playlist_track WHERE playlist_id = ?1 ORDER BY pos ASC",
            )?;
            let mut ids: Vec<String> = stmt
                .query_map(params![playlist_id], |row| row.get(0))?
                .collect::<Result<Vec<_>, _>>()?;
            drop(stmt);

            if pos < ids.len() {
                ids.remove(pos);
                tx.execute("DELETE FROM playlist_track WHERE playlist_id = ?1", params![playlist_id])?;
                for (idx, tid) in ids.into_iter().enumerate() {
                    tx.execute(
                        "INSERT INTO playlist_track (playlist_id, pos, track_id) VALUES (?1, ?2, ?3)",
                        params![playlist_id, idx as i64, tid],
                    )?;
                }
            }
            tx.commit()?;
            Ok(())
        })
        .await
    }

    // ---- Saved YouTube Albums/Playlists (references only) ----

    pub async fn toggle_saved_collection(&self, col: SavedCollection) -> StoreResult<bool> {
        self.exec(move |conn| {
            let exists: Option<i64> = conn
                .query_row(
                    "SELECT 1 FROM saved_collection WHERE yt_id = ?1",
                    params![col.yt_id],
                    |row| row.get(0),
                )
                .optional()?;
            if exists.is_some() {
                conn.execute(
                    "DELETE FROM saved_collection WHERE yt_id = ?1",
                    params![col.yt_id],
                )?;
                Ok(false)
            } else {
                let now = Utc::now().timestamp();
                conn.execute(
                    "INSERT INTO saved_collection (yt_id, kind, title, subtitle, thumb, saved_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![col.yt_id, col.kind, col.title, col.subtitle, col.thumb, now],
                )?;
                Ok(true)
            }
        })
        .await
    }

    pub async fn is_collection_saved(&self, yt_id: String) -> StoreResult<bool> {
        self.exec(move |conn| {
            let exists: Option<i64> = conn
                .query_row(
                    "SELECT 1 FROM saved_collection WHERE yt_id = ?1",
                    params![yt_id],
                    |row| row.get(0),
                )
                .optional()?;
            Ok(exists.is_some())
        })
        .await
    }

    pub async fn list_saved_collections(&self) -> StoreResult<Vec<SavedCollection>> {
        self.exec(|conn| {
            let mut stmt = conn.prepare(
                "SELECT yt_id, kind, title, subtitle, thumb, saved_at
                 FROM saved_collection ORDER BY saved_at DESC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(SavedCollection {
                    yt_id: row.get(0)?,
                    kind: row.get(1)?,
                    title: row.get(2)?,
                    subtitle: row.get(3)?,
                    thumb: row.get(4)?,
                    saved_at: row.get(5)?,
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(StoreError::from)
        })
        .await
    }

    // ---- Stream Cache (10-minute safety window) ----

    pub async fn get_cached_stream(
        &self,
        track_id: TrackId,
    ) -> StoreResult<Option<ResolvedStream>> {
        let min_expiry = Utc::now().timestamp() + STREAM_SAFETY_MARGIN_SECS;
        self.exec(move |conn| {
            let row = conn
                .query_row(
                    "SELECT track_id, url, itag, bitrate_kbps, mime, source, expires_at, user_agent, content_length
                     FROM stream_cache
                     WHERE track_id = ?1 AND expires_at > ?2",
                    params![track_id.as_str(), min_expiry],
                    |r| {
                        Ok(ResolvedStream {
                            track_id: TrackId::new(r.get::<_, String>(0)?),
                            url: r.get(1)?,
                            itag: r.get::<_, i64>(2)?.max(0) as u32,
                            bitrate_kbps: r.get::<_, i64>(3)?.max(0) as u32,
                            mime: r.get(4)?,
                            source: ExtractSource::Cache,
                            expires_at_utc: r.get(6)?,
                            user_agent: r.get(7)?,
                            content_length: r.get::<_, Option<i64>>(8)?.map(|n| n.max(0) as u64),
                        })
                    },
                )
                .optional()?;
            Ok(row)
        })
        .await
    }

    pub async fn put_cached_stream(&self, stream: ResolvedStream) -> StoreResult<()> {
        self.exec(move |conn| {
            conn.execute(
                "INSERT INTO stream_cache (track_id, url, itag, bitrate_kbps, mime, source, expires_at, user_agent, content_length)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(track_id) DO UPDATE SET
                   url = excluded.url,
                   itag = excluded.itag,
                   bitrate_kbps = excluded.bitrate_kbps,
                   mime = excluded.mime,
                   source = excluded.source,
                   expires_at = excluded.expires_at,
                   user_agent = excluded.user_agent,
                   content_length = excluded.content_length",
                params![
                    stream.track_id.as_str(),
                    stream.url,
                    i64::from(stream.itag),
                    i64::from(stream.bitrate_kbps),
                    stream.mime,
                    stream.source.as_db_str(),
                    stream.expires_at_utc,
                    stream.user_agent,
                    stream.content_length.map(|n| n as i64)
                ],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn invalidate_cached_stream(&self, track_id: TrackId) -> StoreResult<()> {
        self.exec(move |conn| {
            conn.execute(
                "DELETE FROM stream_cache WHERE track_id = ?1",
                params![track_id.as_str()],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn clear_stream_cache(&self) -> StoreResult<()> {
        self.exec(move |conn| {
            conn.execute("DELETE FROM stream_cache", [])?;
            conn.execute("DELETE FROM lyrics_cache WHERE kind = 'none'", [])?;
            Ok(())
        })
        .await
    }

    // ---- Lyrics Cache (7-day TTL for 'none') ----

    pub async fn get_cached_lyrics(&self, track_id: TrackId) -> StoreResult<Option<LyricsModel>> {
        let now = Utc::now().timestamp();
        self.exec(move |conn| {
            let row: Option<(String, String, String, i64)> = conn
                .query_row(
                    "SELECT kind, body, provider, fetched_at FROM lyrics_cache WHERE track_id = ?1",
                    params![track_id.as_str()],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()?;

            let Some((kind_str, body, provider, fetched_at)) = row else {
                return Ok(None);
            };
            let kind = LyricsKind::parse(&kind_str);
            if kind == LyricsKind::None && (now - fetched_at) > LYRICS_NONE_TTL_SECS {
                return Ok(None);
            }

            let (lines, plain) = match kind {
                LyricsKind::Synced => {
                    let parsed: Vec<LyricLine> = serde_json::from_str(&body).unwrap_or_default();
                    (parsed, String::new())
                }
                LyricsKind::Plain => (Vec::new(), body),
                LyricsKind::None => (Vec::new(), String::new()),
            };

            Ok(Some(LyricsModel {
                track_id: Some(track_id),
                kind,
                lines,
                plain,
                provider,
            }))
        })
        .await
    }

    pub async fn put_cached_lyrics(&self, model: LyricsModel) -> StoreResult<()> {
        let Some(track_id) = model.track_id.clone() else {
            return Ok(());
        };
        let now = Utc::now().timestamp();
        let body = match model.kind {
            LyricsKind::Synced => serde_json::to_string(&model.lines)?,
            LyricsKind::Plain => model.plain,
            LyricsKind::None => String::new(),
        };
        let kind_str = model.kind.as_str().to_owned();
        let provider = model.provider;
        self.exec(move |conn| {
            conn.execute(
                "INSERT INTO lyrics_cache (track_id, kind, body, provider, fetched_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(track_id) DO UPDATE SET
                   kind = excluded.kind,
                   body = excluded.body,
                   provider = excluded.provider,
                   fetched_at = excluded.fetched_at",
                params![track_id.as_str(), kind_str, body, provider, now],
            )?;
            Ok(())
        })
        .await
    }

    // ---- Queue State Persistence ----

    pub async fn save_queue_state(&self, queue: PersistedQueue) -> StoreResult<()> {
        let json = serde_json::to_string(&queue)?;
        self.exec(move |conn| {
            conn.execute(
                "INSERT INTO queue_state (k, v) VALUES ('current', ?1)
                 ON CONFLICT(k) DO UPDATE SET v = excluded.v",
                params![json],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn load_queue_state(&self) -> StoreResult<Option<PersistedQueue>> {
        self.exec(|conn| {
            let json: Option<String> = conn
                .query_row("SELECT v FROM queue_state WHERE k = 'current'", [], |r| {
                    r.get(0)
                })
                .optional()?;
            match json {
                Some(raw) => Ok(serde_json::from_str(&raw).ok()),
                None => Ok(None),
            }
        })
        .await
    }

    // ---- Settings ----

    pub async fn load_settings(&self) -> StoreResult<AppSettings> {
        self.exec(|conn| {
            let json: Option<String> = conn
                .query_row("SELECT v FROM settings WHERE k = 'app_settings'", [], |r| {
                    r.get(0)
                })
                .optional()?;
            match json {
                Some(raw) => match serde_json::from_str::<AppSettings>(&raw) {
                    Ok(s) => Ok(s),
                    Err(err) => {
                        error!("Failed to deserialize settings, using defaults: {err}");
                        Ok(AppSettings::default())
                    }
                },
                None => Ok(AppSettings::default()),
            }
        })
        .await
    }

    pub async fn save_settings(&self, settings: AppSettings) -> StoreResult<()> {
        let json = serde_json::to_string(&settings)?;
        self.exec(move |conn| {
            conn.execute(
                "INSERT INTO settings (k, v) VALUES ('app_settings', ?1)
                 ON CONFLICT(k) DO UPDATE SET v = excluded.v",
                params![json],
            )?;
            Ok(())
        })
        .await
    }

    // ---- Search History ----

    pub async fn add_search_history(&self, query: String) -> StoreResult<()> {
        let trimmed = query.trim().to_owned();
        if trimmed.is_empty() {
            return Ok(());
        }
        let now = Utc::now().timestamp();
        self.exec(move |conn| {
            conn.execute(
                "INSERT INTO search_history (query, searched_at) VALUES (?1, ?2)
                 ON CONFLICT(query) DO UPDATE SET searched_at = excluded.searched_at",
                params![trimmed, now],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn list_search_history(&self, limit: usize) -> StoreResult<Vec<String>> {
        self.exec(move |conn| {
            let mut stmt = conn
                .prepare("SELECT query FROM search_history ORDER BY searched_at DESC LIMIT ?1")?;
            let rows = stmt.query_map(params![limit as i64], |r| r.get(0))?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(StoreError::from)
        })
        .await
    }

    pub async fn remove_search_history_item(&self, query: String) -> StoreResult<()> {
        self.exec(move |conn| {
            conn.execute(
                "DELETE FROM search_history WHERE query = ?1",
                params![query],
            )?;
            Ok(())
        })
        .await
    }

    pub async fn clear_search_history(&self) -> StoreResult<()> {
        self.exec(|conn| {
            conn.execute("DELETE FROM search_history", [])?;
            Ok(())
        })
        .await
    }

    // ---- Extract Failure Diagnostics ----

    pub async fn log_extract_failure(
        &self,
        track_id: TrackId,
        tier: String,
        error_msg: String,
    ) -> StoreResult<()> {
        let now = Utc::now().timestamp();
        self.exec(move |conn| {
            conn.execute(
                "INSERT INTO extract_failures (track_id, tier, error, at) VALUES (?1, ?2, ?3, ?4)",
                params![track_id.as_str(), tier, error_msg, now],
            )?;
            // Keep table bounded to last 500 failure records
            conn.execute(
                "DELETE FROM extract_failures WHERE id NOT IN (
                    SELECT id FROM extract_failures ORDER BY at DESC LIMIT 500
                 )",
                [],
            )?;
            Ok(())
        })
        .await
    }

    // ---- JSON Export / Import (Phase 5 local backup) ----

    pub async fn export_library_json(&self) -> StoreResult<String> {
        let now = Utc::now().timestamp();
        self.exec(move |conn| {
            let mut track_stmt = conn.prepare(
                "SELECT id, title, artists_json, album_id, album_title, duration_s, thumb, kind, explicit
                 FROM track",
            )?;
            let tracks = track_stmt
                .query_map([], row_to_track)?
                .collect::<Result<Vec<_>, _>>()?;

            let mut liked_stmt = conn.prepare("SELECT track_id, liked_at FROM liked ORDER BY liked_at DESC")?;
            let liked_ids = liked_stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
                .collect::<Result<Vec<_>, _>>()?;

            let mut pl_stmt = conn.prepare("SELECT id, name, created_at, yt_id FROM playlist ORDER BY created_at ASC")?;
            let pl_rows: Vec<(i64, String, i64, Option<String>)> = pl_stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<Result<Vec<_>, _>>()?;

            let mut playlists = Vec::with_capacity(pl_rows.len());
            for (pid, name, created_at, yt_id) in pl_rows {
                let mut pt_stmt = conn.prepare(
                    "SELECT track_id FROM playlist_track WHERE playlist_id = ?1 ORDER BY pos ASC",
                )?;
                let track_ids = pt_stmt
                    .query_map(params![pid], |r| r.get::<_, String>(0))?
                    .collect::<Result<Vec<_>, _>>()?;
                playlists.push(ExportedPlaylist {
                    name,
                    created_at,
                    yt_id,
                    track_ids,
                });
            }

            let mut col_stmt = conn.prepare(
                "SELECT yt_id, kind, title, subtitle, thumb, saved_at FROM saved_collection ORDER BY saved_at DESC",
            )?;
            let saved_collections = col_stmt
                .query_map([], |r| {
                    Ok(SavedCollection {
                        yt_id: r.get(0)?,
                        kind: r.get(1)?,
                        title: r.get(2)?,
                        subtitle: r.get(3)?,
                        thumb: r.get(4)?,
                        saved_at: r.get(5)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;

            let export = LibraryExport {
                version: 1,
                exported_at_utc: now,
                tracks,
                liked_ids,
                playlists,
                saved_collections,
            };
            Ok(serde_json::to_string_pretty(&export)?)
        })
        .await
    }

    pub async fn import_library_json(&self, json: String) -> StoreResult<usize> {
        let export: LibraryExport = serde_json::from_str(&json)?;
        self.exec(move |conn| {
            let tx = conn.transaction()?;
            let mut imported_tracks = 0usize;

            for track in &export.tracks {
                upsert_track_sync(&tx, track)?;
                imported_tracks += 1;
            }
            for (tid, liked_at) in &export.liked_ids {
                tx.execute(
                    "INSERT INTO liked (track_id, liked_at) VALUES (?1, ?2)
                     ON CONFLICT(track_id) DO UPDATE SET liked_at = excluded.liked_at",
                    params![tid, liked_at],
                )?;
            }
            for pl in &export.playlists {
                tx.execute(
                    "INSERT INTO playlist (name, created_at, yt_id) VALUES (?1, ?2, ?3)",
                    params![pl.name, pl.created_at, pl.yt_id],
                )?;
                let pid = tx.last_insert_rowid();
                for (pos, tid) in pl.track_ids.iter().enumerate() {
                    tx.execute(
                        "INSERT INTO playlist_track (playlist_id, pos, track_id) VALUES (?1, ?2, ?3)",
                        params![pid, pos as i64, tid],
                    )?;
                }
            }
            for col in &export.saved_collections {
                tx.execute(
                    "INSERT INTO saved_collection (yt_id, kind, title, subtitle, thumb, saved_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                     ON CONFLICT(yt_id) DO UPDATE SET
                       title = excluded.title,
                       subtitle = excluded.subtitle,
                       thumb = excluded.thumb",
                    params![col.yt_id, col.kind, col.title, col.subtitle, col.thumb, col.saved_at],
                )?;
            }
            tx.commit()?;
            Ok(imported_tracks)
        })
        .await
    }

    /// Safely merges a parsed direct library backup (Musik JSON, SimpMusic, Metrolist/InnerTune,
    /// ViMusic/RiMusic, or YouTube Music playlist) into SQLite without duplicating likes or
    /// existing local playlists of the same name.
    pub async fn apply_direct_import(
        &self,
        import: DirectLibraryImport,
    ) -> StoreResult<ImportSummary> {
        self.exec(move |conn| {
            let tx = conn.transaction()?;
            let mut liked_added = 0usize;
            let mut playlists_added = 0usize;
            let mut playlist_tracks_added = 0usize;
            let mut saved_collections_added = 0usize;

            let mut known_track_ids = std::collections::HashSet::with_capacity(import.tracks.len());
            for track in &import.tracks {
                if track.id.as_str().trim().is_empty() {
                    continue;
                }
                upsert_track_sync(&tx, track)?;
                known_track_ids.insert(track.id.as_str().to_owned());
            }

            let ensure_track_exists = |tx: &rusqlite::Transaction<'_>,
                                       known: &mut std::collections::HashSet<String>,
                                       tid: &str|
             -> StoreResult<bool> {
                if tid.trim().is_empty() {
                    return Ok(false);
                }
                if known.contains(tid) {
                    return Ok(true);
                }
                let exists: bool = tx
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM track WHERE id = ?1)",
                        params![tid],
                        |r| r.get(0),
                    )
                    .unwrap_or(false);
                if exists {
                    known.insert(tid.to_owned());
                    return Ok(true);
                }
                Ok(false)
            };

            for (tid, liked_at) in &import.liked_ids {
                if !ensure_track_exists(&tx, &mut known_track_ids, tid)? {
                    continue;
                }
                let changed = tx.execute(
                    "INSERT INTO liked (track_id, liked_at) VALUES (?1, ?2)
                     ON CONFLICT(track_id) DO NOTHING",
                    params![tid, liked_at],
                )?;
                liked_added += changed;
            }

            for pl in &import.playlists {
                let clean_name = pl.name.trim();
                if clean_name.is_empty() {
                    continue;
                }
                let existing_id: Option<i64> = tx
                    .query_row(
                        "SELECT id FROM playlist WHERE lower(name) = lower(?1) LIMIT 1",
                        params![clean_name],
                        |r| r.get(0),
                    )
                    .optional()?;

                let pid = if let Some(id) = existing_id {
                    id
                } else {
                    tx.execute(
                        "INSERT INTO playlist (name, created_at, yt_id) VALUES (?1, ?2, ?3)",
                        params![clean_name, pl.created_at, pl.yt_id],
                    )?;
                    playlists_added += 1;
                    tx.last_insert_rowid()
                };

                let mut existing_in_pl: std::collections::HashSet<String> = {
                    let mut stmt =
                        tx.prepare("SELECT track_id FROM playlist_track WHERE playlist_id = ?1")?;
                    stmt.query_map(params![pid], |r| r.get::<_, String>(0))?
                        .filter_map(Result::ok)
                        .collect()
                };

                let mut next_pos: i64 = tx
                    .query_row(
                        "SELECT COALESCE(MAX(pos), -1) + 1 FROM playlist_track WHERE playlist_id = ?1",
                        params![pid],
                        |r| r.get(0),
                    )
                    .unwrap_or(0);

                for tid in &pl.track_ids {
                    if existing_in_pl.contains(tid) {
                        continue;
                    }
                    if !ensure_track_exists(&tx, &mut known_track_ids, tid)? {
                        continue;
                    }
                    tx.execute(
                        "INSERT INTO playlist_track (playlist_id, pos, track_id) VALUES (?1, ?2, ?3)",
                        params![pid, next_pos, tid],
                    )?;
                    existing_in_pl.insert(tid.clone());
                    next_pos += 1;
                    playlist_tracks_added += 1;
                }
            }

            for col in &import.saved_collections {
                if col.yt_id.trim().is_empty() {
                    continue;
                }
                let changed = tx.execute(
                    "INSERT INTO saved_collection (yt_id, kind, title, subtitle, thumb, saved_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                     ON CONFLICT(yt_id) DO NOTHING",
                    params![
                        col.yt_id,
                        col.kind,
                        col.title,
                        col.subtitle,
                        col.thumb,
                        col.saved_at
                    ],
                )?;
                saved_collections_added += changed;
            }

            tx.commit()?;
            Ok(ImportSummary {
                source_label: import.source_label,
                liked_added,
                playlists_added,
                playlist_tracks_added,
                saved_collections_added,
                unresolved_count: 0,
            })
        })
        .await
    }
}

fn upsert_track_sync(conn: &Connection, track: &Track) -> StoreResult<()> {
    let now = Utc::now().timestamp();
    let artists_json = serde_json::to_string(&track.artists)?;
    conn.execute(
        "INSERT INTO track (id, title, artists_json, album_id, album_title, duration_s, thumb, kind, explicit, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT(id) DO UPDATE SET
           title = excluded.title,
           artists_json = CASE
             WHEN excluded.artists_json != '[]' AND excluded.artists_json != '' THEN excluded.artists_json
             ELSE track.artists_json
           END,
           album_id = COALESCE(excluded.album_id, track.album_id),
           album_title = COALESCE(excluded.album_title, track.album_title),
           duration_s = CASE WHEN excluded.duration_s > 0 THEN excluded.duration_s ELSE track.duration_s END,
           thumb = CASE WHEN excluded.thumb != '' THEN excluded.thumb ELSE track.thumb END,
           kind = excluded.kind,
           explicit = excluded.explicit,
           updated_at = excluded.updated_at",
        params![
            track.id.as_str(),
            track.title,
            artists_json,
            track.album_id(),
            track.album_title(),
            i64::from(track.duration_s),
            track.thumb,
            track.kind.as_str(),
            i32::from(track.explicit),
            now
        ],
    )?;
    Ok(())
}

fn row_to_track(row: &rusqlite::Row<'_>) -> rusqlite::Result<Track> {
    let id: String = row.get(0)?;
    let title: String = row.get(1)?;
    let artists_json: String = row.get(2)?;
    let album_id: Option<String> = row.get(3)?;
    let album_title: Option<String> = row.get(4)?;
    let duration_s: i64 = row.get(5)?;
    let thumb: String = row.get(6)?;
    let kind_str: String = row.get(7)?;
    let explicit: i32 = row.get(8)?;

    let artists: Vec<ArtistRef> = serde_json::from_str(&artists_json).unwrap_or_default();
    let album = album_title.map(|t| AlbumRef {
        id: album_id,
        title: t,
    });

    Ok(Track {
        id: TrackId::new(id),
        title,
        artists,
        album,
        duration_s: duration_s.max(0) as u32,
        thumb,
        explicit: explicit != 0,
        kind: TrackKind::parse(&kind_str),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_track(id: &str) -> Track {
        Track {
            id: TrackId::new(id),
            title: format!("Song {id}"),
            artists: vec![ArtistRef {
                id: Some("UC123".into()),
                name: "Daft Punk".into(),
            }],
            album: Some(AlbumRef {
                id: Some("MPRE123".into()),
                title: "Discovery".into(),
            }),
            duration_s: 320,
            thumb: "https://lh3.googleusercontent.com/xyz=w544-h544".into(),
            explicit: false,
            kind: TrackKind::Song,
        }
    }

    #[tokio::test]
    async fn test_likes_playlists_and_export_import() {
        let store1 = Store::open_in_memory().unwrap();
        let t1 = sample_track("FGBhQbmPwH8");
        let t2 = sample_track("a2RA0vsZXf8");

        assert!(store1.toggle_like(t1.clone()).await.unwrap());
        assert!(store1.is_liked(t1.id.clone()).await.unwrap());
        assert_eq!(store1.list_liked().await.unwrap().len(), 1);

        let pl = store1
            .create_playlist("Mix Studio".into(), None)
            .await
            .unwrap();
        store1
            .add_track_to_playlist(pl.id, t1.clone())
            .await
            .unwrap();
        store1
            .add_track_to_playlist(pl.id, t2.clone())
            .await
            .unwrap();

        let json = store1.export_library_json().await.unwrap();
        store1.shutdown().await;

        // Import into a clean profile
        let store2 = Store::open_in_memory().unwrap();
        let count = store2.import_library_json(json).await.unwrap();
        assert_eq!(count, 2);
        assert_eq!(store2.list_liked().await.unwrap().len(), 1);
        let pls = store2.list_playlists().await.unwrap();
        assert_eq!(pls.len(), 1);
        assert_eq!(pls[0].name, "Mix Studio");
        assert_eq!(pls[0].track_count, 2);
        store2.shrink_memory().await.unwrap();
        store2.shutdown().await;
    }

    #[tokio::test]
    async fn test_stream_cache_respects_ten_minute_margin() {
        let store = Store::open_in_memory().unwrap();
        let now = Utc::now().timestamp();

        // Expiring in 5 minutes -> should NOT be returned
        store
            .put_cached_stream(ResolvedStream {
                track_id: TrackId::new("soon"),
                url: "https://example.com/a".into(),
                itag: 251,
                bitrate_kbps: 160,
                mime: "audio/webm".into(),
                source: ExtractSource::RustyPipeL1("web".into()),
                expires_at_utc: now + 300,
                user_agent: None,
                content_length: None,
            })
            .await
            .unwrap();
        assert!(
            store
                .get_cached_stream(TrackId::new("soon"))
                .await
                .unwrap()
                .is_none()
        );

        // Expiring in 30 minutes -> valid
        store
            .put_cached_stream(ResolvedStream {
                track_id: TrackId::new("fresh"),
                url: "https://example.com/b".into(),
                itag: 251,
                bitrate_kbps: 160,
                mime: "audio/webm".into(),
                source: ExtractSource::RustyPipeL1("web".into()),
                expires_at_utc: now + 1800,
                user_agent: None,
                content_length: Some(123456),
            })
            .await
            .unwrap();
        let hit = store
            .get_cached_stream(TrackId::new("fresh"))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(hit.itag, 251);
        assert_eq!(hit.source, ExtractSource::Cache);
        store.shutdown().await;
    }

    #[tokio::test]
    async fn test_playlist_reorder_and_single_search_history_delete() {
        let store = Store::open_in_memory().unwrap();
        let t1 = sample_track("trackA");
        let t2 = sample_track("trackB");
        let t3 = sample_track("trackC");
        let pl = store.create_playlist("Mix".into(), None).await.unwrap();
        store.add_track_to_playlist(pl.id, t1).await.unwrap();
        store.add_track_to_playlist(pl.id, t2).await.unwrap();
        store.add_track_to_playlist(pl.id, t3).await.unwrap();

        store.move_track_in_playlist(pl.id, 2, 0).await.unwrap();
        let (_, tracks) = store.get_playlist_tracks(pl.id).await.unwrap();
        let ids: Vec<&str> = tracks.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, vec!["trackC", "trackA", "trackB"]);

        store.add_search_history("daft punk".into()).await.unwrap();
        store.add_search_history("sfera".into()).await.unwrap();
        store
            .remove_search_history_item("daft punk".into())
            .await
            .unwrap();
        let hist = store.list_search_history(10).await.unwrap();
        assert_eq!(hist, vec!["sfera"]);

        store
            .record_play_event(sample_track("rec1"), 25)
            .await
            .unwrap();
        store
            .record_play_event(sample_track("rec2"), 25)
            .await
            .unwrap();
        store
            .remove_recent_track(TrackId::new("rec1"))
            .await
            .unwrap();
        let rec_ids: Vec<String> = store
            .list_recent(10)
            .await
            .unwrap()
            .into_iter()
            .map(|t| t.id.as_str().to_owned())
            .collect();
        assert_eq!(rec_ids, vec!["rec2"]);

        store
            .record_play_event(sample_track("rec2"), 40)
            .await
            .unwrap();
        store
            .record_play_event(sample_track("rec3"), 15)
            .await
            .unwrap();
        let top_ids: Vec<String> = store
            .list_most_played(10)
            .await
            .unwrap()
            .into_iter()
            .map(|t| t.id.as_str().to_owned())
            .collect();
        assert_eq!(top_ids, vec!["rec2", "rec3"]);

        store.shutdown().await;
    }
}
