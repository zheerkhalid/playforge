//! `--demo`: plays media PlayForge makes itself (never the user's files).
//! With ffmpeg on PATH it renders a short test film with two audio tracks,
//! chapters and Kurdish / English subtitles; without it, mpv's own lavfi
//! source is used. Also drives `--screenshot` captures and the self-test.

use crate::app::{App, TIMER_DEMO};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MEDIA_VERSION: &str = "3";

static READY: Mutex<Option<Result<Vec<String>, String>>> = Mutex::new(None);
static mut STATE: Option<DemoState> = None;

struct DemoState {
    loaded_at: Option<Instant>,
    shot_phase: u32,
    files: Vec<String>,
    opened: bool,
}

fn state() -> &'static mut DemoState {
    unsafe {
        let p = &raw mut STATE;
        (*p).get_or_insert_with(|| DemoState { loaded_at: None, shot_phase: 0, files: Vec::new(), opened: false })
    }
}

pub fn demo_dir() -> PathBuf {
    if let Ok(d) = std::env::var("PLAYFORGE_DEMO_DIR") {
        if !d.trim().is_empty() {
            return PathBuf::from(d);
        }
    }
    std::env::temp_dir().join("PlayForge-demo")
}

pub const KU_SRT: &str = "1\r\n00:00:01,000 --> 00:00:06,000\r\nسڵاو! ئەمە ڤیدیۆیەکی تاقیکردنەوەیە.\r\n\r\n2\r\n00:00:06,000 --> 00:00:12,000\r\nبەخێربێن بۆ PlayForge\r\n\r\n3\r\n00:00:12,000 --> 00:00:20,000\r\nژێرنووسی کوردی لە ڕاستەوە بۆ چەپ دەنووسرێت\r\n\r\n4\r\n00:00:20,000 --> 00:00:29,000\r\nسوپاس بۆ سەیرکردن\r\n";
pub const EN_SRT: &str = "1\r\n00:00:01,000 --> 00:00:06,000\r\nHello! This is a test video.\r\n\r\n2\r\n00:00:06,000 --> 00:00:12,000\r\nWelcome to PlayForge\r\n\r\n3\r\n00:00:12,000 --> 00:00:20,000\r\nKurdish subtitles are written right to left\r\n\r\n4\r\n00:00:20,000 --> 00:00:29,000\r\nThanks for watching\r\n";
pub const AR_SRT: &str = "1\r\n00:00:01,000 --> 00:00:10,000\r\nمرحباً بكم في PlayForge\r\n\r\n2\r\n00:00:10,000 --> 00:00:20,000\r\nالترجمة العربية تُكتب من اليمين إلى اليسار\r\n\r\n3\r\n00:00:20,000 --> 00:00:29,000\r\nشكراً للمشاهدة\r\n";
const CHAPTERS: &str = ";FFMETADATA1\ntitle=PlayForge demo\n\n[CHAPTER]\nTIMEBASE=1/1000\nSTART=0\nEND=10000\ntitle=Opening\n\n[CHAPTER]\nTIMEBASE=1/1000\nSTART=10000\nEND=20000\ntitle=Middle\n\n[CHAPTER]\nTIMEBASE=1/1000\nSTART=20000\nEND=30000\ntitle=Closing\n";

/// Lines of the Kurdish file shown at a given second (for checks).
pub fn ku_line_at(t: f64) -> &'static str {
    match t {
        x if (1.0..6.0).contains(&x) => "سڵاو! ئەمە ڤیدیۆیەکی تاقیکردنەوەیە.",
        x if (6.0..12.0).contains(&x) => "بەخێربێن بۆ PlayForge",
        x if (12.0..20.0).contains(&x) => "ژێرنووسی کوردی لە ڕاستەوە بۆ چەپ دەنووسرێت",
        x if (20.0..29.0).contains(&x) => "سوپاس بۆ سەیرکردن",
        _ => "",
    }
}

fn ffmpeg_ok() -> bool {
    Command::new("ffmpeg").arg("-version").creation_flags(CREATE_NO_WINDOW).output().map(|o| o.status.success()).unwrap_or(false)
}

