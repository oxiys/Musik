use rusqlite_migration::{M, Migrations};

pub fn migrations() -> Migrations<'static> {
    Migrations::new(vec![
        M::up(
            r#"
        CREATE TABLE IF NOT EXISTS track (
            id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            artists_json TEXT NOT NULL,
            album_id TEXT,
            album_title TEXT,
            duration_s INTEGER NOT NULL DEFAULT 0,
            thumb TEXT NOT NULL DEFAULT '',
            kind TEXT NOT NULL DEFAULT 'unknown',
            explicit INTEGER NOT NULL DEFAULT 0,
            updated_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS liked (
            track_id TEXT PRIMARY KEY REFERENCES track(id) ON DELETE CASCADE,
            liked_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS play_event (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            track_id TEXT NOT NULL REFERENCES track(id) ON DELETE CASCADE,
            started_at_utc INTEGER NOT NULL,
            tz_offset_min INTEGER NOT NULL,
            listened_s INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS play_event_time ON play_event(started_at_utc DESC);
        CREATE INDEX IF NOT EXISTS play_event_track ON play_event(track_id);

        CREATE TABLE IF NOT EXISTS playlist (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            yt_id TEXT
        );

        CREATE TABLE IF NOT EXISTS playlist_track (
            playlist_id INTEGER NOT NULL REFERENCES playlist(id) ON DELETE CASCADE,
            pos INTEGER NOT NULL,
            track_id TEXT NOT NULL REFERENCES track(id) ON DELETE CASCADE,
            PRIMARY KEY(playlist_id, pos)
        );

        CREATE TABLE IF NOT EXISTS saved_collection (
            yt_id TEXT PRIMARY KEY,
            kind TEXT NOT NULL,
            title TEXT NOT NULL,
            subtitle TEXT NOT NULL DEFAULT '',
            thumb TEXT NOT NULL DEFAULT '',
            saved_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS stream_cache (
            track_id TEXT PRIMARY KEY,
            url TEXT NOT NULL,
            itag INTEGER NOT NULL,
            bitrate_kbps INTEGER NOT NULL DEFAULT 0,
            mime TEXT NOT NULL DEFAULT '',
            source TEXT NOT NULL,
            expires_at INTEGER NOT NULL,
            user_agent TEXT,
            content_length INTEGER
        );

        CREATE TABLE IF NOT EXISTS lyrics_cache (
            track_id TEXT PRIMARY KEY,
            kind TEXT NOT NULL,
            body TEXT NOT NULL,
            provider TEXT NOT NULL,
            fetched_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS queue_state (
            k TEXT PRIMARY KEY,
            v TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS settings (
            k TEXT PRIMARY KEY,
            v TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS search_history (
            query TEXT PRIMARY KEY,
            searched_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS extract_failures (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            track_id TEXT NOT NULL,
            tier TEXT NOT NULL,
            error TEXT NOT NULL,
            at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS extract_failures_at ON extract_failures(at DESC);
        "#,
        ),
        // Migration 2: Purge previously cached lyrics matched before strict artist + duration verification.
        M::up("DELETE FROM lyrics_cache;"),
        // Migration 3: Re-fetch tracks cached as plain/none now that SimpMusic, BetterLyrics TTML,
        // and YouTube timed captions are available.
        M::up("DELETE FROM lyrics_cache WHERE kind != 'synced';"),
        // Migration 4: Re-fetch tracks cached as plain/none now that official YouTube Music
        // ANDROID_MUSIC timed lyrics (LyricFind / Musixmatch cueRange) are supported.
        M::up("DELETE FROM lyrics_cache WHERE kind != 'synced';"),
    ])
}
