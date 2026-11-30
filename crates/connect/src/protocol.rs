use glassmusic_core::{
    Command, EnqueuePos, EqPreset, LyricLine, PlayState, RepeatMode, Rgb, SleepTimerMode, Track,
    TrackId, resize_thumb_url,
};
use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Wire protocol version shared between Musik Desktop, Mobile PWA (Stage 1),
/// and future native Android Musik Connect clients (Stage 2).
pub const PROTOCOL_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_id: String,
    pub artist_id: String,
    pub duration_s: u32,
    pub thumb_url: String,
    pub cover_url: String,
}

impl RemoteTrack {
    pub fn from_track(t: &Track) -> Self {
        Self {
            id: t.id.as_str().to_owned(),
            title: t.title.clone(),
            artist: t.artist_display(),
            album: t.album_title().unwrap_or("").to_owned(),
            album_id: t.album_id().unwrap_or("").to_owned(),
            artist_id: t.primary_artist_id().unwrap_or("").to_owned(),
            duration_s: t.duration_s,
            thumb_url: resize_thumb_url(&t.thumb, 140),
            cover_url: resize_thumb_url(&t.thumb, 544),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteState {
    pub protocol: u32,
    pub device_name: String,
    pub now_playing: Option<RemoteTrack>,
    pub liked: bool,
    pub play_state: String,
    pub play_when_ready: bool,
    pub pos_ms: u64,
    pub dur_ms: u64,
    pub updated_at_ms: u64,
    pub volume: f32,
    pub muted: bool,
    pub shuffle: bool,
    pub repeat: String,
    pub accent: [u8; 3],
    pub codec_badge: String,
    pub sleep_timer_active: bool,
    pub sleep_timer_mode: i32,
    pub sleep_timer_label: String,
    pub eq_preset: i32,
    pub queue: Vec<RemoteTrack>,
    pub queue_index: Option<usize>,
    pub lyrics_kind: String,
    pub lyrics_provider: String,
    pub lyrics_lines: Vec<LyricLine>,
    pub lyrics_plain: String,
    pub lyrics_active_index: i32,
}

impl RemoteState {
    pub fn new(device_name: String) -> Self {
        let accent = Rgb::default();
        Self {
            protocol: PROTOCOL_VERSION,
            device_name,
            now_playing: None,
            liked: false,
            play_state: String::from("idle"),
            play_when_ready: false,
            pos_ms: 0,
            dur_ms: 0,
            updated_at_ms: now_unix_ms(),
            volume: 0.8,
            muted: false,
            shuffle: false,
            repeat: String::from("off"),
            accent: [accent.r, accent.g, accent.b],
            codec_badge: String::new(),
            sleep_timer_active: false,
            sleep_timer_mode: 0,
            sleep_timer_label: String::new(),
            eq_preset: 0,
            queue: Vec::new(),
            queue_index: None,
            lyrics_kind: String::from("none"),
            lyrics_provider: String::new(),
            lyrics_lines: Vec::new(),
            lyrics_plain: String::new(),
            lyrics_active_index: -1,
        }
    }

    pub fn touch(&mut self) {
        self.updated_at_ms = now_unix_ms();
    }

    pub fn set_play_state(&mut self, state: &PlayState, play_when_ready: bool) {
        self.play_state = match state {
            PlayState::Idle => "idle",
            PlayState::Loading => "loading",
            PlayState::Playing => "playing",
            PlayState::Paused => "paused",
            PlayState::Buffering => "buffering",
            PlayState::Ended => "ended",
            PlayState::Error(_) => "error",
        }
        .to_owned();
        self.play_when_ready = play_when_ready;
        self.touch();
    }

    pub fn set_repeat(&mut self, repeat: RepeatMode) {
        self.repeat = match repeat {
            RepeatMode::Off => "off",
            RepeatMode::All => "all",
            RepeatMode::One => "one",
        }
        .to_owned();
    }
}

pub fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum RemoteCommand {
    PlayPause,
    Play,
    Pause,
    Next,
    Previous,
    SeekMs {
        ms: u64,
    },
    SeekRelativeS {
        delta_s: i64,
    },
    SetVolume {
        volume: f32,
    },
    ToggleMute,
    ToggleShuffle,
    CycleRepeat,
    ToggleLikeCurrent,
    ToggleLikeTrack {
        track_id: String,
    },
    PlayQueueIndex {
        index: usize,
    },
    MoveQueueItem {
        from: usize,
        to: usize,
    },
    RemoveQueueItem {
        index: usize,
    },
    ClearQueue,
    SetSleepTimer {
        mode: i32,
    },
    SetEqPreset {
        preset: i32,
    },
    PlayTrack {
        track: Track,
    },
    EnqueueTrack {
        track: Track,
        #[serde(default)]
        next: bool,
    },
    PlayLiked {
        index: usize,
    },
    PlayRecent {
        index: usize,
    },
    PlayLocalPlaylist {
        playlist_id: i64,
        #[serde(default)]
        index: usize,
        #[serde(default)]
        shuffle: bool,
    },
    PlayCollection {
        kind: String,
        id: String,
        #[serde(default)]
        index: usize,
        #[serde(default)]
        shuffle: bool,
    },
}

/// Maps an incoming Musik Connect wire command into a desktop `glassmusic_core::Command`.
pub fn map_remote_command(rcmd: RemoteCommand, current_track_id: Option<&str>) -> Option<Command> {
    Some(match rcmd {
        RemoteCommand::PlayPause => Command::PlayPause,
        RemoteCommand::Play => Command::Play,
        RemoteCommand::Pause => Command::Pause,
        RemoteCommand::Next => Command::Next,
        RemoteCommand::Previous => Command::Previous,
        RemoteCommand::SeekMs { ms } => Command::Seek(Duration::from_millis(ms)),
        RemoteCommand::SeekRelativeS { delta_s } => Command::SeekRelative(delta_s),
        RemoteCommand::SetVolume { volume } => Command::SetVolume(volume.clamp(0.0, 1.0)),
        RemoteCommand::ToggleMute => Command::ToggleMute,
        RemoteCommand::ToggleShuffle => Command::ToggleShuffle,
        RemoteCommand::CycleRepeat => Command::CycleRepeat,
        RemoteCommand::ToggleLikeCurrent => {
            let id = current_track_id?;
            if id.is_empty() {
                return None;
            }
            Command::ToggleLike(TrackId::new(id))
        }
        RemoteCommand::ToggleLikeTrack { track_id } => {
            if track_id.trim().is_empty() {
                return None;
            }
            Command::ToggleLike(TrackId::new(track_id))
        }
        RemoteCommand::PlayQueueIndex { index } => Command::PlayQueueIndex(index),
        RemoteCommand::MoveQueueItem { from, to } => Command::MoveQueueItem { from, to },
        RemoteCommand::RemoveQueueItem { index } => Command::RemoveQueueItem(index),
        RemoteCommand::ClearQueue => Command::ClearQueue,
        RemoteCommand::SetSleepTimer { mode } => {
            Command::SetSleepTimer(SleepTimerMode::from_index(mode))
        }
        RemoteCommand::SetEqPreset { preset } => Command::SetEqPreset(EqPreset::from_index(preset)),
        RemoteCommand::PlayTrack { track } => Command::StartRadio(track),
        RemoteCommand::EnqueueTrack { track, next } => Command::Enqueue {
            tracks: vec![track],
            pos: if next {
                EnqueuePos::Next
            } else {
                EnqueuePos::End
            },
        },
        RemoteCommand::PlayLiked { index } => Command::PlayLikedIndex(index),
        RemoteCommand::PlayRecent { index } => Command::PlayRecentIndex(index),
        RemoteCommand::PlayLocalPlaylist {
            playlist_id,
            index,
            shuffle,
        } => Command::PlayLocalPlaylist {
            playlist_id,
            index,
            shuffle,
        },
        RemoteCommand::PlayCollection {
            kind,
            id,
            index,
            shuffle,
        } => Command::PlayRemoteCollection {
            kind,
            id,
            index,
            shuffle,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_remote_command_json_roundtrip_and_mapping() {
        let json = r#"{"cmd":"seek_ms","ms":42500}"#;
        let parsed: RemoteCommand = serde_json::from_str(json).expect("parse seek_ms");
        let cmd = map_remote_command(parsed, Some("abc123")).expect("mapped command");
        assert!(matches!(cmd, Command::Seek(d) if d == Duration::from_millis(42500)));

        let like_json = r#"{"cmd":"toggle_like_current"}"#;
        let parsed_like: RemoteCommand = serde_json::from_str(like_json).expect("parse like");
        assert!(map_remote_command(parsed_like.clone(), None).is_none());
        let mapped_like = map_remote_command(parsed_like, Some("vid42")).expect("mapped like");
        assert!(matches!(mapped_like, Command::ToggleLike(id) if id.as_str() == "vid42"));

        let vol_json = r#"{"cmd":"set_volume","volume":1.8}"#;
        let parsed_vol: RemoteCommand = serde_json::from_str(vol_json).expect("parse vol");
        let mapped_vol = map_remote_command(parsed_vol, None).expect("mapped vol");
        assert!(matches!(mapped_vol, Command::SetVolume(v) if (v - 1.0).abs() < 1e-6));
    }
}
