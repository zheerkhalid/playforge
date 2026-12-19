//! libmpv, loaded at run time from `libmpv-2.dll` (or `mpv-2.dll`) next to the EXE.
//! Only the stable client API is used (client.h); the DLL stays a separate,
//! replaceable file, which is what the LGPL asks of us.

#![allow(dead_code)]

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const FORMAT_NONE: c_int = 0;
pub const FORMAT_STRING: c_int = 1;
pub const FORMAT_FLAG: c_int = 3;
pub const FORMAT_INT64: c_int = 4;
pub const FORMAT_DOUBLE: c_int = 5;
pub const FORMAT_NODE: c_int = 6;

pub const EVENT_NONE: c_int = 0;
pub const EVENT_SHUTDOWN: c_int = 1;
pub const EVENT_LOG_MESSAGE: c_int = 2;
pub const EVENT_COMMAND_REPLY: c_int = 5;
pub const EVENT_START_FILE: c_int = 6;
pub const EVENT_END_FILE: c_int = 7;
pub const EVENT_FILE_LOADED: c_int = 8;
pub const EVENT_CLIENT_MESSAGE: c_int = 16;
pub const EVENT_VIDEO_RECONFIG: c_int = 17;
pub const EVENT_AUDIO_RECONFIG: c_int = 18;
pub const EVENT_SEEK: c_int = 20;
pub const EVENT_PLAYBACK_RESTART: c_int = 21;
pub const EVENT_PROPERTY_CHANGE: c_int = 22;

pub const END_EOF: c_int = 0;
pub const END_STOP: c_int = 2;
pub const END_QUIT: c_int = 3;
pub const END_ERROR: c_int = 4;
pub const END_REDIRECT: c_int = 5;

#[repr(C)]
pub struct RawEvent {
    pub event_id: c_int,
    pub error: c_int,
    pub reply_userdata: u64,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct RawEventProperty {
    pub name: *const c_char,
    pub format: c_int,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct RawEventEndFile {
    pub reason: c_int,
    pub error: c_int,
    pub playlist_entry_id: i64,
    pub playlist_insert_id: i64,
    pub playlist_insert_num_entries: c_int,
}

#[repr(C)]
pub struct RawLogMessage {
    pub prefix: *const c_char,
    pub level: *const c_char,
    pub text: *const c_char,
    pub log_level: c_int,
}

type Handle = *mut c_void;

struct Api {
    client_api_version: unsafe extern "C" fn() -> u64,
    error_string: unsafe extern "C" fn(c_int) -> *const c_char,
    free: unsafe extern "C" fn(*mut c_void),
    create: unsafe extern "C" fn() -> Handle,
    initialize: unsafe extern "C" fn(Handle) -> c_int,
    terminate_destroy: unsafe extern "C" fn(Handle),
    set_option_string: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    command: unsafe extern "C" fn(Handle, *mut *const c_char) -> c_int,
    command_async: unsafe extern "C" fn(Handle, u64, *mut *const c_char) -> c_int,
    set_property: unsafe extern "C" fn(Handle, *const c_char, c_int, *mut c_void) -> c_int,
    set_property_string: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    get_property: unsafe extern "C" fn(Handle, *const c_char, c_int, *mut c_void) -> c_int,
    get_property_string: unsafe extern "C" fn(Handle, *const c_char) -> *mut c_char,
    observe_property: unsafe extern "C" fn(Handle, u64, *const c_char, c_int) -> c_int,
    request_log_messages: unsafe extern "C" fn(Handle, *const c_char) -> c_int,
    wait_event: unsafe extern "C" fn(Handle, f64) -> *mut RawEvent,
    wakeup: unsafe extern "C" fn(Handle),
    set_wakeup_callback: unsafe extern "C" fn(Handle, Option<unsafe extern "C" fn(*mut c_void)>, *mut c_void),
}

static API: OnceLock<Result<Api, String>> = OnceLock::new();
static DLL_PATH: OnceLock<PathBuf> = OnceLock::new();

/// DLL names tried, in order, next to the EXE and then in `mpv\` below it.
pub const DLL_NAMES: [&str; 2] = ["libmpv-2.dll", "mpv-2.dll"];

pub fn exe_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| PathBuf::from("."))
}

