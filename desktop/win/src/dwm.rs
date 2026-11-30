use glassmusic_core::{MiniPlayerSize, Rgb};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tracing::{debug, warn};

#[cfg(windows)]
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
#[cfg(windows)]
use windows::Win32::Graphics::Dwm::{
    DWM_WINDOW_CORNER_PREFERENCE, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND, DWMWCP_ROUNDSMALL,
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
};
#[cfg(windows)]
use windows::Win32::Graphics::Gdi::{
    CreateRectRgn, CreateRoundRectRgn, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST,
    MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromPoint, MonitorFromRect, MonitorFromWindow,
    SetWindowRgn,
};
#[cfg(windows)]
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
#[cfg(windows)]
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, KEY_READ, RRF_RT_REG_DWORD, RegGetValueW, RegOpenKeyExW,
};
#[cfg(windows)]
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
#[cfg(windows)]
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
#[cfg(windows)]
use windows::Win32::UI::HiDpi::GetDpiForWindow;
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SetActiveWindow, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE,
    VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
};
#[cfg(windows)]
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, FindWindowExW, FindWindowW, GWL_EXSTYLE, GWL_STYLE, GetCursorPos,
    GetForegroundWindow, GetSystemMetrics, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCLIENT, HTLEFT, HTRIGHT,
    HTTOP, HTTOPLEFT, HTTOPRIGHT, HWND_NOTOPMOST, HWND_TOPMOST, ICON_BIG, ICON_SMALL, IMAGE_ICON,
    IsWindowVisible, LR_DEFAULTCOLOR, LR_SHARED, LoadImageW, MONITORINFOF_PRIMARY, SM_CXICON,
    SM_CXSMICON, SM_CYICON, SM_CYSMICON, SPI_GETCLIENTAREAANIMATION, SPI_GETWORKAREA,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
    SendMessageW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, SystemParametersInfoW,
    WM_ACTIVATE, WM_ERASEBKGND, WM_EXITSIZEMOVE, WM_MOUSEMOVE, WM_MOVING, WM_NCACTIVATE,
    WM_NCCALCSIZE, WM_NCDESTROY, WM_NCHITTEST, WM_NCPAINT, WM_SETICON, WM_SHOWWINDOW, WS_BORDER,
    WS_CAPTION, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_DLGFRAME, WS_EX_APPWINDOW, WS_EX_CLIENTEDGE,
    WS_EX_DLGMODALFRAME, WS_EX_STATICEDGE, WS_EX_TOOLWINDOW, WS_EX_WINDOWEDGE, WS_MAXIMIZEBOX,
    WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME, WS_VISIBLE,
};
#[cfg(windows)]
use windows::core::{PCWSTR, w};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowBackdrop {
    Mica,
    Acrylic,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CornerStyle {
    Round,
    RoundSmall,
    /// No DWM rounding/shadow: the app draws its own shape (Dynamic Island).
    None,
}

pub type MiniMoveCallback = Arc<dyn Fn(i32, i32, MiniPlayerSize) + Send + Sync + 'static>;
pub type MiniHoverCallback = Arc<dyn Fn(bool) + Send + Sync + 'static>;
pub type TrayMenuBlurCallback = Arc<dyn Fn() + Send + Sync + 'static>;

/// Exact physical client-space rounded-pill bounds used for pixel-accurate Dynamic Island hover detection.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct IslandHitBounds {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub r: i32,
}

static ISLAND_HIT_BOUNDS: Mutex<IslandHitBounds> = Mutex::new(IslandHitBounds {
    x: 0,
    y: 0,
    w: 0,
    h: 0,
    r: 0,
});

/// Updates the exact client-space rounded-pill bounds for Dynamic Island hover detection.
pub fn set_island_hit_bounds(bounds: IslandHitBounds) {
    if let Ok(mut guard) = ISLAND_HIT_BOUNDS.lock() {
        *guard = bounds;
    }
}

fn point_in_round_rect(px: i32, py: i32, b: IslandHitBounds) -> bool {
    if b.w <= 0 || b.h <= 0 {
        return false;
    }
    if px < b.x || px >= b.x + b.w || py < b.y || py >= b.y + b.h {
        return false;
    }
    let r = b.r.min(b.w / 2).min(b.h / 2).max(0);
    if r == 0 {
        return true;
    }
    // Evaluate pixel center (lx + 0.5, ly + 0.5) in doubled integer space for exact symmetry
    // on both even and odd dimensions without floating-point rounding drift.
    let lx2 = i64::from(px - b.x) * 2 + 1;
    let ly2 = i64::from(py - b.y) * 2 + 1;
    let w2 = i64::from(b.w) * 2;
    let h2 = i64::from(b.h) * 2;
    let r2 = i64::from(r) * 2;

    let cx2 = if lx2 < r2 {
        r2
    } else if lx2 > w2 - r2 {
        w2 - r2
    } else {
        return true;
    };
    let cy2 = if ly2 < r2 {
        r2
    } else if ly2 > h2 - r2 {
        h2 - r2
    } else {
        return true;
    };
    let dx = lx2 - cx2;
    let dy = ly2 - cy2;
    dx * dx + dy * dy <= r2 * r2
}

/// Applies Windows 11 DWM material (Mica/Acrylic), dark frame mode, rounded corners,
/// and extends the frame into the client area only when transparency is active.
/// Returns `true` if DWM transparency backdrop is active, `false` if solid cover-tinted fallback is used.
#[cfg(windows)]
pub fn apply_window_material(
    raw_hwnd: *mut c_void,
    backdrop: WindowBackdrop,
    dark: bool,
    corners: CornerStyle,
) -> bool {
    let hwnd = HWND(raw_hwnd);

    let dark_val: i32 = i32::from(dark);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark_val).cast(),
            std::mem::size_of_val(&dark_val) as u32,
        );
    }

    let corner_pref: DWM_WINDOW_CORNER_PREFERENCE = match corners {
        CornerStyle::Round => DWMWCP_ROUND,
        CornerStyle::RoundSmall => DWMWCP_ROUNDSMALL,
        CornerStyle::None => DWMWCP_DONOTROUND,
    };
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corner_pref).cast(),
            std::mem::size_of_val(&corner_pref) as u32,
        );
    }

    let transparency_enabled = is_system_transparency_enabled();
    let effective = if transparency_enabled {
        backdrop
    } else {
        WindowBackdrop::None
    };

    let margins = if effective != WindowBackdrop::None {
        MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        }
    } else {
        MARGINS {
            cxLeftWidth: 0,
            cxRightWidth: 0,
            cyTopHeight: 0,
            cyBottomHeight: 0,
        }
    };
    unsafe {
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
    }

    let backdrop_val: u32 = match effective {
        WindowBackdrop::None => 1,
        WindowBackdrop::Mica => 2,
        WindowBackdrop::Acrylic => 3,
    };
    let ok = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            (&raw const backdrop_val).cast(),
            std::mem::size_of_val(&backdrop_val) as u32,
        )
        .is_ok()
    };

    if !ok && effective != WindowBackdrop::None {
        warn!(
            ?effective,
            "DWMWA_SYSTEMBACKDROP_TYPE failed; falling back to cover-tinted solid"
        );
    } else {
        debug!(?effective, dark, "Applied Windows 11 DWM backdrop");
    }

    ok && effective != WindowBackdrop::None
}

