use crate::controller::format_total_duration;
use crate::i18n::{UiLang, apply_i18n};
use glassmusic_core::{
    AccentMode, AlbumCard, AppUpdateInfo, ArtistCard, AudioQuality, Command, EnqueuePos, EqPreset,
    HomeArtistPill, LocalPlaylist, LyricsKind, MiniPlayerSize, PageRef, PlayState, PlaylistCard,
    QueueSource, RepeatMode, Rgb, SavedCollection, SearchFilter, SearchResults, Shelf, ShelfItem,
    SleepTimerMode, ThemeMode, Track, TrackId, TrackKind, UiPatch, best_on_accent,
    build_collage_2x2, compute_inline_completion_suffix, extract_accent, format_duration_ms,
    format_duration_s, generate_composited_backdrop, generate_idle_backdrop, musik_brand_accent,
};
use glassmusic_store::ImageCache;
use glassmusic_win::{
    CornerStyle, IslandHitBounds, SmtcController, TrayAction, TrayController, TrayMenuWatchdog,
    WindowBackdrop, apply_exe_window_icon, apply_window_material, configure_island_window,
    configure_tray_menu_window, copy_text_to_clipboard, focus_window, get_cursor_pos,
    get_system_accent_color, get_window_dpi_scale, get_window_rect, install_island_subclass,
    install_tray_menu_subclass, is_system_dark_mode, island_anchor_position,
    move_and_resize_window_logical, move_window_snapped, open_url_in_browser,
    set_island_hit_bounds, set_window_hit_region, set_window_topmost, show_tray_menu_at,
    trim_process_memory, validate_or_default_mini_rect,
};

