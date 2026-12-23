//! The main window: a native Win32 frame with a menu bar, the video child window
//! (libmpv draws into it through `wid`), the seek bar, controls and status bar,
//! and the docked panels. Input (keys, mouse, app commands) is mapped here.

use crate::commands::Cmd;
use crate::history::History;
use crate::keys::{Hotkey, KeyMap, MouseButton, MouseTrigger};
use crate::mpv::Mpv;
use crate::playlist::Playlist;
use crate::settings::Settings;
use crate::win::*;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, DragQueryPoint, HDROP};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};

pub const WM_MPV: u32 = WM_APP + 1;
pub const WM_SMTC: u32 = WM_APP + 2;
pub const WM_REMOTE: u32 = WM_APP + 3;
pub const WM_TASKBAR_CREATED_FALLBACK: u32 = WM_APP + 4;
pub const WM_OPEN_PENDING: u32 = WM_APP + 5;

pub const TIMER_TICK: usize = 1;
pub const TIMER_SAVE: usize = 2;
pub const TIMER_STATS: usize = 3;
pub const TIMER_DEMO: usize = 4;

pub const ID_SEEK: i32 = 101;
pub const ID_TOOLS: i32 = 102;
pub const ID_STATUS: i32 = 103;

pub const SEEK_H: i32 = 22;
pub const TOOLS_H: i32 = 30;
pub const STATUS_H: i32 = 22;
pub const SPLIT: i32 = 5;

/// What the player is doing; filled from mpv events and property changes.
#[derive(Default, Clone, Debug)]
pub struct Play {
    pub path: String,
    pub title: String,
    pub loaded: bool,
    pub opening: bool,
    pub pos: f64,
    pub dur: f64,
    pub paused: bool,
    pub stopped: bool,
    pub eof: bool,
    pub volume: f64,
    pub mute: bool,
    pub speed: f64,
    pub vw: i64,
    pub vh: i64,
    pub has_video: bool,
    pub tracks: Vec<Track>,
    pub chapters: Vec<(f64, String)>,
    pub chapter: i64,
    pub ab_a: Option<f64>,
    pub ab_b: Option<f64>,
    pub buffering: Option<f64>,
    pub hwdec: String,
    pub sub_text: String,
    pub sub_delay: f64,
    pub audio_delay: f64,
    pub video_codec: String,
    pub audio_codec: String,
    pub error: Option<String>,
    pub seekable: bool,
    pub fps: f64,
    pub reconfigured_for: String,
}

#[derive(Default, Clone, Debug, PartialEq)]
pub struct Track {
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub lang: String,
    pub codec: String,
    pub selected: bool,
    pub external: bool,
    pub default: bool,
    pub forced: bool,
    pub channels: String,
    pub w: i64,
    pub h: i64,
    pub fps: f64,
    pub main_selection: i64,
    pub external_filename: String,
}

impl Track {
    pub fn label(&self) -> String {
        let mut s = format!("{}", self.id);
        if !self.lang.is_empty() {
            s.push_str(&format!(" [{}]", self.lang));
        }
        if !self.title.is_empty() {
            s.push_str(&format!(" {}", self.title));
        }
        let mut extra = Vec::new();
        if !self.codec.is_empty() {
            extra.push(self.codec.clone());
        }
        if self.kind == "audio" && !self.channels.is_empty() {
            extra.push(self.channels.clone());
        }
        if self.kind == "video" && self.w > 0 {
            extra.push(format!("{}x{}", self.w, self.h));
        }
        if self.external {
            extra.push("external".into());
        }
        if self.forced {
            extra.push("forced".into());
        }
        if !extra.is_empty() {
            s.push_str(&format!(" ({})", extra.join(", ")));
        }
        s
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PanelKind {
    Playlist,
    Navigation,
    Info,
    Stats,
    Subtitles,
}

pub struct Panel {
    pub kind: PanelKind,
    pub hwnd: HWND,
    pub list: HWND,
    pub label: HWND,
}

#[derive(Default)]
pub struct Drag {
    pub active: bool,
    pub split: u8, // 1 = right dock, 2 = bottom dock
    pub start: (i32, i32),
    pub orig: i32,
}

pub struct App {
    pub hwnd: HWND,
    pub video: HWND,
    pub seek: HWND,
    pub tools: HWND,
    pub status: HWND,
    pub tip: HWND,
    pub panels: Vec<Panel>,
    pub menubar: HMENU,
    pub font: HFONT,
    pub font_bold: HFONT,
    pub font_small: HFONT,
    pub font_big: HFONT,
    pub dpi: u32,
    pub s: Settings,
    pub km: KeyMap,
    pub hist: History,
    pub mpv: Option<Mpv>,
    pub mpv_error: Option<String>,
    pub pl: Playlist,
    pub st: Play,
    pub fullscreen: bool,
    pub saved_place: WINDOWPLACEMENT,
    pub saved_style: u32,
    pub fs_controls: bool,
    pub last_bottom_zone: Instant,
    pub last_mouse_move: Instant,
    pub last_mouse_pos: (i32, i32),
    pub cursor_hidden: bool,
    pub drag: Drag,
    pub video_drag: Option<(i32, i32)>,
    pub seek_drag: bool,
    pub seek_hover: Option<i32>,
    pub vol_drag: bool,
    pub tool_hover: Option<usize>,
    pub tool_pressed: Option<usize>,
    pub status_msg: Option<(String, Instant)>,
    pub logo_cache: Option<(i32, tiny_skia::Pixmap)>,
    pub external_logo: Option<(String, tiny_skia::Pixmap)>,
    pub demo: bool,
    pub screenshot_out: Option<PathBuf>,
    pub screenshot_view: String,
    pub selftest_report: Vec<String>,
    pub start_time: Instant,
    pub pending_seek_exact: Option<f64>,
    pub rotate: i64,
    pub flip_h: bool,
    pub flip_v: bool,
    pub crop: f64,
    pub last_cmd: Option<(Cmd, Instant)>,
    pub web: Option<crate::web::WebServer>,
    pub smtc: Option<crate::smtc::Smtc>,
    pub taskbar: Option<crate::taskbar::Taskbar>,
    pub taskbar_msg: u32,
    pub resume_pending: Option<f64>,
    pub last_saved_pos: Instant,
    pub mpv_window: HWND,
    pub layout_busy: bool,
    pub ignore_size: bool,
    /// What the playlist panel shows: (playlist generation, current entry).
    pub pl_shown: Option<(u64, Option<usize>)>,
    /// Files handed over by another PlayForge process, opened from the message loop.
    pub pending_open: Vec<(bool, Vec<String>)>,
    /// Files in a row that failed to open; auto-advance stops at `MAX_ERROR_STREAK`.
    pub error_streak: u32,
    /// Subtitle files opened together with videos: (the video, or None to match by name; the file).
    pub open_subs: Vec<(Option<String>, String)>,
    /// When files last arrived from Explorer, and all of that selection so far.
    pub burst: Option<(Instant, Vec<String>)>,
    /// The last click on the video toggled pause (a double click takes that back).
    pub click_toggled: bool,
    pub preview: crate::preview::Preview,
}

static mut APP_PTR: *mut App = std::ptr::null_mut();

/// The single App instance (the UI is single-threaded; wndprocs re-enter freely).
pub fn app() -> &'static mut App {
    unsafe { &mut *APP_PTR }
}

pub fn has_app() -> bool {
    unsafe { !APP_PTR.is_null() }
}

#[derive(Default)]
pub struct StartOptions {
    pub files: Vec<String>,
    pub add: bool,
    pub demo: bool,
    pub screenshot: Option<PathBuf>,
    pub screenshot_view: String,
    pub fullscreen: bool,
    /// `--theme light|dark|system` with `--demo`: the theme for that run.
    pub theme: Option<String>,
}

fn register_class(name: PCWSTR, proc_: WNDPROC, bg: HBRUSH, dbl: bool) {
    unsafe {
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: if dbl { CS_DBLCLKS } else { WNDCLASS_STYLES(0) },
            lpfnWndProc: proc_,
            hInstance: hinstance(),
            hIcon: LoadIconW(hinstance(), PCWSTR(1 as _)).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: bg,
            lpszClassName: name,
            ..Default::default()
        };
        RegisterClassExW(&wc);
    }
}

