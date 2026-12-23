//! Custom-drawn bars in the classic style: seek bar, controls (toolbar with
//! volume) and status bar; plus the idle logo in the video area and a tooltip.
//! Everything is drawn off-screen first (Canvas), so nothing flickers.

use crate::app::{app, has_app, App, ID_SEEK, ID_STATUS, ID_TOOLS};
use crate::commands::Cmd;
use crate::player::fmt_time;
use crate::theme::{palette, Palette, Rgb};
use crate::win::*;
use tiny_skia::{FillRule, Paint, PathBuilder, Stroke, Transform};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};

fn rect_path(x: f32, y: f32, w_: f32, h: f32) -> Option<tiny_skia::Path> {
    tiny_skia::Rect::from_xywh(x, y, w_, h).map(PathBuilder::from_rect)
}

fn fill_path(cv: &mut Canvas, p: &tiny_skia::Path, col: tiny_skia::Color) {
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.set_color(col);
    cv.pixmap().fill_path(p, &paint, FillRule::Winding, Transform::identity(), None);
}

fn line(cv: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, col: tiny_skia::Color, w_: f32) {
    let mut pb = PathBuilder::new();
    pb.move_to(x0, y0);
    pb.line_to(x1, y1);
    if let Some(p) = pb.finish() {
        let mut paint = Paint::default();
        paint.anti_alias = false;
        paint.set_color(col);
        cv.pixmap().stroke_path(&p, &paint, &Stroke { width: w_, ..Stroke::default() }, Transform::identity(), None);
    }
}

/// Classic 3D edge: light top/left, dark bottom/right (or the reverse when sunken).
fn edge(cv: &mut Canvas, x: f32, y: f32, w_: f32, h: f32, sunken: bool, p: &Palette) {
    let (light, dark) = (p.bar_hi.sk(), p.bar_lo.sk());
    let (tl, br) = if sunken { (dark, light) } else { (light, dark) };
    line(cv, x, y + 0.5, x + w_, y + 0.5, tl, 1.0);
    line(cv, x + 0.5, y, x + 0.5, y + h, tl, 1.0);
    line(cv, x, y + h - 0.5, x + w_, y + h - 0.5, br, 1.0);
    line(cv, x + w_ - 0.5, y, x + w_ - 0.5, y + h, br, 1.0);
}

