//! Native modal dialogs built in code: Go To, Open URL, Properties, About,
//! Licences, Favorites, History, a text viewer and the key-capture control.

use crate::app::App;
use crate::player::{fmt_time, parse_time};
use crate::win::*;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::Win32::System::SystemServices::*;

pub const IDOK_: u16 = 1;
pub const IDCANCEL_: u16 = 2;

type InitFn<'a> = Box<dyn FnMut(HWND) + 'a>;
type CmdFn<'a> = Box<dyn FnMut(HWND, u16, u16) -> Option<isize> + 'a>;
type NotifyFn<'a> = Box<dyn FnMut(HWND, &NMHDR, LPARAM) -> Option<isize> + 'a>;

/// A dialog described by closures. Sizes are in 96-DPI pixels.
pub struct Dlg<'a> {
    pub w: i32,
    pub h: i32,
    pub init: InitFn<'a>,
    pub command: CmdFn<'a>,
    pub notify: NotifyFn<'a>,
}

impl<'a> Dlg<'a> {
    pub fn new(w: i32, h: i32) -> Dlg<'a> {
        Dlg { w, h, init: Box::new(|_| {}), command: Box::new(|_, _, _| None), notify: Box::new(|_, _, _| None) }
    }
}

unsafe extern "system" fn dlg_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> isize {
    match msg {
        WM_INITDIALOG => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, lp.0);
            let d = &mut *(lp.0 as *mut Dlg);
            let dpi = dpi_of(hwnd);
            size_dialog(hwnd, sc(d.w, dpi), sc(d.h, dpi));
            (d.init)(hwnd);
            if crate::theme::is_dark() {
                crate::theme::window(hwnd, true);
            }
            1
        }
        m if crate::theme::is_ctl_color(m) => crate::theme::ctl_color(msg, wp, lp).map(|r| r.0).unwrap_or(0),
        WM_COMMAND => {
            let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
            if p == 0 {
                return 0;
            }
            let d = &mut *(p as *mut Dlg);
            let id = (wp.0 & 0xffff) as u16;
            let code = ((wp.0 >> 16) & 0xffff) as u16;
            if let Some(r) = (d.command)(hwnd, id, code) {
                let _ = EndDialog(hwnd, r);
                return 1;
            }
            if id == IDCANCEL_ {
                let _ = EndDialog(hwnd, 0);
                return 1;
            }
            0
        }
        WM_NOTIFY => {
            let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
            if p == 0 {
                return 0;
            }
            let d = &mut *(p as *mut Dlg);
            let hdr = &*(lp.0 as *const NMHDR);
            if let Some(r) = crate::theme::check_box_draw(hdr, lp).or_else(|| (d.notify)(hwnd, hdr, lp)) {
                SetWindowLongPtrW(hwnd, WINDOW_LONG_PTR_INDEX(0), r); // DWLP_MSGRESULT
                return 1;
            }
            0
        }
        _ => 0,
    }
}

pub fn run(owner: HWND, title: &str, d: &mut Dlg) -> isize {
    modal_dialog(owner, title, Some(dlg_proc), d as *mut Dlg as isize)
}

/// Creates a control in a dialog; coordinates are 96-DPI pixels.
#[allow(clippy::too_many_arguments)]
pub fn ctl(dlg: HWND, class: PCWSTR, text: &str, style: u32, x: i32, y: i32, w_: i32, h: i32, id: i32) -> HWND {
    let dpi = dpi_of(dlg);
    // Pages inside a dialog have no font of their own: use the dialog's.
    let root = unsafe { GetAncestor(dlg, GA_ROOT) };
    let font = HFONT(unsafe { SendMessageW(if root.is_invalid() { dlg } else { root }, WM_GETFONT, WPARAM(0), LPARAM(0)).0 as *mut _ });
    let ex = if class == w!("EDIT") || class == WC_LISTVIEWW || class == w!("PlayForgeKeyCapture") { WS_EX_CLIENTEDGE.0 } else { 0 };
    child(class, text, style, ex, sc(x, dpi), sc(y, dpi), sc(w_, dpi), sc(h, dpi), dlg, id, font)
}

