//! What each command does.

use crate::app::{App, PanelKind};
use crate::commands::{self, Cmd};
use crate::player::fmt_time;
use crate::playlist::{self, Entry};
use crate::win::*;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

// Dynamic menu id ranges.
pub const RECENT_BASE: u16 = 20000;
pub const AUDIO_BASE: u16 = 21000;
pub const SUB_BASE: u16 = 22000;
pub const SUB2_BASE: u16 = 23000;
pub const VIDEO_BASE: u16 = 24000;
pub const CHAPTER_BASE: u16 = 25000;
pub const FAV_BASE: u16 = 26000;
pub const SPEED_BASE: u16 = 27000;
pub const DEVICE_BASE: u16 = 28000;
pub const SHADER_BASE: u16 = 29000;
pub const PLAYLIST_BASE: u16 = 30000;
pub const RANGE: u16 = 999;

pub const SPEEDS: [f64; 14] = [0.25, 0.5, 0.75, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 3.0, 4.0, 6.0, 8.0];

pub const MEDIA_FILTER: &str = "*.mkv;*.mp4;*.avi;*.mov;*.wmv;*.webm;*.flv;*.ts;*.m2ts;*.mts;*.mpg;*.mpeg;*.vob;*.m4v;*.3gp;*.ogv;*.rm;*.rmvb;*.asf;*.divx;*.mxf;*.mp3;*.flac;*.m4a;*.aac;*.ogg;*.opus;*.wav;*.wma;*.ac3;*.dts;*.ape;*.wv;*.mka;*.m3u;*.m3u8;*.pls";

/// Commands that keep firing while a key is held down.
pub fn repeatable(cmd: Cmd) -> bool {
    use Cmd::*;
    matches!(
        cmd,
        FrameStep
            | FrameStepBack
            | JumpBackSmall
            | JumpFwdSmall
            | JumpBackMedium
            | JumpFwdMedium
            | JumpBackLarge
            | JumpFwdLarge
            | JumpBackKey
            | JumpFwdKey
            | VolumeUp
            | VolumeDown
            | AudioDelayPlus
            | AudioDelayMinus
            | SubDelayPlus
            | SubDelayMinus
            | SubDelayFinePlus
            | SubDelayFineMinus
            | PanLeft
            | PanRight
            | PanUp
            | PanDown
            | PanUpLeft
            | PanUpRight
            | PanDownLeft
            | PanDownRight
            | ZoomIn
            | ZoomOut
            | WidthInc
            | WidthDec
            | HeightInc
            | HeightDec
            | BrightnessUp
            | BrightnessDown
            | ContrastUp
            | ContrastDown
            | HueUp
            | HueDown
            | SaturationUp
            | SaturationDown
            | SubSizeUp
            | SubSizeDown
            | SubPosUp
            | SubPosDown
            | SpeedUp
            | SpeedDown
    )
}

impl App {
    fn m(&self) -> Option<&crate::mpv::Mpv> {
        self.mpv.as_ref()
    }

    fn prop_add(&mut self, name: &str, delta: f64, label: &str, min: f64, max: f64) -> f64 {
        let Some(m) = self.m() else { return 0.0 };
        let v = (m.get_f64(name).unwrap_or(0.0) + delta).clamp(min, max);
        let _ = m.set_f64(name, v);
        self.osd(&format!("{label}: {v:.0}"));
        v
    }

    fn cycle_track(&mut self, kind: &str, prop: &str, up: bool) {
        if !self.st.loaded {
            return;
        }
        if let Some(m) = self.m() {
            let _ = m.command(&["cycle", prop, if up { "up" } else { "down" }]);
        }
        self.read_tracks();
        let sel = self.st.tracks.iter().find(|t| t.kind == kind && t.selected).map(|t| t.label());
        let name = match kind {
            "audio" => "Audio",
            "sub" => "Subtitles",
            _ => "Video",
        };
        self.osd(&format!("{name}: {}", sel.unwrap_or_else(|| "off".into())));
        crate::panels::refresh_all(self);
    }

    pub fn toggle_pause(&mut self) {
        if !self.st.loaded {
            if self.st.opening {
                return;
            }
            // Nothing loaded: play the current playlist entry, or ask for a file.
            if let Some(i) = self.pl.current.or(if self.pl.is_empty() { None } else { Some(0) }) {
                self.play_index(i);
            } else {
                self.exec(Cmd::OpenFile);
            }
            return;
        }
        if self.st.stopped {
            self.st.stopped = false;
            if let Some(m) = self.m() {
                let _ = m.set_flag("pause", false);
            }
            return;
        }
        if self.st.eof {
            // At the end: start over.
            self.seek_abs(0.0, true);
        }
        if let Some(m) = self.m() {
            let _ = m.command(&["cycle", "pause"]);
        }
    }

    pub fn set_pause(&mut self, p: bool) {
        if !self.st.loaded {
            if !p {
                self.toggle_pause();
            }
            return;
        }
        self.st.stopped = false;
        if !p && self.st.eof {
            // At the end: start over.
            self.seek_abs(0.0, true);
        }
        if let Some(m) = self.m() {
            let _ = m.set_flag("pause", p);
        }
    }

    /// MPC's Stop: rewind to the start and pause, keeping the file open.
    pub fn stop(&mut self) {
        if !self.st.loaded {
            return;
        }
        self.store_position();
        if let Some(m) = self.m() {
            let _ = m.set_flag("pause", true);
            let _ = m.command(&["seek", "0", "absolute+exact"]);
        }
        self.st.stopped = true;
        self.st.pos = 0.0;
        invalidate(self.tools);
        invalidate(self.status);
        invalidate(self.seek);
        self.update_smtc();
    }

