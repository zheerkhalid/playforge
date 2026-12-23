//! Light and dark themes: the "Theme" setting (Follow Windows, Light, Dark),
//! one colour palette per theme for everything PlayForge paints itself, and
//! the Win32 calls that darken the native parts (title bar, menus, list and
//! tree views, scroll bars, edit boxes, buttons and dialogs).
//!
//! Dark menus use undocumented uxtheme.dll exports (by ordinal); they are
//! looked up at run time and simply skipped when Windows does not have them.

use crate::win::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use windows::core::{w, PCSTR, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::WindowsAndMessaging::*;

// ---------------------------------------------------------------------------
// The setting

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ThemePref {
    /// Follow Windows' "app mode" (Settings > Personalization > Colours).
    System,
    Light,
    Dark,
}

/// Settings value and label, as shown in Options.
pub const CHOICES: &[(&str, &str)] = &[("system", "Follow Windows"), ("light", "Light"), ("dark", "Dark")];

impl ThemePref {
    /// Reads the settings value; anything unknown means Follow Windows.
    pub fn parse(s: &str) -> ThemePref {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" => ThemePref::Light,
            "dark" => ThemePref::Dark,
            _ => ThemePref::System,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ThemePref::System => "system",
            ThemePref::Light => "light",
            ThemePref::Dark => "dark",
        }
    }

    /// True when the dark theme should be used, given whether Windows' apps
    /// currently use the light theme.
    pub fn is_dark(self, windows_apps_light: bool) -> bool {
        match self {
            ThemePref::System => !windows_apps_light,
            ThemePref::Light => false,
            ThemePref::Dark => true,
        }
    }
}

/// Interprets the AppsUseLightTheme registry value (missing = light, as Windows does).
pub fn apps_light_from(value: Option<u32>) -> bool {
    value.map(|v| v != 0).unwrap_or(true)
}

/// The theme to use: dark only when chosen (or followed from Windows) and
/// High Contrast is off. High Contrast always wins, so the user's system
/// colours are used everywhere.
pub fn resolve(pref: ThemePref, windows_apps_light: bool, high_contrast: bool) -> bool {
    !high_contrast && pref.is_dark(windows_apps_light)
}

/// Windows' High Contrast setting (HIGHCONTRASTW; defined here to avoid
/// pulling in another windows-crate feature for one struct).
#[repr(C)]
struct HighContrastW {
    cb_size: u32,
    dw_flags: u32,
    default_scheme: *mut u16,
}

const HCF_HIGHCONTRASTON: u32 = 0x1;

pub fn windows_high_contrast() -> bool {
    let mut hc = HighContrastW { cb_size: std::mem::size_of::<HighContrastW>() as u32, dw_flags: 0, default_scheme: std::ptr::null_mut() };
    let ok = unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.cb_size, Some(&mut hc as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    ok.is_ok() && hc.dw_flags & HCF_HIGHCONTRASTON != 0
}

/// Reads the setting, Windows' app mode and High Contrast, and makes the
/// result current (palette and process-wide menu mode). Returns "dark".
pub fn activate(pref: &str) -> bool {
    let hc = windows_high_contrast();
    set_high_contrast(hc);
    let dark = resolve(ThemePref::parse(pref), windows_apps_light(), hc);
    set_dark(dark);
    set_app_mode(dark);
    dark
}

/// HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize, AppsUseLightTheme.
pub fn windows_apps_light() -> bool {
    use windows::Win32::System::Registry::*;
    let mut v: u32 = 1;
    let mut size = std::mem::size_of::<u32>() as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as *mut _), Some(&mut size)) };
    apps_light_from(if r.is_ok() { Some(v) } else { None })
}

// ---------------------------------------------------------------------------
// Current theme (the UI is single-threaded; this is read while painting)

static DARK: AtomicBool = AtomicBool::new(false);
static HIGH_CONTRAST: AtomicBool = AtomicBool::new(false);

pub fn is_high_contrast() -> bool {
    HIGH_CONTRAST.load(Ordering::Relaxed)
}

pub fn set_high_contrast(on: bool) {
    HIGH_CONTRAST.store(on, Ordering::Relaxed);
}

pub fn is_dark() -> bool {
    DARK.load(Ordering::Relaxed)
}

pub fn set_dark(on: bool) {
    DARK.store(on, Ordering::Relaxed);
}

/// The palette of the theme in use (system colours in High Contrast).
pub fn palette() -> Palette {
    if is_high_contrast() {
        Palette::high_contrast()
    } else {
        Palette::for_theme(is_dark())
    }
}

// ---------------------------------------------------------------------------
// Palettes

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub const fn hex(v: u32) -> Rgb {
        Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }

    /// tiny-skia colour for a Canvas (BGRA).
    pub fn sk(self) -> tiny_skia::Color {
        c(self.0, self.1, self.2)
    }

    pub fn cr(self) -> COLORREF {
        rgb(self.0, self.1, self.2)
    }

    fn sys(idx: SYS_COLOR_INDEX) -> Rgb {
        let v = unsafe { GetSysColor(idx) };
        Rgb(v as u8, (v >> 8) as u8, (v >> 16) as u8)
    }
}