pub const MAIN_CLASS: PCWSTR = w!("PlayForgeMain");

impl App {
    pub fn run(opts: StartOptions) -> i32 {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
            let icc = windows::Win32::UI::Controls::INITCOMMONCONTROLSEX {
                dwSize: std::mem::size_of::<windows::Win32::UI::Controls::INITCOMMONCONTROLSEX>() as u32,
                dwICC: windows::Win32::UI::Controls::ICC_LISTVIEW_CLASSES | windows::Win32::UI::Controls::ICC_TREEVIEW_CLASSES | windows::Win32::UI::Controls::ICC_BAR_CLASSES | windows::Win32::UI::Controls::ICC_STANDARD_CLASSES,
            };
            let _ = windows::Win32::UI::Controls::InitCommonControlsEx(&icc);
        }
        register_class(MAIN_CLASS, Some(main_proc), HBRUSH((COLOR_BTNFACE.0 + 1) as isize as *mut _), false);
        register_class(w!("PlayForgeVideo"), Some(video_proc), HBRUSH::default(), true);
        register_class(w!("PlayForgeBar"), Some(crate::bars::bar_proc), HBRUSH::default(), true);
        register_class(w!("PlayForgePanel"), Some(crate::panels::panel_proc), HBRUSH((COLOR_BTNFACE.0 + 1) as isize as *mut _), false);
        register_class(w!("PlayForgeTip"), Some(crate::bars::tip_proc), HBRUSH::default(), false);
        register_class(w!("PlayForgePreview"), Some(crate::preview::preview_proc), HBRUSH(unsafe { GetStockObject(BLACK_BRUSH) }.0), false);
        crate::dialogs::register_classes();