#[cfg(not(windows))]
pub fn apply_window_material(
    _raw_hwnd: *mut c_void,
    _backdrop: WindowBackdrop,
    _dark: bool,
    _corners: CornerStyle,
) -> bool {
    false
}

/// Applies the DPI-matched small (titlebar) and large (taskbar/Alt+Tab) icons from the
/// executable's embedded `.ico` resource (resource ID 1 set by `winresource`).
#[cfg(windows)]
pub fn apply_exe_window_icon(raw_hwnd: *mut c_void) {
    let hwnd = HWND(raw_hwnd);
    unsafe {
        let Ok(hmodule) = GetModuleHandleW(None) else {
            return;
        };
        let hinst = HINSTANCE(hmodule.0);
        // Win32 MAKEINTRESOURCEW(1): `winresource::set_icon` embeds the app icon at resource ID 1.
        let icon_res = PCWSTR(std::ptr::without_provenance::<u16>(1));

        let sm_w = GetSystemMetrics(SM_CXSMICON);
        let sm_h = GetSystemMetrics(SM_CYSMICON);
        if let Ok(handle) = LoadImageW(
            Some(hinst),
            icon_res,
            IMAGE_ICON,
            sm_w,
            sm_h,
            LR_DEFAULTCOLOR | LR_SHARED,
        ) && !handle.is_invalid()
        {
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_SMALL as usize)),
                Some(LPARAM(handle.0 as isize)),
            );
        }

        let lg_w = GetSystemMetrics(SM_CXICON);
        let lg_h = GetSystemMetrics(SM_CYICON);
        if let Ok(handle) = LoadImageW(
            Some(hinst),
            icon_res,
            IMAGE_ICON,
            lg_w,
            lg_h,
            LR_DEFAULTCOLOR | LR_SHARED,
        ) && !handle.is_invalid()
        {
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_BIG as usize)),
                Some(LPARAM(handle.0 as isize)),
            );
        }
    }
}

#[cfg(not(windows))]
pub fn apply_exe_window_icon(_raw_hwnd: *mut c_void) {}

/// Returns DPI scale factor (e.g. 1.0, 1.25, 1.5, 2.0) for the given window.
#[cfg(windows)]
pub fn get_window_dpi_scale(raw_hwnd: *mut c_void) -> f32 {
    let dpi = unsafe { GetDpiForWindow(HWND(raw_hwnd)) };
    if dpi == 0 {
        1.0
    } else {
        (dpi as f32 / 96.0).clamp(1.0, 4.0)
    }
}

#[cfg(not(windows))]
pub fn get_window_dpi_scale(_raw_hwnd: *mut c_void) -> f32 {
    1.0
}

/// Reads `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\AppsUseLightTheme`.
#[cfg(windows)]
pub fn is_system_dark_mode() -> bool {
    read_hkcu_dword(
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
        w!("AppsUseLightTheme"),
    )
    .map(|v| v == 0)
    .unwrap_or(true)
}

#[cfg(not(windows))]
pub fn is_system_dark_mode() -> bool {
    true
}

/// Reads `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\EnableTransparency`.
#[cfg(windows)]
pub fn is_system_transparency_enabled() -> bool {
    read_hkcu_dword(
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
        w!("EnableTransparency"),
    )
    .map(|v| v != 0)
    .unwrap_or(true)
}

#[cfg(not(windows))]
pub fn is_system_transparency_enabled() -> bool {
    true
}

/// Reads Windows DWM AccentColor (ABGR DWORD) for the idle no-track gradient.
#[cfg(windows)]
pub fn get_system_accent_color() -> Rgb {
    if let Some(abgr) = read_hkcu_dword(w!("Software\\Microsoft\\Windows\\DWM"), w!("AccentColor"))
    {
        return Rgb {
            r: (abgr & 0xFF) as u8,
            g: ((abgr >> 8) & 0xFF) as u8,
            b: ((abgr >> 16) & 0xFF) as u8,
        };
    }
    Rgb::default()
}

#[cfg(not(windows))]
pub fn get_system_accent_color() -> Rgb {
    Rgb::default()
}

/// Checks Windows "Animation effects" system accessibility preference.
#[cfg(windows)]
pub fn are_animations_enabled() -> bool {
    let mut enabled: i32 = 1;
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut enabled).cast()),
            Default::default(),
        )
        .is_ok()
    };
    !ok || enabled != 0
}

#[cfg(not(windows))]
pub fn are_animations_enabled() -> bool {
    true
}

#[cfg(windows)]
fn read_hkcu_dword(subkey: windows::core::PCWSTR, value: windows::core::PCWSTR) -> Option<u32> {
    let mut hkey = Default::default();
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey, Some(0), KEY_READ, &mut hkey).is_err() {
            return None;
        }
        let mut data: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let res = RegGetValueW(
            hkey,
            None,
            value,
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut data).cast()),
            Some(&mut size),
        );
        let _ = windows::Win32::System::Registry::RegCloseKey(hkey);
        res.is_ok().then_some(data)
    }
}

/// Marks the mini player as a tool window (`WS_EX_TOOLWINDOW`) so it does not clutter taskbar.
#[cfg(windows)]
pub fn set_tool_window(raw_hwnd: *mut c_void) {
    let hwnd = HWND(raw_hwnd);
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | (WS_EX_TOOLWINDOW.0 as isize));
    }
}

#[cfg(not(windows))]
pub fn set_tool_window(_raw_hwnd: *mut c_void) {}

