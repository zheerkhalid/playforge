//! Small Win32 helpers: wide strings, DPI, fonts, child controls, a DIB canvas
//! (tiny-skia + GDI text, double-buffered), in-memory dialogs and common dialogs.

#![allow(clippy::too_many_arguments)]

use std::path::PathBuf;
use tiny_skia::{Color, Pixmap, PixmapMut};
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub fn hinstance() -> HINSTANCE {
    unsafe { GetModuleHandleW(None).map(|h| HINSTANCE(h.0)).unwrap_or_default() }
}

pub fn dpi_of(hwnd: HWND) -> u32 {
    let d = unsafe { GetDpiForWindow(hwnd) };
    if d == 0 {
        96
    } else {
        d
    }
}

/// Scales a 96-DPI length to `dpi`.
pub fn sc(v: i32, dpi: u32) -> i32 {
    (v as i64 * dpi as i64 / 96) as i32
}

pub fn make_font(face: &str, pt: f32, bold: bool, dpi: u32) -> HFONT {
    let h = -((pt * dpi as f32 / 72.0).round() as i32);
    let f = wide(face);
    unsafe {
        CreateFontW(
            h,
            0,
            0,
            0,
            if bold { 700 } else { 400 },
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            CLEARTYPE_QUALITY.0 as u32,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            PCWSTR(f.as_ptr()),
        )
    }
}

pub fn set_font(hwnd: HWND, font: HFONT) {
    unsafe {
        SendMessageW(hwnd, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
    }
}

pub fn get_text(hwnd: HWND) -> String {
    unsafe {
        let n = GetWindowTextLengthW(hwnd);
        let mut buf = vec![0u16; n as usize + 2];
        GetWindowTextW(hwnd, &mut buf);
        from_wide(&buf)
    }
}

pub fn set_text(hwnd: HWND, s: &str) {
    let w = wide(s);
    unsafe {
        let _ = SetWindowTextW(hwnd, PCWSTR(w.as_ptr()));
    }
}

/// Creates a child control (class like "BUTTON", "EDIT", "STATIC", "COMBOBOX").
pub fn child(class: PCWSTR, text: &str, style: u32, ex: u32, x: i32, y: i32, w_: i32, h: i32, parent: HWND, id: i32, font: HFONT) -> HWND {
    let t = wide(text);
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(ex),
            class,
            PCWSTR(t.as_ptr()),
            WINDOW_STYLE(style | WS_CHILD.0 | WS_VISIBLE.0),
            x,
            y,
            w_,
            h,
            parent,
            HMENU(id as isize as *mut _),
            hinstance(),
            None,
        )
        .unwrap_or_default()
    };
    if !font.is_invalid() {
        set_font(hwnd, font);
    }
    hwnd
}

pub fn msg_box(owner: HWND, text: &str, title: &str, flags: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    let t = wide(text);
    let c = wide(title);
    unsafe { MessageBoxW(owner, PCWSTR(t.as_ptr()), PCWSTR(c.as_ptr()), flags) }
}

pub fn error_box(owner: HWND, text: &str) {
    msg_box(owner, text, "PlayForge", MB_OK | MB_ICONWARNING);
}

pub fn confirm(owner: HWND, text: &str) -> bool {
    msg_box(owner, text, "PlayForge", MB_YESNO | MB_ICONQUESTION) == IDYES
}

pub fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | ((g as u32) << 8) | ((b as u32) << 16))
}

pub fn client_rect(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut r);
    }
    r
}

pub fn window_rect(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut r);
    }
    r
}

pub fn move_win(hwnd: HWND, x: i32, y: i32, w_: i32, h: i32) {
    unsafe {
        let _ = MoveWindow(hwnd, x, y, w_.max(0), h.max(0), true);
    }
}

pub fn show(hwnd: HWND, on: bool) {
    unsafe {
        let _ = ShowWindow(hwnd, if on { SW_SHOWNA } else { SW_HIDE });
    }
}

pub fn invalidate(hwnd: HWND) {
    unsafe {
        let _ = InvalidateRect(hwnd, None, false);
    }
}