/// Every colour PlayForge paints itself, per theme.
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    pub dark: bool,
    /// Built from Windows' High Contrast system colours only.
    pub high_contrast: bool,
    // Seek bar, controls and status bar
    pub bar_bg: Rgb,
    /// Light edge of the classic 3D look (light theme), top line in dark.
    pub bar_hi: Rgb,
    /// Shadow edge / borders.
    pub bar_lo: Rgb,
    pub bar_lo2: Rgb,
    pub seek_track: Rgb,
    pub seek_border: Rgb,
    pub played_top: Rgb,
    pub played_bottom: Rgb,
    pub ab_section: Rgb,
    pub chapter_mark: Rgb,
    pub thumb: Rgb,
    pub thumb_border: Rgb,
    pub separator: Rgb,
    // Toolbar glyphs and buttons
    pub ink: Rgb,
    pub ink_checked: Rgb,
    pub ink_disabled: Rgb,
    pub wave: Rgb,
    pub mute_x: Rgb,
    /// Outline drawn around the filled glyph, in 16ths of the glyph box (rounds the corners).
    pub glyph_stroke: f32,
    /// Button corner radius at 96 DPI.
    pub btn_radius: f32,
    pub btn_checked: Rgb,
    pub btn_checked_border: Option<Rgb>,
    pub btn_hover: Rgb,
    pub btn_hover_border: Option<Rgb>,
    /// While the mouse button is down on an unchecked button.
    pub btn_pressed: Rgb,
    // Volume wedge
    pub vol_bg: Rgb,
    pub vol_fill: Rgb,
    pub vol_boost: Rgb,
    pub vol_muted: Rgb,
    pub vol_outline: Rgb,
    // Text and surfaces
    pub status_bg: Rgb,
    pub text: Rgb,
    pub text_dim: Rgb,
    /// Dialogs, panels and the gaps between them.
    pub window_bg: Rgb,
    pub caption_bg: Rgb,
    pub list_bg: Rgb,
    pub edit_bg: Rgb,
    pub conflict: Rgb,
    pub tip_bg: Rgb,
    pub tip_text: Rgb,
    // Menu bar (dark only; the light theme leaves it to Windows)
    pub menu_bar: Rgb,
    pub menu_hot: Rgb,
    pub menu_text: Rgb,
    pub menu_disabled: Rgb,
}

impl Palette {
    pub fn for_theme(dark: bool) -> Palette {
        if dark {
            Palette::dark()
        } else {
            Palette::light()
        }
    }

    /// Style A "Soft rounded": the classic look with rounded glyphs.
    pub fn light() -> Palette {
        let face = Rgb::sys(COLOR_BTNFACE);
        let shadow = Rgb::sys(COLOR_BTNSHADOW);
        Palette {
            dark: false,
            high_contrast: false,
            bar_bg: face,
            bar_hi: Rgb::sys(COLOR_BTNHIGHLIGHT),
            bar_lo: shadow,
            bar_lo2: Rgb::sys(COLOR_3DDKSHADOW),
            seek_track: Rgb::hex(0xfafafa),
            seek_border: shadow,
            played_top: Rgb::hex(0x6aa8f0),
            played_bottom: Rgb::hex(0x1f5fc8),
            ab_section: Rgb::hex(0xffd88a),
            chapter_mark: Rgb::hex(0x404040),
            thumb: face,
            thumb_border: shadow,
            separator: shadow,
            ink: Rgb::hex(0x262a31),
            ink_checked: Rgb::hex(0x1f5fc8),
            ink_disabled: Rgb::sys(COLOR_GRAYTEXT),
            wave: Rgb::hex(0x262a31),
            mute_x: Rgb::hex(0xc02020),
            glyph_stroke: 1.6,
            btn_radius: 4.0,
            btn_checked: Rgb::hex(0xd6e4f7),
            btn_checked_border: Some(Rgb::hex(0x9fb7da)),
            btn_hover: Rgb::hex(0xe8f0fb),
            btn_hover_border: Some(Rgb::hex(0xc3d4ec)),
            btn_pressed: Rgb::hex(0xd6e4f7),
            vol_bg: Rgb::hex(0xffffff),
            vol_fill: Rgb::hex(0x2a6fdb),
            vol_boost: Rgb::hex(0xf59e0b),
            vol_muted: Rgb::hex(0xa0a0a0),
            vol_outline: shadow,
            status_bg: face,
            text: Rgb::hex(0x101010),
            text_dim: Rgb::hex(0x505050),
            window_bg: face,
            caption_bg: face,
            list_bg: Rgb::sys(COLOR_WINDOW),
            edit_bg: Rgb::sys(COLOR_WINDOW),
            conflict: Rgb::hex(0xc01010),
            tip_bg: Rgb::hex(0xffffe8),
            tip_text: Rgb::hex(0x000000),
            menu_bar: face,
            menu_hot: Rgb::hex(0xd6e4f7),
            menu_text: Rgb::sys(COLOR_MENUTEXT),
            menu_disabled: Rgb::sys(COLOR_GRAYTEXT),
        }
    }

