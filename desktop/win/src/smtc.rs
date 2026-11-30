use glassmusic_core::{Command, PlayState, Track};
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
};
use std::ffi::c_void;
use std::sync::Arc;
use std::time::Duration;
use tracing::{info, warn};

/// Windows System Media Transport Controls (SMTC) controller via `souvlaki`.
/// Exposes track metadata, cover art, playback controls, and media keys in the Windows volume OSD
/// and lock screen.
pub struct SmtcController {
    controls: MediaControls,
}

impl SmtcController {
    pub fn new(
        hwnd: *mut c_void,
        on_command: Arc<dyn Fn(Command) + Send + Sync + 'static>,
    ) -> Result<Self, String> {
        let config = PlatformConfig {
            dbus_name: "musik",
            display_name: "Musik",
            hwnd: Some(hwnd),
        };
        let mut controls = MediaControls::new(config).map_err(|e| format!("{e:?}"))?;
        controls
            .attach(move |event: MediaControlEvent| match event {
                MediaControlEvent::Play => on_command(Command::Play),
                MediaControlEvent::Pause => on_command(Command::Pause),
                MediaControlEvent::Toggle => on_command(Command::PlayPause),
                MediaControlEvent::Next => on_command(Command::Next),
                MediaControlEvent::Previous => on_command(Command::Previous),
                MediaControlEvent::Stop => on_command(Command::Pause),
                MediaControlEvent::SetPosition(MediaPosition(pos)) => {
                    on_command(Command::Seek(pos))
                }
                MediaControlEvent::SeekBy(dir, delta) => {
                    let secs = delta.as_secs() as i64;
                    let signed = match dir {
                        souvlaki::SeekDirection::Forward => secs,
                        souvlaki::SeekDirection::Backward => -secs,
                    };
                    on_command(Command::SeekRelative(signed));
                }
                _ => {}
            })
            .map_err(|e| format!("{e:?}"))?;

        info!("Windows SMTC media controls attached");
        Ok(Self { controls })
    }

    pub fn set_metadata(&mut self, track: Option<&Track>) {
        match track {
            Some(t) => {
                let artist = t.artist_display();
                let cover = t.thumb_sized(300);
                let meta = MediaMetadata {
                    title: Some(t.title.as_str()),
                    artist: Some(artist.as_str()),
                    album: t.album_title(),
                    cover_url: (!cover.is_empty()).then_some(cover.as_str()),
                    duration: (t.duration_s > 0)
                        .then(|| Duration::from_secs(u64::from(t.duration_s))),
                };
                if let Err(err) = self.controls.set_metadata(meta) {
                    warn!("SMTC set_metadata failed: {err:?}");
                }
            }
            None => {
                let _ = self.controls.set_playback(MediaPlayback::Stopped);
            }
        }
    }

    pub fn set_playback(&mut self, state: &PlayState, pos_ms: u64) {
        let progress = Some(MediaPosition(Duration::from_millis(pos_ms)));
        let pb = match state {
            PlayState::Playing | PlayState::Buffering | PlayState::Loading => {
                MediaPlayback::Playing { progress }
            }
            PlayState::Paused => MediaPlayback::Paused { progress },
            PlayState::Idle | PlayState::Ended | PlayState::Error(_) => MediaPlayback::Stopped,
        };
        if let Err(err) = self.controls.set_playback(pb) {
            warn!("SMTC set_playback failed: {err:?}");
        }
    }
}