/// Candidate locations of the libmpv DLL.
pub fn dll_candidates() -> Vec<PathBuf> {
    let mut v = Vec::new();
    let dirs = [exe_dir(), exe_dir().join("mpv")];
    for d in &dirs {
        for n in DLL_NAMES {
            v.push(d.join(n));
        }
    }
    // Developer builds: the repository's mpv\ folder (two or three levels above target\...\).
    if let Ok(cwd) = std::env::current_dir() {
        for n in DLL_NAMES {
            v.push(cwd.join("mpv").join(n));
        }
    }
    v
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn load_api() -> Result<Api, String> {
    use windows::core::{PCSTR, PCWSTR};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR};
    let mut tried = Vec::new();
    for path in dll_candidates() {
        if !path.is_file() {
            tried.push(path.display().to_string());
            continue;
        }
        let w = wide(&path.to_string_lossy());
        let module = unsafe { LoadLibraryExW(PCWSTR(w.as_ptr()), None, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS) };
        let module = match module {
            Ok(m) => m,
            Err(e) => {
                tried.push(format!("{} ({e})", path.display()));
                continue;
            }
        };
        let _ = DLL_PATH.set(path.clone());
        macro_rules! sym {
            ($name:literal) => {{
                let p = unsafe { GetProcAddress(module, PCSTR(concat!($name, "\0").as_ptr())) };
                match p {
                    #[allow(clippy::missing_transmute_annotations)] // the target is each field's fn type
                    Some(f) => unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, _>(f) },
                    None => return Err(format!("{} lacks {}", path.display(), $name)),
                }
            }};
        }
        return Ok(Api {
            client_api_version: sym!("mpv_client_api_version"),
            error_string: sym!("mpv_error_string"),
            free: sym!("mpv_free"),
            create: sym!("mpv_create"),
            initialize: sym!("mpv_initialize"),
            terminate_destroy: sym!("mpv_terminate_destroy"),
            set_option_string: sym!("mpv_set_option_string"),
            command: sym!("mpv_command"),
            command_async: sym!("mpv_command_async"),
            set_property: sym!("mpv_set_property"),
            set_property_string: sym!("mpv_set_property_string"),
            get_property: sym!("mpv_get_property"),
            get_property_string: sym!("mpv_get_property_string"),
            observe_property: sym!("mpv_observe_property"),
            request_log_messages: sym!("mpv_request_log_messages"),
            wait_event: sym!("mpv_wait_event"),
            wakeup: sym!("mpv_wakeup"),
            set_wakeup_callback: sym!("mpv_set_wakeup_callback"),
        });
    }
    Err(format!("libmpv-2.dll was not found. Looked in:\n{}", tried.join("\n")))
}

fn api() -> Result<&'static Api, String> {
    API.get_or_init(load_api).as_ref().map_err(Clone::clone)
}

/// Loads the DLL (once) and reports where it came from, or why it failed.
pub fn ensure_loaded() -> Result<PathBuf, String> {
    api()?;
    Ok(DLL_PATH.get().cloned().unwrap_or_default())
}

pub fn error_string(code: c_int) -> String {
    match api() {
        Ok(a) => unsafe { CStr::from_ptr((a.error_string)(code)).to_string_lossy().into_owned() },
        Err(e) => e,
    }
}

pub fn client_api_version() -> u64 {
    api().map(|a| unsafe { (a.client_api_version)() }).unwrap_or(0)
}

/// A decoded event; data the app does not use is dropped.
#[derive(Debug, Clone)]
pub enum Event {
    Shutdown,
    StartFile,
    EndFile { reason: i32, error: i32 },
    FileLoaded,
    VideoReconfig,
    AudioReconfig,
    Seek,
    PlaybackRestart,
    Property { id: u64, name: String, value: PropValue },
    Log { level: String, prefix: String, text: String },
    ClientMessage(Vec<String>),
    CommandReply { id: u64, error: i32 },
    Other(i32),
}

#[derive(Debug, Clone, PartialEq)]
pub enum PropValue {
    None,
    Flag(bool),
    Int(i64),
    Double(f64),
    Str(String),
}

impl PropValue {
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            PropValue::Double(d) => Some(*d),
            PropValue::Int(i) => Some(*i as f64),
            _ => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            PropValue::Flag(b) => Some(*b),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            PropValue::Str(s) => Some(s),
            _ => None,
        }
    }
}

pub struct Mpv {
    h: Handle,
}

// The client API is thread-safe; the handle may be used from any thread.
unsafe impl Send for Mpv {}
unsafe impl Sync for Mpv {}

fn cs(s: &str) -> CString {
    CString::new(s.replace('\0', "")).expect("no nul")
}