    /// High Contrast: nothing but the user's system colours, so every surface
    /// and glyph keeps the contrast the user chose.
    pub fn high_contrast() -> Palette {
        let face = Rgb::sys(COLOR_BTNFACE);
        let fg = Rgb::sys(COLOR_BTNTEXT);
        let window = Rgb::sys(COLOR_WINDOW);
        let hi = Rgb::sys(COLOR_HIGHLIGHT);
        let hi_text = Rgb::sys(COLOR_HIGHLIGHTTEXT);
        let gray = Rgb::sys(COLOR_GRAYTEXT);
        let hot = Rgb::sys(COLOR_HOTLIGHT);
        Palette {
            dark: false,
            high_contrast: true,
            bar_bg: face,
            bar_hi: fg,
            bar_lo: fg,
            bar_lo2: fg,
            seek_track: window,
            seek_border: fg,
            played_top: hi,
            played_bottom: hi,
            ab_section: hot,
            chapter_mark: fg,
            thumb: face,
            thumb_border: fg,
            separator: fg,
            ink: fg,
            ink_checked: hi_text,
            ink_disabled: gray,
            wave: fg,
            mute_x: fg,
            glyph_stroke: 1.6,
            btn_radius: 4.0,
            btn_checked: hi,
            btn_checked_border: Some(fg),
            btn_hover: face,
            btn_hover_border: Some(hi),
            btn_pressed: face,
            vol_bg: window,
            vol_fill: hi,
            vol_boost: hot,
            vol_muted: gray,
            vol_outline: fg,
            status_bg: face,
            text: fg,
            text_dim: fg,
            window_bg: face,
            caption_bg: face,
            list_bg: window,
            edit_bg: window,
            conflict: hot,
            tip_bg: Rgb::sys(COLOR_INFOBK),
            tip_text: Rgb::sys(COLOR_INFOTEXT),
            menu_bar: Rgb::sys(COLOR_MENU),
            menu_hot: hi,
            menu_text: Rgb::sys(COLOR_MENUTEXT),
            menu_disabled: gray,
        }
    }

    /// Style F "Dark bar": charcoal surfaces, white glyphs, white checked buttons.
    pub fn dark() -> Palette {
        Palette {
            dark: true,
            high_contrast: false,
            bar_bg: Rgb::hex(0x2a2f37),
            bar_hi: Rgb::hex(0x3a404a),
            bar_lo: Rgb::hex(0x4b5260),
            bar_lo2: Rgb::hex(0x15181c),
            seek_track: Rgb::hex(0x3a404a),
            seek_border: Rgb::hex(0x4b5260),
            played_top: Rgb::hex(0x6aa8f0),
            played_bottom: Rgb::hex(0x1f5fc8),
            ab_section: Rgb::hex(0xa16207),
            chapter_mark: Rgb::hex(0x9aa3af),
            thumb: Rgb::hex(0xe5e7eb),
            thumb_border: Rgb::hex(0x6b7280),
            separator: Rgb::hex(0x4b5260),
            ink: Rgb::hex(0xffffff),
            ink_checked: Rgb::hex(0x0f172a),
            ink_disabled: Rgb::hex(0x6b7280),
            wave: Rgb::hex(0xe5e7eb),
            mute_x: Rgb::hex(0xdc2626),
            glyph_stroke: 1.2,
            btn_radius: 8.0,
            btn_checked: Rgb::hex(0xffffff),
            btn_checked_border: None,
            btn_hover: Rgb::hex(0x353b45),
            btn_hover_border: None,
            btn_pressed: Rgb::hex(0x444b57),
            vol_bg: Rgb::hex(0x3a404a),
            vol_fill: Rgb::hex(0x60a5fa),
            vol_boost: Rgb::hex(0xf59e0b),
            vol_muted: Rgb::hex(0x6b7280),
            vol_outline: Rgb::hex(0x4b5260),
            status_bg: Rgb::hex(0x2a2f37),
            text: Rgb::hex(0xe5e7eb),
            text_dim: Rgb::hex(0x9aa3af),
            window_bg: Rgb::hex(0x202329),
            caption_bg: Rgb::hex(0x2a2f37),
            list_bg: Rgb::hex(0x1b1e23),
            edit_bg: Rgb::hex(0x2b3038),
            conflict: Rgb::hex(0xf87171),
            tip_bg: Rgb::hex(0x2a2f37),
            tip_text: Rgb::hex(0xe5e7eb),
            menu_bar: Rgb::hex(0x2a2f37),
            menu_hot: Rgb::hex(0x3a404a),
            menu_text: Rgb::hex(0xe5e7eb),
            menu_disabled: Rgb::hex(0x6b7280),
        }
    }
}

/// A solid brush for a colour, created once and kept for the whole run.
pub fn brush(col: Rgb) -> HBRUSH {
    static BRUSHES: Mutex<Vec<(Rgb, isize)>> = Mutex::new(Vec::new());
    let mut v = BRUSHES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, h)) = v.iter().find(|(k, _)| *k == col) {
        return HBRUSH(*h as *mut _);
    }
    let h = unsafe { CreateSolidBrush(col.cr()) };
    v.push((col, h.0 as isize));
    h
}

// ---------------------------------------------------------------------------
// uxtheme.dll (undocumented, by ordinal) and DWM

/// What GetProcAddress hands back (FARPROC).
type Farproc = unsafe extern "system" fn() -> isize;
/// uxtheme 135 (build 18362+): PreferredAppMode SetPreferredAppMode(PreferredAppMode).
type SetPreferredAppModeFn = unsafe extern "system" fn(i32) -> i32;
/// uxtheme 133: bool AllowDarkModeForWindow(HWND, bool) (C++ bool: one byte).
type AllowDarkModeForWindowFn = unsafe extern "system" fn(HWND, u8) -> u8;
/// uxtheme 136 FlushMenuThemes() and 104 RefreshImmersiveColorPolicyState().
type VoidFn = unsafe extern "system" fn();

