//! Docked panels: Playlist and Navigation (chapters) on the right; Information,
//! Statistics and Subtitles at the bottom. Lists are native ListViews, so
//! Kurdish and Arabic names are shaped and ordered by Windows itself.

use crate::app::{app, has_app, App, PanelKind};
use crate::commands::Cmd;
use crate::player::fmt_time;
use crate::win::*;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::Win32::System::SystemServices::*;

pub const CAPTION_H: i32 = 20;

pub fn title_of(k: PanelKind) -> &'static str {
    match k {
        PanelKind::Playlist => "Playlist",
        PanelKind::Navigation => "Navigation (chapters)",
        PanelKind::Info => "Information",
        PanelKind::Stats => "Statistics",
        PanelKind::Subtitles => "Subtitles",
    }
}

// ---------------------------------------------------------------------------
// ListView helpers

pub fn lv_create(parent: HWND, font: HFONT, multi: bool) -> HWND {
    let style = LVS_REPORT | LVS_SHOWSELALWAYS | if multi { 0 } else { LVS_SINGLESEL } | LVS_NOSORTHEADER;
    let h = child(WC_LISTVIEWW, "", WS_TABSTOP.0 | WS_CLIPSIBLINGS.0 | style, WS_EX_CLIENTEDGE.0, 0, 0, 10, 10, parent, 1, font);
    unsafe {
        let ex = LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER | LVS_EX_INFOTIP;
        SendMessageW(h, LVM_SETEXTENDEDLISTVIEWSTYLE, WPARAM(ex as usize), LPARAM(ex as isize));
        let _ = windows::Win32::UI::Controls::SetWindowTheme(h, w!("Explorer"), None);
    }
    h
}

pub fn lv_column(list: HWND, idx: i32, text: &str, width: i32, right: bool) {
    let mut t = wide(text);
    let col = LVCOLUMNW { mask: LVCF_TEXT | LVCF_WIDTH | LVCF_FMT, fmt: if right { LVCFMT_RIGHT } else { LVCFMT_LEFT }, cx: width, pszText: PWSTR(t.as_mut_ptr()), ..Default::default() };
    unsafe {
        SendMessageW(list, LVM_INSERTCOLUMNW, WPARAM(idx as usize), LPARAM(&col as *const _ as isize));
    }
}

pub fn lv_clear(list: HWND) {
    unsafe {
        SendMessageW(list, LVM_DELETEALLITEMS, WPARAM(0), LPARAM(0));
    }
}

pub fn lv_count(list: HWND) -> i32 {
    unsafe { SendMessageW(list, LVM_GETITEMCOUNT, WPARAM(0), LPARAM(0)).0 as i32 }
}

pub fn lv_set(list: HWND, row: i32, col: i32, text: &str) {
    let mut t = wide(text);
    let it = LVITEMW { mask: LVIF_TEXT, iItem: row, iSubItem: col, pszText: PWSTR(t.as_mut_ptr()), ..Default::default() };
    unsafe {
        SendMessageW(list, LVM_SETITEMTEXTW, WPARAM(row as usize), LPARAM(&it as *const _ as isize));
    }
}

pub fn lv_insert(list: HWND, row: i32, cols: &[&str]) {
    let mut t = wide(cols.first().copied().unwrap_or(""));
    let it = LVITEMW { mask: LVIF_TEXT, iItem: row, pszText: PWSTR(t.as_mut_ptr()), ..Default::default() };
    unsafe {
        SendMessageW(list, LVM_INSERTITEMW, WPARAM(0), LPARAM(&it as *const _ as isize));
    }
    for (i, c) in cols.iter().enumerate().skip(1) {
        lv_set(list, row, i as i32, c);
    }
}

pub fn lv_get(list: HWND, row: i32, col: i32) -> String {
    let mut buf = vec![0u16; 1024];
    let it = LVITEMW { iSubItem: col, pszText: PWSTR(buf.as_mut_ptr()), cchTextMax: buf.len() as i32, ..Default::default() };
    unsafe {
        SendMessageW(list, LVM_GETITEMTEXTW, WPARAM(row as usize), LPARAM(&it as *const _ as isize));
    }
    from_wide(&buf)
}