impl Mpv {
    /// Creates a handle and applies `options` before initialisation.
    pub fn new(options: &[(&str, String)]) -> Result<Mpv, String> {
        let a = api()?;
        let h = unsafe { (a.create)() };
        if h.is_null() {
            return Err("mpv_create failed".into());
        }
        let m = Mpv { h };
        for (k, v) in options {
            let r = m.set_option(k, v);
            if r < 0 {
                // Unknown options in a newer/older DLL must not stop the player.
                eprintln!("mpv option {k}={v}: {}", error_string(r));
            }
        }
        let r = unsafe { (a.initialize)(h) };
        if r < 0 {
            return Err(format!("mpv_initialize: {}", error_string(r)));
        }
        Ok(m)
    }

    fn a(&self) -> &'static Api {
        api().expect("api loaded")
    }

    pub fn set_option(&self, name: &str, value: &str) -> i32 {
        let (n, v) = (cs(name), cs(value));
        unsafe { (self.a().set_option_string)(self.h, n.as_ptr(), v.as_ptr()) }
    }

    pub fn command(&self, args: &[&str]) -> Result<(), String> {
        let cstrs: Vec<CString> = args.iter().map(|s| cs(s)).collect();
        let mut ptrs: Vec<*const c_char> = cstrs.iter().map(|c| c.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        let r = unsafe { (self.a().command)(self.h, ptrs.as_mut_ptr()) };
        if r < 0 {
            Err(format!("{}: {}", args.first().unwrap_or(&""), error_string(r)))
        } else {
            Ok(())
        }
    }

    pub fn command_async(&self, id: u64, args: &[&str]) -> Result<(), String> {
        let cstrs: Vec<CString> = args.iter().map(|s| cs(s)).collect();
        let mut ptrs: Vec<*const c_char> = cstrs.iter().map(|c| c.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        let r = unsafe { (self.a().command_async)(self.h, id, ptrs.as_mut_ptr()) };
        if r < 0 {
            Err(error_string(r))
        } else {
            Ok(())
        }
    }

    pub fn set_str(&self, name: &str, value: &str) -> Result<(), String> {
        let (n, v) = (cs(name), cs(value));
        let r = unsafe { (self.a().set_property_string)(self.h, n.as_ptr(), v.as_ptr()) };
        if r < 0 {
            Err(format!("{name}={value}: {}", error_string(r)))
        } else {
            Ok(())
        }
    }

    pub fn set_f64(&self, name: &str, mut value: f64) -> Result<(), String> {
        let n = cs(name);
        let r = unsafe { (self.a().set_property)(self.h, n.as_ptr(), FORMAT_DOUBLE, &mut value as *mut f64 as *mut c_void) };
        if r < 0 {
            Err(format!("{name}: {}", error_string(r)))
        } else {
            Ok(())
        }
    }

    pub fn set_i64(&self, name: &str, mut value: i64) -> Result<(), String> {
        let n = cs(name);
        let r = unsafe { (self.a().set_property)(self.h, n.as_ptr(), FORMAT_INT64, &mut value as *mut i64 as *mut c_void) };
        if r < 0 {
            Err(format!("{name}: {}", error_string(r)))
        } else {
            Ok(())
        }
    }

    pub fn set_flag(&self, name: &str, value: bool) -> Result<(), String> {
        let n = cs(name);
        let mut v: c_int = value as c_int;
        let r = unsafe { (self.a().set_property)(self.h, n.as_ptr(), FORMAT_FLAG, &mut v as *mut c_int as *mut c_void) };
        if r < 0 {
            Err(format!("{name}: {}", error_string(r)))
        } else {
            Ok(())
        }
    }

    pub fn get_str(&self, name: &str) -> Option<String> {
        let n = cs(name);
        let p = unsafe { (self.a().get_property_string)(self.h, n.as_ptr()) };
        if p.is_null() {
            return None;
        }
        let s = unsafe { CStr::from_ptr(p).to_string_lossy().into_owned() };
        unsafe { (self.a().free)(p as *mut c_void) };
        Some(s)
    }

    pub fn get_f64(&self, name: &str) -> Option<f64> {
        let n = cs(name);
        let mut v: f64 = 0.0;
        let r = unsafe { (self.a().get_property)(self.h, n.as_ptr(), FORMAT_DOUBLE, &mut v as *mut f64 as *mut c_void) };
        (r >= 0).then_some(v)
    }

    pub fn get_i64(&self, name: &str) -> Option<i64> {
        let n = cs(name);
        let mut v: i64 = 0;
        let r = unsafe { (self.a().get_property)(self.h, n.as_ptr(), FORMAT_INT64, &mut v as *mut i64 as *mut c_void) };
        (r >= 0).then_some(v)
    }

    pub fn get_flag(&self, name: &str) -> Option<bool> {
        let n = cs(name);
        let mut v: c_int = 0;
        let r = unsafe { (self.a().get_property)(self.h, n.as_ptr(), FORMAT_FLAG, &mut v as *mut c_int as *mut c_void) };
        (r >= 0).then_some(v != 0)
    }

    /// Node properties (track-list, chapter-list, ...) come back as JSON text.
    pub fn get_json(&self, name: &str) -> Option<serde_json::Value> {
        self.get_str(name).and_then(|s| serde_json::from_str(&s).ok())
    }

    pub fn observe(&self, id: u64, name: &str, format: c_int) {
        let n = cs(name);
        unsafe { (self.a().observe_property)(self.h, id, n.as_ptr(), format) };
    }

    pub fn request_log(&self, level: &str) {
        let l = cs(level);
        unsafe { (self.a().request_log_messages)(self.h, l.as_ptr()) };
    }

    /// Calls `cb(data)` from an mpv thread whenever new events are queued.
    pub fn set_wakeup(&self, cb: unsafe extern "C" fn(*mut c_void), data: *mut c_void) {
        unsafe { (self.a().set_wakeup_callback)(self.h, Some(cb), data) };
    }

    pub fn wakeup(&self) {
        unsafe { (self.a().wakeup)(self.h) };
    }

    /// Returns the next event, waiting at most `timeout` seconds (0 = poll).
    pub fn wait_event(&self, timeout: f64) -> Option<Event> {
        let e = unsafe { &*(self.a().wait_event)(self.h, timeout) };
        let s = |p: *const c_char| if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p).to_string_lossy().into_owned() } };
        Some(match e.event_id {
            EVENT_NONE => return None,
            EVENT_SHUTDOWN => Event::Shutdown,
            EVENT_START_FILE => Event::StartFile,
            EVENT_FILE_LOADED => Event::FileLoaded,
            EVENT_VIDEO_RECONFIG => Event::VideoReconfig,
            EVENT_AUDIO_RECONFIG => Event::AudioReconfig,
            EVENT_SEEK => Event::Seek,
            EVENT_PLAYBACK_RESTART => Event::PlaybackRestart,
            EVENT_COMMAND_REPLY => Event::CommandReply { id: e.reply_userdata, error: e.error },
            EVENT_END_FILE => {
                let d = unsafe { &*(e.data as *const RawEventEndFile) };
                Event::EndFile { reason: d.reason, error: d.error }
            }
            EVENT_LOG_MESSAGE => {
                let d = unsafe { &*(e.data as *const RawLogMessage) };
                Event::Log { level: s(d.level), prefix: s(d.prefix), text: s(d.text).trim_end().to_string() }
            }
            EVENT_CLIENT_MESSAGE => {
                #[repr(C)]
                struct Cm {
                    num_args: c_int,
                    args: *const *const c_char,
                }
                let d = unsafe { &*(e.data as *const Cm) };
                let mut v = Vec::new();
                for i in 0..d.num_args.max(0) as usize {
                    v.push(s(unsafe { *d.args.add(i) }));
                }
                Event::ClientMessage(v)
            }
            EVENT_PROPERTY_CHANGE => {
                let d = unsafe { &*(e.data as *const RawEventProperty) };
                let value = if d.data.is_null() {
                    PropValue::None
                } else {
                    match d.format {
                        FORMAT_FLAG => PropValue::Flag(unsafe { *(d.data as *const c_int) } != 0),
                        FORMAT_INT64 => PropValue::Int(unsafe { *(d.data as *const i64) }),
                        FORMAT_DOUBLE => PropValue::Double(unsafe { *(d.data as *const f64) }),
                        FORMAT_STRING => PropValue::Str(s(unsafe { *(d.data as *const *const c_char) })),
                        _ => PropValue::None,
                    }
                };
                Event::Property { id: e.reply_userdata, name: s(d.name), value }
            }
            other => Event::Other(other),
        })
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        if let Ok(a) = api() {
            unsafe { (a.terminate_destroy)(self.h) };
        }
    }
}

/// Quotes a value for an mpv option list (`--glsl-shaders` etc.) or for
/// `vf`/`af` strings: `%len%text` keeps any character intact.
pub fn quote_len(s: &str) -> String {
    format!("%{}%{}", s.len(), s)
}
