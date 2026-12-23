//! The small picture above the seek bar: the frame under the mouse, shown by a
//! second, silent mpv in its own little window. It opens the file only when the
//! mouse first rests on the seek bar, and never touches the real playback.

use crate::app::App;
use crate::mpv::{Event, Mpv};
use crate::playlist;
use crate::win::*;
use std::path::Path;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Default)]
pub struct Preview {
    pub wnd: HWND,
    pub mpv: Option<Mpv>,
    /// Creating mpv failed once; not tried again.
    broken: bool,
    /// The file the second mpv has open.
    path: String,
    /// That file is open and can seek.
    ready: bool,
    /// A seek is under way; the next one waits for it.
    busy: bool,
    /// The moment asked for while busy.
    want: Option<f64>,
    /// At least one picture of this file was drawn.
    drawn: bool,
    /// The mouse is on the seek bar.
    hover: bool,
}

pub unsafe extern "system" fn preview_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// The largest size with the picture's shape inside `max` (both in pixels).
pub fn fit_size(vw: i64, vh: i64, max: (i32, i32)) -> (i32, i32) {
    if vw <= 0 || vh <= 0 {
        return max;
    }
    let k = (max.0 as f64 / vw as f64).min(max.1 as f64 / vh as f64);
    (((vw as f64 * k).round() as i32).clamp(16, max.0), ((vh as f64 * k).round() as i32).clamp(16, max.1))
}