pub fn label(dlg: HWND, text: &str, x: i32, y: i32, w_: i32, h: i32) -> HWND {
    ctl(dlg, w!("STATIC"), text, SS_LEFT.0 | SS_NOPREFIX.0, x, y, w_, h, -1)
}

pub fn button(dlg: HWND, text: &str, x: i32, y: i32, w_: i32, id: i32, default: bool) -> HWND {
    ctl(dlg, w!("BUTTON"), text, WS_TABSTOP.0 | if default { BS_DEFPUSHBUTTON as u32 } else { BS_PUSHBUTTON as u32 }, x, y, w_, 26, id)
}

pub fn edit(dlg: HWND, text: &str, x: i32, y: i32, w_: i32, id: i32) -> HWND {
    ctl(dlg, w!("EDIT"), text, WS_TABSTOP.0 | ES_AUTOHSCROLL as u32, x, y, w_, 24, id)
}

pub fn checkbox(dlg: HWND, text: &str, x: i32, y: i32, w_: i32, id: i32, checked: bool) -> HWND {
    let h = ctl(dlg, w!("BUTTON"), text, WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32, x, y, w_, 22, id);
    set_check(h, checked);
    h
}

pub fn set_check(h: HWND, on: bool) {
    unsafe {
        SendMessageW(h, BM_SETCHECK, WPARAM(if on { 1 } else { 0 }), LPARAM(0));
    }
}

