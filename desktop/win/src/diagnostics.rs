use std::path::{Path, PathBuf};
use tracing::{error, info, warn};

#[cfg(windows)]
use windows::Win32::Foundation::HGLOBAL;
#[cfg(windows)]
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
#[cfg(windows)]
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock, HeapOptimizeResources, HeapSetInformation,
};
#[cfg(windows)]
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, K32EmptyWorkingSet, PROCESS_MEMORY_COUNTERS_EX,
};
#[cfg(windows)]
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, KEY_WRITE, REG_SZ, RegCloseKey, RegDeleteValueW, RegOpenKeyExW,
    RegSetValueExW,
};
#[cfg(windows)]
use windows::Win32::System::Threading::GetCurrentProcess;
#[cfg(windows)]
use windows::Win32::UI::Shell::{SetCurrentProcessExplicitAppUserModelID, ShellExecuteW};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_ICONERROR, MB_YESNO, MessageBoxW, SW_SHOWNORMAL,
};
#[cfg(windows)]
use windows::core::{PCWSTR, w};

/// Registers the process AppUserModelID so Windows SMTC shows "Musik" cleanly.
#[cfg(windows)]
pub fn set_process_aumid(aumid: &str) {
    let wide = to_wide_null(aumid);
    unsafe {
        if let Err(err) = SetCurrentProcessExplicitAppUserModelID(PCWSTR(wide.as_ptr())) {
            warn!("SetCurrentProcessExplicitAppUserModelID failed: {err}");
        }
    }
}

#[cfg(not(windows))]
pub fn set_process_aumid(_aumid: &str) {}

/// Returns the current process private working set / private bytes in MiB (Section 11).
#[cfg(windows)]
pub fn get_private_working_set_mb() -> f64 {
    let mut pmc = PROCESS_MEMORY_COUNTERS_EX {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    let ok = unsafe {
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&raw mut pmc).cast(),
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        )
        .is_ok()
    };
    if ok {
        pmc.PrivateUsage as f64 / (1024.0 * 1024.0)
    } else {
        0.0
    }
}

#[cfg(not(windows))]
pub fn get_private_working_set_mb() -> f64 {
    0.0
}

/// Releases unused native heap segments and trims the Windows working set back to the OS.
/// Intended to be called after dropping off-screen UI bitmaps when the main window is hidden in tray.
#[cfg(windows)]
pub fn trim_process_memory() {
    let before_mb = get_private_working_set_mb();
    unsafe {
        let _ = HeapSetInformation(None, HeapOptimizeResources, None, 0);
        let _ = K32EmptyWorkingSet(GetCurrentProcess());
    }
    let after_mb = get_private_working_set_mb();
    tracing::debug!(
        before_mb = format!("{before_mb:.1}"),
        after_mb = format!("{after_mb:.1}"),
        "Trimmed Windows heap and working set"
    );
}

#[cfg(not(windows))]
pub fn trim_process_memory() {}

/// Installs a panic hook that writes the crash trace to logs and offers to open the logs folder (Phase 7).
pub fn install_panic_hook(logs_dir: PathBuf) {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = format!("{info}");
        error!(panic = %msg, "Musik encountered an unrecoverable panic");
        default_hook(info);
        show_crash_dialog(&msg, &logs_dir);
    }));
}

#[cfg(windows)]
fn show_crash_dialog(summary: &str, logs_dir: &Path) {
    let body = format!(
        "Musik ha riscontrato un errore imprevisto e deve chiudersi.\n\nDettagli:\n{summary}\n\nVuoi aprire la cartella dei log?"
    );
    let wide_body = to_wide_null(&body);
    let wide_title = to_wide_null("Musik — Errore critico");
    let choice = unsafe {
        MessageBoxW(
            None,
            PCWSTR(wide_body.as_ptr()),
            PCWSTR(wide_title.as_ptr()),
            MB_YESNO | MB_ICONERROR,
        )
    };
    if choice == IDYES {
        open_folder_in_explorer(logs_dir);
    }
}

#[cfg(not(windows))]
fn show_crash_dialog(_summary: &str, _logs_dir: &Path) {}

#[cfg(windows)]
pub fn open_folder_in_explorer(path: &Path) {
    let target = to_wide_null(&path.to_string_lossy());
    unsafe {
        ShellExecuteW(
            None,
            w!("explore"),
            PCWSTR(target.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

#[cfg(not(windows))]
pub fn open_folder_in_explorer(_path: &Path) {}

#[cfg(windows)]
pub fn open_url_in_browser(url: &str) {
    let target = to_wide_null(url);
    unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(target.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

#[cfg(not(windows))]
pub fn open_url_in_browser(_url: &str) {}

/// Copies UTF-16 text to the Windows clipboard (CF_UNICODETEXT = 13).
#[cfg(windows)]
pub fn copy_text_to_clipboard(text: &str) -> bool {
    const CF_UNICODETEXT: u32 = 13;
    let wide = to_wide_null(text);
    let bytes = wide.len() * std::mem::size_of::<u16>();

    unsafe {
        if OpenClipboard(None).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, bytes) else {
            let _ = CloseClipboard();
            return false;
        };
        let ptr = GlobalLock(hmem);
        if !ptr.is_null() {
            std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr.cast::<u16>(), wide.len());
            let _ = GlobalUnlock(hmem);
            let _ = SetClipboardData(
                CF_UNICODETEXT,
                Some(windows::Win32::Foundation::HANDLE(hmem.0)),
            );
        }
        let _ = CloseClipboard();
        let _ = HGLOBAL::default();
        true
    }
}

#[cfg(not(windows))]
pub fn copy_text_to_clipboard(_text: &str) -> bool {
    false
}

/// Toggles auto-start with Windows in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
#[cfg(windows)]
pub fn set_auto_start(enabled: bool) -> Result<(), String> {
    let mut hkey = Default::default();
    unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            Some(0),
            KEY_WRITE,
            &mut hkey,
        )
        .ok()
        .map_err(|e| e.to_string())?;

        let result = if enabled {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let cmd = format!("\"{}\"", exe.display());
            let wide = to_wide_null(&cmd);
            let byte_slice = std::slice::from_raw_parts(
                wide.as_ptr().cast::<u8>(),
                wide.len() * std::mem::size_of::<u16>(),
            );
            // Clean up any legacy GlassMusic Run entry so the app never launches twice.
            let _ = RegDeleteValueW(hkey, w!("GlassMusic"));
            RegSetValueExW(hkey, w!("Musik"), Some(0), REG_SZ, Some(byte_slice))
                .ok()
                .map_err(|e| e.to_string())
        } else {
            let _ = RegDeleteValueW(hkey, w!("Musik"));
            let _ = RegDeleteValueW(hkey, w!("GlassMusic"));
            Ok(())
        };

        let _ = RegCloseKey(hkey);
        if result.is_ok() {
            info!(enabled, "Updated Windows auto-start registry entry");
        }
        result
    }
}

#[cfg(not(windows))]
pub fn set_auto_start(_enabled: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