fn run_ffmpeg(dir: &Path, args: &[&str]) -> Result<(), String> {
    let out = Command::new("ffmpeg").current_dir(dir).args(["-hide_banner", "-loglevel", "error", "-y"]).args(args).creation_flags(CREATE_NO_WINDOW).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("ffmpeg failed").to_string())
    }
}

/// Writes the subtitle files and renders the clips. Returns the playlist.
pub fn generate(dir: &Path) -> Result<Vec<String>, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    std::fs::write(dir.join("demo-film.ku.srt"), KU_SRT).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("demo-film.en.srt"), EN_SRT).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("demo-arabic.srt"), AR_SRT).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("chapters.txt"), CHAPTERS).map_err(|e| e.to_string())?;
    if !ffmpeg_ok() {
        return Ok(vec!["av://lavfi:testsrc2=size=1280x720:rate=30:duration=30".to_string()]);
    }
    let film = dir.join("demo-film.mkv");
    let clip = dir.join("demo-bars.mp4");
    let tone = dir.join("demo-tone.mka");
    let stamp = dir.join("version.txt");
    let fresh = std::fs::read_to_string(&stamp).map(|s| s.trim() == MEDIA_VERSION).unwrap_or(false) && film.exists() && clip.exists() && tone.exists();
    if !fresh {
        for vcodec in [["-c:v", "libx264", "-preset", "veryfast", "-crf", "23"], ["-c:v", "mpeg4", "-q:v", "4", "-f", "matroska"]] {
            let mut args: Vec<&str> = vec![
                "-f", "lavfi", "-i", "testsrc2=size=1280x720:rate=30:duration=30",
                "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000:duration=30",
                "-f", "lavfi", "-i", "sine=frequency=660:sample_rate=48000:duration=30",
                "-i", "demo-film.ku.srt", "-i", "demo-film.en.srt", "-i", "chapters.txt",
                "-map", "0:v", "-map", "1:a", "-map", "2:a", "-map", "3:s", "-map", "4:s", "-map_metadata", "5", "-map_chapters", "5",
            ];
            args.extend_from_slice(&vcodec);
            args.extend_from_slice(&[
                "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "96k", "-c:s", "srt",
                "-metadata:s:a:0", "language=kur", "-metadata:s:a:0", "title=Tone 440 Hz",
                "-metadata:s:a:1", "language=eng", "-metadata:s:a:1", "title=Tone 660 Hz",
                "-metadata:s:s:0", "language=kur", "-metadata:s:s:0", "title=Kurdish (Sorani)",
                "-metadata:s:s:1", "language=eng", "-metadata:s:s:1", "title=English",
                "demo-film.mkv",
            ]);
            if run_ffmpeg(dir, &args).is_ok() {
                break;
            }
        }
        if !film.exists() {
            return Err("ffmpeg could not render the demo film".into());
        }
        run_ffmpeg(dir, &["-f", "lavfi", "-i", "smptehdbars=size=960x540:rate=25:duration=10", "-f", "lavfi", "-i", "sine=frequency=1000:sample_rate=48000:duration=10", "-c:v", "libx264", "-preset", "veryfast", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest", "demo-bars.mp4"])
            .or_else(|_| run_ffmpeg(dir, &["-f", "lavfi", "-i", "smptehdbars=size=960x540:rate=25:duration=10", "-f", "lavfi", "-i", "sine=frequency=1000:duration=10", "-c:v", "mpeg4", "-c:a", "aac", "-shortest", "demo-bars.mp4"]))?;
        run_ffmpeg(dir, &["-f", "lavfi", "-i", "sine=frequency=330:sample_rate=48000:duration=12", "-metadata", "title=PlayForge tone", "-metadata", "artist=PlayForge", "-c:a", "flac", "demo-tone.mka"])?;
        let _ = std::fs::write(&stamp, MEDIA_VERSION);
    }
    Ok(vec![film.to_string_lossy().to_string(), clip.to_string_lossy().to_string(), tone.to_string_lossy().to_string()])
}

pub fn start(a: &mut App) {
    let s = state();
    s.opened = false;
    let dir = demo_dir();
    // The demo builds its own playlist.
    a.s.auto_load_folder = false;
    // Show off the Kurdish (right-to-left) subtitles first.
    a.s.sub_lang = "kur,ckb,ku".into();
    if let Some(m) = &a.mpv {
        let _ = m.set_str("slang", "kur,ckb,ku");
    }
    if crate::selftest::active() {
        // Exact seeks and no automatic side files make the checks repeatable.
        a.s.fast_seek = false;
        a.s.sub_auto = "no".into();
        a.s.audio_file_auto = "no".into();
        a.s.osd_show_filename = false;
        if let Some(m) = &a.mpv {
            let _ = m.set_str("sub-auto", "no");
            let _ = m.set_str("audio-file-auto", "no");
            let _ = m.set_str("hr-seek", "yes");
        }
    }
    a.set_status_msg("Preparing the demo media...");
    std::thread::spawn(move || {
        let r = generate(&dir);
        if let Ok(mut g) = READY.lock() {
            *g = Some(r);
        }
    });
    unsafe {
        SetTimer(a.hwnd, TIMER_DEMO, 250, None);
    }
}

pub fn on_file_loaded(a: &mut App) {
    if !a.demo {
        return;
    }
    let s = state();
    s.loaded_at = Some(Instant::now());
    // The lavfi fallback has no audio or subtitles of its own.
    if a.st.path.starts_with("av://lavfi") {
        if let Some(m) = &a.mpv {
            let _ = m.command(&["audio-add", "av://lavfi:sine=frequency=440:sample_rate=48000:duration=30", "select", "Tone 440 Hz", "kur"]);
            let dir = demo_dir();
            let _ = m.command(&["sub-add", &dir.join("demo-film.ku.srt").to_string_lossy(), "select", "Kurdish (Sorani)", "kur"]);
            let _ = m.command(&["sub-add", &dir.join("demo-film.en.srt").to_string_lossy(), "auto", "English", "eng"]);
        }
    }
}

pub fn on_timer(a: &mut App) {
    let s = state();
    if !s.opened {
        let r = READY.lock().ok().and_then(|mut g| g.take());
        match r {
            None => return,
            Some(Err(e)) => {
                s.opened = true;
                a.set_status_msg(&format!("Demo media failed: {e}"));
                crate::selftest::fail_setup(a, &e);
                return;
            }
            Some(Ok(files)) => {
                s.opened = true;
                s.files = files.clone();
                a.open_paths(&files[..1]);
                if files.len() > 1 {
                    a.add_paths(&files[1..], true);
                }
            }
        }
    }
    if crate::selftest::active() {
        crate::selftest::step(a);
        return;
    }
    if let Some(out) = a.screenshot_out.clone() {
        screenshot_step(a, &out);
    }
}

// ---------------------------------------------------------------------------
// `--screenshot out.png --view <name>`: stage a view, capture, exit.

fn screenshot_step(a: &mut App, out: &Path) {
    let s = state();
    let Some(t) = s.loaded_at else { return };
    let since = t.elapsed();
    let view = a.screenshot_view.clone();
    match s.shot_phase {
        0 if since > Duration::from_millis(600) => {
            s.shot_phase = 1;
            // A frame with the Kurdish subtitle on screen.
            a.seek_abs(13.2, true);
            if let Some(m) = &a.mpv {
                let _ = m.set_flag("pause", true);
            }
            use crate::commands::Cmd;
            match view.as_str() {
                "playlist" => a.exec(Cmd::TogglePlaylist),
                "panels" => {
                    a.exec(Cmd::TogglePlaylist);
                    a.exec(Cmd::ToggleInfo);
                }
                "stats" => a.exec(Cmd::ToggleStats),
                "minimal" => a.exec(Cmd::ViewMinimal),
                "compact" => a.exec(Cmd::ViewCompact),
                "idle" => a.exec(Cmd::Close),
                _ => {}
            }
        }
        1 if since > Duration::from_millis(2200) => {
            s.shot_phase = 2;
            if view == "options" || view == "keys" || view.starts_with("options:") {
                let h = a.hwnd;
                // The dialog runs its own loop; this timer keeps firing inside it.
                unsafe {
                    SetTimer(h, TIMER_DEMO, 250, None);
                }
                s.shot_phase = 3;
                // "options:Audio" opens that page (any name from the options tree).
                let page = if view == "keys" { "Keys" } else { view.strip_prefix("options:").unwrap_or("Player") };
                crate::options::show(a, Some(page));
                // Back from the dialog (closed by phase 3).
                exit_after_capture(a);
                return;
            }
            if view == "menu" {
                // The View menu, open over the window. The menu runs its own
                // loop; this timer keeps firing inside it (phase 5 captures).
                s.shot_phase = 5;
                open_view_menu(a);
                exit_after_capture(a);
                return;
            }
            if view == "preview" {
                // The mouse over the seek bar, without moving the real one.
                s.shot_phase = 7;
                hover_seek_bar(a, 21.0);
                return;
            }
            let ok = capture_window(a.hwnd, out);
            report_capture(out, ok);
            exit_after_capture(a);
        }
        7 if since > Duration::from_millis(4500) => {
            s.shot_phase = 8;
            let ok = capture_with(&[a.hwnd, a.preview.wnd, a.tip], out);
            report_capture(out, ok);
            exit_after_capture(a);
        }
        5 => {
            if let Some(menu) = find_own_menu() {
                std::thread::sleep(Duration::from_millis(400));
                let ok = capture_with(&[a.hwnd, menu], out);
                report_capture(out, ok);
                s.shot_phase = 6;
                unsafe {
                    let _ = EndMenu();
                }
            }
        }
        3 => {
            if let Some(dlg) = find_own_dialog("Options") {
                std::thread::sleep(Duration::from_millis(300));
                let ok = capture_window(dlg, out);
                report_capture(out, ok);
                s.shot_phase = 4;
                unsafe {
                    let _ = PostMessageW(dlg, WM_COMMAND, WPARAM(2), LPARAM(0));
                }
            }
        }
        _ => {}
    }
}

/// Shows the time and the picture for `t` as if the mouse was there on the seek bar.
pub fn hover_seek_bar(a: &mut App, t: f64) {
    let r = crate::win::window_rect(a.seek);
    let x = r.left + ((r.right - r.left) as f64 * t / a.st.dur.max(1.0)) as i32;
    crate::bars::show_tip(a, &crate::player::fmt_time(t, false), x, r.top);
    a.preview_at(t, x, r.top - a.sc(28));
}

fn report_capture(out: &Path, ok: bool) {
    let line = if ok { format!("screenshot: {}", out.display()) } else { format!("screenshot failed: {}", out.display()) };
    crate::selftest::console(&line);
}

fn exit_after_capture(a: &mut App) {
    unsafe {
        let _ = KillTimer(a.hwnd, TIMER_DEMO);
        let _ = PostMessageW(a.hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

/// A visible top-level window of this process with the given title.
pub fn find_own_dialog(title: &str) -> Option<HWND> {
    struct Find {
        title: String,
        pid: u32,
        out: Option<HWND>,
    }
    unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> BOOL {
        let f = &mut *(lp.0 as *mut Find);
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == f.pid && IsWindowVisible(h).as_bool() && crate::win::get_text(h) == f.title {
            f.out = Some(h);
            return FALSE;
        }
        TRUE
    }
    let mut f = Find { title: title.to_string(), pid: std::process::id(), out: None };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut f as *mut Find as isize));
    }
    f.out
}

/// Opens the menu bar's View menu under its title, as a click would.
fn open_view_menu(a: &mut App) {
    unsafe {
        let bar = GetMenu(a.hwnd);
        if bar.is_invalid() {
            return;
        }
        let pop = GetSubMenu(bar, 1);
        let mut r = RECT::default();
        let _ = GetMenuItemRect(a.hwnd, bar, 1, &mut r);
        let _ = HiliteMenuItem(a.hwnd, bar, 1, (MF_BYPOSITION | MF_HILITE).0);
        let _ = TrackPopupMenu(pop, TPM_LEFTALIGN | TPM_TOPALIGN, r.left, r.bottom, 0, a.hwnd, None);
        let _ = HiliteMenuItem(a.hwnd, bar, 1, (MF_BYPOSITION | MF_UNHILITE).0);
    }
}

/// The open popup menu window (class #32768) of this process.
fn find_own_menu() -> Option<HWND> {
    unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> BOOL {
        let out = &mut *(lp.0 as *mut Option<HWND>);
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let mut buf = [0u16; 16];
        let n = GetClassNameW(h, &mut buf);
        if pid == std::process::id() && IsWindowVisible(h).as_bool() && String::from_utf16_lossy(&buf[..n.max(0) as usize]) == "#32768" {
            *out = Some(h);
            return FALSE;
        }
        TRUE
    }
    let mut out: Option<HWND> = None;
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut out as *mut _ as isize));
    }
    out
}