/// Sets or clears always-on-top (`HWND_TOPMOST`) on the mini player.
#[cfg(windows)]
pub fn set_window_topmost(raw_hwnd: *mut c_void, topmost: bool) {
    let hwnd = HWND(raw_hwnd);
    let insert_after = if topmost {
        HWND_TOPMOST
    } else {
        HWND_NOTOPMOST
    };
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(insert_after),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

#[cfg(not(windows))]
pub fn set_window_topmost(_raw_hwnd: *mut c_void, _topmost: bool) {}

/// Brings a window cleanly into keyboard focus.
#[cfg(windows)]
pub fn focus_window(raw_hwnd: *mut c_void) {
    unsafe {
        let _ = SetForegroundWindow(HWND(raw_hwnd));
    }
}

#[cfg(not(windows))]
pub fn focus_window(_raw_hwnd: *mut c_void) {}

/// Returns the current cursor position in screen physical coordinates.
#[cfg(windows)]
pub fn get_cursor_pos() -> Option<(i32, i32)> {
    let mut pt = POINT::default();
    unsafe { GetCursorPos(&mut pt) }.ok().map(|_| (pt.x, pt.y))
}

#[cfg(not(windows))]
pub fn get_cursor_pos() -> Option<(i32, i32)> {
    None
}

/// Returns `(left, top, width, height)` of the window in screen physical pixels.
#[cfg(windows)]
pub fn get_window_rect(raw_hwnd: *mut c_void) -> Option<(i32, i32, i32, i32)> {
    let mut rect = RECT::default();
    unsafe { GetWindowRect(HWND(raw_hwnd), &mut rect) }
        .ok()
        .map(|_| {
            (
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
            )
        })
}

#[cfg(not(windows))]
pub fn get_window_rect(_raw_hwnd: *mut c_void) -> Option<(i32, i32, i32, i32)> {
    None
}

/// Moves and resizes a window immediately using DPI-scaled physical pixels computed from logical `(w, h)`,
/// clamping the target rectangle inside the nearest monitor's work area so mode changes never go off-screen.
/// Returns the final physical `(x, y)` coordinates.
#[cfg(windows)]
pub fn move_and_resize_window_logical(
    raw_hwnd: *mut c_void,
    mut x: i32,
    mut y: i32,
    logical_w: u32,
    logical_h: u32,
) -> (i32, i32) {
    let scale = get_window_dpi_scale(raw_hwnd);
    let phys_w = (logical_w as f32 * scale).round() as i32;
    let phys_h = (logical_h as f32 * scale).round() as i32;
    let hwnd = HWND(raw_hwnd);

    let proposed = RECT {
        left: x,
        top: y,
        right: x + phys_w,
        bottom: y + phys_h,
    };
    let mon = unsafe { MonitorFromRect(&proposed, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(mon, &mut info).as_bool() } {
        let work = info.rcWork;
        let max_x = (work.right - phys_w).max(work.left);
        let max_y = (work.bottom - phys_h).max(work.top);
        x = x.clamp(work.left, max_x);
        y = y.clamp(work.top, max_y);
    }

    unsafe {
        let _ = SetWindowPos(
            hwnd,
            None,
            x,
            y,
            phys_w,
            phys_h,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    (x, y)
}

#[cfg(not(windows))]
pub fn move_and_resize_window_logical(
    _raw_hwnd: *mut c_void,
    x: i32,
    y: i32,
    _logical_w: u32,
    _logical_h: u32,
) -> (i32, i32) {
    (x, y)
}

/// Smoothly moves the mini player to `(x, y)` (physical screen coords) with 16 px work-area edge snap.
/// Returns the final snapped `(x, y)` position. Never enters Win32 modal move loop so Slint pointer
/// state never gets stuck and live UI animations keep running while dragging.
#[cfg(windows)]
pub fn move_window_snapped(raw_hwnd: *mut c_void, mut x: i32, mut y: i32) -> (i32, i32) {
    const SNAP_PX: i32 = 16;
    let hwnd = HWND(raw_hwnd);
    let mut cur = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut cur) }.is_ok() {
        let w = cur.right - cur.left;
        let h = cur.bottom - cur.top;
        let proposed = RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        let mon = unsafe { MonitorFromRect(&proposed, MONITOR_DEFAULTTONEAREST) };
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetMonitorInfoW(mon, &mut info).as_bool() } {
            let work = info.rcWork;
            if (x - work.left).abs() <= SNAP_PX {
                x = work.left;
            } else if ((x + w) - work.right).abs() <= SNAP_PX {
                x = work.right - w;
            }
            if (y - work.top).abs() <= SNAP_PX {
                y = work.top;
            } else if ((y + h) - work.bottom).abs() <= SNAP_PX {
                y = work.bottom - h;
            }
        }
    }
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            None,
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    (x, y)
}

#[cfg(not(windows))]
pub fn move_window_snapped(_raw_hwnd: *mut c_void, x: i32, y: i32) -> (i32, i32) {
    (x, y)
}

/// Validates a saved mini-player rectangle against currently attached monitors (`MonitorFromRect`).
/// Uses DPI-scaled physical size so bottom-right placement is exact on 100/125/150/200% displays.
#[cfg(windows)]
pub fn validate_or_default_mini_rect(
    raw_hwnd: *mut c_void,
    saved_x: Option<i32>,
    saved_y: Option<i32>,
    logical_w: u32,
    logical_h: u32,
) -> (i32, i32) {
    let scale = get_window_dpi_scale(raw_hwnd);
    let w = (logical_w as f32 * scale).round() as i32;
    let h = (logical_h as f32 * scale).round() as i32;

    if let (Some(x), Some(y)) = (saved_x, saved_y) {
        let rect = RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        let mon = unsafe { MonitorFromRect(&rect, MONITOR_DEFAULTTONULL) };
        if !mon.is_invalid() {
            return (x, y);
        }
    }

    let mut work = RECT::default();
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&raw mut work).cast()),
            Default::default(),
        )
        .is_ok()
    };
    if ok {
        let margin = (20.0 * scale).round() as i32;
        let x = (work.right - w - margin).max(work.left);
        let y = (work.bottom - h - margin).max(work.top);
        (x, y)
    } else {
        (100, 100)
    }
}

#[cfg(not(windows))]
pub fn validate_or_default_mini_rect(
    _raw_hwnd: *mut c_void,
    _x: Option<i32>,
    _y: Option<i32>,
    _w: u32,
    _h: u32,
) -> (i32, i32) {
    (100, 100)
}

#[cfg(windows)]
struct MiniSubclassData {
    on_change: MiniMoveCallback,
    on_hover: MiniHoverCallback,
    hovered: AtomicBool,
}