        let mut s = Settings::load();
        if opts.demo {
            // Demo mode never reads or changes the user's own state.
            s = Settings::default();
            s.window = Default::default();
        }
        if let Some(t) = opts.theme.as_ref().filter(|_| opts.demo) {
            s.theme = crate::theme::ThemePref::parse(t).as_str().to_string();
        }
        // Before any window exists, so menus and controls start in the right theme.
        crate::theme::activate(&s.theme);
        s.seed_shaders();
        let km = KeyMap::from_overrides(&s.keys);
        let hist = if opts.demo { History::default() } else { History::load() };
        let now = Instant::now();
        let a = Box::new(App {
            hwnd: HWND::default(),
            video: HWND::default(),
            seek: HWND::default(),
            tools: HWND::default(),
            status: HWND::default(),
            tip: HWND::default(),
            panels: Vec::new(),
            menubar: HMENU::default(),
            font: HFONT::default(),
            font_bold: HFONT::default(),
            font_small: HFONT::default(),
            font_big: HFONT::default(),
            dpi: 96,
            s,
            km,
            hist,
            mpv: None,
            mpv_error: None,
            pl: Playlist::default(),
            st: Play { volume: 100.0, speed: 1.0, ..Default::default() },
            fullscreen: false,
            saved_place: WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() },
            saved_style: 0,
            fs_controls: false,
            last_bottom_zone: now,
            last_mouse_move: now,
            last_mouse_pos: (0, 0),
            cursor_hidden: false,
            drag: Drag::default(),
            video_drag: None,
            seek_drag: false,
            seek_hover: None,
            vol_drag: false,
            tool_hover: None,
            tool_pressed: None,
            status_msg: None,
            logo_cache: None,
            external_logo: None,
            demo: opts.demo,
            screenshot_out: opts.screenshot.clone(),
            screenshot_view: opts.screenshot_view.clone(),
            selftest_report: Vec::new(),
            start_time: now,
            pending_seek_exact: None,
            rotate: 0,
            flip_h: false,
            flip_v: false,
            crop: 0.0,
            last_cmd: None,
            web: None,
            smtc: None,
            taskbar: None,
            taskbar_msg: 0,
            resume_pending: None,
            last_saved_pos: now,
            mpv_window: HWND::default(),
            layout_busy: false,
            ignore_size: false,
            pl_shown: None,
            pending_open: Vec::new(),
            error_streak: 0,
            open_subs: Vec::new(),
            burst: None,
            click_toggled: false,
            preview: Default::default(),
        });
        unsafe { APP_PTR = Box::into_raw(a) };
        let a = app();
        a.pl.set_shuffle(a.s.shuffle);
        a.create_windows();
        a.init_player();
        a.start_extras();
        if opts.demo {
            crate::demo::start(a);
        } else if !opts.files.is_empty() {
            if opts.add {
                a.add_paths(&opts.files, false);
            } else {
                a.open_handed_over(&opts.files);
            }
        } else if a.s.remember_playlist && !a.s.last_playlist.is_empty() {
            let items = a.s.last_playlist.clone();
            a.pl.extend(items.iter().map(|p| crate::playlist::Entry::new(p)));
            a.pl.select(a.s.last_playlist_index.min(a.pl.len() - 1));
            a.refresh_playlist_panel();
        }
        if opts.fullscreen || (a.s.fs_on_open && !opts.files.is_empty()) {
            a.set_fullscreen(true);
        }

        // Message loop with our own key handling (fully remappable hotkeys).
        let mut msg = MSG::default();
        unsafe {
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                if crate::app::pre_translate(&msg) {
                    continue;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        msg.wParam.0 as i32
    }

    fn create_windows(&mut self) {
        let title = wide("PlayForge");
        let (x, y, w_, h);
        let wp = self.s.window.clone();
        let have_place = self.s.remember_window && wp.w > 200 && wp.h > 150 && !self.demo;
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_ACCEPTFILES,
                MAIN_CLASS,
                PCWSTR(title.as_ptr()),
                WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                800,
                600,
                None,
                None,
                hinstance(),
                None,
            )
            .expect("main window");
            self.hwnd = hwnd;
            self.dpi = dpi_of(hwnd);
            self.make_fonts();
            // Initial size: remembered, or 640x360 video area plus chrome, centred.
            if have_place && crate::app::rect_on_screen(wp.x, wp.y, wp.w, wp.h) {
                (x, y, w_, h) = (wp.x, wp.y, wp.w, wp.h);
            } else {
                let mut wa = RECT::default();
                let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut wa as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
                w_ = sc(700, self.dpi);
                h = sc(560, self.dpi);
                x = wa.left + ((wa.right - wa.left) - w_) / 2;
                y = wa.top + ((wa.bottom - wa.top) - h) / 2;
            }
            let _ = SetWindowPos(hwnd, None, x, y, w_, h, SWP_NOZORDER | SWP_NOACTIVATE);

            let vid = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("PlayForgeVideo"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                0,
                0,
                10,
                10,
                hwnd,
                HMENU(100 as _),
                hinstance(),
                None,
            )
            .expect("video window");
            self.video = vid;
            for (id, out) in [(ID_SEEK, &mut self.seek as *mut HWND), (ID_TOOLS, &mut self.tools as *mut HWND), (ID_STATUS, &mut self.status as *mut HWND)] {
                let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("PlayForgeBar"), w!(""), WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS, 0, 0, 10, 10, hwnd, HMENU(id as isize as *mut _), hinstance(), None).expect("bar");
                *out = h;
            }
            self.tip = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("PlayForgeTip"), w!(""), WS_POPUP | WS_BORDER, 0, 0, 10, 10, hwnd, None, hinstance(), None).unwrap_or_default();
            crate::panels::create_panels(self);
            self.menubar = crate::menus::build_menubar(self);
            self.apply_frame_style();
            self.apply_theme();
            DragAcceptFiles(hwnd, true);
            self.taskbar_msg = RegisterWindowMessageW(w!("TaskbarButtonCreated"));
            if have_place && wp.maximized {
                let _ = ShowWindow(hwnd, SW_SHOWMAXIMIZED);
            } else if self.screenshot_out.is_some() || crate::selftest::active() {
                // Not in the way of whoever works on this PC meanwhile.
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            } else {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
            self.layout();
            let _ = UpdateWindow(hwnd);
            SetTimer(hwnd, TIMER_TICK, 100, None);
            SetTimer(hwnd, TIMER_SAVE, 5000, None);
            SetTimer(hwnd, TIMER_STATS, 1000, None);
        }
        self.update_title();
    }

    /// Applies the Theme setting (or Windows' app mode for Follow Windows) to the
    /// whole app: title bar, menus, bars, panels and any open dialog. High
    /// Contrast overrides it with the system colours.
    pub fn apply_theme(&mut self) {
        let dark = crate::theme::activate(&self.s.theme);
        if self.hwnd.is_invalid() {
            return;
        }
        crate::theme::title_bar(self.hwnd, dark);
        for p in &self.panels {
            crate::theme::controls(p.hwnd, dark);
        }
        // Open dialogs (Options after Apply) follow at once.
        for h in crate::theme::thread_windows() {
            if h != self.hwnd && h != self.tip {
                crate::theme::window(h, dark);
            }
        }
        unsafe {
            let _ = DrawMenuBar(self.hwnd);
            let _ = RedrawWindow(self.hwnd, None, None, RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN);
        }
        invalidate(self.tip);
    }

    pub fn make_fonts(&mut self) {
        unsafe {
            for f in [self.font, self.font_bold, self.font_small, self.font_big] {
                if !f.is_invalid() {
                    let _ = DeleteObject(f);
                }
            }
        }
        self.font = make_font("Segoe UI", 9.0, false, self.dpi);
        self.font_bold = make_font("Segoe UI", 9.0, true, self.dpi);
        self.font_small = make_font("Segoe UI", 8.0, false, self.dpi);
        self.font_big = make_font("Segoe UI Light", 20.0, false, self.dpi);
    }

    pub fn sc(&self, v: i32) -> i32 {
        sc(v, self.dpi)
    }

    /// Caption & menu on or off (windowed mode); view presets use this too.
    pub fn apply_frame_style(&mut self) {
        if self.fullscreen {
            return;
        }
        unsafe {
            let mut style = GetWindowLongW(self.hwnd, GWL_STYLE) as u32;
            let borderless = self.s.view == "minimal";
            let caption = self.s.show_menu && self.s.view == "normal";
            if caption {
                style |= WS_CAPTION.0 | WS_THICKFRAME.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0;
                let _ = SetMenu(self.hwnd, self.menubar);
            } else {
                style &= !WS_CAPTION.0;
                if borderless {
                    style &= !WS_THICKFRAME.0;
                } else {
                    style |= WS_THICKFRAME.0;
                }
                style |= WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0;
                let _ = SetMenu(self.hwnd, None);
            }
            SetWindowLongW(self.hwnd, GWL_STYLE, style as i32);
            let _ = SetWindowPos(self.hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED | SWP_NOACTIVATE);
        }
        self.layout();
    }

    pub fn right_dock_visible(&self) -> bool {
        !self.fullscreen && (self.s.panel_playlist || self.s.panel_navigation)
    }

    pub fn bottom_dock_visible(&self) -> bool {
        !self.fullscreen && (self.s.panel_info || self.s.panel_stats || self.s.panel_subtitles)
    }

    pub fn panel_visible(&self, k: PanelKind) -> bool {
        !self.fullscreen
            && match k {
                PanelKind::Playlist => self.s.panel_playlist,
                PanelKind::Navigation => self.s.panel_navigation,
                PanelKind::Info => self.s.panel_info,
                PanelKind::Stats => self.s.panel_stats,
                PanelKind::Subtitles => self.s.panel_subtitles,
            }
    }

    pub fn seekbar_shown(&self) -> bool {
        if self.fullscreen {
            !self.s.fs_hide_controls || self.fs_controls
        } else {
            self.s.show_seekbar && self.s.view != "minimal"
        }
    }

    pub fn controls_shown(&self) -> bool {
        if self.fullscreen {
            !self.s.fs_hide_controls || self.fs_controls
        } else {
            self.s.show_controls && self.s.view == "normal"
        }
    }

    pub fn status_shown(&self) -> bool {
        !self.fullscreen && self.s.show_status && self.s.view == "normal"
    }

    /// Positions every child window. Overlays the bars on the video in full screen.
    pub fn layout(&mut self) {
        if self.hwnd.is_invalid() || self.video.is_invalid() || self.layout_busy {
            return;
        }
        self.layout_busy = true;
        let rc = client_rect(self.hwnd);
        let (cw, ch) = (rc.right, rc.bottom);
        let (sh, th, st) = (self.sc(SEEK_H), self.sc(TOOLS_H), self.sc(STATUS_H));
        let mut y = ch;
        let status_on = self.status_shown();
        let tools_on = self.controls_shown();
        let seek_on = self.seekbar_shown();
        if status_on {
            y -= st;
            move_win(self.status, 0, y, cw, st);
        }
        if tools_on {
            y -= th;
            move_win(self.tools, 0, y, cw, th);
        }
        if seek_on {
            y -= sh;
            move_win(self.seek, 0, y, cw, sh);
        }
        show(self.status, status_on);
        show(self.tools, tools_on);
        show(self.seek, seek_on);
        let bars_top = y;
        let video_bottom = if self.fullscreen { ch } else { bars_top };
        let mut video_right = cw;
        let split = self.sc(SPLIT);
        let right = self.right_dock_visible();
        let bottom = self.bottom_dock_visible();
        let rw = if right { self.sc(self.s.dock_right_width).min(cw - self.sc(120)).max(self.sc(120)) } else { 0 };
        if right {
            video_right = cw - rw - split;
            let kinds: Vec<PanelKind> = [PanelKind::Playlist, PanelKind::Navigation].into_iter().filter(|k| self.panel_visible(*k)).collect();
            let n = kinds.len() as i32;
            let each = (video_bottom - split * (n - 1)) / n.max(1);
            for (i, k) in kinds.iter().enumerate() {
                let py = i as i32 * (each + split);
                let ph = if i as i32 == n - 1 { video_bottom - py } else { each };
                if let Some(p) = self.panels.iter().find(|p| p.kind == *k) {
                    move_win(p.hwnd, cw - rw, py, rw, ph);
                }
            }
        }
        let mut video_h = video_bottom;
        if bottom {
            let bh = self.sc(self.s.dock_bottom_height).min(video_bottom - self.sc(60)).max(self.sc(60));
            video_h = video_bottom - bh - split;
            let kinds: Vec<PanelKind> = [PanelKind::Info, PanelKind::Stats, PanelKind::Subtitles].into_iter().filter(|k| self.panel_visible(*k)).collect();
            let n = kinds.len() as i32;
            let each = (video_right - split * (n - 1)) / n.max(1);
            for (i, k) in kinds.iter().enumerate() {
                let px = i as i32 * (each + split);
                let pw = if i as i32 == n - 1 { video_right - px } else { each };
                if let Some(p) = self.panels.iter().find(|p| p.kind == *k) {
                    move_win(p.hwnd, px, video_bottom - bh, pw, bh);
                }
            }
        }
        for p in &self.panels {
            show(p.hwnd, self.panel_visible(p.kind));
        }
        move_win(self.video, 0, 0, video_right.max(1), video_h.max(1));
        if self.fullscreen && (seek_on || tools_on) {
            // Keep the bars above the video window.
            unsafe {
                for h in [self.seek, self.tools] {
                    let _ = SetWindowPos(h, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
        }
        for h in [self.seek, self.tools, self.status] {
            invalidate(h);
        }
        invalidate(self.video);
        unsafe {
            let _ = InvalidateRect(self.hwnd, None, true);
        }
        self.layout_busy = false;
    }

    /// The window size needed for a video area of `vw` x `vh` pixels.
    pub fn window_size_for_video(&self, vw: i32, vh: i32) -> (i32, i32) {
        let wr = window_rect(self.hwnd);
        let vr = client_rect(self.video);
        let extra_w = (wr.right - wr.left) - (vr.right - vr.left);
        let extra_h = (wr.bottom - wr.top) - (vr.bottom - vr.top);
        (vw + extra_w, vh + extra_h)
    }

    pub fn work_area(&self) -> RECT {
        unsafe {
            let mon = windows::Win32::Graphics::Gdi::MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut mi);
            mi.rcWork
        }
    }

    /// Resizes the window so the video shows at `factor` (0 = auto-fit rules).
    pub fn zoom_window(&mut self, factor: f64, fit: bool, larger_only: bool) {
        if self.fullscreen || self.st.vw <= 0 || self.st.vh <= 0 {
            return;
        }
        unsafe {
            if IsZoomed(self.hwnd).as_bool() {
                let _ = ShowWindow(self.hwnd, SW_RESTORE);
            }
        }
        let wa = self.work_area();
        let (ww, wh) = (wa.right - wa.left, wa.bottom - wa.top);
        let (mut vw, mut vh) = (self.st.vw as f64, self.st.vh as f64);
        let (ew, eh) = {
            let (a, b) = self.window_size_for_video(0, 0);
            (a as f64, b as f64)
        };
        if fit {
            let pct = self.s.auto_fit_percent as f64 / 100.0;
            let (maxw, maxh) = (ww as f64 * pct - ew, wh as f64 * pct - eh);
            let scale = (maxw / vw).min(maxh / vh);
            if !larger_only || scale < 1.0 {
                vw *= scale;
                vh *= scale;
            }
        } else {
            vw *= factor;
            vh *= factor;
        }
        let (mut w_, mut h) = self.window_size_for_video(vw.round() as i32, vh.round() as i32);
        w_ = w_.min(ww).max(self.sc(320));
        h = h.min(wh).max(self.sc(200));
        let wr = window_rect(self.hwnd);
        // Keep the centre where it was, but stay inside the work area.
        let cx = (wr.left + wr.right) / 2;
        let cy = (wr.top + wr.bottom) / 2;
        let x = (cx - w_ / 2).clamp(wa.left, (wa.right - w_).max(wa.left));
        let y = (cy - h / 2).clamp(wa.top, (wa.bottom - h).max(wa.top));
        unsafe {
            let _ = SetWindowPos(self.hwnd, None, x, y, w_, h, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    pub fn update_title(&self) {
        let t = if self.st.loaded || self.st.opening {
            match self.s.title_mode.as_str() {
                "path" => format!("{} - PlayForge", self.st.path),
                "none" => "PlayForge".to_string(),
                _ => {
                    let name = if !self.st.title.is_empty() { self.st.title.clone() } else { crate::playlist::Entry::new(&self.st.path).display() };
                    format!("{name} - PlayForge")
                }
            }
        } else {
            "PlayForge".to_string()
        };
        set_text(self.hwnd, &t);
    }

    pub fn set_status_msg(&mut self, s: &str) {
        self.status_msg = Some((s.to_string(), Instant::now()));
        invalidate(self.status);
    }

    /// Shows a message on the video (OSD) and in the status bar.
    pub fn osd(&mut self, s: &str) {
        self.set_status_msg(s);
        if self.s.osd_enabled {
            if let Some(m) = &self.mpv {
                let _ = m.command(&["show-text", s, &self.s.osd_duration_ms.to_string()]);
            }
        }
    }

    pub fn set_fullscreen(&mut self, on: bool) {
        if on == self.fullscreen {
            return;
        }
        unsafe {
            if on {
                self.saved_place.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
                let _ = GetWindowPlacement(self.hwnd, &mut self.saved_place);
                self.saved_style = GetWindowLongW(self.hwnd, GWL_STYLE) as u32;
                let r = crate::app::fullscreen_rect(self);
                self.fullscreen = true;
                self.fs_controls = false;
                let style = (self.saved_style & !(WS_CAPTION.0 | WS_THICKFRAME.0)) | WS_POPUP.0;
                SetWindowLongW(self.hwnd, GWL_STYLE, style as i32);
                if self.s.fs_hide_menu {
                    let _ = SetMenu(self.hwnd, None);
                }
                self.layout_busy = true;
                let (z, quiet) = if crate::selftest::active() { (HWND_BOTTOM, SWP_NOACTIVATE) } else { (HWND_TOP, SET_WINDOW_POS_FLAGS(0)) };
                let _ = SetWindowPos(self.hwnd, z, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_FRAMECHANGED | SWP_SHOWWINDOW | quiet);
                self.layout_busy = false;
            } else {
                self.fullscreen = false;
                SetWindowLongW(self.hwnd, GWL_STYLE, self.saved_style as i32);
                self.layout_busy = true;
                let _ = SetWindowPos(self.hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
                let _ = SetWindowPlacement(self.hwnd, &self.saved_place);
                self.layout_busy = false;
                self.show_cursor(true);
                self.apply_frame_style();
            }
        }
        self.layout();
        self.apply_on_top();
    }

    pub fn show_cursor(&mut self, on: bool) {
        if on == !self.cursor_hidden {
            return;
        }
        self.cursor_hidden = !on;
        unsafe {
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let over = WindowFromPoint(pt);
            if over == self.video || IsChild(self.video, over).as_bool() {
                if on {
                    SetCursor(LoadCursorW(None, IDC_ARROW).unwrap_or_default());
                } else {
                    SetCursor(None);
                }
            }
        }
    }

    pub fn apply_on_top(&mut self) {
        let playing = self.st.loaded && !self.st.paused && !self.st.stopped;
        let on = match self.s.on_top.as_str() {
            "always" => true,
            "playing" => playing,
            "video" => playing && self.st.has_video,
            _ => false,
        };
        unsafe {
            let ex = GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32;
            let is_top = ex & WS_EX_TOPMOST.0 != 0;
            if on != is_top {
                let _ = SetWindowPos(self.hwnd, if on { HWND_TOPMOST } else { HWND_NOTOPMOST }, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }

    /// Runs the command bound to a mouse trigger; returns false if none is bound.
    pub fn mouse_action(&mut self, button: MouseButton) -> bool {
        let t = MouseTrigger { mods: current_mods(), button };
        if let Some(cmd) = self.km.by_mouse(t) {
            self.exec(cmd);
            return true;
        }
        false
    }

    pub fn save_state(&mut self) {
        if self.demo {
            return;
        }
        self.store_position();
        // In full screen: the place from before it.
        let mut wp = self.saved_place;
        if self.fullscreen || unsafe { GetWindowPlacement(self.hwnd, &mut wp) }.is_ok() {
            let r = wp.rcNormalPosition;
            self.s.window = crate::settings::WinPlace { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top, maximized: wp.showCmd == SW_SHOWMAXIMIZED.0 as u32 };
        }
        if self.s.remember_playlist {
            self.s.last_playlist = self.pl.entries.iter().map(|e| e.path.clone()).collect();
            self.s.last_playlist_index = self.pl.current.or(self.pl.next_index(true)).unwrap_or(0);
        } else {
            self.s.last_playlist.clear();
        }
        if self.s.remember_volume {
            self.s.volume = self.st.volume;
            self.s.mute = self.st.mute;
        }
        let _ = self.s.save();
        self.hist.save();
    }

    pub fn on_tick(&mut self) {
        let now = Instant::now();
        if let Some((_, t)) = &self.status_msg {
            if now.duration_since(*t) > Duration::from_millis(2500) {
                self.status_msg = None;
                invalidate(self.status);
            }
        }
        if self.fullscreen {
            let mut pt = POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut pt);
            }
            let wr = window_rect(self.hwnd);
            let zone = self.sc(SEEK_H + TOOLS_H + 16);
            let in_zone = pt.y >= wr.bottom - zone && pt.y <= wr.bottom && pt.x >= wr.left && pt.x <= wr.right;
            if in_zone || self.seek_drag || self.vol_drag {
                self.last_bottom_zone = now;
            }
            if self.s.fs_hide_controls && self.s.fs_controls_on_hover {
                let want = in_zone || self.seek_drag || self.vol_drag || now.duration_since(self.last_bottom_zone) < Duration::from_millis(self.s.fs_controls_delay_ms as u64);
                if want != self.fs_controls {
                    self.fs_controls = want;
                    self.layout();
                }
            }
            let idle = now.duration_since(self.last_mouse_move) > Duration::from_millis(self.s.hide_cursor_ms.max(500) as u64);
            if self.s.hide_cursor_ms > 0 && idle && !in_zone && !self.cursor_hidden {
                self.show_cursor(false);
            }
        }
        if self.st.loaded {
            invalidate(self.seek);
            invalidate(self.status);
        }
        if now.duration_since(self.last_saved_pos) > Duration::from_secs(10) {
            self.last_saved_pos = now;
            self.store_position();
        }
        self.update_taskbar_progress();
    }

    pub fn on_drop(&mut self, hdrop: HDROP) {
        let mut files = Vec::new();
        let mut pt = POINT::default();
        unsafe {
            let n = DragQueryFileW(hdrop, 0xFFFFFFFF, None);
            for i in 0..n {
                let len = DragQueryFileW(hdrop, i, None);
                let mut buf = vec![0u16; len as usize + 1];
                DragQueryFileW(hdrop, i, Some(&mut buf));
                files.push(from_wide(&buf));
            }
            let _ = DragQueryPoint(hdrop, &mut pt);
            DragFinish(hdrop);
        }
        if files.is_empty() {
            return;
        }
        // Dropped on the playlist panel (or with Shift): append.
        let on_playlist = self.panels.iter().any(|p| {
            p.kind == PanelKind::Playlist && self.panel_visible(p.kind) && {
                let r = window_rect(p.hwnd);
                let mut sp = pt;
                unsafe {
                    let _ = ClientToScreen(self.hwnd, &mut sp);
                }
                sp.x >= r.left && sp.x < r.right && sp.y >= r.top && sp.y < r.bottom
            }
        });
        unsafe {
            let _ = SetForegroundWindow(self.hwnd);
        }
        if on_playlist || key_down(0x10) {
            self.add_paths(&files, false);
        } else {
            self.open_paths(&files);
        }
    }

    pub fn update_taskbar_progress(&mut self) {
        if let Some(tb) = &self.taskbar {
            tb.set_progress(self.hwnd, &self.st, self.s.tray_progress);
        }
    }

    pub fn start_extras(&mut self) {
        if self.s.taskbar_buttons || self.s.tray_progress {
            // The thumbnail buttons are added once Explorer says the taskbar button exists.
        }
        if self.s.smtc && !self.demo {
            self.smtc = crate::smtc::Smtc::new(self.hwnd);
        }
        self.restart_web();
        if self.s.global_media_keys {
            crate::app::register_media_hotkeys(self.hwnd, true);
        }
    }

    pub fn restart_web(&mut self) {
        if let Some(w) = self.web.take() {
            w.stop();
        }
        if self.s.web_enabled && !self.demo {
            match crate::web::WebServer::start(self.hwnd, self.s.web_port, self.s.web_lan, &self.s.web_token) {
                Ok(w) => self.web = Some(w),
                Err(e) => self.set_status_msg(&format!("Web interface: {e}")),
            }
        }
    }
}

pub fn rect_on_screen(x: i32, y: i32, w_: i32, h: i32) -> bool {
    unsafe {
        let r = RECT { left: x, top: y, right: x + w_, bottom: y + h.min(40) };
        !MonitorFromRect(&r, MONITOR_DEFAULTTONULL).is_invalid()
    }
}

/// Monitors as (device name, rect).
pub fn monitors() -> Vec<(String, RECT)> {
    unsafe extern "system" fn cb(h: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
        let v = &mut *(lp.0 as *mut Vec<(String, RECT)>);
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(h, &mut mi as *mut MONITORINFOEXW as *mut MONITORINFO).as_bool() {
            v.push((from_wide(&mi.szDevice), mi.monitorInfo.rcMonitor));
        }
        TRUE
    }
    let mut v: Vec<(String, RECT)> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(HDC::default(), None, Some(cb), LPARAM(&mut v as *mut _ as isize));
    }
    v
}

pub fn fullscreen_rect(a: &App) -> RECT {
    unsafe {
        let pick = match a.s.fs_monitor.as_str() {
            "current" | "" => None,
            "primary" => Some(MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY)),
            name => {
                if let Some((_, r)) = monitors().into_iter().find(|(n, _)| n == name) {
                    return r;
                }
                None
            }
        };
        let mon = pick.unwrap_or_else(|| MonitorFromWindow(a.hwnd, MONITOR_DEFAULTTONEAREST));
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut mi);
        mi.rcMonitor
    }
}

pub fn register_media_hotkeys(hwnd: HWND, on: bool) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT};
    for (id, vk) in [(1, 0xB3u32), (2, 0xB2), (3, 0xB0), (4, 0xB1)] {
        unsafe {
            if on {
                let _ = RegisterHotKey(hwnd, id, MOD_NOREPEAT, vk);
            } else {
                let _ = UnregisterHotKey(hwnd, id);
            }
        }
    }
}

/// Keys pressed anywhere in the main window go through the key map first.
pub fn pre_translate(msg: &MSG) -> bool {
    if !has_app() || !(msg.message == WM_KEYDOWN || msg.message == WM_SYSKEYDOWN) {
        return false;
    }
    let a = app();
    unsafe {
        if msg.hwnd != a.hwnd && !IsChild(a.hwnd, msg.hwnd).as_bool() {
            return false;
        }
    }
    let vk = msg.wParam.0 as u16;
    if matches!(vk, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0..=0xA5) {
        return false;
    }
    let mods = current_mods();
    // Lists in the panels keep their own navigation keys.
    if msg.hwnd != a.hwnd && msg.hwnd != a.video && mods == 0 && matches!(vk, 0x21..=0x28 | 0x0D | 0x2E | 0x20 | 0x09) {
        let is_list = a.panels.iter().any(|p| p.list == msg.hwnd);
        if is_list {
            return false;
        }
    }
    let k = Hotkey::new(mods, vk);
    if let Some(cmd) = a.km.by_key(k) {
        let repeat = (msg.lParam.0 >> 30) & 1 == 1;
        if repeat && !crate::actions::repeatable(cmd) {
            return true;
        }
        a.exec(cmd);
        return true;
    }
    false
}

unsafe extern "system" fn main_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if !has_app() || app().hwnd != hwnd {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let a = app();
    if let Some(r) = crate::theme::menubar_proc(hwnd, msg, wp, lp) {
        return r;
    }
    if msg == a.taskbar_msg && msg != 0 {
        a.taskbar = crate::taskbar::Taskbar::new(hwnd, a.s.taskbar_buttons);
        a.update_taskbar_buttons();
        return LRESULT(0);
    }
    match msg {
        WM_SIZE => {
            if !a.ignore_size {
                a.layout();
            }
            LRESULT(0)
        }
        WM_GETMINMAXINFO => {
            let mm = &mut *(lp.0 as *mut MINMAXINFO);
            mm.ptMinTrackSize = POINT { x: sc(320, a.dpi), y: sc(200, a.dpi) };
            LRESULT(0)
        }
        WM_ERASEBKGND => {
            // Fill only the gaps between children (splitters).
            let hdc = HDC(wp.0 as *mut _);
            let r = client_rect(hwnd);
            FillRect(hdc, &r, crate::theme::brush(crate::theme::palette().window_bg));
            LRESULT(1)
        }
        WM_SETTINGCHANGE => {
            if wp.0 as u32 == SPI_SETHIGHCONTRAST.0 {
                // High Contrast on or off: switch to (or away from) the system colours.
                a.apply_theme();
            } else if lp.0 != 0 && windows::core::PCWSTR(lp.0 as *const u16).to_string().map(|t| t == "ImmersiveColorSet").unwrap_or(false) {
                // Windows' light/dark app mode changed: follow it when set to.
                crate::theme::refresh_policy();
                if crate::theme::ThemePref::parse(&a.s.theme) == crate::theme::ThemePref::System || crate::theme::windows_high_contrast() != crate::theme::is_high_contrast() {
                    a.apply_theme();
                }
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_SYSCOLORCHANGE => {
            // New system colours (High Contrast themes): repaint with them, and
            // pass the message on to the common controls as Windows asks.
            for p in &a.panels {
                let _ = SendMessageW(p.list, WM_SYSCOLORCHANGE, wp, lp);
            }
            a.apply_theme();
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = (wp.0 & 0xffff) as u16;
            let code = ((wp.0 >> 16) & 0xffff) as u16;
            if code == 0x1800 {
                // THBN_CLICKED from the taskbar thumbnail toolbar.
                a.on_thumb_button(id);
                return LRESULT(0);
            }
            a.on_menu_command(id);
            LRESULT(0)
        }
        WM_INITMENUPOPUP => {
            crate::menus::on_init_popup(a, HMENU(wp.0 as *mut _));
            LRESULT(0)
        }
        WM_MENUSELECT | WM_ENTERMENULOOP => {
            a.show_cursor(true);
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_DROPFILES => {
            a.on_drop(HDROP(wp.0 as *mut _));
            LRESULT(0)
        }
        WM_TIMER => {
            match wp.0 {
                TIMER_TICK => a.on_tick(),
                TIMER_SAVE => {
                    a.hist.save();
                }
                TIMER_STATS => {
                    crate::panels::refresh_live(a);
                    if a.web.is_some() {
                        crate::web::publish(a);
                    }
                }
                TIMER_DEMO => crate::demo::on_timer(a),
                _ => {}
            }
            LRESULT(0)
        }
        WM_MPV => {
            a.drain_events();
            LRESULT(0)
        }
        WM_SMTC => {
            a.on_smtc(wp.0 as i32);
            LRESULT(0)
        }
        WM_REMOTE => {
            a.on_remote(wp.0, lp.0);
            LRESULT(0)
        }
        WM_OPEN_PENDING => {
            for (add, lines) in std::mem::take(&mut a.pending_open) {
                if add {
                    a.add_paths(&lines, false);
                } else {
                    a.open_handed_over(&lines);
                }
            }
            LRESULT(0)
        }
        WM_APPCOMMAND => {
            let code = ((lp.0 >> 16) as u32) & 0x0fff;
            if let Some(cmd) = a.km.by_app(code) {
                a.exec_dedup(cmd);
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            // Route to whatever is under the cursor (bars, panels, video).
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let over = WindowFromPoint(pt);
            if over != hwnd && (over == a.seek || over == a.tools || a.panels.iter().any(|p| p.list == over)) {
                return SendMessageW(over, msg, wp, lp);
            }
            forward_wheel(a, msg, wp);
            LRESULT(0)
        }
        WM_HOTKEY => {
            let cmd = match wp.0 {
                1 => Some(Cmd::PlayPause),
                2 => Some(Cmd::Stop),
                3 => Some(Cmd::Next),
                4 => Some(Cmd::Previous),
                _ => None,
            };
            if let Some(c) = cmd {
                a.exec_dedup(c);
            }
            LRESULT(0)
        }
        // A demo or self-test never takes files meant for the real player.
        WM_COPYDATA if a.demo => LRESULT(0),
        WM_COPYDATA => {
            let cds = &*(lp.0 as *const windows::Win32::System::DataExchange::COPYDATASTRUCT);
            if cds.dwData == 0x5046 && !cds.lpData.is_null() {
                let bytes = std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize);
                let text = String::from_utf8_lossy(bytes).to_string();
                let mut lines: Vec<String> = text.split('\n').filter(|l| !l.is_empty()).map(|s| s.to_string()).collect();
                let add = lines.first().map(|l| l == "--add").unwrap_or(false);
                if add {
                    lines.remove(0);
                }
                if !lines.is_empty() {
                    // Answer at once and open afterwards: scanning a big folder can take
                    // longer than the sender waits, and a sender that times out starts
                    // a second player.
                    a.pending_open.push((add || a.s.enqueue_from_explorer, lines));
                    let _ = PostMessageW(hwnd, WM_OPEN_PENDING, WPARAM(0), LPARAM(0));
                }
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                let _ = SetForegroundWindow(hwnd);
            }
            LRESULT(1)
        }
        WM_MOVING => {
            if a.s.snap_to_edges && !a.fullscreen {
                let r = &mut *(lp.0 as *mut RECT);
                snap_rect(a, r);
            }
            LRESULT(1)
        }
        WM_DPICHANGED => {
            a.dpi = (wp.0 & 0xffff) as u32;
            a.make_fonts();
            crate::panels::set_fonts(a);
            a.logo_cache = None;
            let r = &*(lp.0 as *const RECT);
            let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if (lp.0 & 0xffff) as u32 == HTCLIENT {
                let mut pt = POINT::default();
                let _ = GetCursorPos(&mut pt);
                let _ = ScreenToClient(hwnd, &mut pt);
                match splitter_at(a, pt.x, pt.y) {
                    1 => {
                        SetCursor(LoadCursorW(None, IDC_SIZEWE).unwrap_or_default());
                        return LRESULT(1);
                    }
                    2 => {
                        SetCursor(LoadCursorW(None, IDC_SIZENS).unwrap_or_default());
                        return LRESULT(1);
                    }
                    _ => {}
                }
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = lparam_xy(lp);
            let sp = splitter_at(a, x, y);
            if sp != 0 {
                a.drag = Drag { active: true, split: sp, start: (x, y), orig: if sp == 1 { a.s.dock_right_width } else { a.s.dock_bottom_height } };
                SetCapture(hwnd);
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if a.drag.active {
                let (x, y) = lparam_xy(lp);
                let d = if a.drag.split == 1 { a.drag.start.0 - x } else { a.drag.start.1 - y };
                let v = a.drag.orig + d * 96 / a.dpi as i32;
                if a.drag.split == 1 {
                    a.s.dock_right_width = v.clamp(120, 1200);
                } else {
                    a.s.dock_bottom_height = v.clamp(80, 900);
                }
                a.layout();
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if a.drag.active {
                a.drag.active = false;
                let _ = ReleaseCapture();
            }
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if (wp.0 & 0xffff) != 0 {
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(hwnd);
            }
            LRESULT(0)
        }
        WM_SYSCOMMAND => {
            // Keep the screen awake while a video plays (no screensaver / monitor off).
            let sc_ = (wp.0 & 0xfff0) as u32;
            if (sc_ == SC_SCREENSAVE || sc_ == SC_MONITORPOWER) && a.s.inhibit_sleep && a.st.loaded && !a.st.paused && a.st.has_video {
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_QUERYENDSESSION => LRESULT(1),
        WM_ENDSESSION => {
            // Windows shuts down or the user signs out: there will be no WM_CLOSE.
            if wp.0 != 0 {
                a.save_state();
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            a.save_state();
            // Its window is destroyed before WM_DESTROY arrives here.
            a.preview.mpv = None;
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            if let Some(w) = a.web.take() {
                w.stop();
            }
            register_media_hotkeys(hwnd, false);
            a.smtc = None;
            a.taskbar = None;
            // Stop mpv before the window it draws into goes away.
            a.mpv = None;
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn splitter_at(a: &App, x: i32, y: i32) -> u8 {
    if a.fullscreen {
        return 0;
    }
    let vr = window_rect(a.video);
    let mut tl = POINT { x: vr.left, y: vr.top };
    let mut br = POINT { x: vr.right, y: vr.bottom };
    unsafe {
        let _ = ScreenToClient(a.hwnd, &mut tl);
        let _ = ScreenToClient(a.hwnd, &mut br);
    }
    let split = a.sc(SPLIT);
    if a.right_dock_visible() && x >= br.x && x < br.x + split + 1 {
        return 1;
    }
    if a.bottom_dock_visible() && y >= br.y && y < br.y + split + 1 && x < br.x {
        return 2;
    }
    0
}

fn snap_rect(a: &App, r: &mut RECT) {
    let wa = a.work_area();
    let d = a.sc(16);
    let (w_, h) = (r.right - r.left, r.bottom - r.top);
    if (r.left - wa.left).abs() < d {
        r.left = wa.left;
    } else if (r.right - wa.right).abs() < d {
        r.left = wa.right - w_;
    }
    if (r.top - wa.top).abs() < d {
        r.top = wa.top;
    } else if (r.bottom - wa.bottom).abs() < d {
        r.top = wa.bottom - h;
    }
    r.right = r.left + w_;
    r.bottom = r.top + h;
}

// ---------------------------------------------------------------------------
// The video window: logo when idle, mouse actions, hosts mpv's own window.

unsafe extern "system" fn video_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if !has_app() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let a = app();
    match msg {
        WM_PAINT => {
            crate::bars::paint_video(a, hwnd);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PARENTNOTIFY => {
            // mpv created its window inside ours: let mouse input fall through to us.
            if (wp.0 & 0xffff) as u32 == WM_CREATE {
                let child = HWND(lp.0 as *mut _);
                a.adopt_mpv_window(child);
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if a.cursor_hidden {
                SetCursor(None);
            } else {
                SetCursor(LoadCursorW(None, IDC_ARROW).unwrap_or_default());
            }
            LRESULT(1)
        }
        WM_MOUSEMOVE => {
            let (x, y) = lparam_xy(lp);
            if (x, y) != a.last_mouse_pos {
                a.last_mouse_pos = (x, y);
                a.last_mouse_move = Instant::now();
                if a.cursor_hidden {
                    a.show_cursor(true);
                }
            }
            if let Some((sx, sy)) = a.video_drag {
                let th = GetSystemMetrics(SM_CXDRAG).max(4);
                if ((x - sx).abs() > th || (y - sy).abs() > th) && !a.fullscreen && a.s.video_click_drags_window && !IsZoomed(a.hwnd).as_bool() {
                    a.video_drag = None;
                    let _ = ReleaseCapture();
                    // Hand over to Windows' own move loop, as if the title bar was dragged.
                    let _ = SendMessageW(a.hwnd, WM_NCLBUTTONDOWN, WPARAM(HTCAPTION as usize), LPARAM(0));
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(a.hwnd);
            a.video_drag = Some(lparam_xy(lp));
            SetCapture(hwnd);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            if a.video_drag.take().is_some() {
                let cmd = a.km.by_mouse(MouseTrigger { mods: current_mods(), button: MouseButton::LeftClick });
                a.click_toggled = cmd == Some(Cmd::PlayPause) && a.st.loaded && !a.st.stopped && !a.st.eof;
                a.mouse_action(MouseButton::LeftClick);
            }
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            a.video_drag = None;
            let bound = a.km.by_mouse(MouseTrigger { mods: current_mods(), button: MouseButton::LeftDbl }).is_some();
            if std::mem::take(&mut a.click_toggled) && bound {
                // The first click of the two paused or resumed: take that back.
                a.toggle_pause();
            }
            a.mouse_action(MouseButton::LeftDbl);
            LRESULT(0)
        }
        WM_MBUTTONUP => {
            a.mouse_action(MouseButton::Middle);
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            if !a.mouse_action(MouseButton::Right) {
                crate::menus::show_context_menu(a);
            }
            LRESULT(0)
        }
        WM_XBUTTONUP => {
            let b = if (wp.0 >> 16) & 0xffff == 1 { MouseButton::X1 } else { MouseButton::X2 };
            a.mouse_action(b);
            LRESULT(1)
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            let delta = ((wp.0 >> 16) & 0xffff) as i16;
            let b = if msg == WM_MOUSEWHEEL {
                if delta > 0 {
                    MouseButton::WheelUp
                } else {
                    MouseButton::WheelDown
                }
            } else if delta > 0 {
                MouseButton::WheelRight
            } else {
                MouseButton::WheelLeft
            };
            a.mouse_action(b);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// Mouse wheel over the main window (wheel messages go to the focus window).
pub fn forward_wheel(a: &mut App, msg: u32, wp: WPARAM) {
    let delta = ((wp.0 >> 16) & 0xffff) as i16;
    let b = if msg == WM_MOUSEWHEEL {
        if delta > 0 {
            MouseButton::WheelUp
        } else {
            MouseButton::WheelDown
        }
    } else if delta > 0 {
        MouseButton::WheelRight
    } else {
        MouseButton::WheelLeft
    };
    a.mouse_action(b);
}

impl App {
    /// Disables mpv's window so clicks, the wheel and the cursor reach the video window.
    pub fn adopt_mpv_window(&mut self, child: HWND) {
        if child.is_invalid() {
            return;
        }
        self.mpv_window = child;
        unsafe {
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(child, false);
        }
    }

    /// Fallback for the WM_PARENTNOTIFY path: disable any enabled child of the video window.
    pub fn adopt_all_mpv_windows(&mut self) {
        unsafe extern "system" fn cb(h: HWND, _: LPARAM) -> BOOL {
            if windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(h).as_bool() {
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(h, false);
            }
            TRUE
        }
        unsafe {
            let _ = EnumChildWindows(self.video, Some(cb), LPARAM(0));
        }
    }
}