pub fn lv_selected(list: HWND) -> Vec<usize> {
    let mut v = Vec::new();
    let mut i = -1i32;
    loop {
        let r = unsafe { SendMessageW(list, LVM_GETNEXTITEM, WPARAM(i as usize), LPARAM(LVNI_SELECTED as isize)).0 as i32 };
        if r < 0 {
            break;
        }
        v.push(r as usize);
        i = r;
    }
    v
}

pub fn lv_select(list: HWND, row: i32, ensure_visible: bool) {
    let st = LIST_VIEW_ITEM_STATE_FLAGS(LVIS_SELECTED.0 | LVIS_FOCUSED.0);
    let it = LVITEMW { stateMask: st, state: st, ..Default::default() };
    unsafe {
        // Clear, then select.
        let clear = LVITEMW { stateMask: st, state: LIST_VIEW_ITEM_STATE_FLAGS(0), ..Default::default() };
        SendMessageW(list, LVM_SETITEMSTATE, WPARAM(usize::MAX), LPARAM(&clear as *const _ as isize));
        if row >= 0 {
            SendMessageW(list, LVM_SETITEMSTATE, WPARAM(row as usize), LPARAM(&it as *const _ as isize));
            if ensure_visible {
                SendMessageW(list, LVM_ENSUREVISIBLE, WPARAM(row as usize), LPARAM(0));
            }
        }
    }
}

/// Fills a two-column list (name, value), updating rows in place to avoid flicker.
pub fn lv_fill_pairs(list: HWND, rows: &[(String, String)]) {
    let n = lv_count(list);
    if n != rows.len() as i32 {
        lv_clear(list);
        for (i, (k, v)) in rows.iter().enumerate() {
            lv_insert(list, i as i32, &[k, v]);
        }
    } else {
        for (i, (k, v)) in rows.iter().enumerate() {
            if lv_get(list, i as i32, 0) != *k {
                lv_set(list, i as i32, 0, k);
            }
            if lv_get(list, i as i32, 1) != *v {
                lv_set(list, i as i32, 1, v);
            }
        }
    }
}

// ---------------------------------------------------------------------------

pub fn create_panels(a: &mut App) {
    for k in [PanelKind::Playlist, PanelKind::Navigation, PanelKind::Info, PanelKind::Stats, PanelKind::Subtitles] {
        let hwnd = unsafe {
            CreateWindowExW(WS_EX_CONTROLPARENT, w!("PlayForgePanel"), w!(""), WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS, 0, 0, 10, 10, a.hwnd, HMENU((200 + k as i32) as isize as *mut _), hinstance(), None).unwrap_or_default()
        };
        let list = lv_create(hwnd, a.font, k == PanelKind::Playlist);
        let s = |v| sc(v, a.dpi);
        match k {
            PanelKind::Playlist => {
                lv_column(list, 0, "#", s(34), true);
                lv_column(list, 1, "Title", s(200), false);
                lv_column(list, 2, "Length", s(60), true);
            }
            PanelKind::Navigation => {
                lv_column(list, 0, "#", s(30), true);
                lv_column(list, 1, "Time", s(70), true);
                lv_column(list, 2, "Chapter", s(200), false);
            }
            PanelKind::Info | PanelKind::Stats => {
                lv_column(list, 0, "Property", s(120), false);
                lv_column(list, 1, "Value", s(300), false);
            }
            PanelKind::Subtitles => {
                lv_column(list, 0, "ID", s(34), true);
                lv_column(list, 1, "Language", s(70), false);
                lv_column(list, 2, "Title", s(160), false);
                lv_column(list, 3, "Format", s(70), false);
                lv_column(list, 4, "Source", s(80), false);
            }
        }
        let label = if k == PanelKind::Subtitles { child(w!("STATIC"), "", SS_LEFT.0 | SS_NOPREFIX.0 | SS_EDITCONTROL.0, 0, 0, 0, 10, 10, hwnd, 2, a.font) } else { HWND::default() };
        a.panels.push(crate::app::Panel { kind: k, hwnd, list, label });
    }
}