/// Installs a Win32 subclass on the mini player for:
/// - True flicker-free window-level hover detection (`WM_MOUSEMOVE` + `TME_LEAVE` + `WM_MOUSELEAVE`)
/// - Native 5 px outer border resizing (`WM_NCHITTEST`)
/// - DPI-aware snap-to-preset size (`Pill`/`Card`/`Square`) on `WM_EXITSIZEMOVE`
/// - 16 px work-area edge snapping during system move (`WM_MOVING`)
#[cfg(windows)]
pub fn install_mini_player_subclass(
    raw_hwnd: *mut c_void,
    on_change: MiniMoveCallback,
    on_hover: MiniHoverCallback,
) {
    let hwnd = HWND(raw_hwnd);
    let data = Box::into_raw(Box::new(MiniSubclassData {
        on_change,
        on_hover,
        hovered: AtomicBool::new(false),
    }));
    let ok =
        unsafe { SetWindowSubclass(hwnd, Some(mini_subclass_proc), 1, data as usize).as_bool() };
    if !ok {
        unsafe { drop(Box::from_raw(data)) };
        warn!("SetWindowSubclass failed for mini player");
    }
}

#[cfg(not(windows))]
pub fn install_mini_player_subclass(
    _raw_hwnd: *mut c_void,
    _on_change: MiniMoveCallback,
    _on_hover: MiniHoverCallback,
) {
}

#[cfg(windows)]
unsafe extern "system" fn mini_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uid: usize,
    ref_data: usize,
) -> LRESULT {
    const BORDER: i32 = 5;
    const SNAP_PX: i32 = 16;

    match msg {
        WM_MOUSEMOVE if ref_data != 0 => {
            let data = unsafe { &*(ref_data as *const MiniSubclassData) };
            if !data.hovered.swap(true, Ordering::SeqCst) {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = unsafe { TrackMouseEvent(&mut tme) };
                (data.on_hover)(true);
            }
        }
        WM_MOUSELEAVE if ref_data != 0 => {
            let data = unsafe { &*(ref_data as *const MiniSubclassData) };
            if data.hovered.swap(false, Ordering::SeqCst) {
                (data.on_hover)(false);
            }
        }
        WM_NCHITTEST => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut rect = RECT::default();
            if unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok() {
                let left = x < rect.left + BORDER;
                let right = x >= rect.right - BORDER;
                let top = y < rect.top + BORDER;
                let bottom = y >= rect.bottom - BORDER;
                let hit = match (left, right, top, bottom) {
                    (true, _, true, _) => Some(HTTOPLEFT),
                    (_, true, true, _) => Some(HTTOPRIGHT),
                    (true, _, _, true) => Some(HTBOTTOMLEFT),
                    (_, true, _, true) => Some(HTBOTTOMRIGHT),
                    (true, _, _, _) => Some(HTLEFT),
                    (_, true, _, _) => Some(HTRIGHT),
                    (_, _, true, _) => Some(HTTOP),
                    (_, _, _, true) => Some(HTBOTTOM),
                    _ => None,
                };
                if let Some(code) = hit {
                    return LRESULT(code as isize);
                }
            }
        }
        WM_MOVING => {
            let rect_ptr = lparam.0 as *mut RECT;
            if !rect_ptr.is_null() {
                let rect = unsafe { &mut *rect_ptr };
                let mon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
                let mut info = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if unsafe { GetMonitorInfoW(mon, &mut info).as_bool() } {
                    let work = info.rcWork;
                    let w = rect.right - rect.left;
                    let h = rect.bottom - rect.top;

                    if (rect.left - work.left).abs() <= SNAP_PX {
                        rect.left = work.left;
                        rect.right = work.left + w;
                    } else if (rect.right - work.right).abs() <= SNAP_PX {
                        rect.right = work.right;
                        rect.left = work.right - w;
                    }

                    if (rect.top - work.top).abs() <= SNAP_PX {
                        rect.top = work.top;
                        rect.bottom = work.top + h;
                    } else if (rect.bottom - work.bottom).abs() <= SNAP_PX {
                        rect.bottom = work.bottom;
                        rect.top = work.bottom - h;
                    }
                }
            }
        }
        WM_EXITSIZEMOVE => {
            let mut rect = RECT::default();
            if unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok() && ref_data != 0 {
                let data = unsafe { &*(ref_data as *const MiniSubclassData) };
                let scale = get_window_dpi_scale(hwnd.0);
                let phys_w = (rect.right - rect.left).max(1) as f32;
                let phys_h = (rect.bottom - rect.top).max(1) as f32;
                let logical_w = (phys_w / scale).round() as u32;
                let logical_h = (phys_h / scale).round() as u32;
                let snapped = MiniPlayerSize::snap_from(logical_w, logical_h);
                let (tw, th) = snapped.dimensions();
                let target_phys_w = (tw as f32 * scale).round() as i32;
                let target_phys_h = (th as f32 * scale).round() as i32;
                if (rect.right - rect.left).abs_diff(target_phys_w) > 4
                    || (rect.bottom - rect.top).abs_diff(target_phys_h) > 4
                {
                    let _ = unsafe {
                        SetWindowPos(
                            hwnd,
                            None,
                            rect.left,
                            rect.top,
                            target_phys_w,
                            target_phys_h,
                            SWP_NOZORDER | SWP_NOACTIVATE,
                        )
                    };
                }
                (data.on_change)(rect.left, rect.top, snapped);
            }
        }
        WM_NCDESTROY if ref_data != 0 => {
            unsafe { drop(Box::from_raw(ref_data as *mut MiniSubclassData)) };
        }
        _ => {}
    }

    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

