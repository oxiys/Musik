use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TrackId(pub String);

impl TrackId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for TrackId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for TrackId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl From<String> for TrackId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl From<&str> for TrackId {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ArtistRef {
    pub id: Option<String>,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AlbumRef {
    pub id: Option<String>,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TrackKind {
    Song,
    Video,
    Ugc,
    #[default]
    Unknown,
}

impl TrackKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Song => "song",
            Self::Video => "video",
            Self::Ugc => "ugc",
            Self::Unknown => "unknown",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value.to_ascii_lowercase().as_str() {
            "song" | "music_video_type_atv" => Self::Song,
            "video" | "music_video_type_omv" => Self::Video,
            "ugc" | "music_video_type_ugc" => Self::Ugc,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub id: TrackId,
    pub title: String,
    pub artists: Vec<ArtistRef>,
    pub album: Option<AlbumRef>,
    pub duration_s: u32,
    pub thumb: String,
    pub explicit: bool,
    pub kind: TrackKind,
}

impl Default for Track {
    fn default() -> Self {
        Self {
            id: TrackId::new(""),
            title: String::new(),
            artists: Vec::new(),
            album: None,
            duration_s: 0,
            thumb: String::new(),
            explicit: false,
            kind: TrackKind::default(),
        }
    }
}

impl Track {
    pub fn artist_display(&self) -> String {
        if self.artists.is_empty() {
            return String::from("Artista sconosciuto");
        }
        self.artists
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub fn has_valid_artist(&self) -> bool {
        self.artists
            .iter()
            .any(|a| !is_placeholder_artist_name(&a.name))
    }

    pub fn primary_artist_id(&self) -> Option<&str> {
        self.artists.iter().find_map(|a| a.id.as_deref())
    }

    pub fn album_title(&self) -> Option<&str> {
        self.album.as_ref().map(|a| a.title.as_str())
    }

    pub fn album_id(&self) -> Option<&str> {
        self.album.as_ref().and_then(|a| a.id.as_deref())
    }

    pub fn thumb_sized(&self, px: u32) -> String {
        resize_thumb_url(&self.thumb, px)
    }

    pub fn yt_music_url(&self) -> String {
        format!("https://music.youtube.com/watch?v={}", self.id.as_str())
    }
}

/// Returns true for YouTube Music media-type labels or generic placeholders that are not real artist names.
pub fn is_placeholder_artist_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "" | "song"
            | "video"
            | "brano"
            | "single"
            | "singolo"
            | "album"
            | "episode"
            | "episodio"
            | "podcast"
            | "playlist"
            | "ep"
            | "artista sconosciuto"
            | "unknown artist"
    )
}

/// Rewrites Google/YouTube image URLs (`=wNNN-hNNN...`) to request the exact target dimension.
/// Never downloads a 544px image when displaying a 40px thumbnail.
pub fn resize_thumb_url(url: &str, px: u32) -> String {
    if url.is_empty() {
        return String::new();
    }
    let is_google_thumb = url.contains("googleusercontent.com") || url.contains("ggpht.com");
    if is_google_thumb {
        if let Some(eq_idx) = url.rfind('=') {
            let suffix = &url[eq_idx + 1..];
            if suffix.starts_with('w') || suffix.starts_with('s') {
                return format!("{}=w{px}-h{px}-l90-rj", &url[..eq_idx]);
            }
        }
        return format!("{url}=w{px}-h{px}-l90-rj");
    }
    url.to_owned()
}

/// Normalizes a thumbnail URL to a stable deduplication key without `=wNNN-hNNN` size parameters.
pub fn normalize_thumb_key(url: &str) -> String {
    if url.is_empty() {
        return String::new();
    }
    let is_google_thumb = url.contains("googleusercontent.com") || url.contains("ggpht.com");
    if is_google_thumb && let Some(eq_idx) = url.rfind('=') {
        let suffix = &url[eq_idx + 1..];
        if suffix.starts_with('w') || suffix.starts_with('s') {
            return url[..eq_idx].to_owned();
        }
    }
    url.to_owned()
}

pub fn format_duration_s(seconds: u32) -> String {
    let mins = seconds / 60;
    let secs = seconds % 60;
    if mins >= 60 {
        let hrs = mins / 60;
        let rem_mins = mins % 60;
        format!("{hrs}:{rem_mins:02}:{secs:02}")
    } else {
        format!("{mins}:{secs:02}")
    }
}

pub fn format_duration_ms(ms: u64) -> String {
    format_duration_s((ms / 1000) as u32)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AudioQuality {
    #[default]
    High,
    DataSaver,
}

impl AudioQuality {
    /// Preferred audio-only itags in descending priority.
    pub fn preferred_itags(self) -> &'static [u32] {
        match self {
            Self::High => &[251, 140, 250, 249, 139],
            Self::DataSaver => &[250, 249, 139, 140, 251],
        }
    }

    pub fn yt_dlp_format(self) -> &'static str {
        match self {
            Self::High => "251/140/bestaudio",
            Self::DataSaver => "250/249/139/bestaudio",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExtractSource {
    Cache,
    RustyPipeL1(String),
    RustyPipeL2(String),
    YtDlpL3,
}

impl ExtractSource {
    pub fn label(&self) -> String {
        match self {
            Self::Cache => String::from("Cache locale"),
            Self::RustyPipeL1(client) => format!("L1 RustyPipe ({client})"),
            Self::RustyPipeL2(client) => format!("L2 RustyPipe ({client})"),
            Self::YtDlpL3 => String::from("L3 yt-dlp"),
        }
    }

    pub fn as_db_str(&self) -> String {
        match self {
            Self::Cache => String::from("cache"),
            Self::RustyPipeL1(c) => format!("l1:{c}"),
            Self::RustyPipeL2(c) => format!("l2:{c}"),
            Self::YtDlpL3 => String::from("l3:yt-dlp"),
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        if let Some(c) = s.strip_prefix("l1:") {
            Self::RustyPipeL1(c.to_owned())
        } else if let Some(c) = s.strip_prefix("l2:") {
            Self::RustyPipeL2(c.to_owned())
        } else if s == "l3:yt-dlp" {
            Self::YtDlpL3
        } else {
            Self::Cache
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedStream {
    pub track_id: TrackId,
    pub url: String,
    pub itag: u32,
    pub bitrate_kbps: u32,
    pub mime: String,
    pub source: ExtractSource,
    pub expires_at_utc: i64,
    #[serde(default)]
    pub user_agent: Option<String>,
    #[serde(default)]
    pub content_length: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PlayState {
    #[default]
    Idle,
    Loading,
    Playing,
    Paused,
    Buffering,
    Ended,
    Error(String),
}

impl PlayState {
    pub fn is_active(&self) -> bool {
        matches!(self, Self::Playing | Self::Loading | Self::Buffering)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn cycle(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnqueuePos {
    Next,
    End,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum QueueSource {
    Album(String),
    Playlist(String),
    Search(String),
    Radio(TrackId),
    Artist(String),
    Liked,
    Recent,
    LocalPlaylist(i64),
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct QueueSnapshot {
    pub current_index: Option<usize>,
    pub items: Vec<Track>,
    pub radio_start_index: Option<usize>,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub source: Option<QueueSource>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SearchFilter {
    #[default]
    All,
    Songs,
    Albums,
    Artists,
    Playlists,
    Videos,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlbumCard {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<u16>,
    pub thumb: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaylistCard {
    pub id: String,
    pub title: String,
    pub author: String,
    pub track_count: Option<u32>,
    pub thumb: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtistCard {
    pub id: String,
    pub name: String,
    pub subscribers: Option<String>,
    pub thumb: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShelfItem {
    Track(Track),
    Album(AlbumCard),
    Playlist(PlaylistCard),
    Artist(ArtistCard),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shelf {
    pub title: String,
    pub items: Vec<ShelfItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlbumDetail {
    pub id: String,
    pub title: String,
    pub artists: Vec<ArtistRef>,
    pub year: Option<u16>,
    pub thumb: String,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaylistDetail {
    pub id: String,
    pub title: String,
    pub author: Option<String>,
    pub thumb: String,
    pub tracks: Vec<Track>,
    pub continuation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtistDetail {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub thumb: String,
    pub top_tracks: Vec<Track>,
    pub albums: Vec<AlbumCard>,
    pub singles: Vec<AlbumCard>,
    pub similar_artists: Vec<ArtistCard>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SearchResults {
    pub query: String,
    pub filter: SearchFilter,
    pub top_result: Option<ShelfItem>,
    pub tracks: Vec<Track>,
    pub albums: Vec<AlbumCard>,
    pub artists: Vec<ArtistCard>,
    pub playlists: Vec<PlaylistCard>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SearchSuggestions {
    pub query: String,
    pub terms: Vec<String>,
    pub items: Vec<ShelfItem>,
}

/// Computes an inline ghost-completion suffix for `raw_query` against an ordered list of
/// suggestion candidates (YouTube Music suggestions, search history, recently played tracks).
/// Matches case-insensitively on a prefix longer than `raw_query` and returns only the tail
/// characters to display after the user's typed text.
pub fn compute_inline_completion_suffix<'a, I>(raw_query: &str, candidates: I) -> String
where
    I: IntoIterator<Item = &'a str>,
{
    let q_trimmed_start = raw_query.trim_start();
    if q_trimmed_start.is_empty() {
        return String::new();
    }
    let q_lower = raw_query.to_lowercase();
    let q_chars: Vec<char> = q_lower.chars().collect();
    if q_chars.is_empty() {
        return String::new();
    }
    for cand in candidates {
        let c = cand.trim();
        if c.is_empty() {
            continue;
        }
        let c_chars: Vec<char> = c.chars().collect();
        let c_lower_chars: Vec<char> = c.to_lowercase().chars().collect();
        if c_lower_chars.len() > q_chars.len()
            && c_lower_chars.len() == c_chars.len()
            && c_lower_chars[..q_chars.len()] == q_chars[..]
        {
            return c_chars[q_chars.len()..].iter().collect();
        }
    }
    String::new()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalPlaylist {
    pub id: i64,
    pub name: String,
    pub created_at: i64,
    pub yt_id: Option<String>,
    pub track_count: usize,
    #[serde(default)]
    pub cover_thumb: Option<String>,
}

/// Zero-overhead on-device Home taste profile computed from local SQLite play history & likes.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct HomeArtistPill {
    pub name: String,
    pub artist_id: Option<String>,
    pub thumb: String,
    pub seed_track: Option<Track>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct HomePersonalization {
    pub top_artists: Vec<HomeArtistPill>,
    pub heavy_rotation: Vec<Track>,
    pub for_you_seed: String,
    pub for_you_tracks: Vec<Track>,
}

/// Metadata for an available GitHub Releases update (lazy 30-day or manual check).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AppUpdateInfo {
    pub version: String,
    pub tag: String,
    pub changelog: String,
    pub download_url: Option<String>,
    pub html_url: String,
    pub asset_name: String,
    pub asset_size_bytes: u64,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub checksums_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedCollection {
    pub yt_id: String,
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub thumb: String,
    pub saved_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LyricsKind {
    Synced,
    Plain,
    #[default]
    None,
}

impl LyricsKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Synced => "synced",
            Self::Plain => "plain",
            Self::None => "none",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "synced" => Self::Synced,
            "plain" => Self::Plain,
            _ => Self::None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricLine {
    pub start_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LyricsModel {
    pub track_id: Option<TrackId>,
    pub kind: LyricsKind,
    pub lines: Vec<LyricLine>,
    pub plain: String,
    pub provider: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Default for Rgb {
    fn default() -> Self {
        musik_brand_accent(true)
    }
}

/// Signature Musik brand accent (crimson red from the Musik waveform logo), contrast-tuned per theme.
pub fn musik_brand_accent(dark_theme: bool) -> Rgb {
    if dark_theme {
        Rgb {
            r: 0xfa,
            g: 0x2d,
            b: 0x48,
        }
    } else {
        Rgb {
            r: 0xd6,
            g: 0x1f,
            b: 0x38,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AccentMode {
    #[default]
    Dynamic,
    Musik,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum EqPreset {
    #[default]
    Flat,
    BassBoost,
    Vocal,
    LateNight,
    Treble,
    Custom,
}

impl EqPreset {
    /// 6-band ISO equalizer gains in dB (`60 Hz, 170 Hz, 400 Hz, 1 kHz, 3.5 kHz, 10 kHz`).
    pub fn gains(self) -> [i8; 6] {
        match self {
            Self::Flat => [0, 0, 0, 0, 0, 0],
            Self::BassBoost => [6, 4, 1, 0, 0, 1],
            Self::Vocal => [-2, -1, 2, 4, 3, 1],
            Self::LateNight => [-4, -2, 1, 2, 1, -2],
            Self::Treble => [0, 0, 0, 1, 4, 6],
            Self::Custom => [0, 0, 0, 0, 0, 0],
        }
    }

    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => Self::BassBoost,
            2 => Self::Vocal,
            3 => Self::LateNight,
            4 => Self::Treble,
            5 => Self::Custom,
            _ => Self::Flat,
        }
    }

    pub fn to_index(self) -> i32 {
        match self {
            Self::Flat => 0,
            Self::BassBoost => 1,
            Self::Vocal => 2,
            Self::LateNight => 3,
            Self::Treble => 4,
            Self::Custom => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SleepTimerMode {
    #[default]
    Off,
    Minutes(u32),
    EndOfTrack,
}

impl SleepTimerMode {
    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => Self::Minutes(15),
            2 => Self::Minutes(30),
            3 => Self::Minutes(45),
            4 => Self::Minutes(60),
            5 => Self::EndOfTrack,
            _ => Self::Off,
        }
    }

    pub fn to_index(self) -> i32 {
        match self {
            Self::Off => 0,
            Self::Minutes(15) => 1,
            Self::Minutes(30) => 2,
            Self::Minutes(45) => 3,
            Self::Minutes(60) => 4,
            Self::EndOfTrack => 5,
            Self::Minutes(_) => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MiniPlayerSize {
    Pill,
    #[default]
    Card,
    Square,
}

impl MiniPlayerSize {
    pub fn dimensions(self) -> (u32, u32) {
        match self {
            Self::Pill => (352, 68),
            Self::Card => (396, 140),
            Self::Square => (320, 436),
        }
    }

    pub fn snap_from(width: u32, height: u32) -> Self {
        let candidates = [Self::Pill, Self::Card, Self::Square];
        candidates
            .into_iter()
            .min_by_key(|size| {
                let (w, h) = size.dimensions();
                let dw = width.abs_diff(w) as u64;
                let dh = height.abs_diff(h) as u64;
                dw * dw + dh * dh
            })
            .unwrap_or(Self::Card)
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::Pill => Self::Card,
            Self::Card => Self::Square,
            Self::Square => Self::Pill,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    System,
    Dark,
    Light,
}

fn default_true() -> bool {
    true
}

fn default_remote_port() -> u16 {
    38472
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: ThemeMode,
    #[serde(default)]
    pub accent_mode: AccentMode,
    pub cover_intensity: u8,
    pub audio_quality: AudioQuality,
    pub audio_only_radio: bool,
    pub replaygain: bool,
    #[serde(default)]
    pub eq_preset: EqPreset,
    #[serde(default)]
    pub eq_bands: [i8; 6],
    pub lyrics_offset_ms: i32,
    pub close_to_tray: bool,
    pub auto_start: bool,
    pub mini_idle_transparency: bool,
    /// UI animations (independent of the Windows "Animation effects" setting). Defaults to on.
    #[serde(default = "default_true")]
    pub animations: bool,
    pub mini_pinned: bool,
    pub mini_size: MiniPlayerSize,
    pub mini_x: Option<i32>,
    pub mini_y: Option<i32>,
    pub volume: f32,
    pub visitor_data: Option<String>,
    pub ytdlp_confirmed: bool,
    pub last_health_check_utc: i64,
    /// Last GitHub Releases update check timestamp (UTC seconds; lazy 30-day cadence).
    #[serde(default)]
    pub last_update_check_utc: i64,
    pub language: String,
    /// Musik Connect (local LAN remote control for phone PWA / future Android app).
    #[serde(default = "default_true")]
    pub remote_enabled: bool,
    #[serde(default = "default_remote_port")]
    pub remote_port: u16,
    #[serde(default)]
    pub remote_token: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            accent_mode: AccentMode::Dynamic,
            cover_intensity: 80,
            audio_quality: AudioQuality::High,
            audio_only_radio: true,
            replaygain: false,
            eq_preset: EqPreset::Flat,
            eq_bands: [0; 6],
            lyrics_offset_ms: 0,
            close_to_tray: true,
            auto_start: false,
            mini_idle_transparency: true,
            animations: true,
            mini_pinned: true,
            mini_size: MiniPlayerSize::Card,
            mini_x: None,
            mini_y: None,
            volume: 0.8,
            visitor_data: None,
            ytdlp_confirmed: false,
            last_health_check_utc: 0,
            last_update_check_utc: 0,
            language: String::from("system"),
            remote_enabled: true,
            remote_port: default_remote_port(),
            remote_token: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PageRef {
    Home,
    Explore,
    Search { query: String, filter: SearchFilter },
    Album(String),
    Artist(String),
    Playlist(String),
    Liked,
    Recent,
    LocalPlaylist(i64),
    NowPlaying,
    Settings,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackInfo {
    pub track_id: TrackId,
    pub itag: u32,
    pub mime: String,
    pub bitrate_kbps: u32,
    pub source: ExtractSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthStatus {
    pub ok: bool,
    pub message: String,
    pub checked_at_utc: i64,
    pub last_extract_source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryExport {
    pub version: u32,
    pub exported_at_utc: i64,
    pub tracks: Vec<Track>,
    pub liked_ids: Vec<(String, i64)>,
    pub playlists: Vec<ExportedPlaylist>,
    pub saved_collections: Vec<SavedCollection>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportedPlaylist {
    pub name: String,
    pub created_at: i64,
    pub yt_id: Option<String>,
    pub track_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingTrackQuery {
    pub title: String,
    pub artist: String,
    pub duration_s: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingPlaylistImport {
    pub name: String,
    pub as_liked: bool,
    pub queries: Vec<PendingTrackQuery>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ImportSummary {
    pub source_label: String,
    pub liked_added: usize,
    pub playlists_added: usize,
    pub playlist_tracks_added: usize,
    pub saved_collections_added: usize,
    pub unresolved_count: usize,
}

#[derive(Debug, Clone, Default)]
pub struct DirectLibraryImport {
    pub source_label: String,
    pub tracks: Vec<Track>,
    pub liked_ids: Vec<(String, i64)>,
    pub playlists: Vec<ExportedPlaylist>,
    pub saved_collections: Vec<SavedCollection>,
}

#[derive(Debug, Clone)]
pub enum Command {
    PlayTracks {
        tracks: Vec<Track>,
        index: usize,
        source: QueueSource,
    },
    PlayQueueIndex(usize),
    PlayPause,
    Pause,
    Play,
    Next,
    Previous,
    Seek(Duration),
    SeekRelative(i64),
    SetVolume(f32),
    AdjustVolume(f32),
    ToggleMute,
    ToggleShuffle,
    CycleRepeat,
    ToggleLike(TrackId),
    ToggleLikeTrack(Track),
    StartRadio(Track),
    Enqueue {
        tracks: Vec<Track>,
        pos: EnqueuePos,
    },
    MoveQueueItem {
        from: usize,
        to: usize,
    },
    RemoveQueueItem(usize),
    ClearQueue,
    Navigate(PageRef),
    NavigateBack,
    NavigateForward,
    OpenSearch,
    Search {
        query: String,
        filter: SearchFilter,
    },
    SearchQueryEdited {
        query: String,
        filter: SearchFilter,
    },
    RemoveSearchHistoryItem(String),
    ClearSearchHistory,
    RemoveRecentTrack(TrackId),
    LoadPlaylistContinuation(String),
    // Local library
    CreatePlaylist(String),
    RenamePlaylist {
        id: i64,
        name: String,
    },
    DeletePlaylist(i64),
    AddTrackToPlaylist {
        playlist_id: i64,
        track: Track,
    },
    OpenPlaylistPicker(Track),
    ToggleTrackInPlaylist {
        playlist_id: i64,
        track: Track,
    },
    CreatePlaylistAndAddTrack {
        name: String,
        track: Track,
    },
    MoveTrackInPlaylist {
        playlist_id: i64,
        from: usize,
        to: usize,
    },
    RemoveTrackFromPlaylist {
        playlist_id: i64,
        pos: usize,
    },
    ToggleSaveCollection(SavedCollection),
    ExportLibrary(String),
    ImportLibrary(String),
    ImportFromFile {
        path: String,
        into_favorites: bool,
    },
    ImportFromUrl {
        url: String,
        into_favorites: bool,
    },
    // Settings & maintenance
    UpdateSettings(AppSettings),
    AdjustLyricsOffset(i32),
    SetSleepTimer(SleepTimerMode),
    SetEqPreset(EqPreset),
    RegenerateRemoteToken,
    PlayLikedIndex(usize),
    PlayRecentIndex(usize),
    PlayLocalPlaylist {
        playlist_id: i64,
        index: usize,
        shuffle: bool,
    },
    PlayRemoteCollection {
        kind: String,
        id: String,
        index: usize,
        shuffle: bool,
    },
    ClearImageCache,
    VacuumDatabase,
    RunHealthCheck,
    CheckForUpdates {
        manual: bool,
    },
    DownloadAndInstallUpdate,
    ConfirmYtDlpDownload(bool),
    OpenLogsFolder,
    // Window & lifecycle
    ToggleMiniPlayer,
    SetMiniPlayerSize(MiniPlayerSize),
    SetMiniPlayerPinned(bool),
    SaveMiniPlayerPosition {
        x: i32,
        y: i32,
        size: MiniPlayerSize,
    },
    MainWindowVisibilityChanged(bool),
    ShowMainWindow,
    HandleExternalArg(String),
    Quit,
}

#[derive(Debug, Clone)]
pub enum UiPatch {
    NowPlaying {
        track: Option<Track>,
        liked: bool,
    },
    PlayState {
        state: PlayState,
        play_when_ready: bool,
    },
    Position {
        pos_ms: u64,
        dur_ms: u64,
    },
    Volume {
        volume: f32,
        muted: bool,
    },
    TrackInfo(Option<TrackInfo>),
    Queue(QueueSnapshot),
    Accent(Rgb),
    CoverBackdrop {
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
    CoverArt {
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
    Lyrics(LyricsModel),
    LyricsActiveLine(i32),
    PageChanged {
        page: PageRef,
        can_back: bool,
        can_forward: bool,
    },
    SearchPageActivated {
        can_back: bool,
        can_forward: bool,
    },
    SearchLoading(bool),
    HomeLoaded(Result<Vec<Shelf>, String>),
    HomePersonalized(HomePersonalization),
    ExploreLoaded(Result<Vec<Shelf>, String>),
    SearchLoaded {
        result: Result<SearchResults, String>,
        is_live: bool,
    },
    SearchSuggestionsLoaded(SearchSuggestions),
    SearchHistory(Vec<String>),
    AlbumLoaded(Result<(AlbumDetail, bool), String>),
    ArtistLoaded(Result<ArtistDetail, String>),
    PlaylistLoaded(Result<(PlaylistDetail, bool), String>),
    PlaylistAppended {
        playlist_id: String,
        tracks: Vec<Track>,
        continuation: Option<String>,
    },
    LikedLoaded(Vec<Track>),
    RecentLoaded(Vec<Track>),
    LocalPlaylists(Vec<LocalPlaylist>),
    PlaylistPickerLoaded {
        track: Track,
        member_playlist_ids: Vec<i64>,
    },
    LocalPlaylistTracks {
        playlist: LocalPlaylist,
        tracks: Vec<Track>,
    },
    SavedCollections(Vec<SavedCollection>),
    Settings(AppSettings),
    StorageStats {
        img_cache_bytes: u64,
        db_bytes: u64,
    },
    HealthBanner(Option<HealthStatus>),
    UpdateAvailable(Option<AppUpdateInfo>),
    UpdateStatus {
        checking: bool,
        downloading: bool,
        progress_pct: u8,
        status_text: String,
    },
    PromptYtDlp,
    Toast(String),
    ImportProgress {
        active: bool,
        done: usize,
        total: usize,
        label: String,
    },
    SleepTimer {
        active: bool,
        label: String,
        mode_index: i32,
    },
    RemoteStatus {
        enabled: bool,
        listening: bool,
        pair_url: String,
        display_addr: String,
        clients_count: usize,
        qr_rgba: Vec<u8>,
        qr_size: u32,
        error: Option<String>,
    },
    MiniPlayerVisible(bool),
    ShowMainWindow,
    /// Releases off-screen decoded UI image models when hidden in the system tray.
    ReleaseHiddenUiMemory,
    /// Re-hydrates visible list/card thumbnails from local disk cache after restoring from tray.
    RestoreHiddenUiThumbs,
    QuitApp,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_thumb_url_resize_and_normalize() {
        let raw = "https://lh3.googleusercontent.com/abc123XYZ=w544-h544-l90-rj";
        assert_eq!(
            resize_thumb_url(raw, 120),
            "https://lh3.googleusercontent.com/abc123XYZ=w120-h120-l90-rj"
        );
        assert_eq!(
            normalize_thumb_key(raw),
            "https://lh3.googleusercontent.com/abc123XYZ"
        );
        assert_eq!(
            normalize_thumb_key(&resize_thumb_url(raw, 40)),
            normalize_thumb_key(&resize_thumb_url(raw, 544))
        );
    }

    #[test]
    fn test_mini_player_snap() {
        assert_eq!(MiniPlayerSize::snap_from(295, 70), MiniPlayerSize::Pill);
        assert_eq!(MiniPlayerSize::snap_from(390, 140), MiniPlayerSize::Card);
        assert_eq!(MiniPlayerSize::snap_from(330, 380), MiniPlayerSize::Square);
    }

    #[test]
    fn test_inline_completion_suffix() {
        let cands = ["Geolier", "Geolier - Per Noi", "Daft Punk"];
        assert_eq!(compute_inline_completion_suffix("geo", cands), "lier");
        assert_eq!(
            compute_inline_completion_suffix("Geolier", cands),
            " - Per Noi"
        );
        assert_eq!(compute_inline_completion_suffix("   ", cands), "");
        assert_eq!(compute_inline_completion_suffix("xyz", cands), "");
    }
}