    pub fn change_volume(&mut self, delta: f64) {
        let max = self.s.volume_max as f64;
        let v = (self.st.volume + delta).clamp(0.0, max);
        self.set_volume(v);
    }

    pub fn set_volume(&mut self, v: f64) {
        if let Some(m) = self.m() {
            let _ = m.set_f64("volume", v);
            if v > 0.0 && self.st.mute {
                let _ = m.set_flag("mute", false);
            }
        }
        self.st.volume = v;
        self.osd(&format!("Volume: {:.0}%", v));
        invalidate(self.tools);
    }

    fn change_speed(&mut self, up: bool) {
        let cur = self.st.speed.max(0.01);
        let step = self.s.speed_step;
        let v = if step <= 0.0 {
            if up {
                cur * 2.0
            } else {
                cur / 2.0
            }
        } else if up {
            cur + step
        } else {
            cur - step
        };
        self.set_speed(v);
    }

    pub fn set_speed(&mut self, v: f64) {
        let v = (v * 1000.0).round() / 1000.0;
        let v = v.clamp(0.0625, 16.0);
        if let Some(m) = self.m() {
            let _ = m.set_f64("speed", v);
        }
        self.st.speed = v;
        self.osd(&format!("Speed: {v:.2}x"));
    }

    fn go_next(&mut self, chapters_first: bool) {
        if chapters_first && !self.st.chapters.is_empty() && self.st.loaded {
            let next = self.st.chapter + 1;
            if (next as usize) < self.st.chapters.len() {
                if let Some(m) = self.m() {
                    let _ = m.set_i64("chapter", next);
                }
                self.osd(&format!("Chapter: {}", self.st.chapters[next as usize].1));
                return;
            }
        }
        let wrap = self.s.loop_mode == "playlist";
        if let Some(n) = self.pl.next_index(wrap) {
            self.play_index(n);
        }
    }

    fn go_prev(&mut self, chapters_first: bool) {
        if chapters_first && !self.st.chapters.is_empty() && self.st.loaded {
            // Like most players: back to the start of the chapter if we are well into it.
            let cur = self.st.chapter.max(0) as usize;
            let start = self.st.chapters.get(cur).map(|c| c.0).unwrap_or(0.0);
            let target = if self.st.pos - start > 3.0 || cur == 0 { cur } else { cur - 1 };
            if cur > 0 || self.st.pos - start > 3.0 {
                if let Some(m) = self.m() {
                    let _ = m.set_i64("chapter", target as i64);
                }
                return;
            }
        }
        let wrap = self.s.loop_mode == "playlist";
        if let Some(n) = self.pl.prev_index(wrap) {
            self.play_index(n);
        }
    }