/// Returns the physical `(x, y)` that anchors a window of logical size `logical_w` horizontally
/// centered at the very top edge of the monitor nearest `ref_hwnd` (Dynamic Island placement).
#[cfg(windows)]
pub fn island_anchor_position(
    ref_hwnd: *mut c_void,
    scale_hwnd: *mut c_void,
    logical_w: u32,
) -> (i32, i32) {
    let scale = get_window_dpi_scale(scale_hwnd);
    let phys_w = (logical_w as f32 * scale).round() as i32;
    let mon = unsafe { MonitorFromWindow(HWND(ref_hwnd), MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(mon, &mut info).as_bool() } {
        let m = info.rcMonitor;
        let x = m.left + ((m.right - m.left) - phys_w) / 2;
        (x, m.top)
    } else {
        (100, 0)
    }
}

#[cfg(not(windows))]
pub fn island_anchor_position(_ref: *mut c_void, _s: *mut c_void, _w: u32) -> (i32, i32) {
    (0, 0)
}

/// Restricts hit-testing (and painting) of the island window to the given rectangle in client
/// physical pixels, so the transparent area around the island never swallows clicks meant for
/// the windows underneath. `radius > 0` produces a rounded region (used when per-pixel alpha is off).
#[cfg(windows)]
pub fn set_window_hit_region(raw_hwnd: *mut c_void, x: i32, y: i32, w: i32, h: i32, radius: i32) {
    let hwnd = HWND(raw_hwnd);
    unsafe {
        let rgn = if radius > 0 {
            CreateRoundRectRgn(x, y, x + w + 1, y + h + 1, radius * 2, radius * 2)
        } else {
            CreateRectRgn(x, y, x + w, y + h)
        };
        if !rgn.is_invalid() {
            // The system owns the region after a successful call. No forced redraw: the island
            // is animating anyway, and a synchronous repaint mid-morph causes a dropped frame.
            let _ = SetWindowRgn(hwnd, Some(rgn), false);
        }
    }
}

#[cfg(not(windows))]
pub fn set_window_hit_region(_h: *mut c_void, _x: i32, _y: i32, _w: i32, _hh: i32, _r: i32) {}

/// Converts the Dynamic Island HWND into a pure frameless `WS_POPUP` tool window with NO
/// caption, resize frame, or system buttons, and disables DWM rounding/backdrop while preserving
/// winit's per-pixel alpha compositing. Prevents Windows from ever painting a classic Win95
/// titlebar when `SetWindowRgn` is active or when the user clicks the top edge.
#[cfg(windows)]
pub fn configure_island_window(raw_hwnd: *mut c_void, topmost: bool) {
    let hwnd = HWND(raw_hwnd);
    unsafe {
        // Strip all overlapped/caption/resize frame flags; keep pure WS_POPUP (+ WS_VISIBLE if set)
        let cur_style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let strip_style = WS_CAPTION.0
            | WS_THICKFRAME.0
            | WS_MINIMIZEBOX.0
            | WS_MAXIMIZEBOX.0
            | WS_SYSMENU.0
            | WS_BORDER.0
            | WS_DLGFRAME.0;
        let new_style = (cur_style & !strip_style)
            | WS_POPUP.0
            | WS_CLIPSIBLINGS.0
            | WS_CLIPCHILDREN.0
            | (cur_style & WS_VISIBLE.0);
        SetWindowLongPtrW(hwnd, GWL_STYLE, new_style as isize);

        // Strip any 3D/frame/taskbar extended styles and mark as tool window (hidden from taskbar/Alt-Tab)
        let cur_ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let strip_ex = WS_EX_APPWINDOW.0
            | WS_EX_WINDOWEDGE.0
            | WS_EX_DLGMODALFRAME.0
            | WS_EX_CLIENTEDGE.0
            | WS_EX_STATICEDGE.0;
        let new_ex = (cur_ex & !strip_ex) | WS_EX_TOOLWINDOW.0;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_ex as isize);

        // Disable DWM window corner rounding / shadow (the island draws its own anti-aliased pill)
        let corner_pref: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_DONOTROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corner_pref).cast(),
            std::mem::size_of_val(&corner_pref) as u32,
        );
        let backdrop_none: u32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            (&raw const backdrop_none).cast(),
            std::mem::size_of_val(&backdrop_none) as u32,
        );

        let insert_after = if topmost {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        let _ = SetWindowPos(
            hwnd,
            Some(insert_after),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

#[cfg(not(windows))]
pub fn configure_island_window(_raw_hwnd: *mut c_void, _topmost: bool) {}

#[cfg(windows)]
struct IslandSubclassData {
    on_hover: MiniHoverCallback,
    hovered: AtomicBool,
    tracking_leave: AtomicBool,
}

/// Installs window-level hover tracking and full non-client suppression on the Dynamic Island:
/// - `WM_NCCALCSIZE` / `WM_NCPAINT` / `WM_NCACTIVATE` / `WM_ERASEBKGND` suppressed so Windows
///   can NEVER draw a classic titlebar or border over the island.
/// - `WM_NCHITTEST` always returns `HTCLIENT` so clicks on the top edge never trigger `HTTOP`
///   or `HTCAPTION` (the hit region itself handles click-through outside the island).
/// - `WM_MOUSEMOVE` tests exact rounded-pill bounds (`ISLAND_HIT_BOUNDS`) so approaching the
///   island or entering the temporary animation overshoot padding never triggers premature hover.
/// - `WM_SHOWWINDOW` resets hover tracking cleanly on hide so re-opening works on first hover.
#[cfg(windows)]
pub fn install_island_subclass(raw_hwnd: *mut c_void, on_hover: MiniHoverCallback) {
    let hwnd = HWND(raw_hwnd);
    let data = Box::into_raw(Box::new(IslandSubclassData {
        on_hover,
        hovered: AtomicBool::new(false),
        tracking_leave: AtomicBool::new(false),
    }));
    let ok =
        unsafe { SetWindowSubclass(hwnd, Some(island_subclass_proc), 2, data as usize).as_bool() };
    if !ok {
        unsafe { drop(Box::from_raw(data)) };
        warn!("SetWindowSubclass failed for dynamic island");
    }
}

#[cfg(not(windows))]
pub fn install_island_subclass(_raw_hwnd: *mut c_void, _on_hover: MiniHoverCallback) {}

#[cfg(windows)]
unsafe extern "system" fn island_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uid: usize,
    ref_data: usize,
) -> LRESULT {
    match msg {
        WM_NCCALCSIZE if wparam.0 != 0 => {
            return LRESULT(0);
        }
        WM_NCPAINT => {
            return LRESULT(0);
        }
        WM_NCACTIVATE => {
            return LRESULT(1);
        }
        WM_ERASEBKGND => {
            return LRESULT(1);
        }
        WM_NCHITTEST => {
            return LRESULT(HTCLIENT as isize);
        }
        WM_SHOWWINDOW if ref_data != 0 && wparam.0 == 0 => {
            let data = unsafe { &*(ref_data as *const IslandSubclassData) };
            data.hovered.store(false, Ordering::SeqCst);
            data.tracking_leave.store(false, Ordering::SeqCst);
        }
        WM_MOUSEMOVE if ref_data != 0 => {
            let data = unsafe { &*(ref_data as *const IslandSubclassData) };
            if !data.tracking_leave.swap(true, Ordering::SeqCst) {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = unsafe { TrackMouseEvent(&mut tme) };
            }
            let mx = (lparam.0 & 0xFFFF) as i16 as i32;
            let my = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let bounds = ISLAND_HIT_BOUNDS.lock().map(|g| *g).unwrap_or_default();
            let inside = if bounds.w > 0 && bounds.h > 0 {
                point_in_round_rect(mx, my, bounds)
            } else {
                true
            };
            if data.hovered.swap(inside, Ordering::SeqCst) != inside {
                (data.on_hover)(inside);
            }
        }
        WM_MOUSELEAVE if ref_data != 0 => {
            let data = unsafe { &*(ref_data as *const IslandSubclassData) };
            data.tracking_leave.store(false, Ordering::SeqCst);
            if data.hovered.swap(false, Ordering::SeqCst) {
                (data.on_hover)(false);
            }
        }
        WM_NCDESTROY if ref_data != 0 => {
            unsafe { drop(Box::from_raw(ref_data as *mut IslandSubclassData)) };
        }
        _ => {}
    }
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

/// Computes the physical top-left `(x, y)` of a tray popup menu anchored at `anchor`,
/// preferring to open cleanly above the taskbar/tray icon and flipping below if near the top edge.
pub fn compute_tray_popup_rect(
    anchor: (i32, i32),
    popup_size: (i32, i32),
    work_area: (i32, i32, i32, i32),
) -> (i32, i32) {
    const MARGIN: i32 = 8;
    let (anchor_x, anchor_y) = anchor;
    let (popup_w, popup_h) = popup_size;
    let (work_left, work_top, work_right, work_bottom) = work_area;

    let min_x = work_left + MARGIN;
    let max_x = (work_right - popup_w - MARGIN).max(min_x);
    let x = (anchor_x - popup_w / 2).clamp(min_x, max_x);

    let min_y = work_top + MARGIN;
    let max_y = (work_bottom - popup_h - MARGIN).max(min_y);
    let above_y = anchor_y.min(work_bottom) - popup_h - MARGIN;
    let y = if above_y >= min_y {
        above_y.clamp(min_y, max_y)
    } else {
        (anchor_y.max(work_top) + MARGIN).clamp(min_y, max_y)
    };
    (x, y)
}

/// Configures the custom Apple-style tray popup window (frameless, topmost, hidden from taskbar).
#[cfg(windows)]
pub fn configure_tray_menu_window(raw_hwnd: *mut c_void) {
    configure_island_window(raw_hwnd, true);
}

#[cfg(not(windows))]
pub fn configure_tray_menu_window(_raw_hwnd: *mut c_void) {}

#[cfg(windows)]
struct TrayMenuSubclassData {
    on_blur: TrayMenuBlurCallback,
}

/// Suppresses Win32 non-client chrome on the tray popup and notifies `on_blur` whenever the user
/// clicks outside the popup (`WM_ACTIVATE` with `WA_INACTIVE`).
#[cfg(windows)]
pub fn install_tray_menu_subclass(raw_hwnd: *mut c_void, on_blur: TrayMenuBlurCallback) {
    let hwnd = HWND(raw_hwnd);
    let data = Box::into_raw(Box::new(TrayMenuSubclassData { on_blur }));
    let ok = unsafe {
        SetWindowSubclass(hwnd, Some(tray_menu_subclass_proc), 3, data as usize).as_bool()
    };
    if !ok {
        unsafe { drop(Box::from_raw(data)) };
        warn!("SetWindowSubclass failed for tray menu popup");
    }
}

#[cfg(not(windows))]
pub fn install_tray_menu_subclass(_raw_hwnd: *mut c_void, _on_blur: TrayMenuBlurCallback) {}

#[cfg(windows)]
unsafe extern "system" fn tray_menu_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uid: usize,
    ref_data: usize,
) -> LRESULT {
    match msg {
        WM_NCCALCSIZE if wparam.0 != 0 => return LRESULT(0),
        WM_NCPAINT => return LRESULT(0),
        WM_NCACTIVATE => return LRESULT(1),
        WM_ERASEBKGND => return LRESULT(1),
        WM_NCHITTEST => return LRESULT(HTCLIENT as isize),
        WM_ACTIVATE if ref_data != 0 && (wparam.0 & 0xFFFF) == 0 => {
            let data = unsafe { &*(ref_data as *const TrayMenuSubclassData) };
            (data.on_blur)();
        }
        WM_NCDESTROY if ref_data != 0 => {
            unsafe { drop(Box::from_raw(ref_data as *mut TrayMenuSubclassData)) };
        }
        _ => {}
    }
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

/// Reliably gives foreground activation to a tray popup even when `explorer.exe` (taskbar /
/// overflow flyout) currently owns the foreground lock.
#[cfg(windows)]
fn force_foreground_window(hwnd: HWND) {
    unsafe {
        let fg = GetForegroundWindow();
        let fg_tid = if !fg.0.is_null() {
            GetWindowThreadProcessId(fg, None)
        } else {
            0
        };
        let cur_tid = GetCurrentThreadId();
        let attached = if fg_tid != 0 && fg_tid != cur_tid {
            AttachThreadInput(cur_tid, fg_tid, true).as_bool()
        } else {
            false
        };
        let _ = BringWindowToTop(hwnd);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetActiveWindow(hwnd);
        if attached {
            let _ = AttachThreadInput(cur_tid, fg_tid, false);
        }
    }
}

/// Positions, sizes (DPI-scaled), shows topmost, and reliably activates the tray popup right
/// above the clicked tray icon so clicking outside or hiding the taskbar dismisses it cleanly.
#[cfg(windows)]
pub fn show_tray_menu_at(
    raw_hwnd: *mut c_void,
    anchor_x: i32,
    anchor_y: i32,
    logical_w: u32,
    logical_h: u32,
) {
    let hwnd = HWND(raw_hwnd);
    let scale = get_window_dpi_scale(raw_hwnd);
    let pw = (logical_w as f32 * scale).round() as i32;
    let ph = (logical_h as f32 * scale).round() as i32;

    let mut work = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    unsafe {
        let mon = MonitorFromPoint(
            POINT {
                x: anchor_x,
                y: anchor_y,
            },
            MONITOR_DEFAULTTONEAREST,
        );
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(mon, &mut info).as_bool() {
            work = info.rcWork;
        }
    }

    let (x, y) = compute_tray_popup_rect(
        (anchor_x, anchor_y),
        (pw, ph),
        (work.left, work.top, work.right, work.bottom),
    );

    unsafe {
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, pw, ph, SWP_SHOWWINDOW);
    }
    force_foreground_window(hwnd);
}

#[cfg(not(windows))]
pub fn show_tray_menu_at(
    _raw_hwnd: *mut c_void,
    _anchor_x: i32,
    _anchor_y: i32,
    _logical_w: u32,
    _logical_h: u32,
) {
}

/// Returns `true` when the intersection of `tb` (`left, top, right, bottom`) with `mon`
/// covers at least 16px on both axes. Auto-hidden Windows 10/11 taskbars slide off-screen so
/// only a 0..4px sliver remains inside the monitor rectangle.
pub fn is_taskbar_rect_expanded(tb: (i32, i32, i32, i32), mon: (i32, i32, i32, i32)) -> bool {
    let vis_w = (tb.2.min(mon.2) - tb.0.max(mon.0)).max(0);
    let vis_h = (tb.3.min(mon.3) - tb.1.max(mon.1)).max(0);
    vis_w >= 16 && vis_h >= 16
}

#[cfg(windows)]
fn is_taskbar_expanded_at(x: i32, y: i32) -> bool {
    unsafe {
        let mon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(mon, &mut info).as_bool() {
            return true;
        }
        let m = info.rcMonitor;
        let mon_rect = (m.left, m.top, m.right, m.bottom);

        if (info.dwFlags & MONITORINFOF_PRIMARY) != 0 {
            if let Ok(tb) = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) {
                if !IsWindowVisible(tb).as_bool() {
                    return false;
                }
                let mut r = RECT::default();
                if GetWindowRect(tb, &mut r).is_ok() {
                    return is_taskbar_rect_expanded((r.left, r.top, r.right, r.bottom), mon_rect);
                }
            }
            return true;
        }

        let mut prev: Option<HWND> = None;
        while let Ok(tb) = FindWindowExW(None, prev, w!("Shell_SecondaryTrayWnd"), PCWSTR::null()) {
            prev = Some(tb);
            let tb_mon = MonitorFromWindow(tb, MONITOR_DEFAULTTONULL);
            let mut r = RECT::default();
            let rect_ok = GetWindowRect(tb, &mut r).is_ok();
            let touches_mon = rect_ok
                && r.right >= m.left - 64
                && r.left <= m.right + 64
                && r.bottom >= m.top - 64
                && r.top <= m.bottom + 64;
            if tb_mon == mon || touches_mon {
                if !IsWindowVisible(tb).as_bool() {
                    return false;
                }
                if rect_ok {
                    return is_taskbar_rect_expanded((r.left, r.top, r.right, r.bottom), mon_rect);
                }
            }
        }
        true
    }
}