/// The main window with a menu or a small window drawn on top, each captured from
/// its own window (PrintWindow), never from the screen.
fn capture_with(windows: &[HWND], out: &Path) -> bool {
    let Some(parts) = windows.iter().map(|h| grab_window(*h)).collect::<Option<Vec<_>>>() else { return false };
    let left = parts.iter().map(|p| p.0.left).min().unwrap_or(0);
    let top = parts.iter().map(|p| p.0.top).min().unwrap_or(0);
    let w_ = parts.iter().map(|p| p.0.left + p.1).max().unwrap_or(0) - left;
    let h = parts.iter().map(|p| p.0.top + p.2).max().unwrap_or(0) - top;
    let mut img = vec![0u8; (w_ * h * 4) as usize];
    for (r, iw, ih, src) in &parts {
        let (ox, oy) = (r.left - left, r.top - top);
        for y in 0..*ih {
            let d = (((oy + y) * w_ + ox) * 4) as usize;
            let s_ = ((y * iw) * 4) as usize;
            img[d..d + (iw * 4) as usize].copy_from_slice(&src[s_..s_ + (iw * 4) as usize]);
        }
    }
    save_png(out, &img, w_ as u32, h as u32)
}

fn save_png(out: &Path, img: &[u8], w_: u32, h: u32) -> bool {
    if let Some(parent) = out.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    image::save_buffer(out, img, w_, h, image::ExtendedColorType::Rgba8).is_ok()
}

