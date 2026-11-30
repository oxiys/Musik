use std::sync::Arc;
use tracing::{info, warn};

#[cfg(windows)]
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, LRESULT, WPARAM,
};
#[cfg(windows)]
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
#[cfg(windows)]
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
#[cfg(windows)]
use windows::Win32::System::Threading::CreateMutexW;
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, GetMessageW,
    HWND_MESSAGE, MSG, PostMessageW, PostQuitMessage, RegisterClassW, SendMessageW,
    TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COPYDATA, WM_DESTROY,
    WM_SETTINGCHANGE, WNDCLASSW,
};
#[cfg(windows)]
use windows::core::w;

const COPYDATA_ARG_ID: usize = 0x474C_4D53; // "GLMS"

pub enum SingleInstanceOutcome {
    Primary(SingleInstanceGuard),
    ForwardedToExisting,
}

pub struct SingleInstanceGuard {
    #[cfg(windows)]
    mutex: HANDLE,
    #[cfg(windows)]
    msg_hwnd: isize,
    #[cfg(windows)]
    exited_rx: Option<std::sync::mpsc::Receiver<()>>,
    #[cfg(windows)]
    thread: Option<std::thread::JoinHandle<()>>,
}

#[cfg(windows)]
unsafe impl Send for SingleInstanceGuard {}

impl SingleInstanceGuard {
    /// Ensures only one GlassMusic instance runs per user session (`Local\GlassMusic.SingleInstance`).
    /// If already running, forwards `arg` (or `"SHOW"`) via `WM_COPYDATA` and returns `ForwardedToExisting`.
    #[cfg(windows)]
    pub fn acquire(
        arg: Option<&str>,
        on_external_arg: Arc<dyn Fn(String) + Send + Sync + 'static>,
        on_theme_change: Arc<dyn Fn() + Send + Sync + 'static>,
    ) -> SingleInstanceOutcome {
        let mutex = unsafe { CreateMutexW(None, false, w!("Local\\GlassMusic.SingleInstance")) };
        let Ok(mutex) = mutex else {
            warn!("CreateMutexW failed; proceeding as primary");
            return SingleInstanceOutcome::Primary(Self {
                mutex: HANDLE::default(),
                msg_hwnd: 0,
                exited_rx: None,
                thread: None,
            });
        };

        let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        if already_exists {
            let payload = arg.unwrap_or("SHOW");
            forward_to_existing(payload);
            unsafe {
                let _ = CloseHandle(mutex);
            }
            return SingleInstanceOutcome::ForwardedToExisting;
        }

        let (hwnd_tx, hwnd_rx) = std::sync::mpsc::channel::<isize>();
        let (exited_tx, exited_rx) = std::sync::mpsc::channel::<()>();
        let thread = std::thread::Builder::new()
            .name("glassmusic-ipc".into())
            .spawn(move || {
                run_message_window_loop(hwnd_tx, on_external_arg, on_theme_change);
                let _ = exited_tx.send(());
            })
            .ok();

        let msg_hwnd = hwnd_rx.recv().unwrap_or(0);
        info!("Primary single-instance mutex acquired");
        SingleInstanceOutcome::Primary(Self {
            mutex,
            msg_hwnd,
            exited_rx: Some(exited_rx),
            thread,
        })
    }

    #[cfg(not(windows))]
    pub fn acquire(
        _arg: Option<&str>,
        _on_external_arg: Arc<dyn Fn(String) + Send + Sync + 'static>,
        _on_theme_change: Arc<dyn Fn() + Send + Sync + 'static>,
    ) -> SingleInstanceOutcome {
        SingleInstanceOutcome::Primary(Self {})
    }
}

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if self.msg_hwnd != 0 {
            // Post WM_CLOSE (never WM_QUIT via PostMessageW!) so ipc_wnd_proc cleanly calls
            // DestroyWindow + PostQuitMessage(0) on the window's owning thread.
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(self.msg_hwnd as *mut _)),
                    WM_CLOSE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
        if let Some(t) = self.thread.take() {
            let finished = self.exited_rx.as_ref().is_none_or(|rx| {
                rx.recv_timeout(std::time::Duration::from_millis(500))
                    .is_ok()
            });
            if finished {
                let _ = t.join();
            } else {
                warn!("IPC message thread did not exit within 500ms; detaching");
            }
        }
        if !self.mutex.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.mutex);
            }
        }
    }
}