    fn screenshot(&mut self, with_subs: bool, ask: bool) {
        if !self.st.loaded || !self.st.has_video {
            self.set_status_msg("No video to capture");
            return;
        }
        let ext = match self.s.screenshot_format.as_str() {
            "jpg" | "jpeg" => "jpg",
            "webp" => "webp",
            _ => "png",
        };
        let stem = std::path::Path::new(&self.st.path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "PlayForge".into());
        let stem: String = stem.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c }).collect();
        let t = fmt_time(self.st.pos, true).replace(':', ".");
        let name = format!("{stem}_{t}.{ext}");
        let dir = if self.s.screenshot_dir.is_empty() { pictures_dir() } else { std::path::PathBuf::from(&self.s.screenshot_dir) };
        let path = if ask {
            let filters = [("PNG image", "*.png"), ("JPEG image", "*.jpg"), ("WebP image", "*.webp")];
            match save_file(self.hwnd, "Save Image", &filters, &dir.join(&name).to_string_lossy(), ext) {
                Some(p) => p,
                None => return,
            }
        } else {
            let _ = std::fs::create_dir_all(&dir);
            let mut p = dir.join(&name);
            let mut i = 2;
            while p.exists() {
                p = dir.join(format!("{stem}_{t}_{i}.{ext}"));
                i += 1;
            }
            p
        };
        let ps = path.to_string_lossy().to_string();
        let r = self.m().map(|m| m.command(&["screenshot-to-file", &ps, if with_subs { "subtitles" } else { "video" }]));
        match r {
            Some(Ok(())) => self.set_status_msg(&format!("Saved {}", ps)),
            Some(Err(e)) => self.set_status_msg(&format!("Screenshot failed: {e}")),
            None => {}
        }
    }

    fn copy_image(&mut self) {
        if !self.st.loaded || !self.st.has_video {
            return;
        }
        let tmp = std::env::temp_dir().join(format!("playforge-copy-{}.png", std::process::id()));
        let ps = tmp.to_string_lossy().to_string();
        let ok = self.m().map(|m| m.command(&["screenshot-to-file", &ps, "subtitles"]).is_ok()).unwrap_or(false);
        if ok {
            if let Ok(img) = image::open(&tmp) {
                let rgba = img.into_rgba8();
                let (w_, h) = rgba.dimensions();
                let mut bgra = rgba.into_raw();
                for px in bgra.as_chunks_mut::<4>().0 {
                    px.swap(0, 2);
                }
                if set_clipboard_image(self.hwnd, w_, h, &bgra) {
                    self.set_status_msg("Image copied to the clipboard");
                }
            }
        }
        let _ = std::fs::remove_file(tmp);
    }

    fn set_panel(&mut self, k: PanelKind, on: Option<bool>) {
        let slot = match k {
            PanelKind::Playlist => &mut self.s.panel_playlist,
            PanelKind::Navigation => &mut self.s.panel_navigation,
            PanelKind::Info => &mut self.s.panel_info,
            PanelKind::Stats => &mut self.s.panel_stats,
            PanelKind::Subtitles => &mut self.s.panel_subtitles,
        };
        *slot = on.unwrap_or(!*slot);
        let shown = *slot;
        if self.fullscreen && shown {
            self.set_fullscreen(false);
        }
        // Make room for the panel instead of squeezing the video (windowed, not maximised).
        self.layout();
        crate::panels::refresh_all(self);
    }

    fn set_view(&mut self, v: &str) {
        if self.fullscreen {
            self.set_fullscreen(false);
        }
        self.s.view = v.to_string();
        if v == "normal" {
            self.s.show_menu = true;
            self.s.show_seekbar = true;
            self.s.show_controls = true;
            self.s.show_status = true;
        }
        self.apply_frame_style();
    }

    fn pan(&mut self, dx: f64, dy: f64) {
        if let Some(m) = self.m() {
            let x = m.get_f64("video-pan-x").unwrap_or(0.0) + dx;
            let y = m.get_f64("video-pan-y").unwrap_or(0.0) + dy;
            let _ = m.set_f64("video-pan-x", x.clamp(-3.0, 3.0));
            let _ = m.set_f64("video-pan-y", y.clamp(-3.0, 3.0));
        }
    }

    fn scale_xy(&mut self, dx: f64, dy: f64) {
        if let Some(m) = self.m() {
            let x = (m.get_f64("video-scale-x").unwrap_or(1.0) + dx).clamp(0.1, 10.0);
            let y = (m.get_f64("video-scale-y").unwrap_or(1.0) + dy).clamp(0.1, 10.0);
            let _ = m.set_f64("video-scale-x", x);
            let _ = m.set_f64("video-scale-y", y);
            self.osd(&format!("Width {:.0}%, height {:.0}%", x * 100.0, y * 100.0));
        }
    }

    fn set_frame_mode(&mut self, mode: &str) {
        self.s.video_frame = mode.to_string();
        self.apply_frame_mode();
        let label = match mode {
            "half" => "Half size",
            "normal" => "Normal size",
            "double" => "Double size",
            "stretch" => "Stretch to window",
            "outside" => "Touch window from outside",
            _ => "Touch window from inside",
        };
        self.osd(label);
    }

    fn set_aspect(&mut self, a: &str) {
        self.s.aspect_override = a.to_string();
        if let Some(m) = self.m() {
            let _ = m.set_str("video-aspect-override", if a.is_empty() { "-1" } else { a });
        }
        self.osd(&format!("Aspect ratio: {}", if a.is_empty() { "default" } else { a }));
    }

    fn set_crop(&mut self, r: f64) {
        self.crop = r;
        self.apply_filters();
        self.osd(&if r > 0.0 { format!("Crop to {r:.2}:1") } else { "Crop: none".into() });
    }

    fn set_theme(&mut self, theme: &str) {
        self.s.theme = theme.to_string();
        self.apply_theme();
        if !self.demo {
            let _ = self.s.save();
        }
    }

    fn set_on_top(&mut self, mode: &str) {
        self.s.on_top = mode.to_string();
        self.apply_on_top();
        let label = match mode {
            "always" => "Always",
            "playing" => "While playing",
            "video" => "While playing video",
            _ => "Never",
        };
        self.osd(&format!("On top: {label}"));
    }

    /// Runs a command unless the same one ran in the last 300 ms (media keys can
    /// arrive both as WM_APPCOMMAND and through the system media controls).
    pub fn exec_dedup(&mut self, cmd: Cmd) {
        if let Some((c, t)) = self.last_cmd {
            if c == cmd && t.elapsed() < Duration::from_millis(300) {
                return;
            }
        }
        self.exec(cmd);
    }

    /// True while a modal window (dialog, file picker, message box) owns the player.
    pub fn modal_open(&self) -> bool {
        !self.hwnd.is_invalid() && unsafe { !windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(self.hwnd).as_bool() }
    }

    pub fn exec(&mut self, cmd: Cmd) {
        // A second dialog on top of an open one (say Options from the web remote
        // while Options is open) would run inside the first one's message loop.
        if commands::opens_dialog(cmd) && (self.modal_open() || crate::options::is_open()) {
            return;
        }
        self.last_cmd = Some((cmd, Instant::now()));
        use Cmd::*;
        let small = self.s.jump_small_ms as f64 / 1000.0;
        let medium = self.s.jump_medium_ms as f64 / 1000.0;
        let large = self.s.jump_large_ms as f64 / 1000.0;
        match cmd {
            // File
            QuickOpen | OpenFile => {
                let files = open_files(self.hwnd, "Open", &[("Media files", MEDIA_FILTER), ("All files", "*.*")], true, &self.s.last_dir.clone());
                if !files.is_empty() {
                    if let Some(d) = files[0].parent() {
                        self.s.last_dir = d.to_string_lossy().to_string();
                    }
                    let v: Vec<String> = files.iter().map(|p| p.to_string_lossy().to_string()).collect();
                    self.open_paths(&v);
                }
            }
            AddFiles => {
                let files = open_files(self.hwnd, "Add to playlist", &[("Media files", MEDIA_FILTER), ("All files", "*.*")], true, &self.s.last_dir.clone());
                let v: Vec<String> = files.iter().map(|p| p.to_string_lossy().to_string()).collect();
                self.add_paths(&v, false);
            }
            OpenFolder => {
                if let Some(d) = pick_folder(self.hwnd, "Open folder") {
                    self.open_paths(&[d.to_string_lossy().to_string()]);
                }
            }
            OpenDisc => {
                if let Some(d) = pick_folder(self.hwnd, "Open a DVD (VIDEO_TS) or Blu-ray (BDMV) folder") {
                    match playlist::disc_folder_items(&d, self.has_bluray()) {
                        Some(items) => self.open_paths(&items),
                        None => error_box(self.hwnd, "That folder has no VIDEO_TS or BDMV folder.\n\nPick the disc's root folder (or the VIDEO_TS / BDMV folder itself)."),
                    }
                }
            }
            OpenUrl => {
                if let Some((url, add)) = crate::dialogs::open_url(self.hwnd) {
                    if add {
                        self.add_paths(&[url], false);
                    } else {
                        self.open_paths(&[url]);
                    }
                }
            }
            Reopen => {
                if let Some(c) = self.pl.current {
                    self.play_index(c);
                } else if let Some(p) = self.s.recent.first().cloned() {
                    // After Close: the file that was closed.
                    match self.pl.entries.iter().position(|e| e.path == p) {
                        Some(i) => self.play_index(i),
                        None => self.open_paths(&[p]),
                    }
                }
            }
            OpenLocation => {
                if self.st.loaded && !playlist::is_url(&self.st.path) {
                    show_in_folder(&self.st.path);
                }
            }
            SavePlaylist => {
                if self.pl.is_empty() {
                    return;
                }
                if let Some(p) = save_file(self.hwnd, "Save Playlist", &[("M3U playlist", "*.m3u"), ("M3U8 playlist (UTF-8)", "*.m3u8"), ("PLS playlist", "*.pls")], "Playlist.m3u", "m3u") {
                    if let Err(e) = self.pl.save(&p) {
                        error_box(self.hwnd, &format!("Could not save the playlist:\n{e}"));
                    }
                }
            }
            LoadSubtitle => {
                if !self.st.loaded {
                    return;
                }
                let dir = std::path::Path::new(&self.st.path).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
                for f in open_files(self.hwnd, "Load Subtitle", &[("Subtitles", "*.srt;*.ass;*.ssa;*.vtt;*.sub;*.sup;*.idx;*.smi;*.lrc"), ("All files", "*.*")], true, &dir) {
                    self.load_subtitle(&f.to_string_lossy());
                }
            }
            LoadAudio => {
                if !self.st.loaded {
                    return;
                }
                let dir = std::path::Path::new(&self.st.path).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
                for f in open_files(self.hwnd, "Load External Audio", &[("Audio", "*.mka;*.ac3;*.dts;*.eac3;*.aac;*.m4a;*.mp3;*.flac;*.opus;*.ogg;*.wav;*.thd"), ("All files", "*.*")], true, &dir) {
                    self.load_audio(&f.to_string_lossy());
                }
            }
            SaveImage => self.screenshot(true, true),
            SaveImageAuto => self.screenshot(true, false),
            SaveImageNoSubs => self.screenshot(false, false),
            CopyImage => self.copy_image(),
            Properties => {
                if self.st.loaded {
                    crate::dialogs::properties(self);
                }
            }
            ClearRecent => self.s.recent.clear(),
            Close => self.close_file(),
            Exit => unsafe {
                let _ = PostMessageW(self.hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
            },

            // View
            ToggleMenu => {
                self.s.show_menu = !self.s.show_menu;
                if self.s.view != "normal" {
                    self.s.view = "normal".into();
                }
                self.apply_frame_style();
            }
            ToggleSeekBar => {
                self.s.show_seekbar = !self.s.show_seekbar;
                self.layout();
            }
            ToggleControls => {
                self.s.show_controls = !self.s.show_controls;
                self.layout();
            }
            ToggleStatus => {
                self.s.show_status = !self.s.show_status;
                self.layout();
            }
            ToggleInfo => self.set_panel(PanelKind::Info, None),
            ToggleStats => self.set_panel(PanelKind::Stats, None),
            ToggleSubsPanel => self.set_panel(PanelKind::Subtitles, None),
            TogglePlaylist => self.set_panel(PanelKind::Playlist, None),
            ToggleNavigation => self.set_panel(PanelKind::Navigation, None),
            ViewMinimal => self.set_view("minimal"),
            ViewCompact => self.set_view("compact"),
            ViewNormal => self.set_view("normal"),
            Fullscreen => {
                let f = !self.fullscreen;
                self.set_fullscreen(f);
            }
            ExitFullscreen => {
                if self.fullscreen {
                    self.set_fullscreen(false);
                }
            }
            Zoom25 => self.zoom_window(0.25, false, false),
            Zoom50 => self.zoom_window(0.5, false, false),
            Zoom100 => self.zoom_window(1.0, false, false),
            Zoom200 => self.zoom_window(2.0, false, false),
            ZoomFit => self.zoom_window(0.0, true, false),
            ZoomFitLarger => self.zoom_window(0.0, true, true),
            FrameHalf => self.set_frame_mode("half"),
            FrameNormal => self.set_frame_mode("normal"),
            FrameDouble => self.set_frame_mode("double"),
            FrameStretch => self.set_frame_mode("stretch"),
            FrameInside => self.set_frame_mode("inside"),
            FrameOutside => self.set_frame_mode("outside"),
            KeepAspect => {
                self.s.keep_aspect = !self.s.keep_aspect;
                self.apply_frame_mode();
                self.osd(if self.s.keep_aspect { "Keep aspect ratio: on" } else { "Keep aspect ratio: off" });
            }
            AspectDefault => self.set_aspect(""),
            Aspect4x3 => self.set_aspect("4:3"),
            Aspect5x4 => self.set_aspect("5:4"),
            Aspect16x9 => self.set_aspect("16:9"),
            Aspect235 => self.set_aspect("2.35:1"),
            Aspect185 => self.set_aspect("1.85:1"),
            AspectNext => {
                let list = ["", "4:3", "5:4", "16:9", "2.35:1", "1.85:1"];
                let i = list.iter().position(|a| *a == self.s.aspect_override).unwrap_or(0);
                let next = list[(i + 1) % list.len()];
                self.set_aspect(next);
            }
            CropNone => self.set_crop(0.0),
            Crop4x3 => self.set_crop(4.0 / 3.0),
            Crop16x9 => self.set_crop(16.0 / 9.0),
            Crop185 => self.set_crop(1.85),
            Crop235 => self.set_crop(2.35),
            PanLeft => self.pan(-0.02, 0.0),
            PanRight => self.pan(0.02, 0.0),
            PanUp => self.pan(0.0, -0.02),
            PanDown => self.pan(0.0, 0.02),
            PanUpLeft => self.pan(-0.02, -0.02),
            PanUpRight => self.pan(0.02, -0.02),
            PanDownLeft => self.pan(-0.02, 0.02),
            PanDownRight => self.pan(0.02, 0.02),
            PanCenter => {
                if let Some(m) = self.m() {
                    let _ = m.set_f64("video-pan-x", 0.0);
                    let _ = m.set_f64("video-pan-y", 0.0);
                }
            }
            ZoomIn | ZoomOut => {
                if let Some(m) = self.m() {
                    let z = (m.get_f64("video-zoom").unwrap_or(0.0) + if cmd == ZoomIn { 0.05 } else { -0.05 }).clamp(-3.0, 3.0);
                    let _ = m.set_f64("video-zoom", z);
                    self.osd(&format!("Zoom: {:.0}%", 2f64.powf(z) * 100.0));
                }
            }
            WidthInc => self.scale_xy(0.02, 0.0),
            WidthDec => self.scale_xy(-0.02, 0.0),
            HeightInc => self.scale_xy(0.0, 0.02),
            HeightDec => self.scale_xy(0.0, -0.02),
            PanReset => {
                if let Some(m) = self.m() {
                    for p in ["video-pan-x", "video-pan-y"] {
                        let _ = m.set_f64(p, 0.0);
                    }
                    for p in ["video-scale-x", "video-scale-y"] {
                        let _ = m.set_f64(p, 1.0);
                    }
                }
                self.apply_frame_mode();
                self.osd("Video frame: reset");
            }
            RotateCw | RotateCcw => {
                self.rotate = (self.rotate + if cmd == RotateCw { 90 } else { 270 }) % 360;
                self.apply_filters();
                self.osd(&format!("Rotation: {}°", self.rotate));
            }
            FlipH => {
                self.flip_h = !self.flip_h;
                self.apply_filters();
                self.osd(if self.flip_h { "Mirrored" } else { "Mirror: off" });
            }
            FlipV => {
                self.flip_v = !self.flip_v;
                self.apply_filters();
                self.osd(if self.flip_v { "Flipped vertically" } else { "Flip: off" });
            }
            TransformReset => {
                self.rotate = 0;
                self.flip_h = false;
                self.flip_v = false;
                self.apply_filters();
                self.osd("Rotation and flip reset");
            }
            BrightnessUp => {
                self.prop_add("brightness", 1.0, "Brightness", -100.0, 100.0);
            }
            BrightnessDown => {
                self.prop_add("brightness", -1.0, "Brightness", -100.0, 100.0);
            }
            ContrastUp => {
                self.prop_add("contrast", 1.0, "Contrast", -100.0, 100.0);
            }
            ContrastDown => {
                self.prop_add("contrast", -1.0, "Contrast", -100.0, 100.0);
            }
            HueUp => {
                self.prop_add("hue", 1.0, "Hue", -100.0, 100.0);
            }
            HueDown => {
                self.prop_add("hue", -1.0, "Hue", -100.0, 100.0);
            }
            SaturationUp => {
                self.prop_add("saturation", 1.0, "Saturation", -100.0, 100.0);
            }
            SaturationDown => {
                self.prop_add("saturation", -1.0, "Saturation", -100.0, 100.0);
            }
            ColorReset => {
                if let Some(m) = self.m() {
                    for p in ["brightness", "contrast", "hue", "saturation", "gamma"] {
                        let _ = m.set_f64(p, 0.0);
                    }
                }
                self.osd("Colour controls reset");
            }
            ShadersToggle => {
                self.s.shaders_on = !self.s.shaders_on;
                self.apply_shaders();
                let n = self.s.shaders.iter().filter(|s| s.enabled).count();
                self.osd(&if self.s.shaders_on { format!("Shaders: on ({n})") } else { "Shaders: off".into() });
            }
            ShadersSelect => crate::options::show(self, Some("Shaders")),
            OnTopNever => self.set_on_top("never"),
            OnTopAlways => self.set_on_top("always"),
            OnTopPlaying => self.set_on_top("playing"),
            OnTopVideo => self.set_on_top("video"),
            ThemeSystem => self.set_theme("system"),
            ThemeLight => self.set_theme("light"),
            ThemeDark => self.set_theme("dark"),
            OnTopCycle => {
                let next = match self.s.on_top.as_str() {
                    "never" => "always",
                    "always" => "playing",
                    "playing" => "video",
                    _ => "never",
                };
                self.set_on_top(next);
            }
            StatsOverlay => {
                if let Some(m) = self.m() {
                    let _ = m.command(&["script-binding", "stats/display-stats-toggle"]);
                }
            }
            OsdTime => {
                let s = format!("{} / {}", fmt_time(self.st.pos, false), fmt_time(self.st.dur, false));
                self.osd(&s);
            }
            OsdFileName => {
                let n = if self.st.title.is_empty() { Entry::new(&self.st.path).display() } else { self.st.title.clone() };
                self.osd(&n);
            }
            PlayerMenu => crate::menus::show_context_menu(self),
            BossKey => {
                self.set_pause(true);
                if self.fullscreen {
                    self.set_fullscreen(false);
                }
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_MINIMIZE);
                }
            }
            History => crate::dialogs::history(self),
            Options => crate::options::show(self, None),

            // Play
            PlayPause => self.toggle_pause(),
            Play => self.set_pause(false),
            Pause => self.set_pause(true),
            Stop => self.stop(),
            FrameStep => {
                if let Some(m) = self.m() {
                    let _ = m.command(&["frame-step"]);
                }
            }
            FrameStepBack => {
                if let Some(m) = self.m() {
                    let _ = m.command(&["frame-back-step"]);
                }
            }
            SpeedUp => self.change_speed(true),
            SpeedDown => self.change_speed(false),
            SpeedReset => self.set_speed(1.0),
            PitchCorrection => {
                self.s.pitch_correction = !self.s.pitch_correction;
                if let Some(m) = self.m() {
                    let _ = m.set_flag("audio-pitch-correction", self.s.pitch_correction);
                }
                self.osd(if self.s.pitch_correction { "Pitch correction: on" } else { "Pitch correction: off" });
            }
            AbSetA => {
                if let Some(m) = self.m() {
                    let _ = m.set_f64("ab-loop-a", self.st.pos);
                }
                self.osd(&format!("A-B repeat: A = {}", fmt_time(self.st.pos, true)));
            }
            AbSetB => {
                if let Some(m) = self.m() {
                    let _ = m.set_f64("ab-loop-b", self.st.pos);
                }
                self.osd(&format!("A-B repeat: B = {}", fmt_time(self.st.pos, true)));
            }
            AbClear => {
                if let Some(m) = self.m() {
                    let _ = m.set_str("ab-loop-a", "no");
                    let _ = m.set_str("ab-loop-b", "no");
                }
                self.osd("A-B repeat: off");
            }
            AudioNext => self.cycle_track("audio", "aid", true),
            AudioPrev => self.cycle_track("audio", "aid", false),
            AudioDelayPlus | AudioDelayMinus => {
                let step = self.s.audio_delay_step_ms as f64 / 1000.0 * if cmd == AudioDelayPlus { 1.0 } else { -1.0 };
                if let Some(m) = self.m() {
                    let v = m.get_f64("audio-delay").unwrap_or(0.0) + step;
                    let _ = m.set_f64("audio-delay", v);
                    self.osd(&format!("Audio delay: {:.0} ms", v * 1000.0));
                }
            }
            AudioDelayReset => {
                if let Some(m) = self.m() {
                    let _ = m.set_f64("audio-delay", 0.0);
                }
                self.osd("Audio delay: 0 ms");
            }
            SubNext => self.cycle_track("sub", "sid", true),
            SubPrev => self.cycle_track("sub", "sid", false),
            SubToggle => {
                self.s.sub_visible = !self.s.sub_visible;
                if let Some(m) = self.m() {
                    let _ = m.set_flag("sub-visibility", self.s.sub_visible);
                }
                self.osd(if self.s.sub_visible { "Subtitles: shown" } else { "Subtitles: hidden" });
            }
            SubDelayPlus | SubDelayMinus | SubDelayFinePlus | SubDelayFineMinus => {
                let ms = if matches!(cmd, SubDelayFinePlus | SubDelayFineMinus) { 100.0 } else { self.s.sub_delay_step_ms as f64 };
                let sign = if matches!(cmd, SubDelayPlus | SubDelayFinePlus) { 1.0 } else { -1.0 };
                if let Some(m) = self.m() {
                    let v = m.get_f64("sub-delay").unwrap_or(0.0) + sign * ms / 1000.0;
                    let _ = m.set_f64("sub-delay", v);
                    self.osd(&format!("Subtitle delay: {:.0} ms", v * 1000.0));
                }
            }
            SubDelayReset => {
                if let Some(m) = self.m() {
                    let _ = m.set_f64("sub-delay", 0.0);
                }
                self.osd("Subtitle delay: 0 ms");
            }
            SubSeekPrev | SubSeekNext => {
                if let Some(m) = self.m() {
                    let _ = m.command(&["sub-seek", if cmd == SubSeekNext { "1" } else { "-1" }]);
                }
            }
            SubSizeUp | SubSizeDown => {
                if let Some(m) = self.m() {
                    let v = (m.get_f64("sub-scale").unwrap_or(1.0) + if cmd == SubSizeUp { 0.1 } else { -0.1 }).clamp(0.1, 5.0);
                    let _ = m.set_f64("sub-scale", v);
                    self.osd(&format!("Subtitle size: {:.0}%", v * 100.0));
                }
            }
            SubPosUp | SubPosDown => {
                if let Some(m) = self.m() {
                    let v = (m.get_f64("sub-pos").unwrap_or(100.0) + if cmd == SubPosUp { -1.0 } else { 1.0 }).clamp(0.0, 150.0);
                    let _ = m.set_f64("sub-pos", v);
                    self.osd(&format!("Subtitle position: {v:.0}"));
                }
            }
            SecondarySubNext => {
                let subs: Vec<i64> = self.st.tracks.iter().filter(|t| t.kind == "sub").map(|t| t.id).collect();
                if subs.is_empty() {
                    return;
                }
                let cur = self.m().and_then(|m| m.get_i64("secondary-sid")).unwrap_or(0);
                let pos = subs.iter().position(|&i| i == cur);
                let next = match pos {
                    None => Some(subs[0]),
                    Some(p) if p + 1 < subs.len() => Some(subs[p + 1]),
                    _ => None,
                };
                if let Some(m) = self.m() {
                    let _ = m.set_str("secondary-sid", &next.map(|n| n.to_string()).unwrap_or_else(|| "no".into()));
                }
                self.osd(&format!("Secondary subtitles: {}", next.map(|n| n.to_string()).unwrap_or_else(|| "off".into())));
            }
            SubStyle => crate::options::show(self, Some("Default Style")),
            VideoNext => self.cycle_track("video", "vid", true),
            VolumeUp => self.change_volume(self.s.volume_step),
            VolumeDown => self.change_volume(-self.s.volume_step),
            Mute => {
                let m_ = !self.st.mute;
                if let Some(m) = self.m() {
                    let _ = m.set_flag("mute", m_);
                }
                self.st.mute = m_;
                self.osd(if m_ { "Mute: on" } else { "Mute: off" });
                invalidate(self.tools);
            }
            VolumeBoostUp | VolumeBoostDown => {
                let v = if cmd == VolumeBoostUp { (self.s.volume_max + 50).min(1000) } else { self.s.volume_max.saturating_sub(50).max(100) };
                self.s.volume_max = v;
                if let Some(m) = self.m() {
                    let _ = m.set_str("volume-max", &v.to_string());
                }
                if self.st.volume > v as f64 {
                    self.set_volume(v as f64);
                }
                self.osd(&format!("Volume boost: up to {v}%"));
            }
            Normalize => {
                self.s.normalize = !self.s.normalize;
                self.apply_filters();
                self.osd(if self.s.normalize { "Normalize volume: on" } else { "Normalize volume: off" });
            }
            DownmixAuto | DownmixStereo | DownmixMono => {
                let v = match cmd {
                    DownmixStereo => "stereo",
                    DownmixMono => "mono",
                    _ => "auto-safe",
                };
                self.s.audio_channels = v.into();
                if let Some(m) = self.m() {
                    let _ = m.set_str("audio-channels", v);
                }
                self.osd(&format!("Audio channels: {}", if v == "auto-safe" { "as in file" } else { v }));
            }
            HwDecToggle => {
                self.s.hwdec = if self.s.hwdec == "no" { "auto-safe".into() } else { "no".into() };
                self.apply_filters();
                self.osd(if self.s.hwdec == "no" { "Hardware decoding: off" } else { "Hardware decoding: on" });
            }
            Deinterlace => {
                self.s.deinterlace = if self.s.deinterlace == "yes" { "no".into() } else { "yes".into() };
                if let Some(m) = self.m() {
                    let _ = m.set_str("deinterlace", &self.s.deinterlace);
                }
                self.osd(if self.s.deinterlace == "yes" { "Deinterlace: on" } else { "Deinterlace: off" });
            }
            LoopFile => {
                self.s.loop_mode = if self.s.loop_mode == "file" { "off".into() } else { "file".into() };
                self.apply_loop();
                self.osd(if self.s.loop_mode == "file" { "Repeat: file" } else { "Repeat: off" });
            }
            LoopPlaylist => {
                self.s.loop_mode = if self.s.loop_mode == "playlist" { "off".into() } else { "playlist".into() };
                self.apply_loop();
                self.osd(if self.s.loop_mode == "playlist" { "Repeat: playlist" } else { "Repeat: off" });
            }
            Shuffle => {
                self.s.shuffle = !self.s.shuffle;
                self.pl.set_shuffle(self.s.shuffle);
                self.osd(if self.s.shuffle { "Shuffle: on" } else { "Shuffle: off" });
            }
            AfterNothing => self.s.after_playback = "nothing".into(),
            AfterNext => self.s.after_playback = "next".into(),
            AfterClose => self.s.after_playback = "close".into(),
            AfterExit => self.s.after_playback = "exit".into(),

            // Navigate
            Previous => self.go_prev(true),
            Next => self.go_next(true),
            PrevFile => self.go_prev(false),
            NextFile => self.go_next(false),
            PrevChapter => {
                if let Some(m) = self.m() {
                    let _ = m.command(&["add", "chapter", "-1"]);
                }
            }
            NextChapter => {
                if let Some(m) = self.m() {
                    let _ = m.command(&["add", "chapter", "1"]);
                }
            }
            JumpBackSmall => self.seek_rel(-small, None),
            JumpFwdSmall => self.seek_rel(small, None),
            JumpBackMedium => self.seek_rel(-medium, None),
            JumpFwdMedium => self.seek_rel(medium, None),
            JumpBackLarge => self.seek_rel(-large, None),
            JumpFwdLarge => self.seek_rel(large, None),
            JumpBackKey => self.seek_rel(-medium, Some(true)),
            JumpFwdKey => self.seek_rel(medium, Some(true)),
            JumpStart => {
                if self.st.loaded {
                    self.seek_abs(0.0, true);
                }
            }
            GoTo => {
                if self.st.loaded {
                    if let Some(t) = crate::dialogs::goto(self) {
                        self.seek_abs(t, true);
                    }
                }
            }

            // Favorites
            FavAdd => crate::dialogs::add_favorite(self),
            FavOrganize => crate::dialogs::organize_favorites(self),

            // Help
            HelpKeys => crate::options::show(self, Some("Keys")),
            HelpHome => shell_open("https://github.com/zheerkhalid/playforge"),
            HelpDeveloper => shell_open("https://zheer.dev"),
            HelpLicenses => crate::dialogs::licenses(self.hwnd),
            About => crate::dialogs::about(self),
        }
        invalidate(self.tools);
        invalidate(self.status);
    }

    /// WM_COMMAND from menus (static commands and the dynamic ranges).
    pub fn on_menu_command(&mut self, id: u16) {
        if let Some(cmd) = commands::from_menu_id(id) {
            self.exec(cmd);
            return;
        }
        let in_range = |base: u16| id >= base && id <= base + RANGE;
        if in_range(RECENT_BASE) {
            if let Some(p) = self.s.recent.get((id - RECENT_BASE) as usize).cloned() {
                self.open_paths(&[p]);
            }
        } else if in_range(AUDIO_BASE) {
            if let Some(m) = self.m() {
                let _ = m.set_i64("aid", (id - AUDIO_BASE) as i64);
            }
            self.read_tracks();
            crate::panels::refresh_all(self);
        } else if in_range(SUB_BASE) {
            let n = id - SUB_BASE;
            if let Some(m) = self.m() {
                let _ = if n == 0 { m.set_str("sid", "no") } else { m.set_i64("sid", n as i64) };
            }
            self.read_tracks();
            crate::panels::refresh_all(self);
        } else if in_range(SUB2_BASE) {
            let n = id - SUB2_BASE;
            if let Some(m) = self.m() {
                let _ = if n == 0 { m.set_str("secondary-sid", "no") } else { m.set_i64("secondary-sid", n as i64) };
            }
        } else if in_range(VIDEO_BASE) {
            let n = id - VIDEO_BASE;
            if let Some(m) = self.m() {
                let _ = if n == 0 { m.set_str("vid", "no") } else { m.set_i64("vid", n as i64) };
            }
        } else if in_range(CHAPTER_BASE) {
            if let Some(m) = self.m() {
                let _ = m.set_i64("chapter", (id - CHAPTER_BASE) as i64);
            }
        } else if in_range(FAV_BASE) {
            if let Some(f) = self.s.favorites.get((id - FAV_BASE) as usize).cloned() {
                self.open_paths(std::slice::from_ref(&f.path));
                if f.position > 0.0 {
                    self.resume_pending = Some(f.position);
                    if let Some(m) = self.m() {
                        let _ = m.set_str("start", &format!("{:.3}", f.position));
                        let _ = m.command(&["loadfile", &f.path, "replace"]);
                    }
                }
            }
        } else if in_range(SPEED_BASE) {
            if let Some(v) = SPEEDS.get((id - SPEED_BASE) as usize) {
                self.set_speed(*v);
            }
        } else if in_range(DEVICE_BASE) {
            let devs = self.audio_devices();
            if let Some((name, desc)) = devs.get((id - DEVICE_BASE) as usize) {
                self.s.audio_device = name.clone();
                if let Some(m) = self.m() {
                    let _ = m.set_str("audio-device", name);
                }
                self.osd(&format!("Audio device: {desc}"));
            }
        } else if in_range(SHADER_BASE) {
            let i = (id - SHADER_BASE) as usize;
            if let Some(sh) = self.s.shaders.get_mut(i) {
                sh.enabled = !sh.enabled;
            }
            self.s.shaders_on = true;
            self.apply_shaders();
        } else if in_range(PLAYLIST_BASE) {
            self.play_index((id - PLAYLIST_BASE) as usize);
        }
    }

    /// (name, description) of every audio output mpv knows.
    pub fn audio_devices(&self) -> Vec<(String, String)> {
        let mut v = Vec::new();
        if let Some(serde_json::Value::Array(arr)) = self.m().and_then(|m| m.get_json("audio-device-list")) {
            for d in arr {
                let n = d.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                let desc = d.get("description").and_then(|x| x.as_str()).unwrap_or(&n).to_string();
                if !n.is_empty() {
                    v.push((n, desc));
                }
            }
        }
        if v.is_empty() {
            v.push(("auto".into(), "Autoselect device".into()));
        }
        v
    }

    pub fn on_thumb_button(&mut self, id: u16) {
        match id {
            1 => self.exec(Cmd::Previous),
            2 => self.exec(Cmd::PlayPause),
            3 => self.exec(Cmd::Next),
            4 => self.exec(Cmd::Stop),
            _ => {}
        }
    }

    pub fn on_smtc(&mut self, button: i32) {
        // SystemMediaTransportControlsButton values.
        let cmd = match button {
            0 => Cmd::Play,
            1 => Cmd::Pause,
            2 => Cmd::Stop,
            6 => Cmd::Next,
            7 => Cmd::Previous,
            _ => return,
        };
        self.exec_dedup(cmd);
    }

    /// Commands from the web interface: `code` = command index, or special codes.
    pub fn on_remote(&mut self, code: usize, arg: isize) {
        match code {
            0xF000 => self.seek_abs(arg as f64 / 1000.0, true),
            0xF001 => self.set_volume((arg as f64).clamp(0.0, self.s.volume_max as f64)),
            0xF002 => self.play_index(arg as usize),
            c => {
                if let Some(d) = commands::COMMANDS.get(c) {
                    self.exec(d.cmd);
                }
            }
        }
    }

    pub fn update_smtc(&mut self) {
        if let Some(sm) = &self.smtc {
            let title = if self.st.title.is_empty() { Entry::new(&self.st.path).display() } else { self.st.title.clone() };
            sm.update(self.st.loaded, self.st.paused || self.st.stopped, &title, self.st.has_video || !self.st.loaded);
        }
    }

    pub fn update_taskbar_buttons(&mut self) {
        if let Some(tb) = &self.taskbar {
            tb.update_buttons(self.hwnd, self.st.loaded && !self.st.paused && !self.st.stopped);
        }
    }
}

pub fn pictures_dir() -> std::path::PathBuf {
    std::env::var_os("USERPROFILE").map(|p| std::path::PathBuf::from(p).join("Pictures").join("PlayForge")).unwrap_or_else(|| std::env::temp_dir().join("PlayForge"))
}