pub fn lparam_xy(lp: LPARAM) -> (i32, i32) {
    ((lp.0 & 0xffff) as i16 as i32, ((lp.0 >> 16) & 0xffff) as i16 as i32)
}

pub fn key_down(vk: u16) -> bool {
    unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(vk as i32) < 0 }
}

/// Current Ctrl/Alt/Shift state as keys::MOD_* flags.
pub fn current_mods() -> u8 {
    let mut m = 0;
    if key_down(0x11) {
        m |= crate::keys::MOD_CTRL;
    }
    if key_down(0x12) {
        m |= crate::keys::MOD_ALT;
    }
    if key_down(0x10) {
        m |= crate::keys::MOD_SHIFT;
    }
    m
}

/// tiny-skia colour for a DIB canvas (which is BGRA, so red and blue swap).
pub fn c(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba8(b, g, r, 255)
}

pub fn ca(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color::from_rgba8(b, g, r, a)
}

/// Swaps red and blue of an RGBA pixmap so it can be drawn on a BGRA canvas.
pub fn swap_rb(pm: &mut Pixmap) {
    for px in pm.data_mut().as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
}

/// An off-screen 32-bit DIB with a memory DC: draw shapes with tiny-skia and
/// text with GDI, then blit to the window in one go (no flicker).
pub struct Canvas {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    pub w: i32,
    pub h: i32,
}

impl Canvas {
    pub fn new(w_: i32, h: i32) -> Canvas {
        let (w_, h) = (w_.max(1), h.max(1));
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(screen);
            ReleaseDC(None, screen);
            let bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w_, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
                ..Default::default()
            };
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap_or_default();
            let old = SelectObject(dc, bmp);
            SetBkMode(dc, TRANSPARENT);
            Canvas { dc, bmp, old, bits: bits as *mut u8, w: w_, h }
        }
    }

    /// A tiny-skia view of the pixels (BGRA; use `c()`/`ca()` for colours).
    pub fn pixmap(&mut self) -> PixmapMut<'_> {
        unsafe {
            let _ = GdiFlush();
        }
        let len = (self.w * self.h * 4) as usize;
        let data = unsafe { std::slice::from_raw_parts_mut(self.bits, len) };
        PixmapMut::from_bytes(data, self.w as u32, self.h as u32).expect("pixmap")
    }

    pub fn fill(&mut self, col: Color) {
        self.pixmap().fill(col);
    }

    pub fn fill_rect(&mut self, x: f32, y: f32, w_: f32, h: f32, col: Color) {
        if let Some(r) = tiny_skia::Rect::from_xywh(x, y, w_, h) {
            let mut p = tiny_skia::Paint::default();
            p.set_color(col);
            self.pixmap().fill_rect(r, &p, tiny_skia::Transform::identity(), None);
        }
    }

    pub fn text(&mut self, s: &str, rect: RECT, font: HFONT, color: COLORREF, flags: DRAW_TEXT_FORMAT) {
        if s.is_empty() || rect.right <= rect.left || rect.bottom <= rect.top {
            return;
        }
        // DrawText's ellipsis code may look past the given length, so keep
        // spare, zeroed room after the text.
        let mut w_: Vec<u16> = s.encode_utf16().collect();
        let n = w_.len();
        w_.extend_from_slice(&[0u16; 8]);
        let mut r = rect;
        unsafe {
            let old = SelectObject(self.dc, font);
            SetTextColor(self.dc, color);
            DrawTextW(self.dc, &mut w_[..n], &mut r, flags | DT_NOPREFIX);
            SelectObject(self.dc, old);
        }
    }

    pub fn text_width(&self, s: &str, font: HFONT) -> i32 {
        let w_: Vec<u16> = s.encode_utf16().collect();
        let mut sz = SIZE::default();
        unsafe {
            let old = SelectObject(self.dc, font);
            let _ = GetTextExtentPoint32W(self.dc, &w_, &mut sz);
            SelectObject(self.dc, old);
        }
        sz.cx
    }

    pub fn blit(&self, dst: HDC, x: i32, y: i32) {
        unsafe {
            let _ = BitBlt(dst, x, y, self.w, self.h, self.dc, 0, 0, SRCCOPY);
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp);
            let _ = DeleteDC(self.dc);
        }
    }
}

