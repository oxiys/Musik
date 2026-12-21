#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod controller;
mod i18n;
mod updater;

use anyhow::Result;
use bridge::{AppWindow, MiniPlayerWindow, TrayMenuWindow, UiBridge};
use controller::AppController;
use glassmusic_core::{Command, ThemeMode, UiPatch};
use glassmusic_lyrics::LyricsClient;
use glassmusic_player::MpvPlayer;
use glassmusic_store::{AppPaths, ImageCache, Store};
use glassmusic_win::{
    SingleInstanceGuard, SingleInstanceOutcome, get_private_working_set_mb, install_panic_hook,
    is_system_dark_mode, is_system_transparency_enabled, set_process_aumid,
};
use glassmusic_yt::{RangeProxy, YtClient};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

fn main() -> Result<()> {
    let startup_t0 = Instant::now();
    let paths = AppPaths::default_app_paths()?;
    let _log_guard = init_logging(&paths.logs_dir);
    prune_old_logs(&paths.logs_dir, 7);

    install_panic_hook(paths.logs_dir.clone());
    set_process_aumid("Musik.App");

    // Command channel from UI / Tray / SMTC / Single-instance IPC -> AppController
    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel::<Command>();

    // Single-instance check (Mutex + WM_COPYDATA) before heavy initialization
    let cli_arg = std::env::args().nth(1);
    let bridge_slot: Arc<std::sync::Mutex<Option<()>>> = Arc::new(std::sync::Mutex::new(None));
    let _ = &bridge_slot;

    let cmd_ipc = cmd_tx.clone();
    let on_arg = Arc::new(move |arg: String| {
        let _ = cmd_ipc.send(Command::HandleExternalArg(arg));
    });

    // Theme refresh bridge slot filled once UI exists
    type ThemeRefreshSlot = Arc<std::sync::Mutex<Option<Box<dyn Fn() + Send + Sync>>>>;
    let theme_refresh_tx: ThemeRefreshSlot = Arc::new(std::sync::Mutex::new(None));
    let theme_slot_cb = Arc::clone(&theme_refresh_tx);
    let on_theme_change = Arc::new(move || {
        if let Ok(guard) = theme_slot_cb.lock()
            && let Some(ref f) = *guard
        {
            f();
        }
    });

    let _single_instance =
        match SingleInstanceGuard::acquire(cli_arg.as_deref(), on_arg, on_theme_change) {
            SingleInstanceOutcome::ForwardedToExisting => {
                return Ok(());
            }
            SingleInstanceOutcome::Primary(guard) => guard,
        };

    // Tokio runtime with strictly 2 worker threads (Section 3 principle 5)
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("glassmusic-tokio")
        .enable_all()
        .build()?;

    // SQLite store + persisted settings
    let store = Store::open(&paths.db_path)?;
    let settings = rt.block_on(store.load_settings()).unwrap_or_default();

    // Single shared reqwest::Client for images, LRCLIB, RangeProxy, and HEAD/Range verification
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .pool_max_idle_per_host(6)
        .build()?;

    let images = ImageCache::new(http.clone(), &paths.img_cache_dir);
    let proxy = rt.block_on(RangeProxy::start(http.clone()))?;
    let rp_storage = paths.data_dir.join("rustypipe");
    let _ = std::fs::create_dir_all(&rp_storage);
    let yt = YtClient::new(
        http.clone(),
        rp_storage,
        settings.visitor_data.clone(),
        paths.yt_dlp_path(),
        None,
    )?;
    let lyrics_client = LyricsClient::new(http);

    // Single libmpv handle on its dedicated OS thread (gracefully optional if DLL missing)
    let player = match MpvPlayer::spawn(None) {
        Ok(p) => Some(p),
        Err(err) => {
            warn!("libmpv initialization failed: {err}");
            None
        }
    };

    // Configure Slint Winit backend:
    // - The frameless Dynamic Island ALWAYS gets per-pixel transparency and `resizable = false`
    //   (preventing winit from adding resize borders / HTTOP hit-testing at the top edge).
    // - The main window only enables transparency when Windows Transparency Effects are active
    //   so opaque mode uses fast dirty-rect rendering.
    let renderer_name = std::env::var("GLASSMUSIC_RENDERER").unwrap_or_else(|_| "software".into());
    let transparency_enabled = is_system_transparency_enabled();
    let backend = i_slint_backend_winit::Backend::builder()
        .with_renderer_name(renderer_name)
        .with_window_attributes_hook(move |attrs| {
            let is_frameless_popup =
                !attrs.decorations || attrs.title == "Musik Island" || attrs.title == "Musik Tray";
            if is_frameless_popup {
                attrs.with_transparent(true).with_resizable(false)
            } else if transparency_enabled {
                attrs.with_transparent(true)
            } else {
                attrs
            }
        })
        .build()
        .map_err(|e| anyhow::anyhow!("Slint winit backend init failed: {e}"))?;
    slint::platform::set_platform(Box::new(backend))
        .map_err(|e| anyhow::anyhow!("set_platform failed: {e}"))?;

    let app = AppWindow::new()?;
    let mini = MiniPlayerWindow::new()?;
    let tray_menu = TrayMenuWindow::new()?;

    // Show main window first so Win32 HWND is created before DWM/SMTC attachment
    app.show()?;

    // Register thread-local bridge slot before TrayController emits any callback
    thread_local! {
        static UI_BRIDGE_TL: RefCell<Option<Rc<RefCell<UiBridge>>>> = const { RefCell::new(None) };
    }

    let bridge: Rc<RefCell<UiBridge>> = UiBridge::init(
        &app,
        &mini,
        &tray_menu,
        cmd_tx.clone(),
        rt.handle().clone(),
        images.clone(),
        settings.clone(),
    );

    UI_BRIDGE_TL.with(|slot| {
        *slot.borrow_mut() = Some(Rc::clone(&bridge));
    });
    // Wire tray events safely onto the UI thread now that UI_BRIDGE_TL is populated
    bridge.borrow_mut().attach_tray(Arc::new(|action| {
        let _ = slint::invoke_from_event_loop(move || {
            UI_BRIDGE_TL.with(|slot| {
                if let Some(ref br) = *slot.borrow() {
                    br.borrow_mut().handle_tray_action(action);
                }
            });
        });
    }));
    // Attach Win32 HWND (DWM Mica + SMTC) on first event-loop tick once winit has created the native HWND
    let _hwnd_attach_timer = {
        let t = slint::Timer::default();
        t.start(
            slint::TimerMode::SingleShot,
            Duration::from_millis(50),
            move || {
                UI_BRIDGE_TL.with(|slot| {
                    if let Some(ref br) = *slot.borrow() {
                        br.borrow_mut().attach_main_hwnd();
                    }
                });
            },
        );
        t
    };
    if let Ok(mut guard) = theme_refresh_tx.lock() {
        *guard = Some(Box::new(|| {
            let _ = slint::invoke_from_event_loop(|| {
                UI_BRIDGE_TL.with(|slot| {
                    if let Some(ref br) = *slot.borrow() {
                        br.borrow_mut().refresh_system_theme();
                    }
                });
            });
        }));
    }

    // Patch dispatcher: marshals granular UiPatch updates safely onto the Slint UI thread
    let emit = Arc::new(move |patch: UiPatch| {
        let _ = slint::invoke_from_event_loop(move || {
            UI_BRIDGE_TL.with(|slot| {
                if let Some(ref br) = *slot.borrow() {
                    br.borrow_mut().apply_patch(patch);
                }
            });
        });
    });

    let dark_mode = match settings.theme {
        ThemeMode::System => is_system_dark_mode(),
        ThemeMode::Dark => true,
        ThemeMode::Light => false,
    };

    // Spawn core AppController on the 2-worker Tokio runtime
    let (shutdown_tx, shutdown_rx) = std::sync::mpsc::sync_channel::<()>(1);
    rt.block_on(AppController::spawn(
        paths,
        store,
        images,
        yt,
        proxy,
        lyrics_client,
        player,
        settings,
        dark_mode,
        cmd_tx.clone(),
        cmd_rx,
        emit,
        shutdown_tx,
    ));

    // Handle initial external deep-link / YouTube Music URL argument if launched with one
    if let Some(arg) = cli_arg {
        let _ = cmd_tx.send(Command::HandleExternalArg(arg));
    }

    let cold_ms = startup_t0.elapsed().as_millis();
    let ram_mb = get_private_working_set_mb();
    info!(
        cold_start_ms = cold_ms,
        ram_private_mb = format!("{ram_mb:.1}"),
        "Musik window ready"
    );

    // Optional automated benchmark exit (`GLASSMUSIC_BENCH_SECS=N`) for `scripts/measure.ps1`
    let _bench_timer = if let Ok(secs_str) = std::env::var("GLASSMUSIC_BENCH_SECS") {
        if let Ok(secs) = secs_str.parse::<u64>() {
            let cmd_q = cmd_tx.clone();
            let t = slint::Timer::default();
            t.start(
                slint::TimerMode::SingleShot,
                Duration::from_secs(secs),
                move || {
                    let ram = get_private_working_set_mb();
                    info!(
                        ram_private_mb = format!("{ram:.1}"),
                        "Benchmark window closing"
                    );
                    let _ = cmd_q.send(Command::Quit);
                    let _ = slint::quit_event_loop();
                },
            );
            Some(t)
        } else {
            None
        }
    } else {
        None
    };

    // Run Slint UI / Win32 message loop until explicit Quit
    slint::run_event_loop_until_quit()?;

    // 1. Immediately hide all windows so the user gets instant feedback
    let _ = tray_menu.hide();
    let _ = mini.hide();
    let _ = app.hide();

    // 2. Request graceful controller shutdown (idempotent if already sent from tray/close)
    let _ = cmd_tx.send(Command::Quit);

    // 3. Immediately drop Windows tray icon & SMTC so no ghost icon lingers during flush
    bridge.borrow_mut().detach_system_integrations();
    drop(bridge);
    UI_BRIDGE_TL.with(|slot| {
        *slot.borrow_mut() = None;
    });

    // 4. Wait up to 2s for queue/settings flush, libmpv stop, and SQLite PRAGMA optimize
    if shutdown_rx.recv_timeout(Duration::from_secs(2)).is_err() {
        warn!("AppController graceful shutdown timed out after 2s");
    }

    // 5. Release Tokio runtime, single-instance mutex/IPC window, and flush logs
    rt.shutdown_timeout(Duration::from_millis(400));
    drop(_single_instance);
    info!("Musik exited cleanly");
    drop(_log_guard);

    // Deterministic process termination so stray third-party DLL threads (libmpv/WinRT COM)
    // can never leave a zombie Musik.exe process behind in Task Manager.
    std::process::exit(0);
}

