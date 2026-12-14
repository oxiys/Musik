#![allow(non_camel_case_types, dead_code)]

use libloading::{Library, Symbol};
use std::ffi::{CStr, CString, c_char, c_double, c_int, c_void};
use std::path::{Path, PathBuf};
use thiserror::Error;

pub enum mpv_handle {}

pub const MPV_FORMAT_NONE: c_int = 0;
pub const MPV_FORMAT_STRING: c_int = 1;
pub const MPV_FORMAT_FLAG: c_int = 3;
pub const MPV_FORMAT_INT64: c_int = 4;
pub const MPV_FORMAT_DOUBLE: c_int = 5;

pub const MPV_EVENT_NONE: c_int = 0;
pub const MPV_EVENT_SHUTDOWN: c_int = 1;
pub const MPV_EVENT_LOG_MESSAGE: c_int = 2;
pub const MPV_EVENT_START_FILE: c_int = 6;
pub const MPV_EVENT_END_FILE: c_int = 7;
pub const MPV_EVENT_FILE_LOADED: c_int = 8;
pub const MPV_EVENT_SEEK: c_int = 20;
pub const MPV_EVENT_PLAYBACK_RESTART: c_int = 21;
pub const MPV_EVENT_PROPERTY_CHANGE: c_int = 22;

pub const MPV_END_FILE_REASON_EOF: c_int = 0;
pub const MPV_END_FILE_REASON_STOP: c_int = 2;
pub const MPV_END_FILE_REASON_QUIT: c_int = 3;
pub const MPV_END_FILE_REASON_ERROR: c_int = 4;
pub const MPV_END_FILE_REASON_REDIRECT: c_int = 5;

pub const MPV_LOG_LEVEL_FATAL: c_int = 10;
pub const MPV_LOG_LEVEL_ERROR: c_int = 20;
pub const MPV_LOG_LEVEL_WARN: c_int = 30;
pub const MPV_LOG_LEVEL_INFO: c_int = 40;

#[repr(C)]
pub struct mpv_event {
    pub event_id: c_int,
    pub error: c_int,
    pub reply_userdata: u64,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct mpv_event_property {
    pub name: *const c_char,
    pub format: c_int,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct mpv_event_log_message {
    pub prefix: *const c_char,
    pub level: *const c_char,
    pub text: *const c_char,
    pub log_level: c_int,
}

#[repr(C)]
pub struct mpv_event_end_file {
    pub reason: c_int,
    pub error: c_int,
    pub playlist_entry_id: i64,
    pub playlist_insert_id: i64,
    pub playlist_insert_num_entries: c_int,
}

type FnCreate = unsafe extern "C" fn() -> *mut mpv_handle;
type FnInitialize = unsafe extern "C" fn(*mut mpv_handle) -> c_int;
type FnTerminateDestroy = unsafe extern "C" fn(*mut mpv_handle);
type FnErrorString = unsafe extern "C" fn(c_int) -> *const c_char;
type FnSetOptionString =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char, *const c_char) -> c_int;
type FnSetProperty =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char, c_int, *mut c_void) -> c_int;
type FnSetPropertyString =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char, *const c_char) -> c_int;
type FnGetProperty =
    unsafe extern "C" fn(*mut mpv_handle, *const c_char, c_int, *mut c_void) -> c_int;
type FnObserveProperty = unsafe extern "C" fn(*mut mpv_handle, u64, *const c_char, c_int) -> c_int;
type FnCommand = unsafe extern "C" fn(*mut mpv_handle, *const *const c_char) -> c_int;
type FnWaitEvent = unsafe extern "C" fn(*mut mpv_handle, c_double) -> *mut mpv_event;
type FnWakeup = unsafe extern "C" fn(*mut mpv_handle);
type FnRequestLogMessages = unsafe extern "C" fn(*mut mpv_handle, *const c_char) -> c_int;

#[derive(Debug, Error)]
pub enum MpvFfiError {
    #[error("libmpv-2.dll non trovata (cercata accanto all'eseguibile e in vendor/mpv): {0}")]
    LibraryLoad(String),
    #[error("Simbolo libmpv mancante: {0}")]
    MissingSymbol(String),
    #[error("mpv_create ha restituito NULL")]
    CreateFailed,
    #[error("Errore libmpv ({code}): {message}")]
    MpvCode { code: c_int, message: String },
    #[error("Stringa contiene byte NUL")]
    NulByte,
}

pub struct MpvLib {
    _lib: Library,
    create: FnCreate,
    initialize: FnInitialize,
    terminate_destroy: FnTerminateDestroy,
    error_string: FnErrorString,
    set_option_string: FnSetOptionString,
    set_property: FnSetProperty,
    set_property_string: FnSetPropertyString,
    get_property: FnGetProperty,
    observe_property: FnObserveProperty,
    command: FnCommand,
    wait_event: FnWaitEvent,
    wakeup: Option<FnWakeup>,
    request_log_messages: FnRequestLogMessages,
}