struct UxTheme {
    /// 135: SetPreferredAppMode(mode) on Windows 10 1903 and later.
    set_preferred_app_mode: Option<SetPreferredAppModeFn>,
    /// 133: AllowDarkModeForWindow(hwnd, allow).
    allow_dark_for_window: Option<AllowDarkModeForWindowFn>,
    /// 136: FlushMenuThemes().
    flush_menu_themes: Option<VoidFn>,
    /// 104: RefreshImmersiveColorPolicyState().
    refresh_policy: Option<VoidFn>,
}

fn windows_build() -> u32 {
    use windows::Win32::System::Registry::*;
    let mut buf = [0u16; 32];
    let mut size = (buf.len() * 2) as u32;
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"), w!("CurrentBuildNumber"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size)) };
    if r.is_err() {
        return 0;
    }
    from_wide(&buf).trim().parse().unwrap_or(0)
}

fn ux() -> &'static UxTheme {
    static UX: OnceLock<UxTheme> = OnceLock::new();
    UX.get_or_init(|| {
        use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
        let none = UxTheme { set_preferred_app_mode: None, allow_dark_for_window: None, flush_menu_themes: None, refresh_policy: None };
        // Ordinal 135 means SetPreferredAppMode only from build 18362 (1903).
        if windows_build() < 18362 {
            return none;
        }
        unsafe {
            let Ok(h) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return none };
            let ord = |n: usize| GetProcAddress(h, PCSTR(n as *const u8));
            UxTheme {
                set_preferred_app_mode: ord(135).map(|f| std::mem::transmute::<Farproc, SetPreferredAppModeFn>(f)),
                allow_dark_for_window: ord(133).map(|f| std::mem::transmute::<Farproc, AllowDarkModeForWindowFn>(f)),
                flush_menu_themes: ord(136).map(|f| std::mem::transmute::<Farproc, VoidFn>(f)),
                refresh_policy: ord(104).map(|f| std::mem::transmute::<Farproc, VoidFn>(f)),
            }
        }
    })
}

/// Process-wide: makes popup menus (and other immersive parts) dark or light.
pub fn set_app_mode(dark: bool) {
    let u = ux();
    unsafe {
        if let Some(f) = u.set_preferred_app_mode {
            // 0 = Default, 2 = ForceDark, 3 = ForceLight. In High Contrast
            // Windows draws menus in the user's colours: leave them alone.
            f(app_mode(dark, is_high_contrast()));
        }
        if let Some(f) = u.refresh_policy {
            f();
        }
        if let Some(f) = u.flush_menu_themes {
            f();
        }
    }
}

/// The PreferredAppMode value for SetPreferredAppMode.
fn app_mode(dark: bool, high_contrast: bool) -> i32 {
    if high_contrast {
        0
    } else if dark {
        2
    } else {
        3
    }
}

/// Re-reads Windows' colour policy (after WM_SETTINGCHANGE "ImmersiveColorSet").
pub fn refresh_policy() {
    if let Some(f) = ux().refresh_policy {
        unsafe { f() };
    }
}

fn allow_dark(hwnd: HWND, dark: bool) {
    if let Some(f) = ux().allow_dark_for_window {
        unsafe {
            f(hwnd, dark as u8);
        }
    }
}

/// Dark or light title bar for a top-level window.
pub fn title_bar(hwnd: HWND, dark: bool) {
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
    allow_dark(hwnd, dark);
    let v = BOOL::from(dark);
    unsafe {
        // DWMWA_USE_IMMERSIVE_DARK_MODE is 20 (19 on builds before 20H1).
        if DwmSetWindowAttribute(hwnd, DWMWINDOWATTRIBUTE(20), &v as *const BOOL as *const _, 4).is_err() {
            let _ = DwmSetWindowAttribute(hwnd, DWMWINDOWATTRIBUTE(19), &v as *const BOOL as *const _, 4);
        }
    }
}

fn set_theme(hwnd: HWND, name: Option<PCWSTR>) {
    unsafe {
        let _ = SetWindowTheme(hwnd, name.unwrap_or(PCWSTR::null()), PCWSTR::null());
    }
}

fn class_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

// ---------------------------------------------------------------------------
// Native controls

/// Colours a list view (and its header, scroll bars and tooltip) for the theme.
pub fn list_view(list: HWND, dark: bool) {
    let p = Palette::for_theme(dark);
    unsafe {
        let header = HWND(SendMessageW(list, LVM_GETHEADER, WPARAM(0), LPARAM(0)).0 as *mut _);
        let tips = HWND(SendMessageW(list, LVM_GETTOOLTIPS, WPARAM(0), LPARAM(0)).0 as *mut _);
        allow_dark(list, dark);
        set_theme(list, Some(if dark { w!("DarkMode_Explorer") } else { w!("Explorer") }));
        if !header.is_invalid() {
            allow_dark(header, dark);
            set_theme(header, if dark { Some(w!("DarkMode_ItemsView")) } else { None });
        }
        if !tips.is_invalid() {
            allow_dark(tips, dark);
            set_theme(tips, if dark { Some(w!("DarkMode_Explorer")) } else { None });
        }
        let (bg, fg) = if dark { (p.list_bg.cr(), p.text.cr()) } else { (Rgb::sys(COLOR_WINDOW).cr(), Rgb::sys(COLOR_WINDOWTEXT).cr()) };
        SendMessageW(list, LVM_SETBKCOLOR, WPARAM(0), LPARAM(bg.0 as isize));
        SendMessageW(list, LVM_SETTEXTBKCOLOR, WPARAM(0), LPARAM(bg.0 as isize));
        SendMessageW(list, LVM_SETTEXTCOLOR, WPARAM(0), LPARAM(fg.0 as isize));
        // The header's text colour is not part of its dark theme: set it while it draws.
        let _ = windows::Win32::UI::Shell::SetWindowSubclass(list, Some(list_subclass), 0x5046, 0);
        let _ = InvalidateRect(list, None, true);
        if !header.is_invalid() {
            let _ = InvalidateRect(header, None, true);
        }
    }
}