pub fn is_checked(h: HWND) -> bool {
    unsafe { SendMessageW(h, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 == 1 }
}

pub fn item(dlg: HWND, id: i32) -> HWND {
    unsafe { GetDlgItem(dlg, id).unwrap_or_default() }
}

pub fn clipboard_text() -> String {
    use windows::Win32::System::DataExchange::*;
    use windows::Win32::System::Memory::*;
    unsafe {
        if OpenClipboard(None).is_err() {
            return String::new();
        }
        let mut out = String::new();
        if let Ok(h) = GetClipboardData(13) {
            let p = GlobalLock(HGLOBAL(h.0)) as *const u16;
            if !p.is_null() {
                let mut n = 0;
                while *p.add(n) != 0 && n < 8192 {
                    n += 1;
                }
                out = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
                let _ = GlobalUnlock(HGLOBAL(h.0));
            }
        }
        let _ = CloseClipboard();
        out
    }
}

// ---------------------------------------------------------------------------

pub fn open_url(owner: HWND) -> Option<(String, bool)> {
    let clip = clipboard_text();
    let pre = if crate::playlist::is_url(clip.trim()) { clip.trim().to_string() } else { String::new() };
    let mut result: Option<(String, bool)> = None;
    let mut d = Dlg::new(520, 150);
    d.init = Box::new(|h| {
        label(h, "Address (http, https, rtsp, rtmp, udp, a YouTube page...):", 12, 12, 490, 20);
        let e = edit(h, &pre, 12, 34, 494, 10);
        checkbox(h, "Add to the playlist instead of playing now", 12, 66, 400, 11, false);
        label(h, "Web pages such as YouTube need yt-dlp.exe next to PlayForge.exe or on PATH.", 12, 92, 490, 20);
        button(h, "OK", 336, 116, 82, 1, true);
        button(h, "Cancel", 424, 116, 82, 2, false);
        unsafe {
            let _ = SetFocus(e);
        }
    });
    d.command = Box::new(|h, id, _| {
        if id == IDOK_ {
            let t = get_text(item(h, 10)).trim().to_string();
            if t.is_empty() {
                return None;
            }
            result = Some((t, is_checked(item(h, 11))));
            return Some(1);
        }
        None
    });
    run(owner, "Open URL", &mut d);
    drop(d);
    result
}

pub fn goto(a: &App) -> Option<f64> {
    let fps = if a.st.fps > 0.0 { a.st.fps } else { 25.0 };
    let cur = a.st.pos;
    let dur = a.st.dur;
    let mut result = None;
    let mut d = Dlg::new(380, 150);
    d.init = Box::new(|h| {
        label(h, &format!("Time (hh:mm:ss.ms) — length {}", fmt_time(dur, true)), 12, 12, 350, 20);
        let e = edit(h, &fmt_time(cur, true), 12, 34, 250, 10);
        button(h, "Go", 270, 33, 96, 1, true);
        label(h, &format!("Frame (at {fps:.3} fps)"), 12, 70, 350, 20);
        edit(h, &((cur * fps).round() as i64).to_string(), 12, 92, 250, 11);
        button(h, "Go to frame", 270, 91, 96, 3, false);
        unsafe {
            SendMessageW(e, EM_SETSEL, WPARAM(0), LPARAM(-1));
            let _ = SetFocus(e);
        }
    });
    d.command = Box::new(|h, id, _| match id {
        1 => match parse_time(&get_text(item(h, 10))) {
            Some(t) => {
                result = Some(t);
                Some(1)
            }
            None => {
                error_box(h, "Type a time such as 1:23:45, 12:30.5 or 90.");
                None
            }
        },
        3 => match get_text(item(h, 11)).trim().parse::<f64>() {
            Ok(f) if f >= 0.0 => {
                result = Some(f / fps);
                Some(1)
            }
            _ => None,
        },
        _ => None,
    });
    run(a.hwnd, "Go To", &mut d);
    drop(d);
    result
}

/// A read-only text window with a Copy button.
pub fn show_text(owner: HWND, title: &str, text: &str, w_: i32, h: i32) {
    let text = text.replace("\r\n", "\n").replace('\n', "\r\n");
    let mut d = Dlg::new(w_, h);
    d.init = Box::new(|dlg| {
        let e = ctl(dlg, w!("EDIT"), &text, WS_TABSTOP.0 | WS_VSCROLL.0 | WS_HSCROLL.0 | ES_MULTILINE as u32 | ES_READONLY as u32 | ES_AUTOVSCROLL as u32, 10, 10, w_ - 20, h - 56, 10);
        let _ = e;
        button(dlg, "Copy", w_ - 186, h - 38, 84, 3, false);
        button(dlg, "Close", w_ - 96, h - 38, 84, 2, true);
    });
    d.command = Box::new(|dlg, id, _| {
        if id == 3 {
            set_clipboard_text(dlg, &text);
        }
        if id == IDOK_ {
            return Some(0);
        }
        None
    });
    run(owner, title, &mut d);
}

pub fn properties(a: &App) {
    let Some(m) = &a.mpv else { return };
    let g = |p: &str| m.get_str(p).unwrap_or_default();
    let mut s = String::new();
    s.push_str("FILE\n");
    s.push_str(&format!("  Name: {}\n", crate::playlist::Entry::new(&a.st.path).display()));
    s.push_str(&format!("  Location: {}\n", a.st.path));
    if let Ok(md) = std::fs::metadata(&a.st.path) {
        s.push_str(&format!("  Size: {:.2} MB ({} bytes)\n", md.len() as f64 / 1048576.0, md.len()));
    }
    s.push_str(&format!("  Container: {}\n", g("file-format")));
    s.push_str(&format!("  Duration: {}\n", fmt_time(a.st.dur, true)));
    if let Some(b) = m.get_f64("file-size") {
        if a.st.dur > 0.0 {
            s.push_str(&format!("  Overall bitrate: {:.0} kbps\n", b * 8.0 / a.st.dur / 1000.0));
        }
    }
    s.push_str(&format!("  Title: {}\n", a.st.title));
    s.push_str("\nTRACKS\n");
    for t in &a.st.tracks {
        let kind = match t.kind.as_str() {
            "video" => "Video",
            "audio" => "Audio",
            _ => "Subtitle",
        };
        s.push_str(&format!("  {kind} #{}{}: {}\n", t.id, if t.selected { " (selected)" } else { "" }, t.label()));
        if t.kind == "video" && t.fps > 0.0 {
            s.push_str(&format!("      {:.3} fps\n", t.fps));
        }
        if t.external && !t.external_filename.is_empty() {
            s.push_str(&format!("      file: {}\n", t.external_filename));
        }
    }
    if a.st.has_video {
        s.push_str("\nVIDEO (now)\n");
        s.push_str(&format!("  Codec: {}\n", g("video-codec")));
        s.push_str(&format!("  Size: {} x {} (display {} x {}, aspect {})\n", g("video-params/w"), g("video-params/h"), a.st.vw, a.st.vh, g("video-params/aspect")));
        s.push_str(&format!("  Pixel format: {}  ({} bit)\n", g("video-params/pixelformat"), g("video-params/average-bpp")));
        s.push_str(&format!("  Colour: matrix {}, primaries {}, transfer {}, range {}\n", g("video-params/colormatrix"), g("video-params/primaries"), g("video-params/gamma"), g("video-params/colorlevels")));
        let gamma = g("video-params/gamma");
        let hdr = if gamma == "pq" { "HDR10 / PQ" } else if gamma == "hlg" { "HLG" } else { "SDR" };
        s.push_str(&format!("  Dynamic range: {hdr}\n"));
        s.push_str(&format!("  Frame rate: {:.3} fps\n", m.get_f64("container-fps").unwrap_or(0.0)));
        if let Some(b) = m.get_f64("video-bitrate") {
            s.push_str(&format!("  Bitrate: {:.0} kbps\n", b / 1000.0));
        }
        s.push_str(&format!("  Decoding: {}\n", if a.st.hwdec.is_empty() || a.st.hwdec == "no" { "software".into() } else { format!("hardware ({})", a.st.hwdec) }));
    }
    if a.st.tracks.iter().any(|t| t.kind == "audio") {
        s.push_str("\nAUDIO (now)\n");
        s.push_str(&format!("  Codec: {}\n", g("audio-codec")));
        s.push_str(&format!("  Sample rate: {} Hz\n", g("audio-params/samplerate")));
        s.push_str(&format!("  Channels: {} ({})\n", g("audio-params/channel-count"), g("audio-params/hr-channels")));
        if let Some(b) = m.get_f64("audio-bitrate") {
            s.push_str(&format!("  Bitrate: {:.0} kbps\n", b / 1000.0));
        }
    }
    if !a.st.chapters.is_empty() {
        s.push_str("\nCHAPTERS\n");
        for (i, (t, n)) in a.st.chapters.iter().enumerate() {
            s.push_str(&format!("  {:>2}. {}  {}\n", i + 1, fmt_time(*t, false), n));
        }
    }
    if let Some(serde_json::Value::Object(md)) = m.get_json("metadata") {
        if !md.is_empty() {
            s.push_str("\nMETADATA\n");
            for (k, v) in md {
                s.push_str(&format!("  {k}: {}\n", v.as_str().unwrap_or(&v.to_string())));
            }
        }
    }
    show_text(a.hwnd, "Properties", &s, 620, 520);
}

pub const NOTICE: &str = include_str!("../NOTICE");
pub const LICENSE: &str = include_str!("../LICENSE");

pub fn licenses(owner: HWND) {
    let text = format!("{NOTICE}\n\n------------------------------------------------------------\nPlayForge licence\n------------------------------------------------------------\n{LICENSE}");
    show_text(owner, "Licences", &text, 640, 520);
}

pub fn about(a: &App) {
    let mpv_ver = a.mpv.as_ref().and_then(|m| m.get_str("mpv-version")).unwrap_or_else(|| "not loaded".into());
    let ff = a.mpv.as_ref().and_then(|m| m.get_str("ffmpeg-version")).unwrap_or_default();
    let dll = crate::mpv::ensure_loaded().map(|p| p.display().to_string()).unwrap_or_default();
    let settings = crate::settings::settings_path().display().to_string();
    let mut d = Dlg::new(460, 330);
    d.init = Box::new(|h| {
        let icon = ctl(h, w!("STATIC"), "", SS_ICON.0 | SS_REALSIZEIMAGE.0, 16, 16, 64, 64, 20);
        unsafe {
            let dpi = dpi_of(h);
            if let Ok(hi) = LoadImageW(hinstance(), PCWSTR(1 as _), IMAGE_ICON, sc(64, dpi), sc(64, dpi), LR_DEFAULTCOLOR) {
                SendMessageW(icon, STM_SETICON, WPARAM(hi.0 as usize), LPARAM(0));
            }
        }
        let title = ctl(h, w!("STATIC"), &format!("PlayForge {}", env!("CARGO_PKG_VERSION")), SS_LEFT.0, 96, 18, 340, 26, -1);
        let dpi = dpi_of(h);
        let big = make_font("Segoe UI Semibold", 14.0, false, dpi);
        set_font(title, big);
        label(h, "A classic, fast media player for Windows.\nDesigned and developed by Zheer Khalid.", 96, 48, 350, 40);
        label(h, &format!("Playback engine: libmpv {mpv_ver}\nFFmpeg {ff}\n{dll}\n\nSettings: {settings}"), 16, 100, 430, 110);
        label(h, "MIT licence. libmpv and FFmpeg are LGPL and ship as a separate DLL.", 16, 216, 430, 20);
        button(h, "zheer.dev", 16, 250, 100, 3, false);
        button(h, "GitHub", 122, 250, 100, 4, false);
        button(h, "Licences...", 228, 250, 100, 5, false);
        button(h, "OK", 346, 290, 100, 1, true);
    });
    d.command = Box::new(|h, id, _| {
        match id {
            1 => return Some(1),
            3 => shell_open("https://zheer.dev"),
            4 => shell_open("https://github.com/zheerkhalid/playforge"),
            5 => licenses(h),
            _ => {}
        }
        None
    });
    run(a.hwnd, "About PlayForge", &mut d);
}

pub fn add_favorite(a: &mut App) {
    if !a.st.loaded {
        return;
    }
    let name0 = if a.st.title.is_empty() { crate::playlist::Entry::new(&a.st.path).display() } else { a.st.title.clone() };
    let mut result: Option<(String, bool)> = None;
    let pos = a.st.pos;
    let mut d = Dlg::new(440, 140);
    d.init = Box::new(|h| {
        label(h, "Name:", 12, 14, 60, 20);
        let e = edit(h, &name0, 70, 10, 356, 10);
        checkbox(h, &format!("Remember the position ({})", fmt_time(pos, false)), 70, 44, 356, 11, true);
        button(h, "OK", 256, 100, 82, 1, true);
        button(h, "Cancel", 344, 100, 82, 2, false);
        unsafe {
            SendMessageW(e, EM_SETSEL, WPARAM(0), LPARAM(-1));
            let _ = SetFocus(e);
        }
    });
    d.command = Box::new(|h, id, _| {
        if id == 1 {
            result = Some((get_text(item(h, 10)), is_checked(item(h, 11))));
            return Some(1);
        }
        None
    });
    run(a.hwnd, "Add to Favorites", &mut d);
    drop(d);
    if let Some((name, keep)) = result {
        let name = if name.trim().is_empty() { crate::playlist::Entry::new(&a.st.path).display() } else { name.trim().to_string() };
        a.s.favorites.push(crate::settings::Favorite { name, path: a.st.path.clone(), position: if keep { a.st.pos } else { 0.0 } });
        let _ = a.s.save();
        a.set_status_msg("Added to Favorites");
    }
}

fn fill_favorites(list: HWND, favs: &[crate::settings::Favorite]) {
    crate::panels::lv_clear(list);
    for (i, f) in favs.iter().enumerate() {
        let pos = if f.position > 0.0 { fmt_time(f.position, false) } else { String::new() };
        crate::panels::lv_insert(list, i as i32, &[&f.name, &pos, &f.path]);
    }
}

pub fn organize_favorites(a: &mut App) {
    let mut favs = a.s.favorites.clone();
    let mut d = Dlg::new(620, 380);
    let favs_ptr = &mut favs as *mut Vec<crate::settings::Favorite>;
    d.init = Box::new(|h| {
        let list = ctl(h, WC_LISTVIEWW, "", WS_TABSTOP.0 | LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS | LVS_EDITLABELS, 12, 12, 490, 356, 10);
        unsafe {
            let ex = LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER;
            SendMessageW(list, LVM_SETEXTENDEDLISTVIEWSTYLE, WPARAM(ex as usize), LPARAM(ex as isize));
        }
        let dpi = dpi_of(h);
        crate::panels::lv_column(list, 0, "Name", sc(200, dpi), false);
        crate::panels::lv_column(list, 1, "Position", sc(70, dpi), true);
        crate::panels::lv_column(list, 2, "Path", sc(400, dpi), false);
        fill_favorites(list, unsafe { &*favs_ptr });
        button(h, "Rename", 512, 12, 96, 3, false);
        button(h, "Move Up", 512, 44, 96, 4, false);
        button(h, "Move Down", 512, 76, 96, 5, false);
        button(h, "Delete", 512, 108, 96, 6, false);
        button(h, "OK", 512, 310, 96, 1, true);
        button(h, "Cancel", 512, 342, 96, 2, false);
    });
    d.command = Box::new(|h, id, _| {
        let favs = unsafe { &mut *favs_ptr };
        let list = item(h, 10);
        let sel = crate::panels::lv_selected(list).first().copied();
        match (id, sel) {
            (1, _) => return Some(1),
            (3, Some(i)) => unsafe {
                let _ = SetFocus(list);
                SendMessageW(list, LVM_EDITLABELW, WPARAM(i), LPARAM(0));
            },
            (4, Some(i)) if i > 0 => {
                favs.swap(i, i - 1);
                fill_favorites(list, favs);
                crate::panels::lv_select(list, i as i32 - 1, true);
            }
            (5, Some(i)) if i + 1 < favs.len() => {
                favs.swap(i, i + 1);
                fill_favorites(list, favs);
                crate::panels::lv_select(list, i as i32 + 1, true);
            }
            (6, Some(i)) => {
                favs.remove(i);
                fill_favorites(list, favs);
            }
            _ => {}
        }
        None
    });
    d.notify = Box::new(|_h, hdr, lp| {
        if hdr.code == LVN_ENDLABELEDITW {
            let di = unsafe { &*(lp.0 as *const NMLVDISPINFOW) };
            if !di.item.pszText.is_null() {
                let favs = unsafe { &mut *favs_ptr };
                let text = unsafe { di.item.pszText.to_string().unwrap_or_default() };
                if let Some(f) = favs.get_mut(di.item.iItem as usize) {
                    if !text.trim().is_empty() {
                        f.name = text.trim().to_string();
                        return Some(1);
                    }
                }
            }
            return Some(0);
        }
        None
    });
    let r = run(a.hwnd, "Organize Favorites", &mut d);
    drop(d);
    if r == 1 {
        a.s.favorites = favs;
        let _ = a.s.save();
    }
}

fn fill_history(list: HWND, a: &App, filter: &str) -> Vec<String> {
    crate::panels::lv_clear(list);
    let f = filter.to_lowercase();
    let mut paths = Vec::new();
    for e in a.hist.entries.iter().filter(|e| f.is_empty() || e.path.to_lowercase().contains(&f) || e.title.to_lowercase().contains(&f)) {
        let name = if e.title.is_empty() { crate::playlist::Entry::new(&e.path).display() } else { e.title.clone() };
        let when = format_unix(e.last_played);
        let pos = if e.position > 0.0 { format!("{} / {}", fmt_time(e.position, false), fmt_time(e.duration, false)) } else if e.duration > 0.0 { fmt_time(e.duration, false) } else { String::new() };
        crate::panels::lv_insert(list, paths.len() as i32, &[&name, &when, &pos, &e.path]);
        paths.push(e.path.clone());
    }
    paths
}

/// Local date and time for unix seconds.
pub fn format_unix(secs: u64) -> String {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let ft_val = (secs + 11_644_473_600) * 10_000_000;
    let ft = FILETIME { dwLowDateTime: ft_val as u32, dwHighDateTime: (ft_val >> 32) as u32 };
    let mut st = SYSTEMTIME::default();
    let mut lt = SYSTEMTIME::default();
    unsafe {
        if FileTimeToSystemTime(&ft, &mut st).is_err() || SystemTimeToTzSpecificLocalTime(None, &st, &mut lt).is_err() {
            return String::new();
        }
    }
    format!("{:04}-{:02}-{:02} {:02}:{:02}", lt.wYear, lt.wMonth, lt.wDay, lt.wHour, lt.wMinute)
}

pub fn history(a: &mut App) {
    let mut chosen: Option<String> = None;
    let a_ptr = a as *mut App;
    let mut paths: Vec<String> = Vec::new();
    let paths_ptr = &mut paths as *mut Vec<String>;
    let mut d = Dlg::new(760, 460);
    d.init = Box::new(|h| {
        label(h, "Search:", 12, 16, 60, 20);
        edit(h, "", 72, 12, 300, 11);
        let list = ctl(h, WC_LISTVIEWW, "", WS_TABSTOP.0 | LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS, 12, 44, 630, 404, 10);
        unsafe {
            let ex = LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER;
            SendMessageW(list, LVM_SETEXTENDEDLISTVIEWSTYLE, WPARAM(ex as usize), LPARAM(ex as isize));
        }
        let dpi = dpi_of(h);
        crate::panels::lv_column(list, 0, "Name", sc(240, dpi), false);
        crate::panels::lv_column(list, 1, "Last played", sc(120, dpi), false);
        crate::panels::lv_column(list, 2, "Position", sc(110, dpi), false);
        crate::panels::lv_column(list, 3, "Path", sc(400, dpi), false);
        unsafe { *paths_ptr = fill_history(list, &*a_ptr, "") };
        button(h, "Play", 652, 44, 96, 1, true);
        button(h, "Remove", 652, 76, 96, 3, false);
        button(h, "Clear All", 652, 108, 96, 4, false);
        button(h, "Close", 652, 422, 96, 2, false);
    });
    d.command = Box::new(|h, id, code| {
        let a = unsafe { &mut *a_ptr };
        let paths = unsafe { &mut *paths_ptr };
        let list = item(h, 10);
        let sel = crate::panels::lv_selected(list).first().copied();
        match id {
            1 => {
                if let Some(p) = sel.and_then(|i| paths.get(i)) {
                    chosen = Some(p.clone());
                    return Some(1);
                }
            }
            3 => {
                if let Some(p) = sel.and_then(|i| paths.get(i)).cloned() {
                    a.hist.remove(&p);
                    *paths = fill_history(list, a, &get_text(item(h, 11)));
                }
            }
            4 => {
                if confirm(h, "Remove all playback history and resume positions?") {
                    a.hist.clear();
                    a.s.recent.clear();
                    *paths = fill_history(list, a, "");
                }
            }
            11 if code == EN_CHANGE as u16 => {
                *paths = fill_history(list, a, &get_text(item(h, 11)));
            }
            _ => {}
        }
        None
    });
    d.notify = Box::new(|h, hdr, _| {
        if hdr.code == NM_DBLCLK {
            unsafe {
                let _ = PostMessageW(h, WM_COMMAND, WPARAM(1), LPARAM(0));
            }
        }
        None
    });
    run(a.hwnd, "Playback History", &mut d);
    drop(d);
    a.hist.save();
    if let Some(p) = chosen {
        a.open_paths(&[p]);
    }
}

// ---------------------------------------------------------------------------
// Key capture control: shows the key combination pressed while it has focus.

pub fn register_classes() {
    unsafe {
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(capture_proc),
            hInstance: hinstance(),
            hCursor: LoadCursorW(None, IDC_IBEAM).unwrap_or_default(),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as isize as *mut _),
            lpszClassName: w!("PlayForgeKeyCapture"),
            ..Default::default()
        };
        RegisterClassExW(&wc);
    }
}