/// A rectangle with round corners of radius `r`.
fn round_rect(x: f32, y: f32, w_: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w_ / 2.0).min(h / 2.0).max(0.0);
    let k = 0.552_284_8 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w_ - r, y);
    pb.cubic_to(x + w_ - r + k, y, x + w_, y + r - k, x + w_, y + r);
    pb.line_to(x + w_, y + h - r);
    pb.cubic_to(x + w_, y + h - r + k, x + w_ - r + k, y + h, x + w_ - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

fn stroke_path(cv: &mut Canvas, p: &tiny_skia::Path, col: tiny_skia::Color, width: f32) {
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.set_color(col);
    cv.pixmap().stroke_path(p, &paint, &Stroke { width, ..Stroke::default() }, Transform::identity(), None);
}

/// A rounded button face with an optional 1 px inset border.
#[allow(clippy::too_many_arguments)]
fn button_face(cv: &mut Canvas, x: f32, y: f32, w_: f32, h: f32, r: f32, fill: Rgb, border: Option<Rgb>) {
    if let Some(p) = round_rect(x, y, w_, h, r) {
        fill_path(cv, &p, fill.sk());
    }
    if let Some(b) = border {
        if let Some(p) = round_rect(x + 0.5, y + 0.5, w_ - 1.0, h - 1.0, (r - 0.5).max(0.0)) {
            stroke_path(cv, &p, b.sk(), 1.0);
        }
    }
}

// ---------------------------------------------------------------------------
// Seek bar

fn seek_geometry(a: &App, w_: i32, h: i32) -> (f32, f32, f32, f32) {
    let pad = a.sc(8) as f32;
    let ch = a.sc(7) as f32;
    let x0 = pad;
    let x1 = (w_ as f32 - pad).max(x0 + 1.0);
    let y = (h as f32 - ch) / 2.0;
    (x0, x1, y, ch)
}

fn seek_pos_to_x(a: &App, t: f64, w_: i32, h: i32) -> f32 {
    let (x0, x1, _, _) = seek_geometry(a, w_, h);
    if a.st.dur <= 0.0 {
        return x0;
    }
    x0 + (x1 - x0) * (t / a.st.dur).clamp(0.0, 1.0) as f32
}

fn seek_x_to_pos(a: &App, x: i32, w_: i32, h: i32) -> f64 {
    let (x0, x1, _, _) = seek_geometry(a, w_, h);
    ((x as f32 - x0) / (x1 - x0)).clamp(0.0, 1.0) as f64 * a.st.dur.max(0.0)
}

fn paint_seek(a: &App, cv: &mut Canvas) {
    let p = palette();
    cv.fill(p.bar_bg.sk());
    let (w_, h) = (cv.w, cv.h);
    if !p.dark {
        line(cv, 0.0, 0.5, w_ as f32, 0.5, p.bar_hi.sk(), 1.0);
    }
    let (x0, x1, y, ch) = seek_geometry(a, w_, h);
    // Channel: a sunken groove (light) or a flat track with a border (dark).
    if p.dark {
        cv.fill_rect(x0 - 1.0, y - 1.0, x1 - x0 + 2.0, ch + 2.0, p.seek_border.sk());
        cv.fill_rect(x0, y, x1 - x0, ch, p.seek_track.sk());
    } else {
        cv.fill_rect(x0, y, x1 - x0, ch, p.seek_track.sk());
        edge(cv, x0 - 1.0, y - 1.0, x1 - x0 + 2.0, ch + 2.0, true, &p);
    }
    let active = a.st.loaded && a.st.dur > 0.0;
    if active {
        // A-B section.
        if let (Some(ta), Some(tb)) = (a.st.ab_a, a.st.ab_b) {
            let (xa, xb) = (seek_pos_to_x(a, ta, w_, h), seek_pos_to_x(a, tb, w_, h));
            cv.fill_rect(xa.min(xb), y, (xb - xa).abs(), ch, p.ab_section.sk());
        }
        // Played part.
        let xp = seek_pos_to_x(a, a.st.pos, w_, h);
        if xp > x0 {
            let mut paint = Paint::default();
            paint.shader = tiny_skia::LinearGradient::new(tiny_skia::Point::from_xy(0.0, y), tiny_skia::Point::from_xy(0.0, y + ch), vec![tiny_skia::GradientStop::new(0.0, p.played_top.sk()), tiny_skia::GradientStop::new(1.0, p.played_bottom.sk())], tiny_skia::SpreadMode::Pad, Transform::identity()).unwrap();
            if let Some(r) = tiny_skia::Rect::from_xywh(x0, y, xp - x0, ch) {
                cv.pixmap().fill_rect(r, &paint, Transform::identity(), None);
            }
        }
        // Chapter marks.
        for (t, _) in &a.st.chapters {
            if *t > 0.5 {
                let x = seek_pos_to_x(a, *t, w_, h).round() + 0.5;
                line(cv, x, y + ch + 1.0, x, y + ch + a.sc(4) as f32, p.chapter_mark.sk(), 1.0);
                line(cv, x, y - a.sc(3) as f32, x, y - 1.0, p.chapter_mark.sk(), 1.0);
            }
        }
        // A and B markers.
        for (t, col) in [(a.st.ab_a, c(0xe0, 0x80, 0x00)), (a.st.ab_b, c(0xe0, 0x40, 0x00))] {
            if let Some(t) = t {
                let x = seek_pos_to_x(a, t, w_, h);
                let mut pb = PathBuilder::new();
                pb.move_to(x - a.sc(4) as f32, 1.0);
                pb.line_to(x + a.sc(4) as f32, 1.0);
                pb.line_to(x, y - 1.0);
                pb.close();
                if let Some(path) = pb.finish() {
                    fill_path(cv, &path, col);
                }
            }
        }
        // Thumb: a small raised slider (light) or a light rounded handle (dark).
        let tw = a.sc(9) as f32;
        let th = (h - a.sc(6)) as f32;
        let tx = (xp - tw / 2.0).round();
        let ty = ((h as f32 - th) / 2.0).round();
        if p.dark {
            button_face(cv, tx, ty, tw, th, a.sc(2) as f32, p.thumb, Some(p.thumb_border));
        } else {
            cv.fill_rect(tx, ty, tw, th, p.thumb.sk());
            edge(cv, tx, ty, tw, th, false, &p);
            line(cv, tx + tw, ty, tx + tw, ty + th + 1.0, p.bar_lo2.sk(), 1.0);
            line(cv, tx, ty + th, tx + tw + 1.0, ty + th, p.bar_lo2.sk(), 1.0);
        }
    }
}

// ---------------------------------------------------------------------------
// Controls

#[derive(Copy, Clone, PartialEq)]
pub enum Btn {
    Play,
    Pause,
    Stop,
    Prev,
    Slower,
    Faster,
    Next,
    FrameStep,
    Mute,
}

pub struct ToolItem {
    pub btn: Btn,
    pub x: i32,
    pub w: i32,
}

pub fn tool_layout(a: &App, w_: i32) -> (Vec<ToolItem>, (i32, i32)) {
    let bw = a.sc(26);
    let gap = a.sc(8);
    let mut x = a.sc(4);
    let mut v = Vec::new();
    for (i, b) in [Btn::Play, Btn::Pause, Btn::Stop, Btn::Prev, Btn::Slower, Btn::Faster, Btn::Next, Btn::FrameStep].into_iter().enumerate() {
        if i == 3 || i == 7 {
            x += gap;
        }
        v.push(ToolItem { btn: b, x, w: bw });
        x += bw;
    }
    let vol_w = a.sc(72);
    let vol_x = (w_ - vol_w - a.sc(6)).max(x + bw + gap);
    v.push(ToolItem { btn: Btn::Mute, x: vol_x - bw - a.sc(2), w: bw });
    (v, (vol_x, vol_w))
}

pub fn btn_cmd(b: Btn) -> Cmd {
    match b {
        Btn::Play => Cmd::Play,
        Btn::Pause => Cmd::Pause,
        Btn::Stop => Cmd::Stop,
        Btn::Prev => Cmd::Previous,
        Btn::Slower => Cmd::SpeedDown,
        Btn::Faster => Cmd::SpeedUp,
        Btn::Next => Cmd::Next,
        Btn::FrameStep => Cmd::FrameStep,
        Btn::Mute => Cmd::Mute,
    }
}

fn btn_checked(a: &App, b: Btn) -> bool {
    let playing = a.st.loaded && !a.st.paused && !a.st.stopped;
    match b {
        Btn::Play => playing,
        Btn::Pause => a.st.loaded && a.st.paused && !a.st.stopped,
        Btn::Stop => a.st.stopped || (!a.st.loaded && !a.st.opening),
        Btn::Mute => a.st.mute,
        _ => false,
    }
}

/// How a glyph is inked: fill colour, speaker-wave colour, outline width.
#[derive(Copy, Clone)]
pub struct Ink {
    pub fill: Rgb,
    pub wave: Rgb,
    /// Outline in 16ths of the glyph box, drawn in the fill colour with round
    /// joins so the corners come out rounded.
    pub stroke: f32,
    pub mute_x: Rgb,
}

/// Draws a toolbar glyph in a `s`-pixel square at (x, y).
fn glyph(cv: &mut Canvas, b: Btn, x: f32, y: f32, s: f32, ink: Ink, muted: bool) {
    let u = s / 16.0;
    let mut pb = PathBuilder::new();
    let tri = |pb: &mut PathBuilder, x0: f32, x1: f32, right: bool| {
        if right {
            pb.move_to(x + x0 * u, y + 3.0 * u);
            pb.line_to(x + x1 * u, y + 8.0 * u);
            pb.line_to(x + x0 * u, y + 13.0 * u);
        } else {
            pb.move_to(x + x1 * u, y + 3.0 * u);
            pb.line_to(x + x0 * u, y + 8.0 * u);
            pb.line_to(x + x1 * u, y + 13.0 * u);
        }
        pb.close();
    };
    let bar = |pb: &mut PathBuilder, x0: f32, w_: f32| {
        pb.push_rect(tiny_skia::Rect::from_xywh(x + x0 * u, y + 3.0 * u, w_ * u, 10.0 * u).unwrap());
    };
    match b {
        Btn::Play => tri(&mut pb, 4.0, 13.0, true),
        Btn::Pause => {
            bar(&mut pb, 4.0, 3.0);
            bar(&mut pb, 9.0, 3.0);
        }
        Btn::Stop => pb.push_rect(tiny_skia::Rect::from_xywh(x + 4.0 * u, y + 4.0 * u, 8.0 * u, 8.0 * u).unwrap()),
        Btn::Prev => {
            bar(&mut pb, 2.5, 2.0);
            tri(&mut pb, 5.0, 13.5, false);
        }
        Btn::Next => {
            tri(&mut pb, 2.5, 11.0, true);
            bar(&mut pb, 11.5, 2.0);
        }
        Btn::Slower => {
            tri(&mut pb, 1.5, 8.0, false);
            tri(&mut pb, 8.0, 14.5, false);
        }
        Btn::Faster => {
            tri(&mut pb, 1.5, 8.0, true);
            tri(&mut pb, 8.0, 14.5, true);
        }
        Btn::FrameStep => {
            tri(&mut pb, 2.5, 10.0, true);
            bar(&mut pb, 11.0, 2.0);
            bar(&mut pb, 14.0, 1.0);
        }
        Btn::Mute => {
            // Speaker body.
            pb.move_to(x + 2.0 * u, y + 6.0 * u);
            pb.line_to(x + 5.0 * u, y + 6.0 * u);
            pb.line_to(x + 9.0 * u, y + 2.5 * u);
            pb.line_to(x + 9.0 * u, y + 13.5 * u);
            pb.line_to(x + 5.0 * u, y + 10.0 * u);
            pb.line_to(x + 2.0 * u, y + 10.0 * u);
            pb.close();
        }
    }
    if let Some(p) = pb.finish() {
        fill_path(cv, &p, ink.fill.sk());
        if ink.stroke > 0.0 {
            let mut paint = Paint::default();
            paint.anti_alias = true;
            paint.set_color(ink.fill.sk());
            let st = Stroke { width: ink.stroke * u, line_join: tiny_skia::LineJoin::Round, ..Stroke::default() };
            cv.pixmap().stroke_path(&p, &paint, &st, Transform::identity(), None);
        }
    }
    if b == Btn::Mute {
        let mut paint = Paint::default();
        paint.anti_alias = true;
        let st = Stroke { width: 1.3 * u, line_cap: tiny_skia::LineCap::Round, ..Stroke::default() };
        if muted {
            let mut pb = PathBuilder::new();
            pb.move_to(x + 11.0 * u, y + 5.5 * u);
            pb.line_to(x + 15.0 * u, y + 10.5 * u);
            pb.move_to(x + 15.0 * u, y + 5.5 * u);
            pb.line_to(x + 11.0 * u, y + 10.5 * u);
            if let Some(p) = pb.finish() {
                paint.set_color(ink.mute_x.sk());
                cv.pixmap().stroke_path(&p, &paint, &st, Transform::identity(), None);
            }
        } else {
            paint.set_color(ink.wave.sk());
            for r in [3.0f32, 5.5] {
                let mut pb = PathBuilder::new();
                pb.move_to(x + (9.5 + r * 0.55) * u, y + (8.0 - r) * u);
                pb.quad_to(x + (9.5 + r * 1.25) * u, y + 8.0 * u, x + (9.5 + r * 0.55) * u, y + (8.0 + r) * u);
                if let Some(p) = pb.finish() {
                    cv.pixmap().stroke_path(&p, &paint, &st, Transform::identity(), None);
                }
            }
        }
    }
}

/// Button face and glyph colours for a toolbar button in a given state.
pub fn button_style(p: &Palette, enabled: bool, checked: bool, pressed: bool, hover: bool) -> (Option<(Rgb, Option<Rgb>)>, Ink) {
    let face = if checked {
        Some((p.btn_checked, p.btn_checked_border))
    } else if pressed {
        Some((p.btn_pressed, p.btn_checked_border))
    } else if hover {
        Some((p.btn_hover, p.btn_hover_border))
    } else {
        None
    };
    let (fill, wave) = if !enabled {
        (p.ink_disabled, p.ink_disabled)
    } else if checked {
        (p.ink_checked, p.ink_checked)
    } else {
        (p.ink, p.wave)
    };
    (face, Ink { fill, wave, stroke: p.glyph_stroke, mute_x: p.mute_x })
}

fn paint_tools(a: &App, cv: &mut Canvas) {
    let p = palette();
    cv.fill(p.bar_bg.sk());
    let (w_, h) = (cv.w, cv.h);
    let (items, (vx, vw)) = tool_layout(a, w_);
    let bh = a.sc(24);
    let by = (h - bh) / 2;
    let radius = p.btn_radius * a.dpi as f32 / 96.0;
    for (i, it) in items.iter().enumerate() {
        let checked = btn_checked(a, it.btn);
        let hover = a.tool_hover == Some(i);
        let pressed = a.tool_pressed == Some(i);
        let (x, y, bw) = (it.x as f32, by as f32, it.w as f32);
        let enabled = a.st.loaded || matches!(it.btn, Btn::Play | Btn::Mute) || (it.btn == Btn::Next && !a.pl.is_empty());
        let (face, ink) = button_style(&p, enabled, checked, pressed, hover);
        if let Some((fill, border)) = face {
            button_face(cv, x, y, bw, bh as f32, radius, fill, border);
        }
        let gs = a.sc(16) as f32;
        let off = if pressed { 1.0 } else { 0.0 };
        glyph(cv, it.btn, x + (bw - gs) / 2.0 + off, y + (bh as f32 - gs) / 2.0 + off, gs, ink, a.st.mute);
    }
    // Separators.
    for i in [3usize, 7] {
        if let Some(it) = items.get(i) {
            let sx = it.x as f32 - a.sc(4) as f32 - 0.5;
            line(cv, sx, (by + 3) as f32, sx, (by + bh - 3) as f32, p.separator.sk(), 1.0);
            if !p.dark {
                line(cv, sx + 1.0, (by + 3) as f32, sx + 1.0, (by + bh - 3) as f32, p.bar_hi.sk(), 1.0);
            }
        }
    }
    // Volume: a wedge that fills up to the level (amber above 100%).
    let (x0, x1) = (vx as f32, (vx + vw) as f32);
    let (yb, yt) = ((by + bh - 4) as f32, (by + 4) as f32);
    let mut wedge = PathBuilder::new();
    wedge.move_to(x0, yb);
    wedge.line_to(x1, yb);
    wedge.line_to(x1, yt);
    wedge.close();
    let wedge = wedge.finish().unwrap();
    fill_path(cv, &wedge, p.vol_bg.sk());
    let max = a.s.volume_max.max(100) as f64;
    let level = (a.st.volume / max).clamp(0.0, 1.0) as f32;
    let hundred = (100.0 / max) as f32;
    let fill_to = x0 + (x1 - x0) * level;
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.set_color(if a.st.mute { p.vol_muted.sk() } else { p.vol_fill.sk() });
    let clip = tiny_skia::Rect::from_ltrb(x0, yt, fill_to.min(x0 + (x1 - x0) * hundred), yb);
    if let Some(r) = clip {
        let mut mask = tiny_skia::Mask::new(cv.w as u32, cv.h as u32).unwrap();
        mask.fill_path(&PathBuilder::from_rect(r), FillRule::Winding, false, Transform::identity());
        cv.pixmap().fill_path(&wedge, &paint, FillRule::Winding, Transform::identity(), Some(&mask));
    }
    if level > hundred {
        if let Some(r) = tiny_skia::Rect::from_ltrb(x0 + (x1 - x0) * hundred, yt, fill_to, yb) {
            let mut mask = tiny_skia::Mask::new(cv.w as u32, cv.h as u32).unwrap();
            mask.fill_path(&PathBuilder::from_rect(r), FillRule::Winding, false, Transform::identity());
            paint.set_color(p.vol_boost.sk());
            cv.pixmap().fill_path(&wedge, &paint, FillRule::Winding, Transform::identity(), Some(&mask));
        }
    }
    stroke_path(cv, &wedge, p.vol_outline.sk(), 1.0);
}

// ---------------------------------------------------------------------------
// Status bar

pub fn status_text(a: &App) -> String {
    if let Some((m, _)) = &a.status_msg {
        return m.clone();
    }
    if let Some(e) = &a.mpv_error {
        return e.lines().next().unwrap_or("").to_string();
    }
    if let Some(e) = &a.st.error {
        return e.clone();
    }
    if a.st.opening {
        return "Opening...".into();
    }
    if let Some(b) = a.st.buffering {
        if b < 100.0 {
            return format!("Buffering {b:.0}%");
        }
    }
    if !a.st.loaded {
        return if a.pl.is_empty() { "Ready".into() } else { "Stopped".into() };
    }
    if a.st.stopped {
        "Stopped".into()
    } else if a.st.paused {
        "Paused".into()
    } else {
        "Playing".into()
    }
}

pub fn time_text(a: &App) -> String {
    if !a.st.loaded {
        return String::new();
    }
    let ms = a.s.show_milliseconds;
    if a.s.time_remaining && a.st.dur > 0.0 {
        format!("-{} / {}", fmt_time((a.st.dur - a.st.pos).max(0.0), ms), fmt_time(a.st.dur, ms))
    } else if a.st.dur > 0.0 {
        format!("{} / {}", fmt_time(a.st.pos, ms), fmt_time(a.st.dur, ms))
    } else {
        fmt_time(a.st.pos, ms)
    }
}

fn paint_status(a: &App, cv: &mut Canvas) {
    let p = palette();
    cv.fill(p.status_bg.sk());
    let (w_, h) = (cv.w, cv.h);
    if p.dark {
        line(cv, 0.0, 0.5, w_ as f32, 0.5, p.bar_hi.sk(), 1.0);
    } else {
        line(cv, 0.0, 0.5, w_ as f32, 0.5, p.bar_lo.sk(), 1.0);
        line(cv, 0.0, 1.5, w_ as f32, 1.5, p.bar_hi.sk(), 1.0);
    }
    let pad = a.sc(6);
    // State glyph.
    let gs = a.sc(12) as f32;
    let gy = (h as f32 - gs) / 2.0 + 1.0;
    let b = if !a.st.loaded || a.st.stopped {
        Btn::Stop
    } else if a.st.paused {
        Btn::Pause
    } else {
        Btn::Play
    };
    let ink = if p.dark { p.text } else { p.ink };
    glyph(cv, b, pad as f32, gy, gs, Ink { fill: ink, wave: ink, stroke: p.glyph_stroke, mute_x: p.mute_x }, false);
    let time = time_text(a);
    let tw = cv.text_width(&time, a.font) + pad;
    let mut extras = Vec::new();
    if a.st.loaded {
        if (a.st.speed - 1.0).abs() > 0.001 {
            extras.push(format!("{:.2}x", a.st.speed));
        }
        if a.st.ab_a.is_some() || a.st.ab_b.is_some() {
            extras.push("A-B".into());
        }
        if !a.st.hwdec.is_empty() && a.st.hwdec != "no" {
            extras.push("HW".into());
        }
        if a.s.loop_mode == "file" {
            extras.push("Repeat".into());
        }
        if a.st.has_video && a.st.vw > 0 {
            extras.push(format!("{}x{}", a.st.vw, a.st.vh));
        }
    }
    let ex = extras.join("   ");
    let ew = if ex.is_empty() { 0 } else { cv.text_width(&ex, a.font_small) + pad * 2 };
    let text_r = RECT { left: pad + gs as i32 + pad, top: 2, right: w_ - tw - ew - pad, bottom: h };
    cv.text(&status_text(a), text_r, a.font, p.text.cr(), DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    if !ex.is_empty() {
        let r = RECT { left: w_ - tw - ew - pad, top: 2, right: w_ - tw - pad, bottom: h };
        cv.text(&ex, r, a.font_small, p.text_dim.cr(), DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
    }
    let r = RECT { left: w_ - tw - pad, top: 2, right: w_ - pad, bottom: h };
    cv.text(&time, r, a.font, p.text.cr(), DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
}

// ---------------------------------------------------------------------------
// Video area: logo when idle

pub fn logo_pixmap(a: &mut App, size: i32) -> tiny_skia::Pixmap {
    if let Some((s, pm)) = &a.logo_cache {
        if *s == size {
            return pm.clone();
        }
    }
    let mut pm = crate::logo_art::render_logo(size.max(16) as u32);
    swap_rb(&mut pm);
    a.logo_cache = Some((size, pm.clone()));
    pm
}

fn external_logo(a: &mut App) -> Option<tiny_skia::Pixmap> {
    if a.s.logo_mode != "file" || a.s.logo_file.is_empty() {
        return None;
    }
    if let Some((p, pm)) = &a.external_logo {
        if *p == a.s.logo_file {
            return Some(pm.clone());
        }
    }
    let img = image::open(&a.s.logo_file).ok()?.into_rgba8();
    let (w_, h) = img.dimensions();
    let mut data = img.into_raw();
    for px in data.as_chunks_mut::<4>().0 {
        // Premultiply and swap to BGRA.
        let al = px[3] as u16;
        let (r, g, b) = (px[0] as u16 * al / 255, px[1] as u16 * al / 255, px[2] as u16 * al / 255);
        px[0] = b as u8;
        px[1] = g as u8;
        px[2] = r as u8;
    }
    let pm = tiny_skia::Pixmap::from_vec(data, tiny_skia::IntSize::from_wh(w_, h)?)?;
    a.external_logo = Some((a.s.logo_file.clone(), pm.clone()));
    Some(pm)
}

pub fn paint_video(a: &mut App, hwnd: HWND) {
    let bg = crate::settings::parse_color(&a.s.background_color).unwrap_or((0, 0, 0, 255));
    let audio_only = a.st.loaded && !a.st.has_video;
    let idle = !a.st.loaded && !a.st.opening;
    let show_logo = a.s.logo_mode != "none" || a.mpv_error.is_some();
    let ext = external_logo(a);
    let r = client_rect(hwnd);
    let (w_, h) = (r.right, r.bottom);
    let size = ((w_.min(h) as f32 * 0.42) as i32).clamp(48, a.sc(220));
    let logo = logo_pixmap(a, size);
    let a2: &App = a;
    paint_with(hwnd, |cv| {
        cv.fill(c(bg.0, bg.1, bg.2));
        if !(idle || audio_only || a2.st.opening || a2.mpv_error.is_some()) {
            return;
        }
        let text_h = a2.sc(80);
        let mut ly = (h - size - text_h) / 2;
        if show_logo {
            if let Some(pm) = &ext {
                // External logo: fit inside 60% of the area.
                let scale = ((w_ as f32 * 0.6) / pm.width() as f32).min((h as f32 * 0.6) / pm.height() as f32).min(1.0);
                let (dw, dh) = (pm.width() as f32 * scale, pm.height() as f32 * scale);
                let tx = (w_ as f32 - dw) / 2.0;
                let ty = (h as f32 - dh) / 2.0;
                cv.pixmap().draw_pixmap(0, 0, pm.as_ref(), &tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() }, Transform::from_row(scale, 0.0, 0.0, scale, tx, ty), None);
                ly = (ty + dh) as i32 - size - a2.sc(8);
            } else {
                let lx = (w_ - size) / 2;
                cv.pixmap().draw_pixmap(lx, ly.max(0), logo.as_ref(), &tiny_skia::PixmapPaint::default(), Transform::identity(), None);
            }
        }
        let light = luminance(bg) < 128;
        let (fg, dim) = if light { (rgb(0xe8, 0xec, 0xf2), rgb(0x8a, 0x93, 0xa3)) } else { (rgb(0x20, 0x24, 0x2c), rgb(0x60, 0x66, 0x70)) };
        let ty = ly.max(0) + size + a2.sc(10);
        let (title, sub) = if let Some(e) = &a2.mpv_error {
            ("PlayForge".to_string(), format!("The playback engine could not start.\n{e}\n\nPut libmpv-2.dll next to PlayForge.exe (it is in the portable ZIP and the installer)."))
        } else if a2.st.opening {
            ("PlayForge".to_string(), format!("Opening {}...", crate::playlist::Entry::new(&a2.st.path).display()))
        } else if audio_only {
            let t = if a2.st.title.is_empty() { crate::playlist::Entry::new(&a2.st.path).display() } else { a2.st.title.clone() };
            (t, format!("{}   {}", a2.st.audio_codec.to_uppercase(), time_text(a2)))
        } else if let Some(e) = &a2.st.error {
            ("PlayForge".to_string(), e.clone())
        } else {
            ("PlayForge".to_string(), "Open a file with Ctrl+O, or drop files here".to_string())
        };
        if ext.is_none() || audio_only || a2.mpv_error.is_some() {
            let r1 = RECT { left: a2.sc(10), top: ty, right: w_ - a2.sc(10), bottom: ty + a2.sc(40) };
            cv.text(&title, r1, a2.font_big, fg, DT_CENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
            let r2 = RECT { left: a2.sc(20), top: ty + a2.sc(42), right: w_ - a2.sc(20), bottom: h };
            cv.text(&sub, r2, a2.font, dim, DT_CENTER | DT_WORDBREAK);
        }
    });
}

fn luminance(c_: (u8, u8, u8, u8)) -> u32 {
    (c_.0 as u32 * 299 + c_.1 as u32 * 587 + c_.2 as u32 * 114) / 1000
}

// ---------------------------------------------------------------------------
// Tooltip

pub fn show_tip(a: &mut App, text: &str, screen_x: i32, screen_y_above: i32) {
    if a.tip.is_invalid() {
        return;
    }
    set_text(a.tip, text);
    let cv = Canvas::new(1, 1);
    let tw = cv.text_width(text, a.font) + a.sc(10);
    let th = a.sc(20);
    unsafe {
        let _ = SetWindowPos(a.tip, HWND_TOPMOST, screen_x - tw / 2, screen_y_above - th - a.sc(4), tw, th, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
    invalidate(a.tip);
}

pub fn hide_tip(a: &App) {
    show(a.tip, false);
}

pub unsafe extern "system" fn tip_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT if has_app() => {
            let a = app();
            let t = get_text(hwnd);
            paint_with(hwnd, |cv| {
                let p = palette();
                cv.fill(p.tip_bg.sk());
                let r = RECT { left: 0, top: 0, right: cv.w, bottom: cv.h };
                cv.text(&t, r, a.font, p.tip_text.cr(), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            });
            LRESULT(0)
        }
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

// ---------------------------------------------------------------------------
// Bar window procedure (seek, controls, status share one class)

fn track_leave(hwnd: HWND) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
    let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
    unsafe {
        let _ = TrackMouseEvent(&mut t);
    }
}

fn volume_from_x(a: &App, x: i32, w_: i32) -> f64 {
    let (_, (vx, vw)) = tool_layout(a, w_);
    let max = a.s.volume_max.max(100) as f64;
    (((x - vx) as f64 / vw as f64).clamp(0.0, 1.0) * max).round()
}

pub unsafe extern "system" fn bar_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if !has_app() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let a = app();
    let id = GetDlgCtrlID(hwnd);
    let r = client_rect(hwnd);
    let (w_, h) = (r.right, r.bottom);
    match msg {
        WM_PAINT => {
            paint_with(hwnd, |cv| match id {
                ID_SEEK => paint_seek(a, cv),
                ID_TOOLS => paint_tools(a, cv),
                _ => paint_status(a, cv),
            });
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_MOUSEMOVE => {
            let (x, _y) = lparam_xy(lp);
            a.last_mouse_move = std::time::Instant::now();
            if a.cursor_hidden {
                a.show_cursor(true);
            }
            track_leave(hwnd);
            match id {
                ID_SEEK => {
                    if a.st.loaded && a.st.dur > 0.0 {
                        let t = seek_x_to_pos(a, x, w_, h);
                        if a.seek_drag {
                            a.seek_abs(t, false);
                            invalidate(hwnd);
                        }
                        let mut pt = POINT { x, y: 0 };
                        let _ = ClientToScreen(hwnd, &mut pt);
                        let tip_h = if a.s.seekbar_preview_time { a.sc(28) } else { a.sc(4) };
                        a.preview_at(t, pt.x, pt.y - tip_h);
                        if a.s.seekbar_preview_time {
                            let chap = a.st.chapters.iter().rev().find(|(ct, _)| *ct <= t).map(|(_, n)| n.clone());
                            let text = match chap {
                                Some(n) if a.st.chapters.len() > 1 => format!("{}  {}", fmt_time(t, false), n),
                                _ => fmt_time(t, false),
                            };
                            show_tip(a, &text, pt.x, pt.y);
                        }
                    }
                }
                ID_TOOLS => {
                    if a.vol_drag {
                        let v = volume_from_x(a, x, w_);
                        a.set_volume(v);
                    }
                    let (items, (vx, vw)) = tool_layout(a, w_);
                    let hover = items.iter().position(|it| x >= it.x && x < it.x + it.w);
                    if hover != a.tool_hover {
                        a.tool_hover = hover;
                        invalidate(hwnd);
                        match hover {
                            Some(i) => {
                                let it = &items[i];
                                let cmd = btn_cmd(it.btn);
                                let mut label = crate::commands::def(cmd).label.to_string();
                                if let Some(k) = a.km.menu_text(cmd) {
                                    label = format!("{label} ({k})");
                                }
                                let mut pt = POINT { x: it.x + it.w / 2, y: 0 };
                                let _ = ClientToScreen(hwnd, &mut pt);
                                show_tip(a, &label, pt.x, pt.y);
                            }
                            None => hide_tip(a),
                        }
                    }
                    if hover.is_none() && x >= vx && x < vx + vw {
                        let mut pt = POINT { x: vx + vw / 2, y: 0 };
                        let _ = ClientToScreen(hwnd, &mut pt);
                        let text = format!("Volume: {:.0}%", a.st.volume);
                        show_tip(a, &text, pt.x, pt.y);
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        0x02A3 => {
            // WM_MOUSELEAVE
            hide_tip(a);
            a.preview_hide();
            if a.tool_hover.is_some() {
                a.tool_hover = None;
                invalidate(hwnd);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let (x, _) = lparam_xy(lp);
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(a.hwnd);
            match id {
                ID_SEEK => {
                    if a.st.loaded && a.st.dur > 0.0 {
                        a.seek_drag = true;
                        a.preview_hide();
                        SetCapture(hwnd);
                        let t = seek_x_to_pos(a, x, w_, h);
                        a.seek_abs(t, false);
                        invalidate(hwnd);
                    }
                }
                ID_TOOLS => {
                    let (items, (vx, vw)) = tool_layout(a, w_);
                    if let Some(i) = items.iter().position(|it| x >= it.x && x < it.x + it.w) {
                        a.tool_pressed = Some(i);
                        SetCapture(hwnd);
                        invalidate(hwnd);
                    } else if x >= vx - a.sc(3) && x < vx + vw + a.sc(3) {
                        a.vol_drag = true;
                        SetCapture(hwnd);
                        let v = volume_from_x(a, x, w_);
                        a.set_volume(v);
                    }
                }
                ID_STATUS => {
                    // Click the time to switch between elapsed and remaining.
                    if x > w_ / 2 {
                        a.s.time_remaining = !a.s.time_remaining;
                        invalidate(hwnd);
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, _) = lparam_xy(lp);
            let _ = ReleaseCapture();
            if id == ID_SEEK && a.seek_drag {
                a.seek_drag = false;
                let t = seek_x_to_pos(a, x, w_, h);
                a.seek_abs(t, !a.s.fast_seek);
            }
            if id == ID_TOOLS {
                a.vol_drag = false;
                if let Some(i) = a.tool_pressed.take() {
                    let (items, _) = tool_layout(a, w_);
                    if let Some(it) = items.get(i) {
                        if x >= it.x && x < it.x + it.w {
                            let cmd = btn_cmd(it.btn);
                            // Play on a stopped/empty player behaves like Play/Pause.
                            if cmd == Cmd::Play && !a.st.loaded {
                                a.exec(Cmd::PlayPause);
                            } else {
                                a.exec(cmd);
                            }
                        }
                    }
                    invalidate(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            crate::menus::show_context_menu(a);
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wp.0 >> 16) & 0xffff) as i16;
            let up = delta > 0;
            match id {
                ID_SEEK if a.s.scroll_seek_on_seekbar => {
                    let step = a.s.jump_medium_ms as f64 / 1000.0;
                    a.seek_rel(if up { step } else { -step }, None);
                }
                ID_TOOLS => {
                    let (_, (vx, _)) = tool_layout(a, w_);
                    let mut pt = POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    let _ = ScreenToClient(hwnd, &mut pt);
                    if pt.x >= vx - a.sc(30) {
                        a.change_volume(if up { a.s.volume_step } else { -a.s.volume_step });
                    } else {
                        crate::app::forward_wheel(a, msg, wp);
                    }
                }
                _ => crate::app::forward_wheel(a, msg, wp),
            }
            LRESULT(0)
        }
        WM_MOUSEHWHEEL => {
            crate::app::forward_wheel(a, msg, wp);
            LRESULT(0)
        }
        WM_SETCURSOR => {
            SetCursor(LoadCursorW(None, if id == ID_TOOLS || id == ID_SEEK { IDC_HAND } else { IDC_ARROW }).unwrap_or_default());
            LRESULT(1)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