fn init_logging(logs_dir: &Path) -> tracing_appender::non_blocking::WorkerGuard {
    let file_appender = tracing_appender::rolling::daily(logs_dir, "glassmusic.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,rustypipe=warn,hyper=warn,reqwest=warn"));

    let file_layer = tracing_subscriber::fmt::layer()
        .with_writer(non_blocking)
        .with_ansi(false);

    #[cfg(debug_assertions)]
    {
        let stdout_layer = tracing_subscriber::fmt::layer().with_target(true);
        let _ = tracing_subscriber::registry()
            .with(filter)
            .with(file_layer)
            .with(stdout_layer)
            .try_init();
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = tracing_subscriber::registry()
            .with(filter)
            .with(file_layer)
            .try_init();
    }

    guard
}

fn prune_old_logs(logs_dir: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(logs_dir) else {
        return;
    };
    let mut logs: Vec<_> = entries
        .filter_map(Result::ok)
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("glassmusic.log")
        })
        .filter_map(|e| {
            let modified = e.metadata().ok()?.modified().ok()?;
            Some((e.path(), modified))
        })
        .collect();
    if logs.len() <= keep {
        return;
    }
    logs.sort_by_key(|(_, m)| *m);
    let remove_count = logs.len().saturating_sub(keep);
    for (path, _) in logs.into_iter().take(remove_count) {
        let _ = std::fs::remove_file(path);
    }
}