/// The captured key packed as (mods << 16 | vk); 0 = none.
pub fn capture_get(h: HWND) -> Option<crate::keys::Hotkey> {
    let v = unsafe { GetWindowLongPtrW(h, GWLP_USERDATA) } as u32;
    if v == 0 {
        None
    } else {
        Some(crate::keys::Hotkey::new((v >> 16) as u8, (v & 0xffff) as u16))
    }
}

pub fn capture_set(h: HWND, k: Option<crate::keys::Hotkey>) {
    let v = k.map(|k| ((k.mods as u32) << 16) | k.vk as u32).unwrap_or(0);
    unsafe {
        SetWindowLongPtrW(h, GWLP_USERDATA, v as isize);
    }
    set_text(h, &k.map(|k| k.to_string()).unwrap_or_default());
    invalidate(h);
}

unsafe extern "system" fn capture_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_GETDLGCODE => {
            let m = lp.0 as *const MSG;
            if !m.is_null() && (*m).message == WM_KEYDOWN && (*m).wParam.0 == 0x09 {
                return LRESULT(0);
            }
            LRESULT((DLGC_WANTALLKEYS | DLGC_WANTCHARS) as isize)
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let vk = wp.0 as u16;
            if !matches!(vk, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0..=0xA5) {
                capture_set(hwnd, Some(crate::keys::Hotkey::new(current_mods(), vk)));
                let parent = GetParent(hwnd).unwrap_or_default();
                let id = GetDlgCtrlID(hwnd) as usize;
                SendMessageW(parent, WM_COMMAND, WPARAM(id | ((EN_CHANGE as usize) << 16)), LPARAM(hwnd.0 as isize));
            }
            LRESULT(0)
        }
        WM_CHAR | WM_SYSCHAR => LRESULT(0),
        WM_LBUTTONDOWN => {
            let _ = SetFocus(hwnd);
            LRESULT(0)
        }
        WM_SETFOCUS | WM_KILLFOCUS => {
            invalidate(hwnd);
            LRESULT(0)
        }
        WM_PAINT => {
            let focused = GetFocus() == hwnd;
            let text = get_text(hwnd);
            let font = HFONT(SendMessageW(hwnd, WM_GETFONT, WPARAM(0), LPARAM(0)).0 as *mut _);
            paint_with(hwnd, |cv| {
                let p = crate::theme::palette();
                let bg = match (p.dark, focused) {
                    _ if p.high_contrast => p.edit_bg.sk(),
                    (false, true) => c(0xf2, 0xf7, 0xff),
                    (false, false) => c(0xff, 0xff, 0xff),
                    (true, true) => crate::theme::Rgb::hex(0x323946).sk(),
                    (true, false) => p.edit_bg.sk(),
                };
                cv.fill(bg);
                let r = RECT { left: 6, top: 0, right: cv.w - 4, bottom: cv.h };
                // High Contrast: window text (and grey text for the hint) on the window colour.
                let (hint, ink) = if p.high_contrast {
                    (GetSysColor(COLOR_GRAYTEXT), GetSysColor(COLOR_WINDOWTEXT))
                } else if p.dark {
                    (p.text_dim.cr().0, p.text.cr().0)
                } else {
                    (rgb(0x90, 0x90, 0x90).0, 0)
                };
                let (t, col) = if text.is_empty() { (if focused { "Press a key..." } else { "(none)" }.to_string(), COLORREF(hint)) } else { (text.clone(), COLORREF(ink)) };
                cv.text(&t, r, font, col, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            });
            LRESULT(0)
        }
        WM_SETFONT => {
            SetPropW(hwnd, w!("font"), HANDLE(wp.0 as *mut _)).ok();
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_GETFONT => LRESULT(GetPropW(hwnd, w!("font")).0 as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