/// Renders just this window (with the GPU video) to a PNG via PrintWindow,
/// so other windows on the screen are never captured.
pub fn capture_window(hwnd: HWND, out: &Path) -> bool {
    match grab_window(hwnd) {
        Some((_, w_, h, img)) => save_png(out, &img, w_ as u32, h as u32),
        None => false,
    }
}

/// One window's pixels (RGBA) through PrintWindow, cropped to its visible
/// frame; also returns that frame's screen position.
fn grab_window(hwnd: HWND) -> Option<(RECT, i32, i32, Vec<u8>)> {
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
    unsafe {
        let mut wr = RECT::default();
        let _ = GetWindowRect(hwnd, &mut wr);
        let mut fr = wr;
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, &mut fr as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32);
        let (ww, wh) = (wr.right - wr.left, wr.bottom - wr.top);
        if ww <= 0 || wh <= 0 {
            return None;
        }
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, ww, wh);
        let old = SelectObject(mem, bmp);
        // PW_RENDERFULLCONTENT (2) includes DirectX content such as the video.
        let ok = PrintWindow(hwnd, mem, PRINT_WINDOW_FLAGS(2)).as_bool();
        let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: ww, biHeight: -wh, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
        let mut buf = vec![0u8; (ww * wh * 4) as usize];
        GetDIBits(mem, bmp, 0, wh as u32, Some(buf.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
        SelectObject(mem, old);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        if !ok {
            return None;
        }
        // Crop the invisible resize borders.
        let (ox, oy) = ((fr.left - wr.left).clamp(0, ww), (fr.top - wr.top).clamp(0, wh));
        let (cw, ch) = ((fr.right - fr.left).clamp(1, ww - ox), (fr.bottom - fr.top).clamp(1, wh - oy));
        let mut img = Vec::with_capacity((cw * ch * 4) as usize);
        for y in oy..oy + ch {
            let row = &buf[((y * ww + ox) * 4) as usize..((y * ww + ox + cw) * 4) as usize];
            for px in row.as_chunks::<4>().0 {
                img.extend_from_slice(&[px[2], px[1], px[0], 255]);
            }
        }
        Some((RECT { left: wr.left + ox, top: wr.top + oy, right: wr.left + ox + cw, bottom: wr.top + oy + ch }, cw, ch, img))
    }
}
