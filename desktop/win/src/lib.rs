pub mod diagnostics;
pub mod dwm;
pub mod file_dialog;
pub mod single_instance;
pub mod smtc;
pub mod tray;

pub use diagnostics::{
    copy_text_to_clipboard, get_private_working_set_mb, install_panic_hook,
    open_folder_in_explorer, open_url_in_browser, set_auto_start, set_process_aumid,
    trim_process_memory,
};
pub use dwm::{
    CornerStyle, IslandHitBounds, MiniHoverCallback, MiniMoveCallback, TrayMenuBlurCallback,
    TrayMenuPollSnapshot, TrayMenuWatchdog, WindowBackdrop, apply_exe_window_icon,
    apply_window_material, are_animations_enabled, configure_island_window,
    configure_tray_menu_window, focus_window, get_cursor_pos, get_system_accent_color,
    get_window_dpi_scale, get_window_rect, install_island_subclass, install_mini_player_subclass,
    install_tray_menu_subclass, is_system_dark_mode, is_system_transparency_enabled,
    island_anchor_position, move_and_resize_window_logical, move_window_snapped,
    set_island_hit_bounds, set_tool_window, set_window_hit_region, set_window_topmost,
    show_tray_menu_at, validate_or_default_mini_rect,
};
pub use file_dialog::{pick_export_json_file, pick_import_file};
pub use single_instance::{SingleInstanceGuard, SingleInstanceOutcome};
pub use smtc::SmtcController;
pub use tray::{TrayAction, TrayController};