#[cfg(windows)]
fn forward_to_existing(payload: &str) {
    let existing = unsafe { FindWindowW(w!("GlassMusicMsgWindowClass"), None) };
    if let Ok(hwnd) = existing
        && !hwnd.is_invalid()
    {
        let bytes = payload.as_bytes();
        let cds = COPYDATASTRUCT {
            dwData: COPYDATA_ARG_ID,
            cbData: bytes.len() as u32,
            lpData: bytes.as_ptr() as *mut _,
        };
        unsafe {
            let _ = SendMessageW(
                hwnd,
                WM_COPYDATA,
                Some(WPARAM(0)),
                Some(LPARAM(&raw const cds as isize)),
            );
        }
        info!(
            payload,
            "Forwarded activation to existing GlassMusic instance"
        );
    }
}

#[cfg(windows)]
struct IpcCallbacks {
    on_arg: Arc<dyn Fn(String) + Send + Sync + 'static>,
    on_theme: Arc<dyn Fn() + Send + Sync + 'static>,
}

#[cfg(windows)]
thread_local! {
    static IPC_CALLBACKS: std::cell::RefCell<Option<IpcCallbacks>> = const { std::cell::RefCell::new(None) };
}

#[cfg(windows)]
fn run_message_window_loop(
    hwnd_tx: std::sync::mpsc::Sender<isize>,
    on_arg: Arc<dyn Fn(String) + Send + Sync + 'static>,
    on_theme: Arc<dyn Fn() + Send + Sync + 'static>,
) {
    IPC_CALLBACKS.with(|slot| {
        *slot.borrow_mut() = Some(IpcCallbacks { on_arg, on_theme });
    });

    let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let cls = WNDCLASSW {
        lpfnWndProc: Some(ipc_wnd_proc),
        hInstance: hinstance.into(),
        lpszClassName: w!("GlassMusicMsgWindowClass"),
        ..Default::default()
    };
    unsafe {
        let _ = RegisterClassW(&cls);
    }

    // Top-level invisible message window (not HWND_MESSAGE) so it receives both WM_COPYDATA and WM_SETTINGCHANGE!
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("GlassMusicMsgWindowClass"),
            w!("GlassMusicIPC"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinstance.into()),
            None,
        )
    };
    let _ = HWND_MESSAGE;

    let Ok(hwnd) = hwnd else {
        let _ = hwnd_tx.send(0);
        return;
    };
    let _ = hwnd_tx.send(hwnd.0 as isize);

    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, None, 0, 0).as_bool() } {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    unsafe {
        let _ = DestroyWindow(hwnd);
    }
    IPC_CALLBACKS.with(|slot| {
        *slot.borrow_mut() = None;
    });
}

#[cfg(windows)]
unsafe extern "system" fn ipc_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COPYDATA => {
            let cds_ptr = lparam.0 as *const COPYDATASTRUCT;
            if !cds_ptr.is_null() {
                let cds = unsafe { &*cds_ptr };
                if cds.dwData == COPYDATA_ARG_ID && !cds.lpData.is_null() && cds.cbData > 0 {
                    let slice = unsafe {
                        std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize)
                    };
                    if let Ok(text) = std::str::from_utf8(slice) {
                        let owned = text.to_owned();
                        IPC_CALLBACKS.with(|slot| {
                            if let Some(cb) = slot.borrow().as_ref() {
                                (cb.on_arg)(owned);
                            }
                        });
                    }
                }
            }
            return LRESULT(1);
        }
        WM_SETTINGCHANGE => {
            IPC_CALLBACKS.with(|slot| {
                if let Some(cb) = slot.borrow().as_ref() {
                    (cb.on_theme)();
                }
            });
        }
        WM_CLOSE => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            return LRESULT(0);
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