/// Paints a window through a Canvas sized to its client area.
pub fn paint_with(hwnd: HWND, f: impl FnOnce(&mut Canvas)) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let r = client_rect(hwnd);
        let mut cv = Canvas::new(r.right - r.left, r.bottom - r.top);
        f(&mut cv);
        cv.blit(hdc, 0, 0);
        let _ = EndPaint(hwnd, &ps);
    }
}

/// Builds an icon from an RGBA (non-premultiplied is fine) tiny-skia pixmap.
pub fn icon_from_pixmap(pm: &Pixmap) -> HICON {
    let (w_, h) = (pm.width() as i32, pm.height() as i32);
    unsafe {
        let screen = GetDC(None);
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w_, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let color = CreateDIBSection(screen, &bi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap_or_default();
        ReleaseDC(None, screen);
        let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (w_ * h * 4) as usize);
        for (d, s) in dst.as_chunks_mut::<4>().0.iter_mut().zip(pm.pixels()) {
            let c = s.demultiply();
            d[0] = c.blue();
            d[1] = c.green();
            d[2] = c.red();
            d[3] = c.alpha();
        }
        let mask = CreateBitmap(w_, h, 1, 1, None);
        let ii = ICONINFO { fIcon: TRUE, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let icon = CreateIconIndirect(&ii).unwrap_or_default();
        let _ = DeleteObject(color);
        let _ = DeleteObject(mask);
        icon
    }
}

// ---------------------------------------------------------------------------
// In-memory dialogs: an empty DLGTEMPLATE; controls are created in WM_INITDIALOG.

pub type DlgInit = Box<dyn FnMut(HWND)>;

/// Runs a modal dialog whose procedure is `proc_`. `param` is passed in WM_INITDIALOG.
#[allow(clippy::vec_init_then_push)] // builds the DLGTEMPLATE word by word
pub fn modal_dialog(owner: HWND, title: &str, proc_: DLGPROC, param: isize) -> isize {
    // DLGTEMPLATE: style, exstyle, cdit, x, y, cx, cy; then menu, class, title (WORD arrays),
    // then (DS_SETFONT) point size + face name.
    let style = (DS_MODALFRAME as u32) | (DS_SETFONT as u32) | (DS_CENTER as u32) | WS_POPUP.0 | WS_CAPTION.0 | WS_SYSMENU.0;
    let mut t: Vec<u16> = Vec::new();
    t.push((style & 0xffff) as u16);
    t.push((style >> 16) as u16);
    t.push(0);
    t.push(0); // exstyle
    t.push(0); // cdit
    t.extend_from_slice(&[0, 0, 200, 100]); // x, y, cx, cy (resized later)
    t.push(0); // menu
    t.push(0); // class
    t.extend(title.encode_utf16());
    t.push(0);
    t.push(9);
    t.extend("Segoe UI".encode_utf16());
    t.push(0);
    unsafe { DialogBoxIndirectParamW(hinstance(), t.as_ptr() as *const DLGTEMPLATE, owner, proc_, LPARAM(param)) }
}

/// Sets a dialog's client size in pixels and centres it on its owner.
pub fn size_dialog(dlg: HWND, cw: i32, ch: i32) {
    unsafe {
        let mut r = RECT { left: 0, top: 0, right: cw, bottom: ch };
        let style = WINDOW_STYLE(GetWindowLongW(dlg, GWL_STYLE) as u32);
        let ex = WINDOW_EX_STYLE(GetWindowLongW(dlg, GWL_EXSTYLE) as u32);
        let _ = windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi(&mut r, style, false, ex, dpi_of(dlg));
        let (w_, h) = (r.right - r.left, r.bottom - r.top);
        let owner = GetWindow(dlg, GW_OWNER).unwrap_or_default();
        let orc = if owner.is_invalid() {
            let mut wa = RECT::default();
            let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut wa as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
            wa
        } else {
            window_rect(owner)
        };
        let x = orc.left + ((orc.right - orc.left) - w_) / 2;
        let y = orc.top + ((orc.bottom - orc.top) - h) / 2;
        let _ = SetWindowPos(dlg, None, x.max(0), y.max(0), w_, h, SWP_NOZORDER);
    }
}

// ---------------------------------------------------------------------------
// Common dialogs

fn filter_string(filters: &[(&str, &str)]) -> Vec<u16> {
    let mut v = Vec::new();
    for (name, pat) in filters {
        v.extend(name.encode_utf16());
        v.push(0);
        v.extend(pat.encode_utf16());
        v.push(0);
    }
    v.push(0);
    v
}

/// File > Open style dialog. Returns the chosen files (several with `multi`).
pub fn open_files(owner: HWND, title: &str, filters: &[(&str, &str)], multi: bool, initial_dir: &str) -> Vec<PathBuf> {
    let mut buf = vec![0u16; 65536];
    let filter = filter_string(filters);
    let t = wide(title);
    let dir = wide(initial_dir);
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(buf.as_mut_ptr()),
        nMaxFile: buf.len() as u32,
        lpstrTitle: PCWSTR(t.as_ptr()),
        lpstrInitialDir: if initial_dir.is_empty() { PCWSTR::null() } else { PCWSTR(dir.as_ptr()) },
        Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR | if multi { OFN_ALLOWMULTISELECT } else { OPEN_FILENAME_FLAGS(0) },
        ..Default::default()
    };
    if !unsafe { GetOpenFileNameW(&mut ofn) }.as_bool() {
        return Vec::new();
    }
    // Multi-select: "dir\0file1\0file2\0\0"; single: "full path\0".
    let parts: Vec<String> = buf.split(|&c| c == 0).take_while(|s| !s.is_empty()).map(String::from_utf16_lossy).collect();
    match parts.len() {
        0 => Vec::new(),
        1 => vec![PathBuf::from(&parts[0])],
        _ => parts[1..].iter().map(|f| PathBuf::from(&parts[0]).join(f)).collect(),
    }
}