impl MpvLib {
    /// Searches for `libmpv-2.dll` in explicit path, next to the running executable,
    /// in workspace `vendor/mpv/libmpv-2.dll`, or in system PATH.
    pub fn load(explicit_path: Option<&Path>) -> Result<Self, MpvFfiError> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Some(p) = explicit_path {
            candidates.push(p.to_path_buf());
        }
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
        {
            candidates.push(dir.join("libmpv-2.dll"));
            // Also support running from target/debug or target/release inside repo
            for ancestor in dir.ancestors().take(4) {
                candidates.push(ancestor.join("vendor").join("mpv").join("libmpv-2.dll"));
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd.join("vendor").join("mpv").join("libmpv-2.dll"));
            candidates.push(cwd.join("libmpv-2.dll"));
        }
        candidates.push(PathBuf::from("libmpv-2.dll"));

        let mut last_err = String::from("nessun percorso valido");
        let mut loaded = None;
        for cand in candidates {
            if cand != Path::new("libmpv-2.dll") && !cand.exists() {
                continue;
            }
            match unsafe { Library::new(&cand) } {
                Ok(lib) => {
                    tracing::info!(path = %cand.display(), "Loaded libmpv-2.dll");
                    loaded = Some(lib);
                    break;
                }
                Err(err) => {
                    last_err = format!("{}: {err}", cand.display());
                }
            }
        }

        let lib = loaded.ok_or(MpvFfiError::LibraryLoad(last_err))?;

