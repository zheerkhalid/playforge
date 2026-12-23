//! The Options dialog: a tree of pages in the classic layout. Most pages are
//! declared as lists of items bound to settings keys; Keys, Formats and Shaders
//! have their own pages. Changes go to a working copy until OK or Apply.

use crate::app::App;
use crate::commands::{def, Cmd, COMMANDS};
use crate::dialogs::{self, button, checkbox, ctl, edit, is_checked, item, label, Dlg};
use crate::keys::{Binding, KeyMap, MouseTrigger, APP_COMMANDS, MOD_ALT, MOD_CTRL, MOD_SHIFT, MOUSE_NAMES};
use crate::panels::{lv_clear, lv_column, lv_count, lv_insert, lv_selected, lv_set};
use crate::win::*;
use serde_json::Value;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::Win32::System::SystemServices::*;

type Choices = &'static [(&'static str, &'static str)];

pub enum It {
    Group(&'static str),
    Check(&'static str, &'static str),
    Combo(&'static str, &'static str, Choices),
    DynCombo(&'static str, &'static str, fn(&App) -> Vec<(String, String)>),
    Int(&'static str, &'static str, i64, i64),
    Num(&'static str, &'static str, f64, f64),
    Text(&'static str, &'static str),
    Color(&'static str, &'static str),
    Font(&'static str, &'static str),
    Folder(&'static str, &'static str),
    File(&'static str, &'static str, &'static str),
    Multi(&'static str, &'static str, i32),
    Note(&'static str),
    Button(&'static str, u32),
}

#[derive(Copy, Clone, PartialEq)]
pub enum Custom {
    None,
    Keys,
    Formats,
    Shaders,
}

pub struct Page {
    pub name: &'static str,
    pub parent: Option<&'static str>,
    pub items: Vec<It>,
    pub custom: Custom,
}

const ON_TOP: Choices = &[("never", "Never"), ("always", "Always"), ("playing", "While playing"), ("video", "While playing video")];
const TITLE: Choices = &[("name", "File name (or title)"), ("path", "Full path"), ("none", "Just \"PlayForge\"")];
const AFTER: Choices = &[("next", "Play the next file in the playlist"), ("nothing", "Do nothing"), ("close", "Close the file"), ("exit", "Exit PlayForge")];
const LOOP: Choices = &[("off", "Off"), ("file", "Repeat the file"), ("playlist", "Repeat the playlist")];
const AUTOZOOM: Choices = &[("off", "Off (keep the window size)"), ("50", "50%"), ("100", "100%"), ("200", "200%"), ("fit", "Auto fit"), ("fit_larger", "Auto fit (larger videos only)")];
const VO: Choices = &[("gpu-next", "gpu-next (libplacebo, recommended)"), ("gpu", "gpu (classic)")];
const GPU_API: Choices = &[("auto", "Automatic"), ("d3d11", "Direct3D 11"), ("vulkan", "Vulkan"), ("opengl", "OpenGL")];
const HWDEC: Choices = &[("auto-safe", "Automatic (safe)"), ("auto", "Automatic (any)"), ("d3d11va", "D3D11VA"), ("d3d11va-copy", "D3D11VA (copy-back)"), ("dxva2", "DXVA2"), ("nvdec", "NVIDIA NVDEC"), ("vulkan", "Vulkan"), ("no", "Off (software)")];
const VSYNC: Choices = &[("audio", "Sync video to audio"), ("display-resample", "Sync to display (resample audio)"), ("display-tempo", "Sync to display (change tempo)")];
const SCALE: Choices = &[("bilinear", "Bilinear (fastest)"), ("bicubic", "Bicubic"), ("spline36", "Spline36"), ("lanczos", "Lanczos"), ("ewa_lanczossharp", "EWA Lanczos sharp (best, slow)")];
const TONEMAP: Choices = &[("auto", "Automatic"), ("bt.2390", "BT.2390"), ("spline", "Spline"), ("hable", "Hable"), ("reinhard", "Reinhard"), ("mobius", "Mobius"), ("clip", "Clip")];
const FRAME: Choices = &[("inside", "Touch window from inside"), ("outside", "Touch window from outside"), ("stretch", "Stretch to window"), ("normal", "Normal size"), ("half", "Half size"), ("double", "Double size")];
const SUBAUTO: Choices = &[("fuzzy", "Files that contain the video's name"), ("exact", "Files with exactly the video's name"), ("all", "All subtitle files in the folder"), ("no", "Off")];
const CODEPAGE: Choices = &[
    ("auto", "Detect automatically"),
    ("utf-8", "UTF-8"),
    ("cp1256", "Arabic / Kurdish (Windows-1256)"),
    ("iso-8859-6", "Arabic (ISO-8859-6)"),
    ("cp1252", "Western (Windows-1252)"),
    ("cp1250", "Central European (Windows-1250)"),
    ("cp1251", "Cyrillic (Windows-1251)"),
    ("cp1253", "Greek (Windows-1253)"),
    ("cp1254", "Turkish (Windows-1254)"),
    ("cp1255", "Hebrew (Windows-1255)"),
    ("cp1257", "Baltic (Windows-1257)"),
    ("cp874", "Thai (Windows-874)"),
    ("gb18030", "Chinese simplified (GB18030)"),
    ("big5", "Chinese traditional (Big5)"),
    ("shift_jis", "Japanese (Shift-JIS)"),
    ("euc-kr", "Korean (EUC-KR)"),
];
const ASS_OVERRIDE: Choices = &[("no", "Never (keep the file's styles)"), ("scale", "Scale only"), ("yes", "Apply the font and size"), ("force", "Always use this style"), ("strip", "Strip all styling")];
const CHANNELS: Choices = &[("auto-safe", "As in the file"), ("stereo", "Stereo (downmix)"), ("mono", "Mono"), ("5.1", "5.1"), ("7.1", "7.1")];
const AUDIOFILE: Choices = &[("no", "Off"), ("exact", "Same name"), ("fuzzy", "Name contains the video's name"), ("all", "All audio files in the folder")];
const DEINT: Choices = &[("no", "Off"), ("yes", "On"), ("auto", "Automatic (when the file says interlaced)")];
const FRAMEDROP: Choices = &[("vo", "Drop late frames at output"), ("decoder", "Drop at decoder"), ("decoder+vo", "Both"), ("no", "Never drop")];
const CACHE: Choices = &[("auto", "Automatic (network streams)"), ("yes", "Always"), ("no", "Never")];
const SHOTFMT: Choices = &[("png", "PNG"), ("jpg", "JPEG"), ("webp", "WebP")];
const LOGO: Choices = &[("internal", "PlayForge logo"), ("file", "Image file"), ("none", "None (just the background)")];

fn monitors_list(_: &App) -> Vec<(String, String)> {
    let mut v = vec![("current".to_string(), "The monitor the window is on".to_string()), ("primary".to_string(), "Primary monitor".to_string())];
    for (i, (name, r)) in crate::app::monitors().into_iter().enumerate() {
        v.push((name.clone(), format!("Monitor {} ({} x {}) {}", i + 1, r.right - r.left, r.bottom - r.top, name)));
    }
    v
}

fn devices_list(a: &App) -> Vec<(String, String)> {
    a.audio_devices()
}

pub fn pages() -> Vec<Page> {
    use It::*;
    let p = |name, parent, items: Vec<It>| Page { name, parent, items, custom: Custom::None };
    vec![
        p(
            "Player",
            None,
            vec![
                Group("Open options"),
                Check("single_instance", "Use the same player for each media file"),
                Check("enqueue_from_explorer", "Files opened from Explorer are added to the playlist"),
                Combo("title_mode", "Title bar shows", TITLE),
                Group("Window"),
                Combo("on_top", "Stay on top", ON_TOP),
                Check("snap_to_edges", "Snap to screen edges"),
                Check("remember_window", "Remember the window position and size"),
                Check("video_click_drags_window", "Drag the video to move the window"),
                Group("Appearance"),
                Combo("theme", "Theme", crate::theme::CHOICES),
                Group("History"),
                Check("keep_history", "Keep a history of recently opened files"),
                Int("recent_max", "Recent files to remember", 0, 100),
                Check("remember_position", "Remember the position in each file (resume)"),
                Int("resume_min_seconds", "Only for positions after (seconds)", 0, 3600),
                Check("remember_playlist", "Remember the last playlist"),
                Group("Windows integration"),
                Check("taskbar_buttons", "Play/pause, previous and next buttons in the taskbar preview (after a restart)"),
                Check("tray_progress", "Show progress on the taskbar button"),
                Check("smtc", "Windows media controls and \"now playing\" (media keys, lock screen)"),
                Check("global_media_keys", "Media keys work when PlayForge is in the background"),
                Check("inhibit_sleep", "Keep the screen on while a video plays"),
            ],
        ),
        Page { name: "Formats", parent: Some("Player"), items: vec![], custom: Custom::Formats },
        Page { name: "Keys", parent: Some("Player"), items: vec![], custom: Custom::Keys },
        p("Logo", Some("Player"), vec![Combo("logo_mode", "Show when nothing plays", LOGO), File("logo_file", "Image file", "Images\0*.png;*.jpg;*.jpeg;*.bmp\0"), Color("background_color", "Background colour"), Note("The logo also shows while audio-only files play.")]),
        p(
            "Web Interface",
            Some("Player"),
            vec![
                Check("web_enabled", "Control PlayForge from a web browser"),
                Int("web_port", "Port", 1024, 65535),
                Check("web_lan", "Allow other devices on the network (needs the token)"),
                Text("web_token", "Access token"),
                Button("Make a new token", 1),
                Button("Open in the browser", 2),
                Note("Off by default. Without the network option it only answers this PC (127.0.0.1). With it, every request must carry the token, for example http://192.168.1.5:13590/?token=..."),
            ],
        ),
        p("Screenshots", Some("Player"), vec![Folder("screenshot_dir", "Save images to"), Combo("screenshot_format", "Format", SHOTFMT), Int("screenshot_jpeg_quality", "JPEG quality", 1, 100), Note("Leave the folder empty to use Pictures\\PlayForge. Save Image (Alt+I) asks for a name; Save Image (Auto) (F5) does not.")]),
        p(
            "Playback",
            None,
            vec![
                Group("Volume"),
                Num("volume_step", "Volume step (%)", 0.5, 50.0),
                Int("volume_max", "Maximum volume, boost (%)", 100, 1000),
                Check("remember_volume", "Remember the volume"),
                Group("Playback"),
                Check("autoplay", "Start playing when a file opens"),
                Combo("after_playback", "After a file ends", AFTER),
                Combo("loop_mode", "Repeat", LOOP),
                Check("shuffle", "Shuffle the playlist"),
                Check("auto_load_folder", "Opening one file also loads the other files of its folder"),
                Group("Speed"),
                Num("speed_step", "Speed step (0 = double / halve)", 0.0, 1.0),
                Check("pitch_correction", "Keep the pitch when the speed changes"),
                Group("Window size"),
                Combo("auto_zoom", "Auto-zoom when a video opens", AUTOZOOM),
                Int("auto_fit_percent", "Auto fit: share of the screen (%)", 10, 100),
                Group("Seeking"),
                Int("jump_small_ms", "Small jump (ms)", 10, 3_600_000),
                Int("jump_medium_ms", "Medium jump (ms)", 10, 3_600_000),
                Int("jump_large_ms", "Large jump (ms)", 10, 3_600_000),
                Check("fast_seek", "Fast seek (to the nearest keyframe)"),
                Check("scroll_seek_on_seekbar", "Mouse wheel over the seek bar seeks"),
                Check("seekbar_preview_image", "Show a small picture above the seek bar (local videos)"),
                Check("seekbar_preview_time", "Show the time under the mouse on the seek bar"),
                Group("Default tracks"),
                Text("audio_lang", "Preferred audio languages (e.g. ku,ckb,ar,en)"),
                Text("sub_lang", "Preferred subtitle languages"),
            ],
        ),
        p(
            "Output",
            Some("Playback"),
            vec![
                Combo("vo", "Video renderer", VO),
                Combo("gpu_api", "Graphics API", GPU_API),
                Combo("hwdec", "Hardware decoding", HWDEC),
                Text("hwdec_codecs", "Codecs to decode in hardware"),
                Combo("video_sync", "Synchronisation", VSYNC),
                Check("interpolation", "Smooth motion (interpolation; needs display sync)"),
                Check("deband", "Remove banding"),
                Combo("scale", "Upscaling", SCALE),
                Group("HDR and colour"),
                Combo("tone_mapping", "HDR tone mapping", TONEMAP),
                Check("hdr_peak_detect", "Measure the HDR peak per scene"),
                Check("icc_auto", "Use the monitor's colour profile (ICC)"),
                Group("Video frame"),
                Combo("video_frame", "Video frame", FRAME),
                Check("keep_aspect", "Keep the aspect ratio"),
            ],
        ),
        Page { name: "Shaders", parent: Some("Playback"), items: vec![], custom: Custom::Shaders },
        p(
            "Full Screen",
            Some("Playback"),
            vec![
                DynCombo("fs_monitor", "Full-screen monitor", monitors_list),
                Check("fs_on_open", "Open files in full screen"),
                Check("fs_hide_menu", "Hide the menu in full screen"),
                Check("fs_hide_controls", "Hide the controls in full screen"),
                Check("fs_controls_on_hover", "Show the controls when the mouse is at the bottom"),
                Int("fs_controls_delay_ms", "Hide them again after (ms)", 0, 10000),
                Int("hide_cursor_ms", "Hide the mouse pointer after (ms, 0 = never)", 0, 60000),
                Check("fs_exit_at_end", "Leave full screen when playback ends"),
            ],
        ),
        p(
            "Subtitles",
            None,
            vec![
                Combo("sub_auto", "Load subtitle files automatically", SUBAUTO),
                Text("sub_paths", "Also look in these folders (; separated)"),
                Combo("sub_codepage", "Text encoding of old subtitle files", CODEPAGE),
                Int("sub_delay_step_ms", "Delay step (ms)", 10, 10000),
                Check("sub_fix_timing", "Fix small gaps and overlaps"),
                Check("sub_visible", "Show subtitles"),
                Check("secondary_sub_top", "Secondary subtitles at the top"),
                Note("Embedded and external subtitles (SRT, ASS/SSA, WebVTT, PGS/SUP, VobSub) are drawn by libass, which shapes Kurdish, Arabic and other right-to-left scripts correctly."),
            ],
        ),
        p(
            "Default Style",
            Some("Subtitles"),
            vec![
                Font("sub_font", "Font"),
                Int("sub_size", "Size", 8, 200),
                Check("sub_bold", "Bold"),
                Color("sub_color", "Text colour"),
                Color("sub_border_color", "Outline colour"),
                Num("sub_border", "Outline width", 0.0, 20.0),
                Num("sub_shadow", "Shadow offset", 0.0, 20.0),
                Check("sub_back_box", "Draw a box behind the text"),
                Color("sub_back_color", "Box colour (#AARRGGBB)"),
                Int("sub_pos", "Vertical position (0 top - 100 bottom)", 0, 150),
                Int("sub_margin_y", "Bottom margin", 0, 300),
                Combo("sub_override_ass", "Use this style for ASS/SSA subtitles", ASS_OVERRIDE),
            ],
        ),
        p(
            "Audio",
            None,
            vec![
                DynCombo("audio_device", "Output device", devices_list),
                Combo("audio_channels", "Channels", CHANNELS),
                Check("normalize", "Normalize the volume (even out loud and quiet parts)"),
                Int("audio_delay_step_ms", "Delay step (ms)", 1, 5000),
                Check("audio_exclusive", "Exclusive mode (WASAPI)"),
                Combo("audio_file_auto", "Load external audio files automatically", AUDIOFILE),
            ],
        ),
        p(
            "Decoder",
            None,
            vec![
                Combo("deinterlace", "Deinterlace", DEINT),
                Combo("framedrop", "Frame dropping", FRAMEDROP),
                Group("Streams and cache"),
                Combo("cache", "Cache", CACHE),
                Int("cache_secs", "Read ahead (seconds)", 1, 3600),
                Int("demuxer_max_mb", "Cache size (MB)", 8, 4096),
                Int("network_timeout", "Network timeout (seconds)", 1, 600),
            ],
        ),
        p(
            "OSD",
            None,
            vec![
                Check("osd_enabled", "Show on-screen messages (volume, seek, speed...)"),
                Check("osd_bar", "Show a progress bar when seeking"),
                Check("osd_show_filename", "Show the file name when a file opens"),
                Font("osd_font", "Font"),
                Int("osd_size", "Size", 8, 200),
                Color("osd_color", "Text colour"),
                Color("osd_border_color", "Outline colour"),
                Int("osd_duration_ms", "Show messages for (ms)", 200, 20000),
                Group("Status bar"),
                Check("time_remaining", "Show the remaining time"),
                Check("show_milliseconds", "Show milliseconds"),
            ],
        ),
        p(
            "Miscellaneous",
            None,
            vec![
                Button("Export settings...", 10),
                Button("Import settings...", 11),
                Button("Reset all settings...", 12),
                Button("Open the settings folder", 13),
                Button("Clear the playback history...", 14),
                Check("log_to_file", "Write an mpv log (mpv.log in the settings folder; after a restart)"),
                Note("Settings are stored in PlayForge.json. Put a file named PlayForge.portable next to PlayForge.exe to keep them there (portable)."),
            ],
        ),
        p(
            "Advanced",
            Some("Miscellaneous"),
            vec![
                Multi("extra_mpv_options", "Extra mpv options, one per line (name=value), used after a restart", 8),
                Note("For example: deband-iterations=2, or sub-ass-vsfilter-blur-compat=no. Wrong options are ignored."),
            ],
        ),
    ]
}

// ---------------------------------------------------------------------------

struct State {
    a: *mut App,
    work: Value,
    km: KeyMap,
    pages: Vec<Page>,
    page: usize,
    dlg: HWND,
    view: HWND,
    content: HWND,
    content_h: i32,
    scroll: i32,
    key_rows: Vec<Cmd>,
    filling: bool,
    dyn_values: Vec<Vec<(String, String)>>,
}

static mut STATE: *mut State = std::ptr::null_mut();

fn st() -> &'static mut State {
    unsafe { &mut *STATE }
}

fn get(work: &Value, key: &str) -> Value {
    work.get(key).cloned().unwrap_or(Value::Null)
}

fn get_str(work: &Value, key: &str) -> String {
    match get(work, key) {
        Value::String(s) => s,
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

fn set(work: &mut Value, key: &str, v: Value) {
    if let Value::Object(m) = work {
        m.insert(key.to_string(), v);
    }
}

const VIEW_CLASS: PCWSTR = w!("PlayForgeOptView");
const PAGE_CLASS: PCWSTR = w!("PlayForgeOptPage");

fn register() {
    unsafe {
        for (name, proc_) in [(VIEW_CLASS, view_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT), (PAGE_CLASS, page_proc)] {
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(proc_),
                hInstance: hinstance(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as isize as *mut _),
                lpszClassName: name,
                ..Default::default()
            };
            RegisterClassExW(&wc);
        }
    }
}

const DLG_W: i32 = 860;
const DLG_H: i32 = 600;
const TREE_W: i32 = 200;
const ID_TREE: i32 = 50;
const ID_APPLY: i32 = 51;
const ID_TITLE: i32 = 52;

/// Opens the Options dialog, optionally on a named page ("Keys", "Shaders"...).
/// True while the Options dialog is open.
pub fn is_open() -> bool {
    unsafe { !STATE.is_null() }
}

pub fn show(a: &mut App, start: Option<&str>) {
    // One Options dialog at a time: its state is global, and a nested one would
    // clear it when it closes, leaving the outer dialog with nothing to read.
    if is_open() {
        let dlg = st().dlg;
        if !dlg.is_invalid() {
            unsafe {
                let _ = SetForegroundWindow(dlg);
            }
        }
        return;
    }
    register();
    let pages = pages();
    let start_idx = start.and_then(|n| pages.iter().position(|p| p.name == n)).unwrap_or(0);
    let mut state = State {
        a: a as *mut App,
        work: serde_json::to_value(&a.s).unwrap_or(Value::Null),
        km: a.km.clone(),
        pages,
        page: start_idx,
        dlg: HWND::default(),
        view: HWND::default(),
        content: HWND::default(),
        content_h: 0,
        scroll: 0,
        key_rows: Vec::new(),
        filling: false,
        dyn_values: Vec::new(),
    };
    unsafe { STATE = &mut state };
    a.show_cursor(true);
    let mut d = Dlg::new(DLG_W, DLG_H);
    d.init = Box::new(|h| {
        let s = st();
        s.dlg = h;
        let tree = ctl(h, WC_TREEVIEWW, "", WS_TABSTOP.0 | TVS_HASLINES | TVS_HASBUTTONS | TVS_LINESATROOT | TVS_SHOWSELALWAYS, 10, 10, TREE_W, DLG_H - 56, ID_TREE);
        unsafe {
            let ex = WS_EX_CLIENTEDGE.0;
            SetWindowLongW(tree, GWL_EXSTYLE, ex as i32);
            let _ = SetWindowPos(tree, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED | SWP_NOZORDER);
            let _ = windows::Win32::UI::Controls::SetWindowTheme(tree, w!("Explorer"), None);
        }
        let mut handles: Vec<(&'static str, HTREEITEM)> = Vec::new();
        let mut select = HTREEITEM::default();
        for (i, p) in s.pages.iter().enumerate() {
            let parent = p.parent.and_then(|n| handles.iter().find(|(m, _)| *m == n).map(|(_, h)| *h)).unwrap_or(TVI_ROOT);
            let mut t = wide(p.name);
            let ins = TVINSERTSTRUCTW {
                hParent: parent,
                hInsertAfter: TVI_LAST,
                Anonymous: TVINSERTSTRUCTW_0 { itemex: TVITEMEXW { mask: TVIF_TEXT | TVIF_PARAM, pszText: PWSTR(t.as_mut_ptr()), lParam: LPARAM(i as isize), ..Default::default() } },
            };
            let hi = HTREEITEM(unsafe { SendMessageW(tree, TVM_INSERTITEMW, WPARAM(0), LPARAM(&ins as *const _ as isize)).0 });
            handles.push((p.name, hi));
            if i == s.page {
                select = hi;
            }
        }
        for (_, hi) in &handles {
            unsafe {
                SendMessageW(tree, TVM_EXPAND, WPARAM(TVE_EXPAND.0 as usize), LPARAM(hi.0));
            }
        }
        let title = ctl(h, w!("STATIC"), "", SS_LEFT.0 | SS_NOPREFIX.0, TREE_W + 22, 10, DLG_W - TREE_W - 34, 26, ID_TITLE);
        set_font(title, make_font("Segoe UI Semibold", 12.0, false, dpi_of(h)));
        ctl(h, w!("STATIC"), "", SS_ETCHEDHORZ.0, TREE_W + 22, 38, DLG_W - TREE_W - 34, 2, -1);
        let dpi = dpi_of(h);
        s.view = unsafe {
            CreateWindowExW(WS_EX_CONTROLPARENT, VIEW_CLASS, w!(""), WS_CHILD | WS_VISIBLE | WS_VSCROLL | WS_CLIPCHILDREN, sc(TREE_W + 18, dpi), sc(44, dpi), sc(DLG_W - TREE_W - 26, dpi), sc(DLG_H - 92, dpi), h, HMENU(53 as _), hinstance(), None).unwrap_or_default()
        };
        button(h, "OK", DLG_W - 290, DLG_H - 38, 86, 1, true);
        button(h, "Cancel", DLG_W - 196, DLG_H - 38, 86, 2, false);
        button(h, "Apply", DLG_W - 102, DLG_H - 38, 86, ID_APPLY, false);
        unsafe {
            SendMessageW(tree, TVM_SELECTITEM, WPARAM(TVGN_CARET as usize), LPARAM(select.0));
        }
        show_page(s.page);
    });
    d.command = Box::new(|_h, id, _| match id {
        1 => {
            if apply() {
                Some(1)
            } else {
                None
            }
        }
        x if x == ID_APPLY as u16 => {
            apply();
            None
        }
        _ => None,
    });
    d.notify = Box::new(|_h, hdr, lp| {
        if hdr.idFrom == ID_TREE as usize && hdr.code == TVN_SELCHANGEDW {
            let nm = unsafe { &*(lp.0 as *const NMTREEVIEWW) };
            show_page(nm.itemNew.lParam.0 as usize);
        }
        None
    });
    dialogs::run(a.hwnd, "Options", &mut d);
    drop(d);
    unsafe { STATE = std::ptr::null_mut() };
}

/// Copies the working settings into the player and saves them.
fn apply() -> bool {
    let s = st();
    let a = unsafe { &mut *s.a };
    set(&mut s.work, "keys", serde_json::to_value(s.km.overrides()).unwrap_or(Value::Null));
    let mut new: crate::settings::Settings = match serde_json::from_value(s.work.clone()) {
        Ok(v) => v,
        Err(e) => {
            error_box(s.dlg, &format!("A setting has a wrong value: {e}"));
            return false;
        }
    };
    new.sanitize();
    // Remembered state may have changed while the dialog was open.
    new.recent = a.s.recent.clone();
    new.window = a.s.window.clone();
    let web_changed = (new.web_enabled, new.web_port, new.web_lan, new.web_token.clone()) != (a.s.web_enabled, a.s.web_port, a.s.web_lan, a.s.web_token.clone());
    let media_keys_changed = new.global_media_keys != a.s.global_media_keys;
    let smtc_changed = new.smtc != a.s.smtc;
    a.s = new;
    a.km = s.km.clone();
    a.pl.set_shuffle(a.s.shuffle);
    a.logo_cache = None;
    a.apply_theme();
    a.apply_runtime();
    a.apply_frame_style();
    a.apply_on_top();
    if web_changed {
        a.restart_web();
    }
    if media_keys_changed {
        crate::app::register_media_hotkeys(a.hwnd, a.s.global_media_keys);
    }
    if smtc_changed {
        a.smtc = if a.s.smtc { crate::smtc::Smtc::new(a.hwnd) } else { None };
        a.update_smtc();
    }
    if !a.demo {
        let _ = a.s.save();
    }
    invalidate(a.video);
    a.layout();
    true
}

// ---------------------------------------------------------------------------
// Page building

const X0: i32 = 8;
const LABEL_W: i32 = 290;
const ROW: i32 = 30;

fn content_width() -> i32 {
    DLG_W - TREE_W - 26 - 24
}

fn show_page(idx: usize) {
    let s = st();
    s.page = idx;
    s.filling = true;
    unsafe {
        if !s.content.is_invalid() {
            let _ = DestroyWindow(s.content);
        }
    }
    let dpi = dpi_of(s.dlg);
    let cw = content_width();
    s.content = unsafe { CreateWindowExW(WS_EX_CONTROLPARENT, PAGE_CLASS, w!(""), WS_CHILD | WS_CLIPCHILDREN, 0, 0, sc(cw, dpi), sc(2000, dpi), s.view, HMENU(54 as _), hinstance(), None).unwrap_or_default() };
    set_text(item(s.dlg, ID_TITLE), s.pages[idx].name);
    s.dyn_values.clear();
    let h = match s.pages[idx].custom {
        Custom::Keys => build_keys(),
        Custom::Formats => build_formats(),
        Custom::Shaders => build_shaders(),
        Custom::None => build_items(idx),
    };
    s.content_h = h;
    s.scroll = 0;
    move_win(s.content, 0, 0, sc(cw, dpi), sc(h.max(100), dpi));
    if crate::theme::is_dark() {
        crate::theme::controls(s.content, true);
    }
    update_scroll();
    crate::win::show(s.content, true);
    s.filling = false;
}

fn update_scroll() {
    let s = st();
    let dpi = dpi_of(s.dlg);
    let vr = client_rect(s.view);
    let total = sc(s.content_h, dpi);
    let si = SCROLLINFO { cbSize: std::mem::size_of::<SCROLLINFO>() as u32, fMask: SIF_ALL, nMin: 0, nMax: total.max(1) - 1, nPage: vr.bottom.max(1) as u32, nPos: s.scroll, nTrackPos: 0 };
    unsafe {
        SetScrollInfo(s.view, SB_VERT, &si, true);
    }
}

fn scroll_to(pos: i32) {
    let s = st();
    let dpi = dpi_of(s.dlg);
    let vr = client_rect(s.view);
    let max = (sc(s.content_h, dpi) - vr.bottom).max(0);
    s.scroll = pos.clamp(0, max);
    let r = client_rect(s.content);
    move_win(s.content, 0, -s.scroll, r.right, r.bottom);
    update_scroll();
}

fn combo_fill(cb: HWND, choices: &[(String, String)], current: &str) {
    let mut sel = -1;
    for (i, (v, l)) in choices.iter().enumerate() {
        let t = wide(l);
        unsafe {
            SendMessageW(cb, CB_ADDSTRING, WPARAM(0), LPARAM(t.as_ptr() as isize));
        }
        if v == current {
            sel = i as i32;
        }
    }
    if sel < 0 && !current.is_empty() {
        // Keep a value typed in the settings file that is not in the list.
        let t = wide(current);
        unsafe {
            SendMessageW(cb, CB_ADDSTRING, WPARAM(0), LPARAM(t.as_ptr() as isize));
        }
        sel = choices.len() as i32;
    }
    unsafe {
        SendMessageW(cb, CB_SETCURSEL, WPARAM(sel.max(0) as usize), LPARAM(0));
    }
}

fn combo_sel(cb: HWND) -> i32 {
    unsafe { SendMessageW(cb, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0 as i32 }
}

fn build_items(idx: usize) -> i32 {
    let s = st();
    let a = unsafe { &*s.a };
    let p = s.content;
    let cw = content_width();
    let cx = X0 + LABEL_W;
    let ctl_w = cw - cx - 8;
    let mut y = 6;
    let items = &s.pages[idx].items;
    for (i, it) in items.iter().enumerate() {
        let id = 1000 + i as i32;
        let bid = 2000 + i as i32;
        match it {
            It::Group(t) => {
                if y > 6 {
                    y += 6;
                }
                let l = ctl(p, w!("STATIC"), t, SS_LEFT.0 | SS_NOPREFIX.0, X0, y, cw - 16, 20, -1);
                set_font(l, make_font("Segoe UI Semibold", 9.0, false, dpi_of(p)));
                ctl(p, w!("STATIC"), "", SS_ETCHEDHORZ.0, X0, y + 21, cw - 16, 2, -1);
                y += 28;
            }
            It::Check(k, t) => {
                let on = get(&s.work, k).as_bool().unwrap_or(false);
                checkbox(p, t, X0, y, cw - 16, id, on);
                y += 26;
            }
            It::Combo(k, t, ch) => {
                label(p, t, X0, y + 4, LABEL_W - 8, 20);
                let cb = ctl(p, w!("COMBOBOX"), "", WS_TABSTOP.0 | WS_VSCROLL.0 | CBS_DROPDOWNLIST as u32, cx, y, ctl_w, 300, id);
                let v: Vec<(String, String)> = ch.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
                combo_fill(cb, &v, &get_str(&s.work, k));
                s.dyn_values.push(v);
                y += ROW;
            }
            It::DynCombo(k, t, f) => {
                label(p, t, X0, y + 4, LABEL_W - 8, 20);
                let cb = ctl(p, w!("COMBOBOX"), "", WS_TABSTOP.0 | WS_VSCROLL.0 | CBS_DROPDOWNLIST as u32, cx, y, ctl_w, 300, id);
                let v = f(a);
                combo_fill(cb, &v, &get_str(&s.work, k));
                s.dyn_values.push(v);
                y += ROW;
            }
            It::Int(k, t, _, _) | It::Num(k, t, _, _) | It::Text(k, t) => {
                label(p, t, X0, y + 4, LABEL_W - 8, 20);
                let w_ = if matches!(it, It::Text(..)) { ctl_w } else { 110 };
                edit(p, &get_str(&s.work, k), cx, y, w_, id);
                y += ROW;
            }
            It::Color(k, t) | It::Font(k, t) | It::Folder(k, t) | It::File(k, t, _) => {
                label(p, t, X0, y + 4, LABEL_W - 8, 20);
                edit(p, &get_str(&s.work, k), cx, y, ctl_w - 96, id);
                let bt = match it {
                    It::Color(..) => "Colour...",
                    It::Font(..) => "Font...",
                    _ => "Browse...",
                };
                ctl(p, w!("BUTTON"), bt, WS_TABSTOP.0 | BS_PUSHBUTTON as u32, cx + ctl_w - 90, y - 1, 90, 26, bid);
                y += ROW;
            }
            It::Multi(k, t, lines) => {
                label(p, t, X0, y, cw - 16, 20);
                y += 22;
                let hgt = lines * 18 + 8;
                let text = get_str(&s.work, k).replace("\r\n", "\n").replace('\n', "\r\n");
                ctl(p, w!("EDIT"), &text, WS_TABSTOP.0 | WS_VSCROLL.0 | ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32 | ES_WANTRETURN as u32, X0, y, cw - 16, hgt, id);
                y += hgt + 8;
            }
            It::Note(t) => {
                let lines = (t.len() as i32 * 7 / (cw - 16)).max(0) + 1 + t.matches('\n').count() as i32;
                let hgt = lines * 17 + 4;
                let l = label(p, t, X0, y + 4, cw - 16, hgt);
                unsafe {
                    SendMessageW(l, WM_SETFONT, WPARAM(crate::app::app().font_small.0 as usize), LPARAM(1));
                }
                y += hgt + 10;
            }
            It::Button(t, _) => {
                ctl(p, w!("BUTTON"), t, WS_TABSTOP.0 | BS_PUSHBUTTON as u32, X0, y, 240, 26, id);
                y += 32;
            }
        }
    }
    y + 10
}

/// Handles WM_COMMAND from a generic page.
fn item_command(id: i32, code: u16, ctl_hwnd: HWND) {
    let s = st();
    if s.filling {
        return;
    }
    let a = unsafe { &mut *s.a };
    let idx = s.page;
    let (i, companion) = if (2000..3000).contains(&id) { ((id - 2000) as usize, true) } else if (1000..2000).contains(&id) { ((id - 1000) as usize, false) } else { return };
    let Some(it) = s.pages[idx].items.get(i) else { return };
    // Index of this combo among the page's combos (for dyn_values).
    let combo_idx = s.pages[idx].items[..i].iter().filter(|x| matches!(x, It::Combo(..) | It::DynCombo(..))).count();
    let edit_hwnd = item(s.content, 1000 + i as i32);
    match it {
        It::Check(k, _) if code == BN_CLICKED as u16 => {
            let on = is_checked(ctl_hwnd);
            set(&mut s.work, k, Value::Bool(on));
        }
        It::Combo(k, ..) | It::DynCombo(k, ..) if code == CBN_SELCHANGE as u16 => {
            let sel = combo_sel(ctl_hwnd);
            if let Some((v, _)) = s.dyn_values.get(combo_idx).and_then(|v| v.get(sel.max(0) as usize)) {
                set(&mut s.work, k, Value::String(v.clone()));
            }
        }
        It::Int(k, _, min, max) if code == EN_CHANGE as u16 => {
            if let Ok(v) = get_text(ctl_hwnd).trim().parse::<i64>() {
                set(&mut s.work, k, Value::from(v.clamp(*min, *max)));
            }
        }
        It::Num(k, _, min, max) if code == EN_CHANGE as u16 => {
            if let Ok(v) = get_text(ctl_hwnd).trim().replace(',', ".").parse::<f64>() {
                set(&mut s.work, k, Value::from(v.clamp(*min, *max)));
            }
        }
        It::Text(k, _) | It::Multi(k, ..) if code == EN_CHANGE as u16 => {
            let t = get_text(ctl_hwnd).replace("\r\n", "\n");
            set(&mut s.work, k, Value::String(t));
        }
        It::Color(k, _) | It::Font(k, _) | It::Folder(k, _) | It::File(k, _, _) => {
            if companion && code == BN_CLICKED as u16 {
                let cur = get_str(&s.work, k);
                let picked = match it {
                    It::Color(..) => pick_color(s.dlg, &cur),
                    It::Font(..) => pick_font(s.dlg, &cur),
                    It::Folder(..) => pick_folder(s.dlg, "Choose a folder").map(|p| p.to_string_lossy().to_string()),
                    It::File(_, _, filter) => {
                        let parts: Vec<&str> = filter.split('\0').collect();
                        open_files(s.dlg, "Choose a file", &[(parts.first().copied().unwrap_or("Files"), parts.get(1).copied().unwrap_or("*.*"))], false, "").first().map(|p| p.to_string_lossy().to_string())
                    }
                    _ => None,
                };
                if let Some(v) = picked {
                    set_text(edit_hwnd, &v);
                    set(&mut s.work, k, Value::String(v));
                    if matches!(it, It::File(..)) && *k == "logo_file" {
                        set(&mut s.work, "logo_mode", Value::String("file".into()));
                    }
                }
            } else if !companion && code == EN_CHANGE as u16 {
                set(&mut s.work, k, Value::String(get_text(ctl_hwnd)));
            }
        }
        It::Button(_, action) if code == BN_CLICKED as u16 => button_action(*action, a),
        _ => {}
    }
}

fn button_action(action: u32, a: &mut App) {
    let s = st();
    match action {
        1 => {
            let token = make_token();
            set(&mut s.work, "web_token", Value::String(token.clone()));
            // Find the token edit on this page and show it.
            if let Some(i) = s.pages[s.page].items.iter().position(|it| matches!(it, It::Text("web_token", _))) {
                s.filling = true;
                set_text(item(s.content, 1000 + i as i32), &token);
                s.filling = false;
            }
        }
        2 => {
            let port = get(&s.work, "web_port").as_u64().unwrap_or(13590);
            let token = get_str(&s.work, "web_token");
            let url = if token.is_empty() { format!("http://127.0.0.1:{port}/") } else { format!("http://127.0.0.1:{port}/?token={token}") };
            if !a.s.web_enabled {
                msg_box(s.dlg, "Turn on the web interface and press Apply first.", "PlayForge", MB_OK | MB_ICONINFORMATION);
            } else {
                shell_open(&url);
            }
        }
        10 => {
            if let Some(p) = save_file(s.dlg, "Export Settings", &[("PlayForge settings", "*.json")], "PlayForge-settings.json", "json") {
                set(&mut s.work, "keys", serde_json::to_value(s.km.overrides()).unwrap_or(Value::Null));
                let text = serde_json::to_string_pretty(&s.work).unwrap_or_default();
                if let Err(e) = std::fs::write(&p, text) {
                    error_box(s.dlg, &format!("Could not export: {e}"));
                }
            }
        }
        11 => {
            if let Some(p) = open_files(s.dlg, "Import Settings", &[("PlayForge settings", "*.json")], false, "").first() {
                match std::fs::read_to_string(p).map_err(|e| e.to_string()).and_then(|t| crate::settings::Settings::from_json(&t)) {
                    Ok(imported) => {
                        s.work = serde_json::to_value(&imported).unwrap_or(Value::Null);
                        s.km = KeyMap::from_overrides(&imported.keys);
                        show_page(s.page);
                        msg_box(s.dlg, "Settings imported. Press OK or Apply to use them.", "PlayForge", MB_OK | MB_ICONINFORMATION);
                    }
                    Err(e) => error_box(s.dlg, &format!("That is not a PlayForge settings file:\n{e}")),
                }
            }
        }
        12 => {
            if confirm(s.dlg, "Reset every setting (including keys) to the defaults?\nYour history and favorites are kept.") {
                let mut d = crate::settings::Settings::default();
                d.recent = a.s.recent.clone();
                d.favorites = a.s.favorites.clone();
                s.work = serde_json::to_value(&d).unwrap_or(Value::Null);
                s.km = KeyMap::defaults();
                show_page(s.page);
            }
        }
        13 => {
            let dir = crate::settings::settings_dir();
            let _ = std::fs::create_dir_all(&dir);
            shell_open(&dir.to_string_lossy());
        }
        14
            if confirm(s.dlg, "Remove all playback history, recent files and resume positions?") => {
                a.hist.clear();
                a.hist.save();
                a.s.recent.clear();
            }
        _ => {}
    }
}

fn make_token() -> String {
    // 24 random characters from the OS random generator.
    let mut buf = [0u8; 18];
    let ok = unsafe { windows::Win32::Security::Cryptography::BCryptGenRandom(None, &mut buf, windows::Win32::Security::Cryptography::BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_ok();
    if !ok {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(1);
        for (i, b) in buf.iter_mut().enumerate() {
            *b = (t >> (i % 16 * 8)) as u8 ^ (i as u8).wrapping_mul(97);
        }
    }
    const ALPHA: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
    buf.iter().flat_map(|b| [ALPHA[(*b as usize) % ALPHA.len()], ALPHA[(*b as usize / 7) % ALPHA.len()]]).take(24).map(|b| b as char).collect()
}

// ---------------------------------------------------------------------------
// Keys page

const ID_KEYLIST: i32 = 3001;
const ID_KEYFILTER: i32 = 3002;
const ID_KEYEDIT: i32 = 3003;
const ID_KEYCLEAR: i32 = 3004;
const ID_KEYRESET: i32 = 3005;
const ID_KEYRESETALL: i32 = 3006;
const ID_KEYCONFLICT: i32 = 3007;

fn build_keys() -> i32 {
    let s = st();
    let p = s.content;
    let cw = content_width();
    let dpi = dpi_of(p);
    label(p, "Search:", X0, 10, 60, 20);
    edit(p, "", X0 + 60, 6, 260, ID_KEYFILTER);
    label(p, "Double-click a command to change it.", X0 + 330, 10, cw - 340, 20);
    let list = ctl(p, WC_LISTVIEWW, "", WS_TABSTOP.0 | LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS, X0, 36, cw - 16, 380, ID_KEYLIST);
    unsafe {
        let ex = LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER | LVS_EX_GRIDLINES;
        SendMessageW(list, LVM_SETEXTENDEDLISTVIEWSTYLE, WPARAM(ex as usize), LPARAM(ex as isize));
    }
    lv_column(list, 0, "Command", sc(210, dpi), false);
    lv_column(list, 1, "Key", sc(120, dpi), false);
    lv_column(list, 2, "Mouse", sc(100, dpi), false);
    lv_column(list, 3, "Media key", sc(80, dpi), false);
    lv_column(list, 4, "Menu", sc(60, dpi), false);
    button(p, "Edit...", X0, 424, 100, ID_KEYEDIT, false);
    button(p, "Clear", X0 + 106, 424, 100, ID_KEYCLEAR, false);
    button(p, "Reset", X0 + 212, 424, 100, ID_KEYRESET, false);
    button(p, "Reset all", X0 + 318, 424, 100, ID_KEYRESETALL, false);
    let cl = label(p, "", X0 + 430, 424, cw - 446, 40);
    unsafe {
        SetWindowLongW(cl, GWL_ID, ID_KEYCONFLICT);
    }
    fill_keys("");
    470
}

fn fmt_binding(b: &Binding) -> (String, String, String) {
    (
        b.keys.iter().map(|k| k.to_string()).collect::<Vec<_>>().join(", "),
        b.mouse.map(|m| m.to_string()).unwrap_or_default(),
        b.app.and_then(crate::keys::app_command_name).unwrap_or("").to_string(),
    )
}

fn clean_label(cmd: Cmd) -> String {
    def(cmd).label.replace("&&", "&")
}

fn fill_keys(filter: &str) {
    let s = st();
    let list = item(s.content, ID_KEYLIST);
    let f = filter.to_lowercase();
    let sel_cmd = lv_selected(list).first().and_then(|&i| s.key_rows.get(i).copied());
    unsafe {
        SendMessageW(list, WM_SETREDRAW, WPARAM(0), LPARAM(0));
    }
    lv_clear(list);
    s.key_rows.clear();
    for d in COMMANDS {
        let b = s.km.get(d.cmd).cloned().unwrap_or_default();
        let (k, m, ap) = fmt_binding(&b);
        let lab = clean_label(d.cmd);
        if !f.is_empty() && !lab.to_lowercase().contains(&f) && !k.to_lowercase().contains(&f) && !m.to_lowercase().contains(&f) {
            continue;
        }
        let row = s.key_rows.len() as i32;
        lv_insert(list, row, &[&lab, &k, &m, &ap, crate::commands::group(d.cmd)]);
        s.key_rows.push(d.cmd);
    }
    unsafe {
        SendMessageW(list, WM_SETREDRAW, WPARAM(1), LPARAM(0));
    }
    if let Some(c) = sel_cmd {
        if let Some(r) = s.key_rows.iter().position(|x| *x == c) {
            crate::panels::lv_select(list, r as i32, true);
        }
    }
    update_conflicts();
}

fn update_conflicts() {
    let s = st();
    let c = s.km.conflicts();
    let text = if c.is_empty() {
        "No conflicts.".to_string()
    } else {
        let first: Vec<String> = c.iter().take(2).map(|(t, cmds)| format!("{t}: {}", cmds.iter().map(|x| clean_label(*x)).collect::<Vec<_>>().join(" / "))).collect();
        format!("{} conflict(s), shown in red. {}", c.len(), first.join("; "))
    };
    set_text(item(s.content, ID_KEYCONFLICT), &text);
}

fn refresh_key_row(row: usize) {
    let s = st();
    let list = item(s.content, ID_KEYLIST);
    if let Some(cmd) = s.key_rows.get(row) {
        let b = s.km.get(*cmd).cloned().unwrap_or_default();
        let (k, m, ap) = fmt_binding(&b);
        lv_set(list, row as i32, 1, &k);
        lv_set(list, row as i32, 2, &m);
        lv_set(list, row as i32, 3, &ap);
    }
    invalidate(list);
    update_conflicts();
}

fn keys_command(id: i32, code: u16) {
    let s = st();
    let list = item(s.content, ID_KEYLIST);
    let row = lv_selected(list).first().copied();
    match id {
        ID_KEYFILTER if code == EN_CHANGE as u16 => fill_keys(&get_text(item(s.content, ID_KEYFILTER))),
        ID_KEYEDIT => {
            if let Some(r) = row {
                edit_binding(r);
            }
        }
        ID_KEYCLEAR => {
            if let Some(r) = row {
                s.km.set(s.key_rows[r], Binding::default());
                refresh_key_row(r);
            }
        }
        ID_KEYRESET => {
            if let Some(r) = row {
                s.km.set(s.key_rows[r], crate::keys::default_binding(s.key_rows[r]));
                refresh_key_row(r);
            }
        }
        ID_KEYRESETALL
            if confirm(s.dlg, "Reset every key, mouse and media-key binding to the defaults?") => {
                s.km = KeyMap::defaults();
                fill_keys(&get_text(item(s.content, ID_KEYFILTER)));
            }
        _ => {}
    }
}

fn mouse_choices() -> Vec<Option<MouseTrigger>> {
    let mut v = vec![None];
    for mods in [0u8, MOD_CTRL, MOD_SHIFT, MOD_ALT] {
        for (b, _) in MOUSE_NAMES {
            v.push(Some(MouseTrigger { mods, button: b }));
        }
    }
    v
}

/// The key edit dialog for one command.
fn edit_binding(row: usize) {
    let s = st();
    let cmd = s.key_rows[row];
    let mut b = s.km.get(cmd).cloned().unwrap_or_default();
    let mice = mouse_choices();
    let km_snapshot = s.km.clone();
    let b_ptr = &mut b as *mut Binding;
    let check = move |dlg: HWND| {
        let mut km = km_snapshot.clone();
        let cur = unsafe { &*b_ptr }.clone();
        let mut nb = cur;
        nb.keys = [dialogs::capture_get(item(dlg, 10)), dialogs::capture_get(item(dlg, 11))].into_iter().flatten().collect();
        let mi = combo_sel(item(dlg, 12)).max(0) as usize;
        nb.mouse = mouse_choices().get(mi).copied().flatten();
        let ai = combo_sel(item(dlg, 13)).max(0) as usize;
        nb.app = if ai == 0 { None } else { APP_COMMANDS.get(ai - 1).map(|(c, _)| *c) };
        km.set(cmd, nb.clone());
        let msgs: Vec<String> = km.conflicts().into_iter().filter(|(_, v)| v.contains(&cmd)).map(|(t, v)| format!("{t} is also used by {}", v.iter().filter(|c| **c != cmd).map(|c| clean_label(*c)).collect::<Vec<_>>().join(", "))).collect();
        set_text(item(dlg, 20), &if msgs.is_empty() { "No conflicts.".to_string() } else { msgs.join("\n") });
        nb
    };
    let check2 = check.clone();
    let mut result: Option<Binding> = None;
    let mut d = Dlg::new(460, 300);
    d.init = Box::new(move |dlg| {
        let bb = unsafe { &*b_ptr };
        let t = label(dlg, &clean_label(cmd), 12, 12, 430, 24);
        set_font(t, make_font("Segoe UI Semibold", 11.0, false, dpi_of(dlg)));
        label(dlg, "Key:", 12, 48, 110, 20);
        let k1 = ctl(dlg, w!("PlayForgeKeyCapture"), "", WS_TABSTOP.0, 130, 44, 220, 26, 10);
        dialogs::capture_set(k1, bb.keys.first().copied());
        button(dlg, "Clear", 358, 44, 88, 30, false);
        label(dlg, "Second key:", 12, 82, 110, 20);
        let k2 = ctl(dlg, w!("PlayForgeKeyCapture"), "", WS_TABSTOP.0, 130, 78, 220, 26, 11);
        dialogs::capture_set(k2, bb.keys.get(1).copied());
        button(dlg, "Clear", 358, 78, 88, 31, false);
        label(dlg, "Mouse:", 12, 118, 110, 20);
        let mc = ctl(dlg, w!("COMBOBOX"), "", WS_TABSTOP.0 | WS_VSCROLL.0 | CBS_DROPDOWNLIST as u32, 130, 114, 316, 300, 12);
        let mv: Vec<(String, String)> = mice.iter().map(|m| (m.map(|x| x.to_string()).unwrap_or_default(), m.map(|x| x.to_string()).unwrap_or_else(|| "(none)".into()))).collect();
        combo_fill(mc, &mv, &bb.mouse.map(|m| m.to_string()).unwrap_or_default());
        label(dlg, "Media key:", 12, 152, 110, 20);
        let ac = ctl(dlg, w!("COMBOBOX"), "", WS_TABSTOP.0 | WS_VSCROLL.0 | CBS_DROPDOWNLIST as u32, 130, 148, 316, 300, 13);
        let mut av = vec![(String::new(), "(none)".to_string())];
        av.extend(APP_COMMANDS.iter().map(|(_, n)| (n.to_string(), n.to_string())));
        combo_fill(ac, &av, bb.app.and_then(crate::keys::app_command_name).unwrap_or(""));
        let cl = label(dlg, "", 12, 186, 434, 54);
        unsafe {
            SetWindowLongW(cl, GWL_ID, 20);
        }
        button(dlg, "Default", 12, 260, 88, 32, false);
        button(dlg, "OK", 266, 260, 86, 1, true);
        button(dlg, "Cancel", 358, 260, 88, 2, false);
        check2(dlg);
        unsafe {
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(k1);
        }
    });
    d.command = Box::new(|dlg, id, code| {
        match id {
            30 => dialogs::capture_set(item(dlg, 10), None),
            31 => dialogs::capture_set(item(dlg, 11), None),
            32 => {
                let def_b = crate::keys::default_binding(cmd);
                dialogs::capture_set(item(dlg, 10), def_b.keys.first().copied());
                dialogs::capture_set(item(dlg, 11), def_b.keys.get(1).copied());
                let mi = mouse_choices().iter().position(|m| *m == def_b.mouse).unwrap_or(0);
                unsafe {
                    SendMessageW(item(dlg, 12), CB_SETCURSEL, WPARAM(mi), LPARAM(0));
                    let ai = def_b.app.and_then(|c| APP_COMMANDS.iter().position(|(x, _)| *x == c)).map(|i| i + 1).unwrap_or(0);
                    SendMessageW(item(dlg, 13), CB_SETCURSEL, WPARAM(ai), LPARAM(0));
                }
            }
            1 => {
                result = Some(check(dlg));
                return Some(1);
            }
            _ => {}
        }
        if matches!(id, 10..=13 | 30..=32) && (code == EN_CHANGE as u16 || code == CBN_SELCHANGE as u16 || code == BN_CLICKED as u16) {
            check(dlg);
        }
        None
    });
    dialogs::run(s.dlg, "Edit Shortcut", &mut d);
    drop(d);
    if let Some(nb) = result {
        s.km.set(cmd, nb);
        refresh_key_row(row);
    }
}

// ---------------------------------------------------------------------------
// Formats page

const ID_FMTLIST: i32 = 3101;

fn build_formats() -> i32 {
    let s = st();
    let p = s.content;
    let cw = content_width();
    let dpi = dpi_of(p);
    label(p, "Tick the file types PlayForge should open. Nothing changes until you press Register.", X0, 6, cw - 16, 20);
    let list = ctl(p, WC_LISTVIEWW, "", WS_TABSTOP.0 | LVS_REPORT | LVS_SHOWSELALWAYS, X0, 30, 300, 380, ID_FMTLIST);
    unsafe {
        let ex = LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER | LVS_EX_CHECKBOXES;
        SendMessageW(list, LVM_SETEXTENDEDLISTVIEWSTYLE, WPARAM(ex as usize), LPARAM(ex as isize));
    }
    lv_column(list, 0, "Extension", sc(100, dpi), false);
    lv_column(list, 1, "Type", sc(80, dpi), false);
    lv_column(list, 2, "Registered", sc(80, dpi), false);
    let chosen: Vec<String> = get(&s.work, "assoc_exts").as_array().map(|v| v.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
    for (i, e) in crate::assoc::all_exts().iter().enumerate() {
        let kind = if crate::playlist::AUDIO_EXTS.contains(&e.as_str()) {
            "Audio"
        } else if crate::playlist::PLAYLIST_EXTS.contains(&e.as_str()) {
            "Playlist"
        } else {
            "Video"
        };
        let reg = if crate::assoc::is_registered(e) { "yes" } else { "" };
        lv_insert(list, i as i32, &[&format!(".{e}"), kind, reg]);
        lv_check(list, i as i32, chosen.contains(e) || (chosen.is_empty() && !reg.is_empty()));
    }
    let bx = X0 + 310;
    let bw = cw - bx - 8;
    button(p, "All video", bx, 30, 120, 3110, false);
    button(p, "All audio", bx + 126, 30, 120, 3111, false);
    button(p, "Playlists", bx, 62, 120, 3112, false);
    button(p, "None", bx + 126, 62, 120, 3113, false);
    let on = get(&s.work, "assoc_context_menu").as_bool().unwrap_or(true);
    checkbox(p, "Add \"Play with PlayForge\" and \"Add to PlayForge playlist\" to Explorer's right-click menu (also for folders)", bx, 102, bw, 3114, on);
    unsafe {
        SetWindowLongW(item(p, 3114), GWL_STYLE, GetWindowLongW(item(p, 3114), GWL_STYLE) | BS_MULTILINE);
    }
    move_win(item(p, 3114), sc(bx, dpi), sc(102, dpi), sc(bw, dpi), sc(40, dpi));
    button(p, "Preview changes (dry run)", bx, 152, bw, 3115, false);
    button(p, "Register ticked types for me", bx, 186, bw, 3116, false);
    button(p, "Remove PlayForge's registrations", bx, 220, bw, 3117, false);
    button(p, "Open Windows' Default apps", bx, 254, bw, 3118, false);
    let n = label(
        p,
        "Only your user account is changed (HKEY_CURRENT_USER); no administrator rights are needed. Windows does not let programs make themselves the default player: after registering, pick PlayForge in Default apps or in \"Open with\".",
        bx,
        292,
        bw,
        110,
    );
    let _ = n;
    420
}

fn lv_check(list: HWND, row: i32, on: bool) {
    let st_ = LIST_VIEW_ITEM_STATE_FLAGS(((if on { 2 } else { 1 }) as u32) << 12);
    let it = LVITEMW { stateMask: LVIS_STATEIMAGEMASK, state: st_, ..Default::default() };
    unsafe {
        SendMessageW(list, LVM_SETITEMSTATE, WPARAM(row as usize), LPARAM(&it as *const _ as isize));
    }
}

fn lv_is_checked(list: HWND, row: i32) -> bool {
    let v = unsafe { SendMessageW(list, LVM_GETITEMSTATE, WPARAM(row as usize), LPARAM(LVIS_STATEIMAGEMASK.0 as isize)).0 as u32 };
    (v >> 12) == 2
}

fn formats_ticked() -> Vec<String> {
    let s = st();
    let list = item(s.content, ID_FMTLIST);
    let all = crate::assoc::all_exts();
    (0..lv_count(list)).filter(|&r| lv_is_checked(list, r)).filter_map(|r| all.get(r as usize).cloned()).collect()
}

fn formats_command(id: i32) {
    let s = st();
    let list = item(s.content, ID_FMTLIST);
    let all = crate::assoc::all_exts();
    let tick = |pred: &dyn Fn(&str) -> bool| {
        for (i, e) in all.iter().enumerate() {
            lv_check(list, i as i32, pred(e));
        }
    };
    let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    let ctx = is_checked(item(s.content, 3114));
    match id {
        3110 => tick(&|e| crate::playlist::VIDEO_EXTS.contains(&e)),
        3111 => tick(&|e| crate::playlist::AUDIO_EXTS.contains(&e)),
        3112 => tick(&|e| crate::playlist::PLAYLIST_EXTS.contains(&e)),
        3113 => tick(&|_| false),
        3114 => set(&mut s.work, "assoc_context_menu", Value::Bool(ctx)),
        3115 => {
            let exts = formats_ticked();
            let mut text = String::from("Register (for the ticked types):\n");
            for op in crate::assoc::register_plan(&exe, &exts, ctx) {
                text.push_str(&format!("{op}\n"));
            }
            text.push_str("\nRemove (Remove PlayForge's registrations):\n");
            for op in crate::assoc::unregister_plan(&all) {
                text.push_str(&format!("{op}\n"));
            }
            dialogs::show_text(s.dlg, "File associations: what would change", &text, 760, 520);
        }
        3116 => {
            let exts = formats_ticked();
            if exts.is_empty() {
                error_box(s.dlg, "Tick at least one file type first.");
                return;
            }
            if !confirm(s.dlg, &format!("Register PlayForge for {} file type(s) in your user account?", exts.len())) {
                return;
            }
            set(&mut s.work, "assoc_exts", serde_json::to_value(&exts).unwrap_or(Value::Null));
            let mut ops = crate::assoc::unregister_plan(&all);
            ops.extend(crate::assoc::register_plan(&exe, &exts, ctx));
            match crate::assoc::apply(&ops) {
                Ok(()) => msg_box(s.dlg, "Done. Pick PlayForge in Windows' Default apps (or \"Open with\") to make it the default player.", "PlayForge", MB_OK | MB_ICONINFORMATION),
                Err(e) => msg_box(s.dlg, &format!("Some changes failed:\n{e}"), "PlayForge", MB_OK | MB_ICONWARNING),
            };
            show_page(s.page);
        }
        3117 => {
            if confirm(s.dlg, "Remove every file type registration and Explorer menu entry PlayForge made?") {
                let _ = crate::assoc::apply(&crate::assoc::unregister_plan(&all));
                set(&mut s.work, "assoc_exts", Value::Array(vec![]));
                show_page(s.page);
            }
        }
        3118 => shell_open("ms-settings:defaultapps"),
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Shaders page

const ID_SHLIST: i32 = 3201;

fn shader_list(work: &Value) -> Vec<crate::settings::Shader> {
    serde_json::from_value(get(work, "shaders")).unwrap_or_default()
}

fn build_shaders() -> i32 {
    let s = st();
    let p = s.content;
    let cw = content_width();
    let dpi = dpi_of(p);
    checkbox(p, "Use shaders", X0, 6, 300, 3210, get(&s.work, "shaders_on").as_bool().unwrap_or(true));
    let list = ctl(p, WC_LISTVIEWW, "", WS_TABSTOP.0 | LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS, X0, 36, cw - 140, 300, ID_SHLIST);
    unsafe {
        let ex = LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER | LVS_EX_CHECKBOXES;
        SendMessageW(list, LVM_SETEXTENDEDLISTVIEWSTYLE, WPARAM(ex as usize), LPARAM(ex as isize));
    }
    lv_column(list, 0, "Shader", sc(170, dpi), false);
    lv_column(list, 1, "File", sc(360, dpi), false);
    fill_shaders();
    let bx = cw - 124;
    button(p, "Add...", bx, 36, 116, 3211, false);
    button(p, "Remove", bx, 68, 116, 3212, false);
    button(p, "Move Up", bx, 100, 116, 3213, false);
    button(p, "Move Down", bx, 132, 116, 3214, false);
    button(p, "Shaders folder", bx, 176, 116, 3215, false);
    label(
        p,
        "mpv GLSL user shaders (.glsl / .hook) run on the GPU in this order. PlayForge ships a few simple ones in the shaders folder next to PlayForge.exe; many more (FSRCNNX, Anime4K, SSimSuperRes...) work too. Toggle them with Ctrl+P or the View > Shaders menu.",
        X0,
        346,
        cw - 16,
        70,
    );
    420
}

fn fill_shaders() {
    let s = st();
    let list = item(s.content, ID_SHLIST);
    s.filling = true;
    lv_clear(list);
    for (i, sh) in shader_list(&s.work).iter().enumerate() {
        let name = std::path::Path::new(&sh.path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        lv_insert(list, i as i32, &[&name, &sh.path]);
        lv_check(list, i as i32, sh.enabled);
    }
    s.filling = false;
}

fn shaders_command(id: i32) {
    let s = st();
    let list = item(s.content, ID_SHLIST);
    let mut v = shader_list(&s.work);
    let sel = lv_selected(list).first().copied();
    match id {
        3210 => {
            set(&mut s.work, "shaders_on", Value::Bool(is_checked(item(s.content, 3210))));
            return;
        }
        3211 => {
            let dir = crate::mpv::exe_dir().join("shaders");
            for f in open_files(s.dlg, "Add shaders", &[("mpv shaders", "*.glsl;*.hook"), ("All files", "*.*")], true, &dir.to_string_lossy()) {
                v.push(crate::settings::Shader { path: f.to_string_lossy().to_string(), enabled: true });
            }
        }
        3212 => {
            if let Some(i) = sel {
                v.remove(i);
            }
        }
        3213 => {
            if let Some(i) = sel.filter(|&i| i > 0) {
                v.swap(i, i - 1);
            }
        }
        3214 => {
            if let Some(i) = sel.filter(|&i| i + 1 < v.len()) {
                v.swap(i, i + 1);
            }
        }
        3215 => {
            let dir = crate::mpv::exe_dir().join("shaders");
            let _ = std::fs::create_dir_all(&dir);
            shell_open(&dir.to_string_lossy());
            return;
        }
        _ => return,
    }
    set(&mut s.work, "shaders", serde_json::to_value(&v).unwrap_or(Value::Null));
    fill_shaders();
    if let Some(i) = sel {
        let to = match id {
            3213 => i.saturating_sub(1),
            3214 => (i + 1).min(v.len().saturating_sub(1)),
            _ => i,
        };
        crate::panels::lv_select(list, to as i32, true);
    }
}

fn shader_checks_changed() {
    let s = st();
    if s.filling {
        return;
    }
    let list = item(s.content, ID_SHLIST);
    let mut v = shader_list(&s.work);
    for (i, sh) in v.iter_mut().enumerate() {
        sh.enabled = lv_is_checked(list, i as i32);
    }
    set(&mut s.work, "shaders", serde_json::to_value(&v).unwrap_or(Value::Null));
}

// ---------------------------------------------------------------------------
// Window procedures for the scrolling viewport and the page content.

unsafe extern "system" fn view_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if STATE.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    match msg {
        WM_VSCROLL => {
            let s = st();
            let line = sc(30, dpi_of(hwnd));
            let page = client_rect(hwnd).bottom;
            let pos = match (wp.0 & 0xffff) as i32 {
                x if x == SB_LINEUP.0 => s.scroll - line,
                x if x == SB_LINEDOWN.0 => s.scroll + line,
                x if x == SB_PAGEUP.0 => s.scroll - page,
                x if x == SB_PAGEDOWN.0 => s.scroll + page,
                x if x == SB_THUMBTRACK.0 || x == SB_THUMBPOSITION.0 => ((wp.0 >> 16) & 0xffff) as i32,
                x if x == SB_TOP.0 => 0,
                x if x == SB_BOTTOM.0 => i32::MAX / 2,
                _ => s.scroll,
            };
            scroll_to(pos);
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wp.0 >> 16) & 0xffff) as i16 as i32;
            let s = st();
            scroll_to(s.scroll - delta * sc(30, dpi_of(hwnd)) / 40);
            LRESULT(0)
        }
        WM_SIZE => {
            update_scroll();
            LRESULT(0)
        }
        WM_ERASEBKGND => crate::theme::erase(hwnd, wp),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn page_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if STATE.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let s = st();
    match msg {
        WM_COMMAND => {
            let id = (wp.0 & 0xffff) as i32;
            let code = ((wp.0 >> 16) & 0xffff) as u16;
            let from = HWND(lp.0 as *mut _);
            match s.pages[s.page].custom {
                Custom::Keys => keys_command(id, code),
                Custom::Formats => {
                    if code == BN_CLICKED as u16 {
                        formats_command(id)
                    }
                }
                Custom::Shaders => {
                    if code == BN_CLICKED as u16 {
                        shaders_command(id)
                    }
                }
                Custom::None => item_command(id, code, from),
            }
            LRESULT(0)
        }
        WM_NOTIFY => {
            let hdr = &*(lp.0 as *const NMHDR);
            if let Some(r) = crate::theme::check_box_draw(hdr, lp) {
                return LRESULT(r);
            }
            match s.pages[s.page].custom {
                Custom::Keys if hdr.idFrom == ID_KEYLIST as usize => {
                    if hdr.code == NM_DBLCLK || hdr.code == NM_RETURN {
                        if let Some(r) = lv_selected(hdr.hwndFrom).first().copied() {
                            edit_binding(r);
                        }
                    } else if hdr.code == NM_CUSTOMDRAW {
                        let cd = &mut *(lp.0 as *mut NMLVCUSTOMDRAW);
                        if cd.nmcd.dwDrawStage == CDDS_PREPAINT {
                            return LRESULT(CDRF_NOTIFYITEMDRAW as isize);
                        }
                        if cd.nmcd.dwDrawStage == CDDS_ITEMPREPAINT {
                            let row = cd.nmcd.dwItemSpec;
                            if let Some(cmd) = s.key_rows.get(row) {
                                if s.km.has_conflict(*cmd) {
                                    cd.clrText = crate::theme::palette().conflict.cr();
                                }
                            }
                            return LRESULT(CDRF_DODEFAULT as isize);
                        }
                    }
                }
                Custom::Shaders if hdr.idFrom == ID_SHLIST as usize && hdr.code == LVN_ITEMCHANGED => {
                    let nm = &*(lp.0 as *const NMLISTVIEW);
                    if (nm.uChanged.0 & LVIF_STATE.0) != 0 && ((nm.uNewState ^ nm.uOldState) & LVIS_STATEIMAGEMASK.0) != 0 {
                        shader_checks_changed();
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        m if crate::theme::is_ctl_color(m) => {
            if let Some(r) = crate::theme::ctl_color(msg, wp, lp) {
                return r;
            }
            if msg == WM_CTLCOLORSTATIC {
                let hdc = HDC(wp.0 as *mut _);
                SetBkMode(hdc, TRANSPARENT);
                return LRESULT(GetSysColorBrush(COLOR_BTNFACE).0 as isize);
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_ERASEBKGND => crate::theme::erase(hwnd, wp),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
