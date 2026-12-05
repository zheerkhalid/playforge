//! Taskbar integration: progress on the taskbar button and Previous /
//! Play-Pause / Next buttons in the thumbnail preview.

use crate::app::Play;
use std::cell::Cell;
use tiny_skia::{Paint, PathBuilder, Pixmap, Rect, Transform};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};

pub struct Taskbar {
    tb: ITaskbarList3,
    buttons: bool,
    icons: [HICON; 4],
    last: Cell<(i32, u64)>,
    last_playing: Cell<Option<bool>>,
}

fn icon(kind: u8) -> HICON {
    let s = 32u32;
    let mut pm = Pixmap::new(s, s).unwrap();
    let mut p = Paint::default();
    p.anti_alias = true;
    p.set_color_rgba8(255, 255, 255, 255);
    let u = s as f32 / 16.0;
    let mut pb = PathBuilder::new();
    let tri = |pb: &mut PathBuilder, x0: f32, x1: f32, right: bool| {
        if right {
            pb.move_to(x0 * u, 3.0 * u);
            pb.line_to(x1 * u, 8.0 * u);
            pb.line_to(x0 * u, 13.0 * u);
        } else {
            pb.move_to(x1 * u, 3.0 * u);
            pb.line_to(x0 * u, 8.0 * u);
            pb.line_to(x1 * u, 13.0 * u);
        }
        pb.close();
    };
    let bar = |pb: &mut PathBuilder, x0: f32, w: f32| pb.push_rect(Rect::from_xywh(x0 * u, 3.0 * u, w * u, 10.0 * u).unwrap());
    match kind {
        0 => {
            bar(&mut pb, 2.5, 2.0);
            tri(&mut pb, 5.0, 13.5, false);
        }
        1 => tri(&mut pb, 4.0, 13.0, true),
        2 => {
            bar(&mut pb, 4.0, 3.0);
            bar(&mut pb, 9.0, 3.0);
        }
        _ => {
            tri(&mut pb, 2.5, 11.0, true);
            bar(&mut pb, 11.5, 2.0);
        }
    }
    if let Some(path) = pb.finish() {
        pm.fill_path(&path, &p, tiny_skia::FillRule::Winding, Transform::identity(), None);
    }
    crate::win::icon_from_pixmap(&pm)
}

fn tip(s: &str) -> [u16; 260] {
    let mut t = [0u16; 260];
    for (i, c) in s.encode_utf16().take(259).enumerate() {
        t[i] = c;
    }
    t
}

impl Taskbar {
    pub fn new(hwnd: HWND, buttons: bool) -> Option<Taskbar> {
        let tb: ITaskbarList3 = unsafe { CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER) }.ok()?;
        unsafe { tb.HrInit() }.ok()?;
        let icons = [icon(0), icon(1), icon(2), icon(3)];
        let t = Taskbar { tb, buttons, icons, last: Cell::new((-1, 0)), last_playing: Cell::new(None) };
        if buttons {
            let btns = [
                THUMBBUTTON { dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS, iId: 1, hIcon: t.icons[0], szTip: tip("Previous"), dwFlags: THBF_ENABLED, ..Default::default() },
                THUMBBUTTON { dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS, iId: 2, hIcon: t.icons[1], szTip: tip("Play"), dwFlags: THBF_ENABLED, ..Default::default() },
                THUMBBUTTON { dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS, iId: 3, hIcon: t.icons[3], szTip: tip("Next"), dwFlags: THBF_ENABLED, ..Default::default() },
            ];
            unsafe {
                let _ = t.tb.ThumbBarAddButtons(hwnd, &btns);
            }
        }
        Some(t)
    }

    pub fn update_buttons(&self, hwnd: HWND, playing: bool) {
        if !self.buttons || self.last_playing.get() == Some(playing) {
            return;
        }
        self.last_playing.set(Some(playing));
        let b = THUMBBUTTON {
            dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS,
            iId: 2,
            hIcon: if playing { self.icons[2] } else { self.icons[1] },
            szTip: tip(if playing { "Pause" } else { "Play" }),
            dwFlags: THBF_ENABLED,
            ..Default::default()
        };
        unsafe {
            let _ = self.tb.ThumbBarUpdateButtons(hwnd, &[b]);
        }
    }

    pub fn set_progress(&self, hwnd: HWND, st: &Play, on: bool) {
        let (state, value) = if !on || !st.loaded || st.dur <= 0.0 {
            (0, 0)
        } else if st.paused || st.stopped {
            (2, (st.pos / st.dur * 1000.0) as u64)
        } else {
            (1, (st.pos / st.dur * 1000.0) as u64)
        };
        if self.last.get() == (state, value) {
            return;
        }
        self.last.set((state, value));
        unsafe {
            let flag = match state {
                0 => TBPF_NOPROGRESS,
                2 => TBPF_PAUSED,
                _ => TBPF_NORMAL,
            };
            let _ = self.tb.SetProgressState(hwnd, flag);
            if state != 0 {
                let _ = self.tb.SetProgressValue(hwnd, value.min(1000), 1000);
            }
        }
    }
}

impl Drop for Taskbar {
    fn drop(&mut self) {
        for i in self.icons {
            unsafe {
                let _ = DestroyIcon(i);
            }
        }
    }
}