impl App {
    /// Shows the frame at `t` above the seek bar; `x` and `y` are the middle of its
    /// lower edge on the screen.
    pub fn preview_at(&mut self, t: f64, x: i32, y: i32) {
        let ok = self.s.seekbar_preview_image && self.st.has_video && !self.seek_drag && !playlist::is_url(&self.st.path);
        if !ok || self.preview.broken || (self.preview.path != self.st.path && !Path::new(&self.st.path).is_file()) {
            self.preview_hide();
            return;
        }
        if self.preview.mpv.is_none() && !self.preview_start() {
            return;
        }
        let max = (self.sc(208), self.sc(150));
        let (vw, vh) = if self.rotate % 180 == 0 { (self.st.vw, self.st.vh) } else { (self.st.vh, self.st.vw) };
        let (w_, h) = fit_size(vw, vh, max);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = unsafe { GetMonitorInfoW(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST), &mut mi) };
        let left = (x - w_ / 2).clamp(mi.rcMonitor.left, (mi.rcMonitor.right - w_).max(mi.rcMonitor.left));
        let p = &mut self.preview;
        p.hover = true;
        p.want = Some(t);
        unsafe {
            let show = if p.drawn && p.path == self.st.path { SWP_SHOWWINDOW } else { SET_WINDOW_POS_FLAGS(0) };
            let _ = SetWindowPos(p.wnd, HWND_TOPMOST, left, y - h - 2, w_ + 2, h + 2, SWP_NOACTIVATE | show);
        }
        if p.path != self.st.path {
            show(p.wnd, false);
            p.path = self.st.path.clone();
            (p.ready, p.busy, p.drawn) = (false, false, false);
            if let Some(m) = &p.mpv {
                let _ = m.command_async(0, &["loadfile", &p.path, "replace"]);
            }
        }
        self.preview_seek();
    }

    pub fn preview_hide(&mut self) {
        self.preview.hover = false;
        self.preview.want = None;
        if !self.preview.wnd.is_invalid() {
            show(self.preview.wnd, false);
        }
    }

    /// (visible, seconds of the frame shown), for the self-test.
    pub fn preview_shown(&self) -> Option<(bool, f64)> {
        let p = &self.preview;
        let t = p.mpv.as_ref()?.get_f64("time-pos")?;
        Some((p.drawn && !p.busy && unsafe { IsWindowVisible(p.wnd) }.as_bool(), t))
    }

    /// Lets go of the file (another one plays, or it was closed).
    pub fn preview_close(&mut self) {
        self.preview_hide();
        let p = &mut self.preview;
        if !p.path.is_empty() {
            p.path.clear();
            (p.ready, p.busy, p.drawn) = (false, false, false);
            if let Some(m) = &p.mpv {
                let _ = m.command_async(0, &["stop"]);
            }
        }
    }

    fn preview_start(&mut self) -> bool {
        unsafe {
            if self.preview.wnd.is_invalid() {
                // Disabled, so that the mouse never lands on it.
                self.preview.wnd = CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                    w!("PlayForgePreview"),
                    w!(""),
                    WS_POPUP | WS_BORDER | WS_CLIPCHILDREN | WS_DISABLED,
                    0,
                    0,
                    160,
                    90,
                    self.hwnd,
                    None,
                    hinstance(),
                    None,
                )
                .unwrap_or_default();
            }
        }
        if self.preview.wnd.is_invalid() {
            self.preview.broken = true;
            return false;
        }
        let no = || "no".to_string();
        let opts: Vec<(&str, String)> = vec![
            ("wid", (self.preview.wnd.0 as isize).to_string()),
            ("vo", self.s.vo.clone()),
            ("gpu-api", self.s.gpu_api.clone()),
            ("idle", "yes".into()),
            ("pause", "yes".into()),
            ("keep-open", "always".into()),
            ("force-window", no()),
            // Pictures only: no sound, no subtitles, nothing looked up beside the file.
            ("ao", "null".into()),
            ("aid", no()),
            ("sid", no()),
            ("audio-file-auto", no()),
            ("sub-auto", no()),
            ("cover-art-auto", no()),
            ("hr-seek", no()),
            ("hwdec", no()),
            ("vd-lavc-fast", "yes".into()),
            ("vd-lavc-skiploopfilter", "all".into()),
            ("cache", no()),
            ("demuxer-max-bytes", "8MiB".into()),
            ("demuxer-max-back-bytes", "0".into()),
            ("scale", "bilinear".into()),
            ("stop-screensaver", no()),
            ("osd-level", "0".into()),
            ("osc", no()),
            ("ytdl", no()),
            ("input-default-bindings", no()),
            ("input-vo-keyboard", no()),
            ("input-cursor", no()),
            ("load-scripts", no()),
            ("load-unsafe-playlists", no()),
            ("input-ipc-server", String::new()),
            ("terminal", no()),
            ("config", no()),
        ];
        match Mpv::new(&opts) {
            Ok(m) => {
                m.set_wakeup(crate::player::wakeup, self.hwnd.0);
                self.preview.mpv = Some(m);
                true
            }
            Err(_) => {
                self.preview.broken = true;
                false
            }
        }
    }

    fn preview_seek(&mut self) {
        let p = &mut self.preview;
        if !p.ready || p.busy {
            return;
        }
        if let (Some(t), Some(m)) = (p.want.take(), &p.mpv) {
            p.busy = m.command_async(0, &["seek", &format!("{t:.3}"), "absolute+keyframes"]).is_ok();
        }
    }

    /// Events of the second mpv; called whenever either mpv has some.
    pub fn preview_events(&mut self) {
        while let Some(ev) = self.preview.mpv.as_ref().and_then(|m| m.wait_event(0.0)) {
            let p = &mut self.preview;
            match ev {
                Event::FileLoaded => p.ready = !p.path.is_empty(),
                Event::PlaybackRestart if p.ready => {
                    p.busy = false;
                    p.drawn = true;
                    if p.hover {
                        unsafe {
                            let _ = ShowWindow(p.wnd, SW_SHOWNOACTIVATE);
                        }
                    }
                }
                Event::EndFile { .. } => {
                    (p.ready, p.busy) = (false, false);
                }
                // A seek that was refused gets no picture: do not wait for one.
                Event::CommandReply { error, .. } if error < 0 => p.busy = false,
                _ => {}
            }
            self.preview_seek();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_keeps_the_shape() {
        assert_eq!(fit_size(1920, 1080, (208, 150)), (208, 117));
        assert_eq!(fit_size(1080, 1920, (208, 150)), (84, 150));
        assert_eq!(fit_size(0, 0, (208, 150)), (208, 150));
        // A very wide strip still has a height.
        assert_eq!(fit_size(10_000, 10, (208, 150)), (208, 16));
    }
}