unsafe extern "system" fn list_subclass(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    if msg == WM_NOTIFY && is_dark() {
        let hdr = &*(lp.0 as *const NMHDR);
        let header = HWND(SendMessageW(hwnd, LVM_GETHEADER, WPARAM(0), LPARAM(0)).0 as *mut _);
        if hdr.hwndFrom == header && hdr.code == NM_CUSTOMDRAW {
            let cd = &*(lp.0 as *const NMCUSTOMDRAW);
            if cd.dwDrawStage == CDDS_PREPAINT {
                return LRESULT(CDRF_NOTIFYITEMDRAW as isize);
            }
            if cd.dwDrawStage == CDDS_ITEMPREPAINT {
                SetTextColor(cd.hdc, palette().text.cr());
                return LRESULT(CDRF_DODEFAULT as isize);
            }
        }
    }
    windows::Win32::UI::Shell::DefSubclassProc(hwnd, msg, wp, lp)
}

fn tree_view(tree: HWND, dark: bool) {
    let p = Palette::for_theme(dark);
    unsafe {
        allow_dark(tree, dark);
        set_theme(tree, Some(if dark { w!("DarkMode_Explorer") } else { w!("Explorer") }));
        let (bg, fg) = if dark { (p.list_bg.cr().0 as isize, p.text.cr().0 as isize) } else { (-1, -1) };
        SendMessageW(tree, TVM_SETBKCOLOR, WPARAM(0), LPARAM(bg));
        SendMessageW(tree, TVM_SETTEXTCOLOR, WPARAM(0), LPARAM(fg));
        let tips = HWND(SendMessageW(tree, TVM_GETTOOLTIPS, WPARAM(0), LPARAM(0)).0 as *mut _);
        if !tips.is_invalid() {
            allow_dark(tips, dark);
            set_theme(tips, if dark { Some(w!("DarkMode_Explorer")) } else { None });
        }
    }
}

/// Themes one control by its class. Unknown classes (such as mpv's window) are left alone.
pub fn control(hwnd: HWND, dark: bool) {
    let class = class_of(hwnd).to_ascii_lowercase();
    match class.as_str() {
        "syslistview32" => list_view(hwnd, dark),
        "systreeview32" => tree_view(hwnd, dark),
        "button" => {
            let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32 & 0x0f;
            allow_dark(hwnd, dark);
            match style {
                // Push buttons: Windows has a dark version.
                0 | 1 => set_theme(hwnd, if dark { Some(w!("DarkMode_Explorer")) } else { None }),
                // Check boxes, radio buttons, group boxes: without a sub-app theme
                // their text follows WM_CTLCOLORSTATIC (light on dark).
                _ => set_theme(hwnd, if dark { Some(w!("")) } else { None }),
            }
        }
        "edit" | "combobox" => {
            allow_dark(hwnd, dark);
            set_theme(hwnd, if dark { Some(w!("DarkMode_CFD")) } else { None });
        }
        "playforgeoptview" | "scrollbar" => {
            allow_dark(hwnd, dark);
            set_theme(hwnd, if dark { Some(w!("DarkMode_Explorer")) } else { None });
        }
        _ => return,
    }
    unsafe {
        SendMessageW(hwnd, WM_THEMECHANGED, WPARAM(0), LPARAM(0));
    }
}

/// Themes every descendant control of `parent`.
pub fn controls(parent: HWND, dark: bool) {
    unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> BOOL {
        control(h, lp.0 != 0);
        TRUE
    }
    unsafe {
        let _ = EnumChildWindows(parent, Some(cb), LPARAM(dark as isize));
    }
}

/// Themes a dialog or other top-level window of ours and everything in it.
pub fn window(hwnd: HWND, dark: bool) {
    title_bar(hwnd, dark);
    controls(hwnd, dark);
    unsafe {
        let _ = RedrawWindow(hwnd, None, None, RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN);
    }
}

/// Every visible top-level window of this thread except `skip` (open dialogs).
pub fn thread_windows() -> Vec<HWND> {
    use windows::Win32::System::Threading::GetCurrentThreadId;
    unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> BOOL {
        let v = &mut *(lp.0 as *mut Vec<HWND>);
        if IsWindowVisible(h).as_bool() {
            v.push(h);
        }
        TRUE
    }
    let mut v: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumThreadWindows(GetCurrentThreadId(), Some(cb), LPARAM(&mut v as *mut _ as isize));
    }
    v
}

/// WM_CTLCOLOR* in the dark theme: light text on dark surfaces. None in the
/// light theme (keep the caller's usual handling).
pub fn ctl_color(msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if !is_dark() {
        return None;
    }
    let p = Palette::dark();
    let hdc = HDC(wp.0 as *mut _);
    let ctl = HWND(lp.0 as *mut _);
    let bg = match msg {
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => p.edit_bg,
        // Read-only edit boxes ask with WM_CTLCOLORSTATIC.
        WM_CTLCOLORSTATIC if class_of(ctl).eq_ignore_ascii_case("edit") => p.edit_bg,
        _ => p.window_bg,
    };
    unsafe {
        SetTextColor(hdc, p.text.cr());
        SetBkColor(hdc, bg.cr());
    }
    Some(LRESULT(brush(bg).0 as isize))
}