/// Fixed logical canvas of the Dynamic Island window (must match `IslandMetrics` in mini-player.slint).
const ISLAND_CANVAS_W: u32 = 452;
const ISLAND_CANVAS_H: u32 = 228;
const ISLAND_TOP_INSET: f32 = 8.0;
/// Duration of the island morph animation; the hit region shrinks only after it completes.
const ISLAND_MORPH_MS: u64 = 500;
/// Fixed logical canvas of the Apple-style tray popup menu (must match `TrayMenuWindow` in tray-menu.slint).
const TRAY_MENU_W: u32 = 252;
const TRAY_MENU_H: u32 = 226;
use i_slint_backend_winit::WinitWindowAccessor;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::{
    Color, ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString,
    Timer, TimerMode, VecModel, Weak,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedSender;
use tracing::{debug, info, warn};

slint::include_modules!();

mod callbacks;
mod helpers;
mod patches;

use callbacks::wire_callbacks;
use helpers::*;

#[derive(Clone, Copy)]
enum TrackListTarget {
    Detail,
    Search,
    Artist,
    Liked,
    Recent,
    Queue,
}

#[derive(Clone, Copy)]
enum CardListTarget {
    SearchAlbums,
    SearchArtists,
    SearchPlaylists,
    ArtistAlbums,
    ArtistSingles,
    ArtistSimilar,
}

#[derive(Clone, Copy)]
enum ShelfFeedTarget {
    Home,
    Explore,
}

/// UI-thread owned state bridging `AppController` (`UiPatch`) and Slint (`AppWindow` + `MiniPlayerWindow`).
pub struct UiBridge {
    app: Weak<AppWindow>,
    mini: Weak<MiniPlayerWindow>,
    tray_menu: Weak<TrayMenuWindow>,
    cmd_tx: UnboundedSender<Command>,
    rt: tokio::runtime::Handle,
    images: ImageCache,

    main_hwnd: Option<isize>,
    mini_hwnd: Option<isize>,
    tray_menu_hwnd: Option<isize>,
    smtc: Option<SmtcController>,
    tray: Option<TrayController>,
    last_smtc_pos_sync: Instant,

    // Cached current page domain lists so click indices & context menu map directly to Track objects
    current_settings: glassmusic_core::AppSettings,
    current_track: Option<Track>,
    current_play_state: PlayState,
    current_pos_ms: u64,
    liked_set: std::collections::HashSet<TrackId>,
    home_tracks_by_id: HashMap<String, Track>,
    search_tracks: Vec<Track>,
    search_results: Option<SearchResults>,
    search_history_cache: Vec<String>,
    search_suggestions: Vec<String>,
    search_suggestion_items: Vec<ShelfItem>,
    detail_tracks: Vec<Track>,
    detail_continuation: Option<String>,
    detail_collection: Option<SavedCollection>,
    artist_tracks: Vec<Track>,
    liked_tracks: Vec<Track>,
    recent_tracks: Vec<Track>,
    local_playlists_cache: Vec<LocalPlaylist>,
    picker_track: Option<Track>,
    picker_member_ids: Vec<i64>,
    home_top_artists_cache: Vec<HomeArtistPill>,
    home_heavy_rotation_cache: Vec<Track>,
    home_for_you_cache: Vec<Track>,
    pending_update: Option<AppUpdateInfo>,
    saved_collections_cache: Vec<SavedCollection>,
    queue_tracks: Vec<Track>,
    lyrics_lines: Vec<glassmusic_core::LyricLine>,
    page_generation: u64,
    thumb_gen: Arc<AtomicU64>,

    // Client-side filter/sort mappings (UI row idx -> domain Vec idx)
    library_filter: String,
    library_sort: i32,
    detail_filter: String,
    detail_sort: i32,
    liked_view_indices: Vec<usize>,
    recent_view_indices: Vec<usize>,
    detail_view_indices: Vec<usize>,

    // Incremental models owned by the UI thread
    detail_model: Rc<VecModel<TrackRow>>,
    search_tracks_model: Rc<VecModel<TrackRow>>,
    artist_tracks_model: Rc<VecModel<TrackRow>>,
    liked_model: Rc<VecModel<TrackRow>>,
    recent_model: Rc<VecModel<TrackRow>>,
    queue_model: Rc<VecModel<TrackRow>>,

    toast_timer: Timer,
    mini_attach_timer: Timer,
    mini_initialized: bool,
    self_weak: std::rc::Weak<RefCell<Self>>,

    // Visual theme & single-layer pre-composited backdrop state
    dwm_active: bool,
    dark_mode: bool,
    sys_accent: Rgb,
    last_cover_accent: Option<Rgb>,
    last_cover_rgba: Option<(u32, u32, Vec<u8>)>,

    // Non-modal cursor-delta mini player drag state
    mini_drag_anchor: Option<(i32, i32, i32, i32)>,
    mini_drag_moved: bool,
    mini_last_pos: Option<(i32, i32)>,

    // Dynamic Island hit-region state: logical (w, h, r) currently applied + delayed shrink timer
    island_region: Option<(f32, f32, f32)>,
    island_region_timer: Timer,

    // Apple-style tray popup state
    tray_menu_initialized: bool,
    tray_menu_visible: bool,
    tray_menu_opened_at: Arc<std::sync::Mutex<Option<Instant>>>,
    tray_menu_closed_at: Option<Instant>,
    tray_menu_watchdog: Option<TrayMenuWatchdog>,
    tray_menu_watch_timer: Timer,
    tray_menu_attach_timer: Timer,
}

impl UiBridge {
    pub fn init(
        app: &AppWindow,
        mini: &MiniPlayerWindow,
        tray_menu: &TrayMenuWindow,
        cmd_tx: UnboundedSender<Command>,
        rt: tokio::runtime::Handle,
        images: ImageCache,
        initial_settings: glassmusic_core::AppSettings,
    ) -> Rc<RefCell<Self>> {
        let app_weak = app.as_weak();
        let mini_weak = mini.as_weak();
        let tray_menu_weak = tray_menu.as_weak();

        // Extract main window HWND after first show-preparation
        let main_hwnd = extract_hwnd(app.window());
        let dark = resolve_dark_mode(initial_settings.theme);
        let anim = initial_settings.animations;
        let sys_accent = get_system_accent_color();

        let dwm_ok = main_hwnd
            .map(|h| {
                apply_window_material(
                    h as *mut c_void,
                    WindowBackdrop::Mica,
                    dark,
                    CornerStyle::Round,
                )
            })
            .unwrap_or(false);

        apply_theme_globals(app, mini, Some(tray_menu), dark, dwm_ok, anim, sys_accent);
        apply_i18n(
            app,
            Some(mini),
            Some(tray_menu),
            UiLang::from_setting(&initial_settings.language),
        );

        // Attach SMTC to main window HWND
        let cmd_for_smtc = cmd_tx.clone();
        let smtc = main_hwnd.and_then(|h| {
            SmtcController::new(
                h as *mut c_void,
                Arc::new(move |cmd| {
                    let _ = cmd_for_smtc.send(cmd);
                }),
            )
            .map_err(|e| warn!("SMTC init skipped: {e}"))
            .ok()
        });

        let detail_model = Rc::new(VecModel::default());
        let search_tracks_model = Rc::new(VecModel::default());
        let artist_tracks_model = Rc::new(VecModel::default());
        let liked_model = Rc::new(VecModel::default());
        let recent_model = Rc::new(VecModel::default());
        let queue_model = Rc::new(VecModel::default());

        let ui = app.global::<AppUi>();
        ui.set_detail_tracks(ModelRc::from(detail_model.clone()));
        ui.set_search_tracks(ModelRc::from(search_tracks_model.clone()));
        ui.set_artist_tracks(ModelRc::from(artist_tracks_model.clone()));
        ui.set_liked_tracks(ModelRc::from(liked_model.clone()));
        ui.set_recent_tracks(ModelRc::from(recent_model.clone()));
        ui.set_queue_items(ModelRc::from(queue_model.clone()));

        let bridge = Rc::new(RefCell::new(Self {
            app: app_weak,
            mini: mini_weak,
            tray_menu: tray_menu_weak,
            cmd_tx,
            rt,
            images,
            main_hwnd,
            mini_hwnd: None,
            tray_menu_hwnd: None,
            smtc,
            tray: None,
            last_smtc_pos_sync: Instant::now(),
            current_settings: initial_settings,
            current_track: None,
            current_play_state: PlayState::Idle,
            current_pos_ms: 0,
            liked_set: Default::default(),
            home_tracks_by_id: HashMap::new(),
            search_tracks: Vec::new(),
            search_results: None,
            search_history_cache: Vec::new(),
            search_suggestions: Vec::new(),
            search_suggestion_items: Vec::new(),
            detail_tracks: Vec::new(),
            detail_continuation: None,
            detail_collection: None,
            artist_tracks: Vec::new(),
            liked_tracks: Vec::new(),
            recent_tracks: Vec::new(),
            local_playlists_cache: Vec::new(),
            picker_track: None,
            picker_member_ids: Vec::new(),
            home_top_artists_cache: Vec::new(),
            home_heavy_rotation_cache: Vec::new(),
            home_for_you_cache: Vec::new(),
            pending_update: None,
            saved_collections_cache: Vec::new(),
            queue_tracks: Vec::new(),
            lyrics_lines: Vec::new(),
            page_generation: 0,
            thumb_gen: Arc::new(AtomicU64::new(0)),
            library_filter: String::new(),
            library_sort: 0,
            detail_filter: String::new(),
            detail_sort: 0,
            liked_view_indices: Vec::new(),
            recent_view_indices: Vec::new(),
            detail_view_indices: Vec::new(),
            detail_model,
            search_tracks_model,
            artist_tracks_model,
            liked_model,
            recent_model,
            queue_model,
            toast_timer: Timer::default(),
            mini_attach_timer: Timer::default(),
            mini_initialized: false,
            self_weak: std::rc::Weak::new(),
            dwm_active: dwm_ok,
            dark_mode: dark,
            sys_accent,
            last_cover_accent: None,
            last_cover_rgba: None,
            mini_drag_anchor: None,
            mini_drag_moved: false,
            mini_last_pos: None,
            island_region: None,
            island_region_timer: Timer::default(),
            tray_menu_initialized: false,
            tray_menu_visible: false,
            tray_menu_opened_at: Arc::new(std::sync::Mutex::new(None)),
            tray_menu_closed_at: None,
            tray_menu_watchdog: None,
            tray_menu_watch_timer: Timer::default(),
            tray_menu_attach_timer: Timer::default(),
        }));

        bridge.borrow_mut().self_weak = Rc::downgrade(&bridge);
        bridge.borrow().apply_effective_accent();
        bridge.borrow().recompute_backdrop();

        wire_callbacks(app, mini, tray_menu, Rc::clone(&bridge));
        bridge
    }

    pub fn attach_tray(&mut self, on_action: Arc<dyn Fn(TrayAction) + Send + Sync + 'static>) {
        self.tray = TrayController::new(on_action)
            .map_err(|e| warn!("Tray init skipped: {e}"))
            .ok();
    }

    pub fn detach_system_integrations(&mut self) {
        self.tray = None;
        self.smtc = None;
    }

    pub fn handle_tray_action(&mut self, action: TrayAction) {
        match action {
            TrayAction::ToggleMenu { x, y } => self.toggle_tray_menu(x, y),
            TrayAction::ShowMainWindow => {
                self.hide_tray_menu();
                let _ = self.cmd_tx.send(Command::ShowMainWindow);
            }
        }
    }

    fn toggle_tray_menu(&mut self, raw_x: i32, raw_y: i32) {
        let elapsed_ok = self
            .tray_menu_opened_at
            .lock()
            .ok()
            .and_then(|g| *g)
            .is_none_or(|t| t.elapsed() >= Duration::from_millis(160));
        if self.tray_menu_visible && elapsed_ok {
            self.hide_tray_menu();
            return;
        }
        // Prevent reopen bounce when clicking the tray icon dismissed the popup on mouse-down
        // and the matching mouse-up arrives moments later.
        if !self.tray_menu_visible
            && self
                .tray_menu_closed_at
                .is_some_and(|t| t.elapsed() < Duration::from_millis(260))
        {
            return;
        }
        let Some(tm) = self.tray_menu.upgrade() else {
            return;
        };
        let (ax, ay) = if raw_x == 0 && raw_y == 0 {
            get_cursor_pos().unwrap_or((raw_x, raw_y))
        } else {
            (raw_x, raw_y)
        };
        tm.window().set_size(slint::LogicalSize::new(
            TRAY_MENU_W as f32,
            TRAY_MENU_H as f32,
        ));
        let _ = tm.show();
        self.tray_menu_visible = true;
        if let Ok(mut g) = self.tray_menu_opened_at.lock() {
            *g = Some(Instant::now());
        }
        self.ensure_tray_menu_configured(&tm);
        if let Some(th) = self.tray_menu_hwnd {
            show_tray_menu_at(th as *mut c_void, ax, ay, TRAY_MENU_W, TRAY_MENU_H);
            if let Ok(mut g) = self.tray_menu_opened_at.lock() {
                *g = Some(Instant::now());
            }
            self.start_tray_menu_watchdog(th, (ax, ay));
            tm.invoke_focus_keys();
        } else {
            let weak_self = self.self_weak.clone();
            let tm_w = self.tray_menu.clone();
            self.tray_menu_attach_timer.start(
                TimerMode::SingleShot,
                Duration::from_millis(25),
                move || {
                    if let (Some(br_rc), Some(tm)) = (weak_self.upgrade(), tm_w.upgrade()) {
                        let mut br = br_rc.borrow_mut();
                        if !br.tray_menu_visible {
                            return;
                        }
                        br.ensure_tray_menu_configured(&tm);
                        if let Some(th) = br.tray_menu_hwnd {
                            show_tray_menu_at(th as *mut c_void, ax, ay, TRAY_MENU_W, TRAY_MENU_H);
                            if let Ok(mut g) = br.tray_menu_opened_at.lock() {
                                *g = Some(Instant::now());
                            }
                            br.start_tray_menu_watchdog(th, (ax, ay));
                            tm.invoke_focus_keys();
                        }
                    }
                },
            );
        }
    }

    fn start_tray_menu_watchdog(&mut self, th: isize, anchor: (i32, i32)) {
        self.tray_menu_watchdog = Some(TrayMenuWatchdog::new(th as *mut c_void, anchor));
        let weak_self = self.self_weak.clone();
        self.tray_menu_watch_timer.start(
            TimerMode::Repeated,
            Duration::from_millis(40),
            move || {
                let Some(br_rc) = weak_self.upgrade() else {
                    return;
                };
                let Ok(mut br) = br_rc.try_borrow_mut() else {
                    return;
                };
                if !br.tray_menu_visible {
                    br.tray_menu_watch_timer.stop();
                    br.tray_menu_watchdog = None;
                    return;
                }
                let should_close = match (br.tray_menu_hwnd, br.tray_menu_watchdog.as_mut()) {
                    (Some(hwnd), Some(wd)) => wd.poll(hwnd as *mut c_void),
                    _ => false,
                };
                if should_close {
                    br.hide_tray_menu();
                }
            },
        );
    }

    fn ensure_tray_menu_configured(&mut self, tm: &TrayMenuWindow) {
        if self.tray_menu_initialized {
            if let Some(th) = self.tray_menu_hwnd {
                configure_tray_menu_window(th as *mut c_void);
            }
            return;
        }
        let Some(th) = extract_hwnd(tm.window()) else {
            return;
        };
        self.tray_menu_hwnd = Some(th);
        self.tray_menu_initialized = true;

        let tm_w = self.tray_menu.clone();
        let opened_at = Arc::clone(&self.tray_menu_opened_at);
        install_tray_menu_subclass(
            th as *mut c_void,
            Arc::new(move || {
                let allow_dismiss = opened_at
                    .lock()
                    .ok()
                    .and_then(|g| *g)
                    .is_none_or(|t| t.elapsed() >= Duration::from_millis(180));
                if allow_dismiss {
                    let _ = tm_w.upgrade_in_event_loop(|tm| tm.invoke_dismiss());
                }
            }),
        );
        configure_tray_menu_window(th as *mut c_void);
    }

    fn hide_tray_menu(&mut self) {
        self.tray_menu_watch_timer.stop();
        self.tray_menu_watchdog = None;
        if self.tray_menu_visible {
            self.tray_menu_closed_at = Some(Instant::now());
        }
        self.tray_menu_visible = false;
        if let Ok(mut g) = self.tray_menu_opened_at.lock() {
            *g = None;
        }
        if let Some(tm) = self.tray_menu.upgrade() {
            let _ = tm.hide();
        }
    }

    fn trigger_quit(&mut self) {
        self.hide_tray_menu();
        if let Some(m) = self.mini.upgrade() {
            let _ = m.hide();
        }
        if let Some(a) = self.app.upgrade() {
            let _ = a.hide();
        }
        let _ = self.cmd_tx.send(Command::Quit);
        let _ = slint::quit_event_loop();
    }

    pub fn attach_main_hwnd(&mut self) {
        if self.main_hwnd.is_some() {
            return;
        }
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let Some(hwnd) = extract_hwnd(app.window()) else {
            warn!("Main window HWND not yet available");
            return;
        };
        self.main_hwnd = Some(hwnd);

        let dark = resolve_dark_mode(self.current_settings.theme);
        let anim = self.current_settings.animations;
        let sys_accent = get_system_accent_color();
        apply_exe_window_icon(hwnd as *mut c_void);
        let dwm_ok = apply_window_material(
            hwnd as *mut c_void,
            WindowBackdrop::Mica,
            dark,
            CornerStyle::Round,
        );
        self.dwm_active = dwm_ok;
        self.dark_mode = dark;
        self.sys_accent = sys_accent;
        if let Some(mini) = self.mini.upgrade() {
            let tm = self.tray_menu.upgrade();
            apply_theme_globals(&app, &mini, tm.as_ref(), dark, dwm_ok, anim, sys_accent);
        }
        self.recompute_backdrop();
        info!(
            dwm_mica = dwm_ok,
            dark, "Main window HWND attached (DWM Mica)"
        );

        if self.smtc.is_none() {
            let cmd_for_smtc = self.cmd_tx.clone();
            match SmtcController::new(
                hwnd as *mut c_void,
                Arc::new(move |cmd| {
                    let _ = cmd_for_smtc.send(cmd);
                }),
            ) {
                Ok(mut smtc) => {
                    if let Some(ref tr) = self.current_track {
                        smtc.set_metadata(Some(tr));
                        smtc.set_playback(&self.current_play_state, self.current_pos_ms);
                    }
                    self.smtc = Some(smtc);
                }
                Err(e) => warn!("SMTC init skipped: {e}"),
            }
        }
    }

    pub fn refresh_system_theme(&mut self) {
        let dark = resolve_dark_mode(self.current_settings.theme);
        let anim = self.current_settings.animations;
        let sys_accent = get_system_accent_color();
        let dwm_ok = self
            .main_hwnd
            .map(|h| {
                apply_window_material(
                    h as *mut c_void,
                    WindowBackdrop::Mica,
                    dark,
                    CornerStyle::Round,
                )
            })
            .unwrap_or(false);
        self.dwm_active = dwm_ok;
        self.dark_mode = dark;
        self.sys_accent = sys_accent;
        if let Some(mh) = self.mini_hwnd {
            configure_island_window(mh as *mut c_void, self.current_settings.mini_pinned);
        }
        if let (Some(app), Some(mini)) = (self.app.upgrade(), self.mini.upgrade()) {
            let tm = self.tray_menu.upgrade();
            apply_theme_globals(&app, &mini, tm.as_ref(), dark, dwm_ok, anim, sys_accent);
            if let Some((cw, ch, ref rgba)) = self.last_cover_rgba {
                self.last_cover_accent = extract_accent(rgba, cw, ch, dark);
            }
        }
        self.apply_effective_accent();
        self.recompute_backdrop();
    }

    fn effective_accent_rgb(&self) -> Rgb {
        match self.current_settings.accent_mode {
            AccentMode::Musik => musik_brand_accent(self.dark_mode),
            AccentMode::System => self.sys_accent,
            AccentMode::Dynamic => self
                .last_cover_accent
                .unwrap_or_else(|| musik_brand_accent(self.dark_mode)),
        }
    }

    fn apply_effective_accent(&self) {
        if let Some(app) = self.app.upgrade() {
            let mini = self.mini.upgrade();
            let tm = self.tray_menu.upgrade();
            apply_accent_globals(
                &app,
                mini.as_ref(),
                tm.as_ref(),
                self.effective_accent_rgb(),
            );
        }
    }

    fn recompute_backdrop(&self) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let mini = self.mini.upgrade();
        let (w, h, rgba) = if let Some((cw, ch, ref cover_rgba)) = self.last_cover_rgba {
            generate_composited_backdrop(
                cover_rgba,
                cw,
                ch,
                self.dark_mode,
                self.current_settings.cover_intensity,
                self.dwm_active,
            )
        } else {
            generate_idle_backdrop(self.effective_accent_rgb(), self.dark_mode, self.dwm_active)
        };
        let img = rgba_to_slint_image(w, h, &rgba);
        self.update_now_playing_globals(&app, mini.as_ref(), |np| {
            let use_b = !np.get_backdrop_use_b();
            if use_b {
                np.set_backdrop_b(img.clone());
            } else {
                np.set_backdrop_a(img.clone());
            }
            np.set_backdrop_use_b(use_b);
            np.set_backdrop_has_image(true);
        });
    }
}