pub fn save_file(owner: HWND, title: &str, filters: &[(&str, &str)], default_name: &str, def_ext: &str) -> Option<PathBuf> {
    let mut buf = vec![0u16; 4096];
    for (i, c) in default_name.encode_utf16().enumerate().take(4000) {
        buf[i] = c;
    }
    let filter = filter_string(filters);
    let t = wide(title);
    let de = wide(def_ext);
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(buf.as_mut_ptr()),
        nMaxFile: buf.len() as u32,
        lpstrTitle: PCWSTR(t.as_ptr()),
        lpstrDefExt: PCWSTR(de.as_ptr()),
        Flags: OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    if !unsafe { GetSaveFileNameW(&mut ofn) }.as_bool() {
        return None;
    }
    Some(PathBuf::from(from_wide(&buf)))
}

/// Folder picker (IFileOpenDialog with FOS_PICKFOLDERS).
pub fn pick_folder(owner: HWND, title: &str) -> Option<PathBuf> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::*;
    unsafe {
        let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let opts = dlg.GetOptions().ok()?;
        dlg.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        let t = wide(title);
        let _ = dlg.SetTitle(PCWSTR(t.as_ptr()));
        dlg.Show(owner).ok()?;
        let item = dlg.GetResult().ok()?;
        let p = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

/// Colour picker; `initial` and the result are "#RRGGBB" (alpha is kept from `initial`).
pub fn pick_color(owner: HWND, initial: &str) -> Option<String> {
    let (r, g, b, a) = crate::settings::parse_color(initial).unwrap_or((255, 255, 255, 255));
    static mut CUSTOM: [COLORREF; 16] = [COLORREF(0xffffff); 16];
    let mut cc = CHOOSECOLORW {
        lStructSize: std::mem::size_of::<CHOOSECOLORW>() as u32,
        hwndOwner: owner,
        rgbResult: rgb(r, g, b),
        lpCustColors: std::ptr::addr_of_mut!(CUSTOM) as *mut COLORREF,
        Flags: CC_RGBINIT | CC_FULLOPEN,
        ..Default::default()
    };
    if !unsafe { ChooseColorW(&mut cc) }.as_bool() {
        return None;
    }
    let v = cc.rgbResult.0;
    Some(crate::settings::format_color(v as u8, (v >> 8) as u8, (v >> 16) as u8, a))
}

/// Font picker: returns the chosen face name.
pub fn pick_font(owner: HWND, face: &str) -> Option<String> {
    let mut lf = LOGFONTW::default();
    for (i, ch) in face.encode_utf16().take(31).enumerate() {
        lf.lfFaceName[i] = ch;
    }
    lf.lfHeight = -16;
    let mut cf = CHOOSEFONTW { lStructSize: std::mem::size_of::<CHOOSEFONTW>() as u32, hwndOwner: owner, lpLogFont: &mut lf, Flags: CF_INITTOLOGFONTSTRUCT | CF_SCREENFONTS | CF_NOSIZESEL | CF_NOSTYLESEL, ..Default::default() };
    if !unsafe { ChooseFontW(&mut cf) }.as_bool() {
        return None;
    }
    Some(from_wide(&lf.lfFaceName))
}

pub fn shell_open(target: &str) {
    use windows::Win32::UI::Shell::ShellExecuteW;
    let t = wide(target);
    unsafe {
        ShellExecuteW(None, w!("open"), PCWSTR(t.as_ptr()), None, None, SW_SHOWNORMAL);
    }
}

/// Opens Explorer with `path` selected.
pub fn show_in_folder(path: &str) {
    use windows::Win32::UI::Shell::ShellExecuteW;
    let args = wide(&format!("/select,\"{path}\""));
    unsafe {
        ShellExecuteW(None, w!("open"), w!("explorer.exe"), PCWSTR(args.as_ptr()), None, SW_SHOWNORMAL);
    }
}

pub fn set_clipboard_text(owner: HWND, text: &str) -> bool {
    use windows::Win32::System::DataExchange::*;
    use windows::Win32::System::Memory::*;
    let w_ = wide(text);
    unsafe {
        if OpenClipboard(owner).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let bytes = w_.len() * 2;
        let ok = if let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, bytes) {
            let p = GlobalLock(h) as *mut u16;
            std::ptr::copy_nonoverlapping(w_.as_ptr(), p, w_.len());
            let _ = GlobalUnlock(h);
            SetClipboardData(13, HANDLE(h.0)).is_ok()
        } else {
            false
        };
        let _ = CloseClipboard();
        ok
    }
}

/// Puts a 32-bit BGRA image (top-down rows) on the clipboard as CF_DIB.
pub fn set_clipboard_image(owner: HWND, w_: u32, h: u32, bgra: &[u8]) -> bool {
    use windows::Win32::System::DataExchange::*;
    use windows::Win32::System::Memory::*;
    let header = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w_ as i32, biHeight: h as i32, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() };
    let hs = std::mem::size_of::<BITMAPINFOHEADER>();
    let row = (w_ * 4) as usize;
    unsafe {
        if OpenClipboard(owner).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let ok = if let Ok(hm) = GlobalAlloc(GMEM_MOVEABLE, hs + row * h as usize) {
            let p = GlobalLock(hm) as *mut u8;
            std::ptr::copy_nonoverlapping(&header as *const _ as *const u8, p, hs);
            // Bottom-up rows for a positive height.
            for y in 0..h as usize {
                let src = &bgra[(h as usize - 1 - y) * row..][..row];
                std::ptr::copy_nonoverlapping(src.as_ptr(), p.add(hs + y * row), row);
            }
            let _ = GlobalUnlock(hm);
            SetClipboardData(8, HANDLE(hm.0)).is_ok()
        } else {
            false
        };
        let _ = CloseClipboard();
        ok
    }
}