        unsafe {
            let create = *load_sym::<FnCreate>(&lib, b"mpv_create\0")?;
            let initialize = *load_sym::<FnInitialize>(&lib, b"mpv_initialize\0")?;
            let terminate_destroy =
                *load_sym::<FnTerminateDestroy>(&lib, b"mpv_terminate_destroy\0")?;
            let error_string = *load_sym::<FnErrorString>(&lib, b"mpv_error_string\0")?;
            let set_option_string =
                *load_sym::<FnSetOptionString>(&lib, b"mpv_set_option_string\0")?;
            let set_property = *load_sym::<FnSetProperty>(&lib, b"mpv_set_property\0")?;
            let set_property_string =
                *load_sym::<FnSetPropertyString>(&lib, b"mpv_set_property_string\0")?;
            let get_property = *load_sym::<FnGetProperty>(&lib, b"mpv_get_property\0")?;
            let observe_property = *load_sym::<FnObserveProperty>(&lib, b"mpv_observe_property\0")?;
            let command = *load_sym::<FnCommand>(&lib, b"mpv_command\0")?;
            let wait_event = *load_sym::<FnWaitEvent>(&lib, b"mpv_wait_event\0")?;
            let wakeup = load_sym::<FnWakeup>(&lib, b"mpv_wakeup\0").ok().map(|s| *s);
            let request_log_messages =
                *load_sym::<FnRequestLogMessages>(&lib, b"mpv_request_log_messages\0")?;

            Ok(Self {
                _lib: lib,
                create,
                initialize,
                terminate_destroy,
                error_string,
                set_option_string,
                set_property,
                set_property_string,
                get_property,
                observe_property,
                command,
                wait_event,
                wakeup,
                request_log_messages,
            })
        }
    }

    pub fn create_handle(&self) -> Result<*mut mpv_handle, MpvFfiError> {
        let h = unsafe { (self.create)() };
        if h.is_null() {
            Err(MpvFfiError::CreateFailed)
        } else {
            Ok(h)
        }
    }

    pub fn err_str(&self, code: c_int) -> String {
        unsafe {
            let ptr = (self.error_string)(code);
            if ptr.is_null() {
                format!("code {code}")
            } else {
                CStr::from_ptr(ptr).to_string_lossy().into_owned()
            }
        }
    }

    fn check(&self, code: c_int) -> Result<(), MpvFfiError> {
        if code >= 0 {
            Ok(())
        } else {
            Err(MpvFfiError::MpvCode {
                code,
                message: self.err_str(code),
            })
        }
    }

    pub fn set_option_str(
        &self,
        h: *mut mpv_handle,
        name: &str,
        value: &str,
    ) -> Result<(), MpvFfiError> {
        let cname = CString::new(name).map_err(|_| MpvFfiError::NulByte)?;
        let cval = CString::new(value).map_err(|_| MpvFfiError::NulByte)?;
        self.check(unsafe { (self.set_option_string)(h, cname.as_ptr(), cval.as_ptr()) })
    }

    pub fn initialize(&self, h: *mut mpv_handle) -> Result<(), MpvFfiError> {
        self.check(unsafe { (self.initialize)(h) })
    }

    pub fn terminate_destroy(&self, h: *mut mpv_handle) {
        unsafe { (self.terminate_destroy)(h) }
    }

    pub fn request_log_messages(&self, h: *mut mpv_handle, level: &str) -> Result<(), MpvFfiError> {
        let clevel = CString::new(level).map_err(|_| MpvFfiError::NulByte)?;
        self.check(unsafe { (self.request_log_messages)(h, clevel.as_ptr()) })
    }

    pub fn observe_property(
        &self,
        h: *mut mpv_handle,
        id: u64,
        name: &str,
        format: c_int,
    ) -> Result<(), MpvFfiError> {
        let cname = CString::new(name).map_err(|_| MpvFfiError::NulByte)?;
        self.check(unsafe { (self.observe_property)(h, id, cname.as_ptr(), format) })
    }

    pub fn set_property_str(
        &self,
        h: *mut mpv_handle,
        name: &str,
        value: &str,
    ) -> Result<(), MpvFfiError> {
        let cname = CString::new(name).map_err(|_| MpvFfiError::NulByte)?;
        let cval = CString::new(value).map_err(|_| MpvFfiError::NulByte)?;
        self.check(unsafe { (self.set_property_string)(h, cname.as_ptr(), cval.as_ptr()) })
    }

    pub fn set_property_flag(
        &self,
        h: *mut mpv_handle,
        name: &str,
        flag: bool,
    ) -> Result<(), MpvFfiError> {
        let cname = CString::new(name).map_err(|_| MpvFfiError::NulByte)?;
        let mut val: c_int = i32::from(flag);
        self.check(unsafe {
            (self.set_property)(h, cname.as_ptr(), MPV_FORMAT_FLAG, (&raw mut val).cast())
        })
    }

    pub fn set_property_double(
        &self,
        h: *mut mpv_handle,
        name: &str,
        value: f64,
    ) -> Result<(), MpvFfiError> {
        let cname = CString::new(name).map_err(|_| MpvFfiError::NulByte)?;
        let mut val: c_double = value;
        self.check(unsafe {
            (self.set_property)(h, cname.as_ptr(), MPV_FORMAT_DOUBLE, (&raw mut val).cast())
        })
    }

    pub fn get_property_double(&self, h: *mut mpv_handle, name: &str) -> Option<f64> {
        let cname = CString::new(name).ok()?;
        let mut val: c_double = 0.0;
        let rc = unsafe {
            (self.get_property)(h, cname.as_ptr(), MPV_FORMAT_DOUBLE, (&raw mut val).cast())
        };
        (rc >= 0).then_some(val)
    }

    pub fn command(&self, h: *mut mpv_handle, args: &[&str]) -> Result<(), MpvFfiError> {
        let cstrings: Vec<CString> = args
            .iter()
            .map(|s| CString::new(*s).map_err(|_| MpvFfiError::NulByte))
            .collect::<Result<_, _>>()?;
        let mut ptrs: Vec<*const c_char> = cstrings.iter().map(|s| s.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        self.check(unsafe { (self.command)(h, ptrs.as_ptr()) })
    }

    pub fn wait_event(&self, h: *mut mpv_handle, timeout_secs: f64) -> *mut mpv_event {
        unsafe { (self.wait_event)(h, timeout_secs) }
    }

    pub fn wakeup_fn(&self) -> Option<FnWakeup> {
        self.wakeup
    }
}

/// Thread-safe handle to interrupt `mpv_wait_event` immediately when new commands arrive.
/// Guarded by a mutex cleared before `mpv_terminate_destroy` so wakeup never touches a freed handle.
pub struct MpvWaker {
    inner: std::sync::Mutex<Option<(FnWakeup, usize)>>,
}

impl MpvWaker {
    pub fn empty() -> Self {
        Self {
            inner: std::sync::Mutex::new(None),
        }
    }

    pub fn arm(&self, f: Option<FnWakeup>, h: *mut mpv_handle) {
        if let Some(wf) = f
            && let Ok(mut guard) = self.inner.lock()
        {
            *guard = Some((wf, h as usize));
        }
    }

    pub fn disarm(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            *guard = None;
        }
    }

    pub fn is_armed(&self) -> bool {
        self.inner.lock().map(|g| g.is_some()).unwrap_or(false)
    }

    pub fn wake(&self) {
        if let Ok(guard) = self.inner.lock()
            && let Some((wf, addr)) = *guard
            && addr != 0
        {
            unsafe { wf(addr as *mut mpv_handle) };
        }
    }
}

unsafe fn load_sym<'a, T>(lib: &'a Library, name: &[u8]) -> Result<Symbol<'a, T>, MpvFfiError> {
    unsafe { lib.get::<T>(name) }.map_err(|err| {
        MpvFfiError::MissingSymbol(format!(
            "{}: {err}",
            String::from_utf8_lossy(name).trim_end_matches('\0')
        ))
    })
}