/// NM_CUSTOMDRAW of check boxes and radio buttons in the dark theme. Windows draws
/// their labels black whatever WM_CTLCOLORSTATIC says, so they are drawn here.
pub fn check_box_draw(hdr: &NMHDR, lp: LPARAM) -> Option<isize> {
    if !is_dark() || hdr.code != NM_CUSTOMDRAW || !class_of(hdr.hwndFrom).eq_ignore_ascii_case("button") {
        return None;
    }
    let hwnd = hdr.hwndFrom;
    let part = match unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32 & 0x0f {
        2 | 3 | 5 | 6 => BP_CHECKBOX,
        4 | 9 => BP_RADIOBUTTON,
        _ => return None,
    };
    let cd = unsafe { &*(lp.0 as *const NMCUSTOMDRAW) };
    if cd.dwDrawStage != CDDS_PREPAINT {
        return None;
    }
    let p = palette();
    let has = |f: NMCUSTOMDRAW_DRAW_STATE_FLAGS| cd.uItemState.0 & f.0 != 0;
    let mut r = client_rect(hwnd);
    unsafe {
        FillRect(cd.hdc, &r, brush(p.window_bg));
        let mut theme = OpenThemeData(hwnd, w!("DarkMode_Explorer::Button"));
        if theme.is_invalid() {
            theme = OpenThemeData(hwnd, w!("Button"));
        }
        if theme.is_invalid() {
            return None;
        }
        // Normal, hot, pressed, disabled; the same four again when checked.
        let look = if has(CDIS_DISABLED) {
            4
        } else if has(CDIS_SELECTED) {
            3
        } else if has(CDIS_HOT) {
            2
        } else {
            1
        };
        let checked = SendMessageW(hwnd, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 == 1;
        let state = look + if checked { 4 } else { 0 };
        let size = GetThemePartSize(theme, cd.hdc, part.0, state, None, TS_DRAW).unwrap_or(SIZE { cx: 13, cy: 13 });
        let top = (r.bottom - size.cy) / 2;
        let glyph = RECT { left: 0, top, right: size.cx, bottom: top + size.cy };
        let _ = DrawThemeBackground(theme, cd.hdc, part.0, state, &glyph, None);
        let _ = CloseThemeData(theme);
        let font = SendMessageW(hwnd, WM_GETFONT, WPARAM(0), LPARAM(0)).0;
        let old = SelectObject(cd.hdc, HGDIOBJ(font as *mut _));
        SetBkMode(cd.hdc, TRANSPARENT);
        SetTextColor(cd.hdc, if has(CDIS_DISABLED) { p.text_dim.cr() } else { p.text.cr() });
        r.left = size.cx + size.cx / 4;
        let mut text = wide(&get_text(hwnd));
        text.pop();
        let mut need = r;
        DrawTextW(cd.hdc, &mut text, &mut need, DT_SINGLELINE | DT_VCENTER | DT_CALCRECT);
        DrawTextW(cd.hdc, &mut text, &mut r, DT_SINGLELINE | DT_VCENTER);
        if has(CDIS_FOCUS) && SendMessageW(hwnd, WM_QUERYUISTATE, WPARAM(0), LPARAM(0)).0 & 1 == 0 {
            let mid = r.bottom / 2;
            let half = (need.bottom - need.top) / 2 + 1;
            let _ = DrawFocusRect(cd.hdc, &RECT { left: r.left - 1, top: mid - half, right: need.right + 1, bottom: mid + half });
        }
        SelectObject(cd.hdc, old);
    }
    Some(CDRF_SKIPDEFAULT as isize)
}

pub fn is_ctl_color(msg: u32) -> bool {
    matches!(msg, WM_CTLCOLORDLG | WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORSCROLLBAR)
}

/// Fills a window's client area with the theme's window background (WM_ERASEBKGND).
pub fn erase(hwnd: HWND, wp: WPARAM) -> LRESULT {
    let hdc = HDC(wp.0 as *mut _);
    let r = client_rect(hwnd);
    unsafe {
        FillRect(hdc, &r, brush(palette().window_bg));
    }
    LRESULT(1)
}

// ---------------------------------------------------------------------------
// Dark menu bar. Windows draws the menu bar itself even in dark mode, so the
// (undocumented) UAH messages are answered: they ask the window to paint the
// bar background and each item.

pub const WM_UAHDRAWMENU: u32 = 0x0091;
pub const WM_UAHDRAWMENUITEM: u32 = 0x0092;

#[repr(C)]
struct UahMenu {
    hmenu: HMENU,
    hdc: HDC,
    flags: u32,
}

#[repr(C)]
struct UahMenuItemMetrics {
    sizes: [u32; 8],
}

#[repr(C)]
struct UahMenuPopupMetrics {
    cx: [u32; 4],
    flags: u32,
}

#[repr(C)]
struct UahMenuItem {
    position: i32,
    metrics: UahMenuItemMetrics,
    popup: UahMenuPopupMetrics,
}

#[repr(C)]
struct UahDrawMenuItem {
    dis: DRAWITEMSTRUCT,
    um: UahMenu,
    umi: UahMenuItem,
}

fn menubar_rect(hwnd: HWND) -> Option<RECT> {
    let mut mbi = MENUBARINFO { cbSize: std::mem::size_of::<MENUBARINFO>() as u32, ..Default::default() };
    unsafe {
        GetMenuBarInfo(hwnd, OBJID_MENU, 0, &mut mbi).ok()?;
    }
    let wr = window_rect(hwnd);
    let mut r = mbi.rcBar;
    r.left -= wr.left;
    r.right -= wr.left;
    r.top -= wr.top;
    r.bottom -= wr.top;
    Some(r)
}

/// Covers the light line Windows draws between the menu bar and the client area.
fn menubar_line(hwnd: HWND) {
    unsafe {
        if GetMenu(hwnd).is_invalid() {
            return;
        }
        let mut cr = client_rect(hwnd);
        let mut pts = [POINT { x: cr.left, y: cr.top }, POINT { x: cr.right, y: cr.bottom }];
        MapWindowPoints(hwnd, None, &mut pts);
        let wr = window_rect(hwnd);
        cr = RECT { left: pts[0].x - wr.left, top: pts[0].y - wr.top - 1, right: pts[1].x - wr.left, bottom: pts[0].y - wr.top };
        let hdc = GetWindowDC(hwnd);
        FillRect(hdc, &cr, brush(palette().menu_bar));
        ReleaseDC(hwnd, hdc);
    }
}

/// Handles the menu bar messages of a window with a menu in the dark theme.
pub fn menubar_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if !is_dark() {
        return None;
    }
    let p = Palette::dark();
    match msg {
        WM_UAHDRAWMENU => {
            let um = unsafe { &*(lp.0 as *const UahMenu) };
            if let Some(r) = menubar_rect(hwnd) {
                unsafe {
                    FillRect(um.hdc, &r, brush(p.menu_bar));
                }
            }
            Some(LRESULT(1))
        }
        WM_UAHDRAWMENUITEM => {
            let d = unsafe { &*(lp.0 as *const UahDrawMenuItem) };
            let mut buf = [0u16; 256];
            let mut mii = MENUITEMINFOW { cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_STRING, dwTypeData: windows::core::PWSTR(buf.as_mut_ptr()), cch: 255, ..Default::default() };
            unsafe {
                let _ = GetMenuItemInfoW(d.um.hmenu, d.umi.position as u32, true, &mut mii);
            }
            let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
            let state = d.dis.itemState.0;
            let hot = state & (ODS_HOTLIGHT.0 | ODS_SELECTED.0) != 0;
            let disabled = state & (ODS_GRAYED.0 | ODS_DISABLED.0) != 0;
            // The window is not active: dimmed, but still easy to read.
            let inactive = state & ODS_INACTIVE.0 != 0;
            let bg = if hot { p.menu_hot } else { p.menu_bar };
            let fg = if disabled {
                p.menu_disabled
            } else if inactive {
                p.text_dim
            } else {
                p.menu_text
            };
            let mut flags = DT_CENTER | DT_SINGLELINE | DT_VCENTER;
            if state & ODS_NOACCEL.0 != 0 {
                flags |= DT_HIDEPREFIX;
            }
            let mut r = d.dis.rcItem;
            unsafe {
                FillRect(d.um.hdc, &r, brush(bg));
                SetBkMode(d.um.hdc, TRANSPARENT);
                SetTextColor(d.um.hdc, fg.cr());
                DrawTextW(d.um.hdc, &mut buf[..n], &mut r, flags);
            }
            Some(LRESULT(1))
        }
        WM_NCPAINT | WM_NCACTIVATE => {
            let r = unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
            menubar_line(hwnd);
            Some(r)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_names() {
        assert_eq!(ThemePref::parse("dark"), ThemePref::Dark);
        assert_eq!(ThemePref::parse(" Light "), ThemePref::Light);
        assert_eq!(ThemePref::parse("system"), ThemePref::System);
        assert_eq!(ThemePref::parse(""), ThemePref::System);
        assert_eq!(ThemePref::parse("purple"), ThemePref::System);
        for p in [ThemePref::System, ThemePref::Light, ThemePref::Dark] {
            assert_eq!(ThemePref::parse(p.as_str()), p);
            assert!(CHOICES.iter().any(|(v, _)| *v == p.as_str()));
        }
    }

    #[test]
    fn follow_windows_resolution() {
        // Explicit choices ignore Windows.
        for light in [true, false] {
            assert!(!ThemePref::Light.is_dark(light));
            assert!(ThemePref::Dark.is_dark(light));
        }
        // Follow Windows: AppsUseLightTheme = 0 means dark; missing means light.
        assert!(ThemePref::System.is_dark(apps_light_from(Some(0))));
        assert!(!ThemePref::System.is_dark(apps_light_from(Some(1))));
        assert!(!ThemePref::System.is_dark(apps_light_from(None)));
        // Reading the real value works (whatever it is).
        let _ = windows_apps_light();
    }

    #[test]
    fn palette_selection() {
        let l = Palette::for_theme(false);
        let d = Palette::for_theme(true);
        assert!(!l.dark && d.dark);
        // Style A: rounded dark-ink glyphs, blue checked state with an inset border.
        assert_eq!(l.ink, Rgb::hex(0x262a31));
        assert_eq!(l.ink_checked, Rgb::hex(0x1f5fc8));
        assert_eq!(l.btn_checked, Rgb::hex(0xd6e4f7));
        assert_eq!(l.btn_checked_border, Some(Rgb::hex(0x9fb7da)));
        assert_eq!(l.glyph_stroke, 1.6);
        // Style F: charcoal bar, white glyphs, white checked square with a dark glyph.
        assert_eq!(d.bar_bg, Rgb::hex(0x2a2f37));
        assert_eq!(d.seek_track, Rgb::hex(0x3a404a));
        assert_eq!(d.seek_border, Rgb::hex(0x4b5260));
        assert_eq!(d.separator, Rgb::hex(0x4b5260));
        assert_eq!(d.ink, Rgb::hex(0xffffff));
        assert_eq!(d.wave, Rgb::hex(0xe5e7eb));
        assert_eq!(d.btn_checked, Rgb::hex(0xffffff));
        assert_eq!(d.ink_checked, Rgb::hex(0x0f172a));
        assert_eq!(d.btn_hover, Rgb::hex(0x353b45));
        assert_eq!(d.ink_disabled, Rgb::hex(0x6b7280));
        assert_eq!((d.vol_bg, d.vol_fill, d.vol_outline), (Rgb::hex(0x3a404a), Rgb::hex(0x60a5fa), Rgb::hex(0x4b5260)));
        assert_eq!((d.text, d.text_dim), (Rgb::hex(0xe5e7eb), Rgb::hex(0x9aa3af)));
        assert_eq!(d.btn_radius, 8.0);
        assert_eq!(d.glyph_stroke, 1.2);
        // The played part keeps the blue gradient in both.
        assert_eq!((l.played_top, l.played_bottom), (d.played_top, d.played_bottom));
        // The global switch picks the palette.
        set_dark(true);
        assert!(palette().dark);
        set_dark(false);
        assert!(!palette().dark);
        // High Contrast overrides both (kept in this test: the switches are global).
        set_high_contrast(true);
        for dark in [false, true] {
            set_dark(dark);
            let p = palette();
            assert!(p.high_contrast && !p.dark);
        }
        set_high_contrast(false);
        set_dark(false);
        assert!(!palette().high_contrast);
    }

    #[test]
    fn high_contrast_wins() {
        for pref in [ThemePref::System, ThemePref::Light, ThemePref::Dark] {
            for light in [true, false] {
                assert!(!resolve(pref, light, true), "{pref:?} must not be dark in High Contrast");
                assert_eq!(resolve(pref, light, false), pref.is_dark(light));
            }
        }
        // Menus are left to Windows in High Contrast, forced otherwise.
        assert_eq!(app_mode(true, true), 0);
        assert_eq!(app_mode(false, true), 0);
        assert_eq!(app_mode(true, false), 2);
        assert_eq!(app_mode(false, false), 3);
        // Reading the real setting works (whatever it is).
        let _ = windows_high_contrast();
        assert_eq!(std::mem::size_of::<HighContrastW>(), 16);
    }

    #[test]
    fn high_contrast_palette_is_system_colours() {
        let p = Palette::high_contrast();
        let sys = Rgb::sys;
        assert!(p.high_contrast && !p.dark);
        // Surfaces and text.
        for (got, want) in [(p.bar_bg, COLOR_BTNFACE), (p.status_bg, COLOR_BTNFACE), (p.window_bg, COLOR_BTNFACE), (p.caption_bg, COLOR_BTNFACE), (p.text, COLOR_BTNTEXT), (p.text_dim, COLOR_BTNTEXT), (p.list_bg, COLOR_WINDOW), (p.edit_bg, COLOR_WINDOW), (p.tip_bg, COLOR_INFOBK), (p.tip_text, COLOR_INFOTEXT)] {
            assert_eq!(got, sys(want));
        }
        // Glyphs: button text on the face, highlight text on the checked (highlight) face.
        assert_eq!(p.ink, sys(COLOR_BTNTEXT));
        assert_eq!(p.ink_disabled, sys(COLOR_GRAYTEXT));
        assert_eq!((p.btn_checked, p.ink_checked), (sys(COLOR_HIGHLIGHT), sys(COLOR_HIGHLIGHTTEXT)));
        let (face, ink) = crate::bars::button_style(&p, true, false, false, true);
        assert_eq!(face.map(|f| f.0), Some(sys(COLOR_BTNFACE)), "hover keeps the face, marks it with a border");
        assert_eq!(ink.fill, sys(COLOR_BTNTEXT));
        let (face, ink) = crate::bars::button_style(&p, true, false, true, false);
        assert_eq!(face.map(|f| f.0), Some(sys(COLOR_BTNFACE)));
        assert_eq!(ink.fill, sys(COLOR_BTNTEXT));
        // Seek bar and volume.
        assert_eq!((p.seek_track, p.played_top, p.played_bottom), (sys(COLOR_WINDOW), sys(COLOR_HIGHLIGHT), sys(COLOR_HIGHLIGHT)));
        assert_eq!((p.vol_bg, p.vol_fill), (sys(COLOR_WINDOW), sys(COLOR_HIGHLIGHT)));
    }

    #[test]
    fn rgb_conversions() {
        let r = Rgb::hex(0x123456);
        assert_eq!(r, Rgb(0x12, 0x34, 0x56));
        assert_eq!(r.cr().0, 0x563412);
    }

    #[test]
    fn uah_layout() {
        // Matches the x64 layout Windows uses for WM_UAHDRAWMENUITEM.
        assert_eq!(std::mem::size_of::<UahMenu>(), 24);
        assert_eq!(std::mem::size_of::<UahMenuItem>(), 56);
        assert_eq!(std::mem::offset_of!(UahDrawMenuItem, um), std::mem::size_of::<DRAWITEMSTRUCT>());
    }
}