#[cfg(not(windows))]
fn is_taskbar_expanded_at(_x: i32, _y: i32) -> bool {
    true
}

#[cfg(windows)]
fn any_mouse_button_down() -> bool {
    unsafe {
        (GetAsyncKeyState(i32::from(VK_LBUTTON.0)) as u16 & 0x8000) != 0
            || (GetAsyncKeyState(i32::from(VK_RBUTTON.0)) as u16 & 0x8000) != 0
            || (GetAsyncKeyState(i32::from(VK_MBUTTON.0)) as u16 & 0x8000) != 0
    }
}

#[cfg(not(windows))]
fn any_mouse_button_down() -> bool {
    false
}

#[cfg(windows)]
fn is_escape_down() -> bool {
    unsafe { (GetAsyncKeyState(i32::from(VK_ESCAPE.0)) as u16 & 0x8000) != 0 }
}

#[cfg(not(windows))]
fn is_escape_down() -> bool {
    false
}

#[cfg(windows)]
fn is_window_foreground(raw_hwnd: *mut c_void) -> bool {
    unsafe { GetForegroundWindow() == HWND(raw_hwnd) }
}

#[cfg(not(windows))]
fn is_window_foreground(_raw_hwnd: *mut c_void) -> bool {
    true
}

/// Snapshot sampled every ~40ms while the custom tray popup is visible.
#[derive(Debug, Clone, Copy)]
pub struct TrayMenuPollSnapshot {
    pub elapsed_ms: u64,
    pub cursor: (i32, i32),
    pub popup_rect: (i32, i32, i32, i32),
    pub is_foreground: bool,
    pub buttons_down: bool,
    pub escape_down: bool,
    pub taskbar_expanded: bool,
}

