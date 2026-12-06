//! Minimal zero-bloat Win32 Open/Save File Dialog wrappers via `comdlg32.dll`.

use std::path::PathBuf;

#[cfg(windows)]
mod imp {
    use std::ffi::{OsStr, OsString};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::PathBuf;

    const OFN_OVERWRITEPROMPT: u32 = 0x0000_0002;
    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
    const OFN_EXPLORER: u32 = 0x0008_0000;
    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const COINIT_DISABLE_OLE1DDE: u32 = 0x4;

    #[repr(C)]
    struct OpenFileNameW {
        l_struct_size: u32,
        hwnd_owner: isize,
        h_instance: isize,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_cust_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: isize,
        lpfn_hook: isize,
        lp_template_name: *const u16,
        pv_reserved: *mut core::ffi::c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }

    #[link(name = "comdlg32")]
    unsafe extern "system" {
        fn GetOpenFileNameW(lpofn: *mut OpenFileNameW) -> i32;
        fn GetSaveFileNameW(lpofn: *mut OpenFileNameW) -> i32;
        fn CommDlgExtendedError() -> u32;
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(pv_reserved: *mut core::ffi::c_void, dw_co_init: u32) -> i32;
        fn CoUninitialize();
    }

    fn run_on_sta_thread<F>(f: F) -> Option<PathBuf>
    where
        F: FnOnce() -> Option<PathBuf> + Send + 'static,
    {
        std::thread::Builder::new()
            .name(String::from("musik-file-dialog"))
            .spawn(move || {
                // SAFETY: Dedicated fresh OS thread initialized as COM STA for Windows 11 shell dialogs.
                let hr = unsafe {
                    CoInitializeEx(
                        std::ptr::null_mut(),
                        COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE,
                    )
                };
                let res = f();
                if hr >= 0 {
                    unsafe { CoUninitialize() };
                }
                res
            })
            .ok()?
            .join()
            .ok()?
    }

    fn to_wide_nul(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    fn build_filter(pairs: &[(&str, &str)]) -> Vec<u16> {
        let mut out = Vec::new();
        for (label, pattern) in pairs {
            out.extend(OsStr::new(label).encode_wide());
            out.push(0);
            out.extend(OsStr::new(pattern).encode_wide());
            out.push(0);
        }
        out.push(0);
        out
    }

    pub fn pick_open_file(title: &str, filters: &[(&str, &str)]) -> Option<PathBuf> {
        let title_w = to_wide_nul(title);
        let filter_w = build_filter(filters);
        run_on_sta_thread(move || {
            let mut buf = vec![0u16; 32_768];
            let mut ofn = OpenFileNameW {
                l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
                hwnd_owner: 0,
                h_instance: 0,
                lpstr_filter: filter_w.as_ptr(),
                lpstr_custom_filter: std::ptr::null_mut(),
                n_max_cust_filter: 0,
                n_filter_index: 1,
                lpstr_file: buf.as_mut_ptr(),
                n_max_file: buf.len() as u32,
                lpstr_file_title: std::ptr::null_mut(),
                n_max_file_title: 0,
                lpstr_initial_dir: std::ptr::null(),
                lpstr_title: title_w.as_ptr(),
                flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
                n_file_offset: 0,
                n_file_extension: 0,
                lpstr_def_ext: std::ptr::null(),
                l_cust_data: 0,
                lpfn_hook: 0,
                lp_template_name: std::ptr::null(),
                pv_reserved: std::ptr::null_mut(),
                dw_reserved: 0,
                flags_ex: 0,
            };
            // SAFETY: `ofn` points to live stack/heap buffers valid for the duration of the modal call.
            let ok = unsafe { GetOpenFileNameW(&mut ofn) };
            if ok == 0 {
                let err = unsafe { CommDlgExtendedError() };
                if err != 0 {
                    tracing::warn!(code = err, "GetOpenFileNameW failed");
                }
                return None;
            }
            let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            Some(PathBuf::from(OsString::from_wide(&buf[..end])))
        })
    }

    pub fn pick_save_file(
        title: &str,
        default_name: &str,
        default_ext: &str,
        filters: &[(&str, &str)],
    ) -> Option<PathBuf> {
        let def_w = to_wide_nul(default_name);
        let title_w = to_wide_nul(title);
        let ext_w = to_wide_nul(default_ext);
        let filter_w = build_filter(filters);
        run_on_sta_thread(move || {
            let mut buf = vec![0u16; 32_768];
            let copy_len = def_w.len().min(buf.len() - 1);
            buf[..copy_len].copy_from_slice(&def_w[..copy_len]);

            let mut ofn = OpenFileNameW {
                l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
                hwnd_owner: 0,
                h_instance: 0,
                lpstr_filter: filter_w.as_ptr(),
                lpstr_custom_filter: std::ptr::null_mut(),
                n_max_cust_filter: 0,
                n_filter_index: 1,
                lpstr_file: buf.as_mut_ptr(),
                n_max_file: buf.len() as u32,
                lpstr_file_title: std::ptr::null_mut(),
                n_max_file_title: 0,
                lpstr_initial_dir: std::ptr::null(),
                lpstr_title: title_w.as_ptr(),
                flags: OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
                n_file_offset: 0,
                n_file_extension: 0,
                lpstr_def_ext: ext_w.as_ptr(),
                l_cust_data: 0,
                lpfn_hook: 0,
                lp_template_name: std::ptr::null(),
                pv_reserved: std::ptr::null_mut(),
                dw_reserved: 0,
                flags_ex: 0,
            };
            // SAFETY: `ofn` points to live stack/heap buffers valid for the duration of the modal call.
            let ok = unsafe { GetSaveFileNameW(&mut ofn) };
            if ok == 0 {
                let err = unsafe { CommDlgExtendedError() };
                if err != 0 {
                    tracing::warn!(code = err, "GetSaveFileNameW failed");
                }
                return None;
            }
            let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            Some(PathBuf::from(OsString::from_wide(&buf[..end])))
        })
    }
}

/// Opens a native file picker for Musik / SimpMusic / Metrolist / RiMusic / Spotify CSV / M3U files.
pub fn pick_import_file() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        imp::pick_open_file(
            "Importa libreria o playlist in Musik",
            &[
                (
                    "Backup e Playlist (SimpMusic, Metrolist, RiMusic, Spotify CSV, M3U, JSON)",
                    "*.backup;*.db;*.sqlite;*.json;*.csv;*.m3u;*.m3u8;*.txt",
                ),
                ("Tutti i file (*.*)", "*.*"),
            ],
        )
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Opens a native save dialog for exporting a portable Musik JSON backup.
pub fn pick_export_json_file() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        imp::pick_save_file(
            "Esporta backup libreria Musik",
            "musik-backup.json",
            "json",
            &[("Backup Musik JSON (*.json)", "*.json")],
        )
    }
    #[cfg(not(windows))]
    {
        None
    }
}
