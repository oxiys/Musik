use std::sync::Arc;
use tracing::{info, warn};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

/// High-level interactions emitted from the Windows system tray icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    /// Right-click or left-click on the tray icon: toggle the custom Apple-style popup menu at `(x, y)`.
    ToggleMenu { x: i32, y: i32 },
    /// Left double-click on the tray icon: restore and focus the main Musik window immediately.
    ShowMainWindow,
}

/// Windows system tray icon running on the UI thread message pump.
/// Uses a custom Slint Apple-style popup (`TrayMenuWindow`) instead of the legacy Win32 `HMENU`.
pub struct TrayController {
    _tray: TrayIcon,
}

impl Drop for TrayController {
    fn drop(&mut self) {
        TrayIconEvent::set_event_handler(None::<fn(TrayIconEvent)>);
    }
}

impl TrayController {
    pub fn new(on_action: Arc<dyn Fn(TrayAction) + Send + Sync + 'static>) -> Result<Self, String> {
        let icon = build_tray_icon()?;

        let tray = TrayIconBuilder::new()
            .with_tooltip("Musik")
            .with_icon(icon)
            .build()
            .map_err(|e| format!("TrayIconBuilder failed: {e}"))?;

        TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| match ev {
            TrayIconEvent::Click {
                button: MouseButton::Right | MouseButton::Left,
                button_state: MouseButtonState::Up,
                position,
                ..
            } => {
                on_action(TrayAction::ToggleMenu {
                    x: position.x.round() as i32,
                    y: position.y.round() as i32,
                });
            }
            TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } => {
                on_action(TrayAction::ShowMainWindow);
            }
            _ => {}
        }));

        info!("System tray icon initialized (custom Apple popup mode)");
        Ok(Self { _tray: tray })
    }

    pub fn update_now_playing(&self, title: &str, artist: &str, _is_playing: bool) {
        let tooltip = if title.is_empty() {
            String::from("Musik")
        } else if artist.is_empty() {
            format!("Musik — {title}")
        } else {
            format!("Musik — {title} · {artist}")
        };
        if let Err(err) = self._tray.set_tooltip(Some(tooltip)) {
            warn!("Failed to update tray tooltip: {err}");
        }
    }
}

const MUSIK_TRAY_ICON_SIZE: u32 = 32;
const MUSIK_TRAY_ICON_RGBA: &[u8] = include_bytes!("../../../assets/musik-tray-32.rgba");

/// Loads the embedded 32x32 RGBA Musik logo for the Windows system tray.
pub fn build_tray_icon() -> Result<Icon, String> {
    Icon::from_rgba(
        MUSIK_TRAY_ICON_RGBA.to_vec(),
        MUSIK_TRAY_ICON_SIZE,
        MUSIK_TRAY_ICON_SIZE,
    )
    .map_err(|e| format!("{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_musik_tray_icon_has_expected_rgba_dimensions() {
        assert_eq!(
            MUSIK_TRAY_ICON_RGBA.len(),
            (MUSIK_TRAY_ICON_SIZE * MUSIK_TRAY_ICON_SIZE * 4) as usize
        );
        assert!(
            MUSIK_TRAY_ICON_RGBA
                .as_chunks::<4>()
                .0
                .iter()
                .any(|px| px[3] > 200),
            "tray icon must have visible opaque pixels"
        );
    }
}