/// Lightweight watchdog active ONLY while `TrayMenuWindow` is shown (zero cost when hidden).
/// Guarantees deterministic dismissal when clicking anywhere outside, pressing Escape,
/// losing foreground focus, or when an auto-hide Windows 11 taskbar slides away.
#[derive(Debug, Clone)]
pub struct TrayMenuWatchdog {
    opened_at: std::time::Instant,
    anchor: (i32, i32),
    prev_buttons_down: bool,
    was_foreground: bool,
    taskbar_was_expanded: bool,
    cursor_entered_popup: bool,
}

impl TrayMenuWatchdog {
    pub fn new(raw_hwnd: *mut c_void, anchor: (i32, i32)) -> Self {
        Self::from_initial(
            anchor,
            any_mouse_button_down(),
            is_window_foreground(raw_hwnd),
            is_taskbar_expanded_at(anchor.0, anchor.1),
        )
    }

    pub fn from_initial(
        anchor: (i32, i32),
        buttons_down: bool,
        is_foreground: bool,
        taskbar_was_expanded: bool,
    ) -> Self {
        Self {
            opened_at: std::time::Instant::now(),
            anchor,
            prev_buttons_down: buttons_down,
            was_foreground: is_foreground,
            taskbar_was_expanded,
            cursor_entered_popup: false,
        }
    }

    /// Samples current Win32 state and returns `true` if the tray popup should be dismissed.
    pub fn poll(&mut self, raw_hwnd: *mut c_void) -> bool {
        let Some((x, y, w, h)) = get_window_rect(raw_hwnd) else {
            return false;
        };
        let cursor = get_cursor_pos().unwrap_or(self.anchor);
        self.step(TrayMenuPollSnapshot {
            elapsed_ms: self.opened_at.elapsed().as_millis() as u64,
            cursor,
            popup_rect: (x, y, x + w, y + h),
            is_foreground: is_window_foreground(raw_hwnd),
            buttons_down: any_mouse_button_down(),
            escape_down: is_escape_down(),
            taskbar_expanded: is_taskbar_expanded_at(self.anchor.0, self.anchor.1),
        })
    }