pub fn set_fonts(a: &App) {
    for p in &a.panels {
        set_font(p.list, a.font);
        if !p.label.is_invalid() {
            set_font(p.label, a.font);
        }
    }
}

fn panel_of(a: &App, hwnd: HWND) -> Option<usize> {
    a.panels.iter().position(|p| p.hwnd == hwnd)
}

fn layout_panel(a: &App, i: usize) {
    let p = &a.panels[i];
    let r = client_rect(p.hwnd);
    let cap = a.sc(CAPTION_H);
    let label_h = if p.kind == PanelKind::Subtitles { a.sc(48) } else { 0 };
    move_win(p.list, 0, cap, r.right, r.bottom - cap - label_h);
    if !p.label.is_invalid() {
        move_win(p.label, a.sc(4), r.bottom - label_h + a.sc(2), r.right - a.sc(8), label_h - a.sc(4));
    }
}

fn close_rect(a: &App, w_: i32) -> RECT {
    let cap = a.sc(CAPTION_H);
    RECT { left: w_ - cap, top: 0, right: w_, bottom: cap }
}

pub unsafe extern "system" fn panel_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if !has_app() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let a = app();
    let Some(i) = panel_of(a, hwnd) else { return DefWindowProcW(hwnd, msg, wp, lp) };
    let kind = a.panels[i].kind;
    match msg {
        WM_SIZE => {
            layout_panel(a, i);
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let r = client_rect(hwnd);
            let cap = a.sc(CAPTION_H);
            let mut cv = Canvas::new(r.right, cap);
            let pal = crate::theme::palette();
            cv.fill(pal.caption_bg.sk());
            let tr = RECT { left: a.sc(6), top: 0, right: r.right - cap, bottom: cap };
            let mut title = title_of(kind).to_string();
            if kind == PanelKind::Playlist && !a.pl.is_empty() {
                title = format!("Playlist ({})", a.pl.len());
            }
            let (fg, dim) = if pal.dark || pal.high_contrast { (pal.text.cr(), pal.text_dim.cr()) } else { (rgb(0x20, 0x20, 0x20), rgb(0x50, 0x50, 0x50)) };
            cv.text(&title, tr, a.font_bold, fg, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
            let cr = close_rect(a, r.right);
            cv.text("✕", cr, a.font, dim, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            cv.blit(hdc, 0, 0);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = lparam_xy(lp);
            let r = client_rect(hwnd);
            let cr = close_rect(a, r.right);
            if x >= cr.left && y < cr.bottom {
                let cmd = match kind {
                    PanelKind::Playlist => Cmd::TogglePlaylist,
                    PanelKind::Navigation => Cmd::ToggleNavigation,
                    PanelKind::Info => Cmd::ToggleInfo,
                    PanelKind::Stats => Cmd::ToggleStats,
                    PanelKind::Subtitles => Cmd::ToggleSubsPanel,
                };
                a.exec(cmd);
            }
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC => {
            if let Some(r) = crate::theme::ctl_color(msg, wp, lp) {
                return r;
            }
            let hdc = HDC(wp.0 as *mut _);
            SetBkMode(hdc, TRANSPARENT);
            LRESULT(GetSysColorBrush(COLOR_BTNFACE).0 as isize)
        }
        WM_ERASEBKGND => crate::theme::erase(hwnd, wp),
        WM_NOTIFY => {
            let hdr = &*(lp.0 as *const NMHDR);
            let list = a.panels[i].list;
            if hdr.hwndFrom != list {
                return LRESULT(0);
            }
            let code = hdr.code as i32;
            match code {
                c_ if c_ == NM_DBLCLK as i32 || c_ == NM_RETURN as i32 => on_activate(a, kind, list),
                c_ if c_ == NM_RCLICK as i32 => on_context(a, kind, list),
                c_ if c_ == LVN_KEYDOWN as i32 => {
                    let kd = &*(lp.0 as *const NMLVKEYDOWN);
                    if kd.wVKey == 0x2E && kind == PanelKind::Playlist {
                        remove_selected(a);
                    } else if kd.wVKey == 0x0D {
                        on_activate(a, kind, list);
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn on_activate(a: &mut App, kind: PanelKind, list: HWND) {
    let Some(&row) = lv_selected(list).first() else { return };
    match kind {
        PanelKind::Playlist => a.play_index(row),
        PanelKind::Navigation => {
            if let Some(m) = &a.mpv {
                let _ = m.set_i64("chapter", row as i64);
            }
        }
        PanelKind::Subtitles => {
            let subs: Vec<i64> = a.st.tracks.iter().filter(|t| t.kind == "sub").map(|t| t.id).collect();
            if let Some(id) = subs.get(row) {
                if let Some(m) = &a.mpv {
                    let _ = m.set_i64("sid", *id);
                }
                a.read_tracks();
                refresh_all(a);
            }
        }
        _ => {}
    }
}

fn remove_selected(a: &mut App) {
    let list = a.panels.iter().find(|p| p.kind == PanelKind::Playlist).map(|p| p.list).unwrap_or_default();
    let mut sel = lv_selected(list);
    sel.sort_unstable();
    for i in sel.into_iter().rev() {
        a.pl.remove(i);
    }
    a.refresh_playlist_panel();
}

fn popup(a: &App, items: &[(u32, &str, bool)]) -> u32 {
    unsafe {
        let m = CreatePopupMenu().unwrap_or_default();
        for (id, text, checked) in items {
            if *id == 0 {
                let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
            } else {
                let t = wide(text);
                let _ = AppendMenuW(m, if *checked { MF_STRING | MF_CHECKED } else { MF_STRING }, *id as usize, PCWSTR(t.as_ptr()));
            }
        }
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let r = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, a.hwnd, None);
        let _ = DestroyMenu(m);
        r.0 as u32
    }
}

fn on_context(a: &mut App, kind: PanelKind, list: HWND) {
    match kind {
        PanelKind::Playlist => {
            let sel = lv_selected(list);
            let r = popup(
                a,
                &[
                    (1, "Play", false),
                    (2, "Remove\tDelete", false),
                    (0, "", false),
                    (3, "Move Up", false),
                    (4, "Move Down", false),
                    (5, "Sort by Name", false),
                    (6, "Shuffle", a.s.shuffle),
                    (0, "", false),
                    (7, "Add Files...", false),
                    (8, "Add Folder...", false),
                    (9, "Save Playlist...", false),
                    (10, "Clear", false),
                    (0, "", false),
                    (11, "Copy Path", false),
                    (12, "Open File Location", false),
                ],
            );
            let first = sel.first().copied();
            match r {
                1 => {
                    if let Some(i) = first {
                        a.play_index(i);
                    }
                }
                2 => remove_selected(a),
                3 | 4 => {
                    if let Some(i) = first {
                        let to = a.pl.move_entry(i, if r == 3 { -1 } else { 1 });
                        a.refresh_playlist_panel();
                        lv_select(list, to as i32, true);
                    }
                }
                5 => {
                    a.pl.sort_by_name();
                    a.refresh_playlist_panel();
                }
                6 => a.exec(Cmd::Shuffle),
                7 => a.exec(Cmd::AddFiles),
                8 => {
                    if let Some(d) = pick_folder(a.hwnd, "Add folder") {
                        a.add_paths(&[d.to_string_lossy().to_string()], false);
                    }
                }
                9 => a.exec(Cmd::SavePlaylist),
                10 => {
                    a.pl.clear();
                    a.refresh_playlist_panel();
                }
                11 => {
                    let text: Vec<String> = sel.iter().filter_map(|&i| a.pl.entries.get(i).map(|e| e.path.clone())).collect();
                    set_clipboard_text(a.hwnd, &text.join("\r\n"));
                }
                12 => {
                    if let Some(e) = first.and_then(|i| a.pl.entries.get(i)) {
                        if !crate::playlist::is_url(&e.path) {
                            show_in_folder(&e.path);
                        }
                    }
                }
                _ => {}
            }
        }
        PanelKind::Subtitles => {
            let r = popup(a, &[(1, "Use This Track", false), (2, "Use as Secondary", false), (3, "Subtitles Off", false), (0, "", false), (4, "Load Subtitle...", false), (5, "Subtitle Style...", false)]);
            let subs: Vec<i64> = a.st.tracks.iter().filter(|t| t.kind == "sub").map(|t| t.id).collect();
            let id = lv_selected(list).first().and_then(|&r| subs.get(r).copied());
            match (r, id) {
                (1, Some(id)) => {
                    if let Some(m) = &a.mpv {
                        let _ = m.set_i64("sid", id);
                    }
                }
                (2, Some(id)) => {
                    if let Some(m) = &a.mpv {
                        let _ = m.set_i64("secondary-sid", id);
                    }
                }
                (3, _) => {
                    if let Some(m) = &a.mpv {
                        let _ = m.set_str("sid", "no");
                    }
                }
                (4, _) => a.exec(Cmd::LoadSubtitle),
                (5, _) => a.exec(Cmd::SubStyle),
                _ => {}
            }
            a.read_tracks();
            refresh_all(a);
        }
        PanelKind::Info | PanelKind::Stats => {
            if popup(a, &[(1, "Copy All", false)]) == 1 {
                let n = lv_count(list);
                let text: Vec<String> = (0..n).map(|r| format!("{}: {}", lv_get(list, r, 0), lv_get(list, r, 1))).collect();
                set_clipboard_text(a.hwnd, &text.join("\r\n"));
            }
        }
        PanelKind::Navigation => {}
    }
}

impl App {
    pub fn refresh_playlist_panel(&mut self) {
        let Some(p) = self.panels.iter().find(|p| p.kind == PanelKind::Playlist) else { return };
        let (list, hwnd) = (p.list, p.hwnd);
        let mark = |i: usize, cur: Option<usize>| if cur == Some(i) { format!("▶ {}", i + 1) } else { (i + 1).to_string() };
        let cur = self.pl.current;
        match self.pl_shown {
            // Same entries: only the "playing" mark moves (no rebuild of a long list
            // each time a file starts or fails).
            Some((gen, old)) if gen == self.pl.gen && lv_count(list) as usize == self.pl.len() => {
                if old == cur {
                    return;
                }
                for i in [old, cur].into_iter().flatten() {
                    if i < self.pl.len() {
                        lv_set(list, i as i32, 0, &mark(i, cur));
                    }
                }
            }
            _ => {
                unsafe {
                    SendMessageW(list, WM_SETREDRAW, WPARAM(0), LPARAM(0));
                }
                lv_clear(list);
                for (i, e) in self.pl.entries.iter().enumerate() {
                    let len = e.duration.map(|d| fmt_time(d, false)).unwrap_or_default();
                    lv_insert(list, i as i32, &[&mark(i, cur), &e.display(), &len]);
                }
                unsafe {
                    SendMessageW(list, WM_SETREDRAW, WPARAM(1), LPARAM(0));
                }
            }
        }
        self.pl_shown = Some((self.pl.gen, cur));
        if let Some(c) = cur {
            lv_select(list, c as i32, true);
        }
        invalidate(hwnd);
    }
}

fn meta(a: &App, key: &str) -> String {
    a.mpv.as_ref().and_then(|m| m.get_str(&format!("metadata/by-key/{key}"))).unwrap_or_default()
}

fn info_rows(a: &App) -> Vec<(String, String)> {
    if !a.st.loaded {
        return vec![("Status".into(), "No file open".into())];
    }
    let m = a.mpv.as_ref();
    let g = |p: &str| m.and_then(|m| m.get_str(p)).unwrap_or_default();
    let mut rows = vec![("Title".to_string(), if a.st.title.is_empty() { crate::playlist::Entry::new(&a.st.path).display() } else { a.st.title.clone() })];
    for (k, label) in [("artist", "Artist"), ("album", "Album"), ("date", "Date"), ("genre", "Genre"), ("comment", "Comment"), ("copyright", "Copyright")] {
        let v = meta(a, k);
        if !v.is_empty() {
            rows.push((label.into(), v));
        }
    }
    rows.push(("Location".into(), a.st.path.clone()));
    rows.push(("Format".into(), g("file-format")));
    rows.push(("Duration".into(), fmt_time(a.st.dur, false)));
    if let Some(v) = a.st.tracks.iter().find(|t| t.kind == "video" && t.selected) {
        rows.push(("Video".into(), v.label()));
    }
    if let Some(t) = a.st.tracks.iter().find(|t| t.kind == "audio" && t.selected) {
        rows.push(("Audio".into(), t.label()));
    }
    let subs = a.st.tracks.iter().find(|t| t.kind == "sub" && t.selected).map(|t| t.label()).unwrap_or_else(|| "off".into());
    rows.push(("Subtitles".into(), subs));
    if !a.st.chapters.is_empty() {
        let cur = a.st.chapters.get(a.st.chapter.max(0) as usize).map(|c| c.1.clone()).unwrap_or_default();
        rows.push(("Chapter".into(), format!("{} of {}: {}", a.st.chapter + 1, a.st.chapters.len(), cur)));
    }
    rows
}

fn stats_rows(a: &App) -> Vec<(String, String)> {
    let Some(m) = a.mpv.as_ref().filter(|_| a.st.loaded) else {
        return vec![("Status".into(), "No file open".into())];
    };
    let f = |p: &str| m.get_f64(p);
    let s = |p: &str| m.get_str(p).unwrap_or_default();
    let kbps = |v: Option<f64>| v.map(|b| format!("{:.0} kbps", b / 1000.0)).unwrap_or_else(|| "-".into());
    let mut rows = Vec::new();
    if a.st.has_video {
        rows.push(("Resolution".into(), format!("{} x {} (shown {} x {})", s("video-params/w"), s("video-params/h"), a.st.vw, a.st.vh)));
        rows.push(("Frame rate".into(), format!("{:.3} fps (container), {:.3} estimated, display {:.2} Hz", f("container-fps").unwrap_or(0.0), f("estimated-vf-fps").unwrap_or(0.0), f("display-fps").unwrap_or(0.0))));
        rows.push(("Dropped frames".into(), format!("{} (decoder {})", s("frame-drop-count"), s("decoder-frame-drop-count"))));
        rows.push(("Video bitrate".into(), kbps(f("video-bitrate"))));
        rows.push(("Decoder".into(), format!("{} ({})", s("video-codec"), if a.st.hwdec.is_empty() || a.st.hwdec == "no" { "software".to_string() } else { format!("hardware: {}", a.st.hwdec) })));
        rows.push(("Pixel format".into(), format!("{} → {}", s("video-params/hw-pixelformat").chars().chain(s("video-params/pixelformat").chars()).collect::<String>(), s("video-out-params/pixelformat"))));
        rows.push(("Colour".into(), format!("{} / {} / {}", s("video-params/colormatrix"), s("video-params/primaries"), s("video-params/gamma"))));
        let gamma = s("video-params/gamma");
        if gamma == "pq" || gamma == "hlg" {
            rows.push(("HDR".into(), format!("{} (peak {} nits)", gamma.to_uppercase(), s("video-params/max-luma"))));
        }
        rows.push(("A/V sync".into(), f("avsync").map(|v| format!("{:+.3} s", v)).unwrap_or_else(|| "-".into())));
        rows.push(("Output".into(), format!("{} ({})", s("current-vo"), s("current-gpu-context"))));
    }
    rows.push(("Audio".into(), format!("{} {} Hz, {}", a.st.audio_codec, s("audio-params/samplerate"), s("audio-params/hr-channels"))));
    rows.push(("Audio bitrate".into(), kbps(f("audio-bitrate"))));
    rows.push(("Audio output".into(), s("current-ao")));
    rows.push(("Cache".into(), f("demuxer-cache-duration").map(|d| format!("{d:.1} s ahead")).unwrap_or_else(|| "-".into())));
    rows.push(("Speed".into(), format!("{:.2}x", a.st.speed)));
    rows.push(("Delays".into(), format!("audio {:.0} ms, subtitles {:.0} ms", a.st.audio_delay * 1000.0, a.st.sub_delay * 1000.0)));
    rows
}

pub fn refresh_all(a: &mut App) {
    for i in 0..a.panels.len() {
        let (kind, list) = (a.panels[i].kind, a.panels[i].list);
        if !a.panel_visible(kind) {
            continue;
        }
        match kind {
            PanelKind::Info => lv_fill_pairs(list, &info_rows(a)),
            PanelKind::Stats => lv_fill_pairs(list, &stats_rows(a)),
            PanelKind::Navigation => {
                lv_clear(list);
                for (n, (t, title)) in a.st.chapters.iter().enumerate() {
                    lv_insert(list, n as i32, &[&(n + 1).to_string(), &fmt_time(*t, false), title]);
                }
                if a.st.chapter >= 0 {
                    lv_select(list, a.st.chapter as i32, true);
                }
            }
            PanelKind::Subtitles => {
                lv_clear(list);
                let subs: Vec<&crate::app::Track> = a.st.tracks.iter().filter(|t| t.kind == "sub").collect();
                for (n, t) in subs.iter().enumerate() {
                    let src = if t.external { "external" } else { "embedded" };
                    let mark = if t.selected { format!("▶ {}", t.id) } else { t.id.to_string() };
                    lv_insert(list, n as i32, &[&mark, &t.lang, &t.title, &t.codec, src]);
                }
                if let Some(p) = subs.iter().position(|t| t.selected) {
                    lv_select(list, p as i32, false);
                }
                refresh_sub_text(a);
            }
            PanelKind::Playlist => {}
        }
    }
}

/// Live values (statistics, current chapter), once a second.
pub fn refresh_live(a: &mut App) {
    for i in 0..a.panels.len() {
        let (kind, list) = (a.panels[i].kind, a.panels[i].list);
        if !a.panel_visible(kind) {
            continue;
        }
        match kind {
            PanelKind::Stats => lv_fill_pairs(list, &stats_rows(a)),
            PanelKind::Navigation => {
                if a.st.chapter >= 0 && lv_selected(list).first().copied() != Some(a.st.chapter as usize) && unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetFocus() } != list {
                    lv_select(list, a.st.chapter as i32, true);
                }
            }
            _ => {}
        }
    }
}

/// Does the text start with a right-to-left letter (Arabic, Kurdish, Hebrew...)?
pub fn starts_rtl(s: &str) -> bool {
    for ch in s.chars() {
        let c_ = ch as u32;
        if (0x0590..=0x08FF).contains(&c_) || (0xFB1D..=0xFDFF).contains(&c_) || (0xFE70..=0xFEFF).contains(&c_) {
            return true;
        }
        if ch.is_alphabetic() {
            return false;
        }
    }
    false
}

pub fn refresh_sub_text(a: &mut App) {
    let Some(p) = a.panels.iter().find(|p| p.kind == PanelKind::Subtitles) else { return };
    if p.label.is_invalid() || !a.panel_visible(PanelKind::Subtitles) {
        return;
    }
    let text = a.st.sub_text.replace("\r\n", "\n").replace('\n', "\r\n");
    let shown = format!("{}\r\nDelay: {:.0} ms", if text.is_empty() { "(no subtitle on screen)" } else { &text }, a.st.sub_delay * 1000.0);
    unsafe {
        let ex = GetWindowLongW(p.label, GWL_EXSTYLE) as u32;
        let want = if starts_rtl(&text) { ex | WS_EX_RTLREADING.0 | WS_EX_RIGHT.0 } else { ex & !(WS_EX_RTLREADING.0 | WS_EX_RIGHT.0) };
        if want != ex {
            SetWindowLongW(p.label, GWL_EXSTYLE, want as i32);
        }
    }
    set_text(p.label, &shown);
}