    /// Pure state transition returning `true` when the popup should dismiss.
    pub fn step(&mut self, snap: TrayMenuPollSnapshot) -> bool {
        let (cx, cy) = snap.cursor;
        let (pl, pt, pr, pb) = snap.popup_rect;
        let in_popup = cx >= pl && cx <= pr && cy >= pt && cy <= pb;
        if in_popup {
            self.cursor_entered_popup = true;
        }
        if snap.is_foreground {
            self.was_foreground = true;
        }

        // 1. Escape key
        if snap.escape_down && snap.elapsed_ms >= 80 {
            return true;
        }

        // 2. New mouse click anywhere outside the popup (works even if foreground lock blocked focus)
        let new_click = snap.buttons_down && !self.prev_buttons_down;
        self.prev_buttons_down = snap.buttons_down;
        if new_click && !in_popup && snap.elapsed_ms >= 100 {
            return true;
        }

        // 3. Foreground window moved to another window / desktop after we were activated
        if self.was_foreground && !snap.is_foreground && snap.elapsed_ms >= 160 {
            return true;
        }

        // 4. Auto-hide taskbar slid off-screen while the user is not interacting with the popup
        if self.taskbar_was_expanded && !snap.taskbar_expanded {
            if in_popup {
                return false;
            }
            if self.cursor_entered_popup {
                return true;
            }
            // Small corridor connecting click anchor -> popup so moving straight up into the menu
            // is never cut off if an auto-hide taskbar starts sliding away early.
            let (ax, ay) = self.anchor;
            let bl = pl.min(ax - 24);
            let br = pr.max(ax + 24);
            let bt = pt.min(ay - 24);
            let bb = pb.max(ay + 24);
            let in_bridge = cx >= bl && cx <= br && cy >= bt && cy <= bb;
            if !in_bridge && snap.elapsed_ms >= 140 {
                return true;
            }
            if snap.elapsed_ms >= 1000 {
                return true;
            }
        }

        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compute_tray_popup_rect_clamps_bottom_right_and_top_taskbar() {
        // Bottom-right system tray on 1920x1080 (work area bottom = 1032)
        let (x, y) = compute_tray_popup_rect((1890, 1055), (288, 364), (0, 0, 1920, 1032));
        assert_eq!(x, 1920 - 288 - 8);
        assert_eq!(y, 1032 - 364 - 8);

        // Overflow tray icon centered at (1650, 960)
        let (x2, y2) = compute_tray_popup_rect((1650, 960), (288, 364), (0, 0, 1920, 1032));
        assert_eq!(x2, 1650 - 144);
        assert_eq!(y2, 960 - 364 - 8);

        // Top taskbar (work top = 48): must flip below anchor cleanly
        let (x3, y3) = compute_tray_popup_rect((1800, 24), (288, 364), (0, 48, 1920, 1080));
        assert_eq!(x3, 1920 - 288 - 8);
        assert_eq!(y3, 48 + 8);
    }

    #[test]
    fn test_taskbar_rect_expanded_vs_autohidden() {
        let mon = (0, 0, 1920, 1080);
        // Bottom taskbar visible vs auto-hidden (2px sliver) vs fully off-screen
        assert!(is_taskbar_rect_expanded((0, 1032, 1920, 1080), mon));
        assert!(!is_taskbar_rect_expanded((0, 1078, 1920, 1126), mon));
        assert!(!is_taskbar_rect_expanded((0, 1080, 1920, 1128), mon));
        // Top & side taskbars
        assert!(is_taskbar_rect_expanded((0, 0, 1920, 48), mon));
        assert!(!is_taskbar_rect_expanded((0, -46, 1920, 2), mon));
        assert!(is_taskbar_rect_expanded((0, 0, 60, 1080), mon));
        assert!(!is_taskbar_rect_expanded((-58, 0, 2, 1080), mon));
    }

    #[test]
    fn test_tray_watchdog_dismisses_on_outside_click_and_taskbar_autohide() {
        let popup = (1500, 720, 1752, 946);
        let anchor = (1620, 960);

        // 1. Outside click dismisses even if Windows blocked foreground focus
        let mut wd = TrayMenuWatchdog::from_initial(anchor, false, false, true);
        assert!(!wd.step(TrayMenuPollSnapshot {
            elapsed_ms: 150,
            cursor: (1600, 800),
            popup_rect: popup,
            is_foreground: false,
            buttons_down: true, // click inside popup -> must NOT dismiss
            escape_down: false,
            taskbar_expanded: true,
        }));
        assert!(!wd.step(TrayMenuPollSnapshot {
            elapsed_ms: 200,
            cursor: (500, 500),
            popup_rect: popup,
            is_foreground: false,
            buttons_down: false,
            escape_down: false,
            taskbar_expanded: true,
        }));
        assert!(wd.step(TrayMenuPollSnapshot {
            elapsed_ms: 240,
            cursor: (500, 500),
            popup_rect: popup,
            is_foreground: false,
            buttons_down: true, // fresh click outside -> MUST dismiss
            escape_down: false,
            taskbar_expanded: true,
        }));

        // 2. Auto-hide taskbar slides away: stays open while hovering popup, dismisses once cursor leaves
        let mut wd2 = TrayMenuWatchdog::from_initial(anchor, false, true, true);
        assert!(!wd2.step(TrayMenuPollSnapshot {
            elapsed_ms: 200,
            cursor: (1600, 820), // hovering popup
            popup_rect: popup,
            is_foreground: true,
            buttons_down: false,
            escape_down: false,
            taskbar_expanded: false, // taskbar hid while hovering -> keep open!
        }));
        assert!(wd2.step(TrayMenuPollSnapshot {
            elapsed_ms: 300,
            cursor: (1200, 820), // moved away after taskbar hid -> dismiss!
            popup_rect: popup,
            is_foreground: true,
            buttons_down: false,
            escape_down: false,
            taskbar_expanded: false,
        }));

        // 3. Auto-hide taskbar slides away while cursor never entered popup and moved far away
        let mut wd3 = TrayMenuWatchdog::from_initial(anchor, false, true, true);
        assert!(wd3.step(TrayMenuPollSnapshot {
            elapsed_ms: 200,
            cursor: (900, 500),
            popup_rect: popup,
            is_foreground: true,
            buttons_down: false,
            escape_down: false,
            taskbar_expanded: false,
        }));
    }

    #[test]
    fn test_point_in_round_rect_exact_pill_corners() {
        // 212x36 pill centered at x=120, y=8 with radius 18
        let b = IslandHitBounds {
            x: 120,
            y: 8,
            w: 212,
            h: 36,
            r: 18,
        };
        // Center and edges inside
        assert!(point_in_round_rect(226, 26, b));
        assert!(point_in_round_rect(120, 26, b));
        assert!(point_in_round_rect(331, 26, b));
        // Outside top gap & bottom margin
        assert!(!point_in_round_rect(226, 7, b));
        assert!(!point_in_round_rect(226, 44, b));
        // Corner of bounding box (120, 8) is outside the rounded semicircular cap!
        assert!(!point_in_round_rect(120, 8, b));
        assert!(!point_in_round_rect(331, 8, b));
        assert!(!point_in_round_rect(120, 43, b));
        // Point just inside top-left arc
        assert!(point_in_round_rect(126, 14, b));
    }
}
