//! Playback: creating mpv inside the video window, applying settings to it,
//! opening files and playlists, and turning mpv events into player state.

use crate::app::{App, Track, WM_MPV};
use crate::mpv::{self, Event, Mpv, PropValue};
use crate::playlist::{self, Entry};
use crate::settings::parse_color;
use crate::win::*;
use std::path::Path;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

// Observed property ids.
const P_TIME: u64 = 1;
const P_DUR: u64 = 2;
const P_PAUSE: u64 = 3;
const P_VOL: u64 = 4;
const P_MUTE: u64 = 5;
const P_SPEED: u64 = 6;
const P_EOF: u64 = 7;
const P_IDLE: u64 = 8;
const P_TITLE: u64 = 9;
const P_TRACKS: u64 = 10;
const P_CHAPTERS: u64 = 11;
const P_CHAPTER: u64 = 12;
const P_ABA: u64 = 13;
const P_ABB: u64 = 14;
const P_BUFFER: u64 = 15;
const P_HWDEC: u64 = 16;
const P_SUBTEXT: u64 = 17;
const P_SUBDELAY: u64 = 18;
const P_AUDIODELAY: u64 = 19;
const P_PAUSED_CACHE: u64 = 20;
const P_SEEKABLE: u64 = 21;
const P_VCODEC: u64 = 22;
const P_ACODEC: u64 = 23;
const P_DW: u64 = 24;
const P_DH: u64 = 25;

pub unsafe extern "C" fn wakeup(data: *mut std::ffi::c_void) {
    let hwnd = HWND(data);
    let _ = PostMessageW(hwnd, WM_MPV, WPARAM(0), LPARAM(0));
}

/// Files in a row that may fail to open before the playlist stops skipping ahead.
pub const MAX_ERROR_STREAK: u32 = 25;

/// Files handed over within this time of the last ones belong to the same selection.
const BURST: Duration = Duration::from_millis(1000);

/// Splits (subtitle files, everything else).
fn split_subtitles(paths: &[String]) -> (Vec<String>, Vec<String>) {
    paths.iter().cloned().partition(|p| playlist::is_subtitle(p) && !playlist::is_url(p) && !Path::new(p).is_dir())
}

/// Is `sub` named after `video` ("Film.mkv" and "Film.en.srt")?
fn names_match(video: &str, sub: &str) -> bool {
    let stem = |p: &str| Path::new(p).file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    let (v, s) = (stem(video), stem(sub));
    !v.is_empty() && s.strip_prefix(&v).is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric()))
}

fn yes(b: bool) -> String {
    if b { "yes" } else { "no" }.to_string()
}

/// Turns "#AARRGGBB"/"#RRGGBB" into mpv's colour syntax ("#AARRGGBB").
fn mpv_color(s: &str) -> String {
    let (r, g, b, a) = parse_color(s).unwrap_or((255, 255, 255, 255));
    format!("#{a:02X}{r:02X}{g:02X}{b:02X}")
}

impl App {
    pub fn init_player(&mut self) {
        if let Err(e) = mpv::ensure_loaded() {
            self.mpv_error = Some(e);
            invalidate(self.video);
            return;
        }
        let wid = (self.video.0 as isize).to_string();
        let mut opts: Vec<(&str, String)> = vec![
            ("wid", wid),
            ("idle", "yes".into()),
            ("keep-open", "yes".into()),
            ("force-window", "no".into()),
            ("input-default-bindings", "no".into()),
            ("input-builtin-bindings", "no".into()),
            ("input-vo-keyboard", "no".into()),
            ("input-cursor", "no".into()),
            ("cursor-autohide", "no".into()),
            ("osc", "no".into()),
            ("load-osd-console", "no".into()),
            ("load-console", "no".into()),
            ("load-select", "no".into()),
            ("load-context-menu", "no".into()),
            ("load-positioning", "no".into()),
            ("load-commands", "no".into()),
            ("load-auto-profiles", "no".into()),
            ("load-stats-overlay", "yes".into()),
            // No user scripts, and no IPC socket another process could drive mpv through.
            ("load-scripts", "no".into()),
            ("input-ipc-server", "".into()),
            // Entries inside playlists mpv opens itself must not use unsafe protocols.
            ("load-unsafe-playlists", "no".into()),
            ("terminal", "no".into()),
            ("config", "no".into()),
            ("osd-bar", "yes".into()),
            ("screenshot-sw", "no".into()),
            ("ytdl", "yes".into()),
            ("reset-on-next-file", "speed,video-aspect-override,video-zoom,video-pan-x,video-pan-y,ab-loop-a,ab-loop-b".into()),
        ];
        opts.extend(self.mpv_options());
        if crate::selftest::active() || self.screenshot_out.is_some() {
            // Tests and captures make no sound.
            opts.push(("ao", "null".into()));
        }
        if self.s.log_to_file && !self.demo {
            opts.push(("log-file", crate::settings::settings_dir().join("mpv.log").to_string_lossy().to_string()));
        }
        // Extra options typed by the user on the Advanced page ("name=value" lines).
        let extra: Vec<(String, String)> = self
            .s
            .extra_mpv_options
            .lines()
            .filter_map(|l| {
                let l = l.trim().trim_start_matches("--");
                if l.is_empty() || l.starts_with('#') {
                    return None;
                }
                let (k, v) = l.split_once('=').unwrap_or((l, "yes"));
                Some((k.trim().to_string(), v.trim().to_string()))
            })
            .collect();
        let mut all: Vec<(&str, String)> = opts;
        for (k, v) in &extra {
            all.push((k.as_str(), v.clone()));
        }
        match Mpv::new(&all) {
            Ok(m) => {
                for (id, name, fmt) in [
                    (P_TIME, "time-pos", mpv::FORMAT_DOUBLE),
                    (P_DUR, "duration", mpv::FORMAT_DOUBLE),
                    (P_PAUSE, "pause", mpv::FORMAT_FLAG),
                    (P_VOL, "volume", mpv::FORMAT_DOUBLE),
                    (P_MUTE, "mute", mpv::FORMAT_FLAG),
                    (P_SPEED, "speed", mpv::FORMAT_DOUBLE),
                    (P_EOF, "eof-reached", mpv::FORMAT_FLAG),
                    (P_IDLE, "idle-active", mpv::FORMAT_FLAG),
                    (P_TITLE, "media-title", mpv::FORMAT_STRING),
                    (P_TRACKS, "track-list", mpv::FORMAT_NONE),
                    (P_CHAPTERS, "chapter-list", mpv::FORMAT_NONE),
                    (P_CHAPTER, "chapter", mpv::FORMAT_INT64),
                    (P_ABA, "ab-loop-a", mpv::FORMAT_DOUBLE),
                    (P_ABB, "ab-loop-b", mpv::FORMAT_DOUBLE),
                    (P_BUFFER, "cache-buffering-state", mpv::FORMAT_INT64),
                    (P_HWDEC, "hwdec-current", mpv::FORMAT_STRING),
                    (P_SUBTEXT, "sub-text", mpv::FORMAT_STRING),
                    (P_SUBDELAY, "sub-delay", mpv::FORMAT_DOUBLE),
                    (P_AUDIODELAY, "audio-delay", mpv::FORMAT_DOUBLE),
                    (P_PAUSED_CACHE, "paused-for-cache", mpv::FORMAT_FLAG),
                    (P_SEEKABLE, "seekable", mpv::FORMAT_FLAG),
                    (P_VCODEC, "video-codec", mpv::FORMAT_STRING),
                    (P_ACODEC, "audio-codec-name", mpv::FORMAT_STRING),
                    (P_DW, "dwidth", mpv::FORMAT_INT64),
                    (P_DH, "dheight", mpv::FORMAT_INT64),
                ] {
                    m.observe(id, name, fmt);
                }
                m.request_log("warn");
                m.set_wakeup(wakeup, self.hwnd.0);
                let _ = m.set_f64("volume", if self.s.remember_volume { self.s.volume } else { 100.0 });
                let _ = m.set_flag("mute", self.s.remember_volume && self.s.mute);
                self.st.volume = m.get_f64("volume").unwrap_or(100.0);
                self.mpv = Some(m);
                self.apply_runtime();
            }
            Err(e) => self.mpv_error = Some(e),
        }
        invalidate(self.video);
    }

    /// Options derived from settings (used at start and, via set_str, at run time).
    pub fn mpv_options(&self) -> Vec<(&'static str, String)> {
        let s = &self.s;
        let mut v: Vec<(&'static str, String)> = vec![
            ("vo", s.vo.clone()),
            ("gpu-api", s.gpu_api.clone()),
            ("hwdec", s.hwdec.clone()),
            ("hwdec-codecs", if s.hwdec_codecs.trim().is_empty() { "all".into() } else { s.hwdec_codecs.clone() }),
            ("video-sync", s.video_sync.clone()),
            ("interpolation", yes(s.interpolation)),
            ("deband", yes(s.deband)),
            ("deinterlace", s.deinterlace.clone()),
            ("stop-screensaver", yes(s.inhibit_sleep)),
            ("scale", s.scale.clone()),
            ("tone-mapping", s.tone_mapping.clone()),
            ("hdr-compute-peak", yes(s.hdr_peak_detect)),
            ("icc-profile-auto", yes(s.icc_auto)),
            ("framedrop", s.framedrop.clone()),
            ("cache", s.cache.clone()),
            ("cache-secs", s.cache_secs.to_string()),
            ("demuxer-max-bytes", format!("{}MiB", s.demuxer_max_mb)),
            ("network-timeout", s.network_timeout.to_string()),
            ("audio-device", s.audio_device.clone()),
            ("audio-channels", s.audio_channels.clone()),
            ("audio-exclusive", yes(s.audio_exclusive)),
            ("audio-file-auto", s.audio_file_auto.clone()),
            ("volume-max", s.volume_max.to_string()),
            ("audio-pitch-correction", yes(s.pitch_correction)),
            ("alang", s.audio_lang.clone()),
            ("slang", s.sub_lang.clone()),
            ("sub-auto", s.sub_auto.clone()),
            ("sub-file-paths", s.sub_paths.replace(',', ";")),
            ("sub-codepage", if s.sub_codepage.is_empty() { "auto".into() } else { s.sub_codepage.clone() }),
            ("sub-fix-timing", yes(s.sub_fix_timing)),
            ("sub-font", s.sub_font.clone()),
            ("sub-font-size", s.sub_size.to_string()),
            ("sub-color", mpv_color(&s.sub_color)),
            ("sub-border-color", mpv_color(&s.sub_border_color)),
            ("sub-outline-color", mpv_color(&s.sub_border_color)),
            ("sub-border-size", s.sub_border.to_string()),
            ("sub-outline-size", s.sub_border.to_string()),
            ("sub-shadow-offset", s.sub_shadow.to_string()),
            ("sub-bold", yes(s.sub_bold)),
            ("sub-pos", s.sub_pos.to_string()),
            ("sub-margin-y", s.sub_margin_y.to_string()),
            ("sub-border-style", if s.sub_back_box { "background-box".into() } else { "outline-and-shadow".into() }),
            ("sub-back-color", mpv_color(&s.sub_back_color)),
            ("sub-ass-override", s.sub_override_ass.clone()),
            ("secondary-sub-pos", if s.secondary_sub_top { "10".into() } else { "90".into() }),
            ("osd-font", s.osd_font.clone()),
            ("osd-font-size", s.osd_size.to_string()),
            ("osd-color", mpv_color(&s.osd_color)),
            ("osd-border-color", mpv_color(&s.osd_border_color)),
            ("osd-outline-color", mpv_color(&s.osd_border_color)),
            ("osd-duration", s.osd_duration_ms.to_string()),
            ("osd-level", if s.osd_enabled { "1".into() } else { "0".into() }),
            ("screenshot-format", s.screenshot_format.clone()),
            ("screenshot-jpeg-quality", s.screenshot_jpeg_quality.to_string()),
            ("screenshot-template", s.screenshot_template.clone()),
            ("hr-seek", if s.fast_seek { "default".into() } else { "yes".into() }),
            ("keepaspect", yes(s.keep_aspect)),
            ("video-aspect-override", if s.aspect_override.is_empty() { "-1".into() } else { s.aspect_override.clone() }),
            ("background-color", mpv_color(&s.background_color)),
            ("background", "color".into()),
        ];
        if !s.screenshot_dir.is_empty() {
            v.push(("screenshot-directory", s.screenshot_dir.clone()));
        }
        v
    }

    /// Re-applies every setting to a running mpv (after the Options dialog).
    pub fn apply_runtime(&mut self) {
        let opts = self.mpv_options();
        if let Some(m) = &self.mpv {
            for (k, v) in &opts {
                if *k == "vo" && m.get_str("vo").as_deref() == Some(v.as_str()) {
                    continue;
                }
                let _ = m.set_str(k, v);
            }
            let _ = m.set_flag("sub-visibility", self.s.sub_visible);
        }
        self.apply_shaders();
        self.apply_filters();
        self.apply_frame_mode();
        self.apply_loop();
    }

    pub fn apply_shaders(&self) {
        if let Some(m) = &self.mpv {
            let list: Vec<String> = if self.s.shaders_on { self.s.shaders.iter().filter(|s| s.enabled && Path::new(&s.path).is_file()).map(|s| s.path.clone()).collect() } else { Vec::new() };
            let _ = m.command(&["change-list", "glsl-shaders", "clr", ""]);
            for p in list {
                let _ = m.command(&["change-list", "glsl-shaders", "append", &p]);
            }
        }
    }

    /// Video filters (flip, crop) and audio filters (normalisation).
    pub fn apply_filters(&self) {
        let Some(m) = &self.mpv else { return };
        let mut vf: Vec<String> = Vec::new();
        if self.crop > 0.0 {
            let r = format!("{:.4}", self.crop);
            vf.push(format!("@pfcrop:lavfi=[crop=w=min(iw\\,ih*{r}):h=min(ih\\,iw/{r})]"));
        }
        if self.flip_h {
            vf.push("@pfhflip:lavfi=[hflip]".into());
        }
        if self.flip_v {
            vf.push("@pfvflip:lavfi=[vflip]".into());
        }
        let _ = m.set_str("vf", &vf.join(","));
        // Filters need decoded frames in memory: switch to the copy-back variant meanwhile.
        let hw = if vf.is_empty() || self.s.hwdec == "no" { self.s.hwdec.clone() } else { "auto-copy-safe".to_string() };
        let _ = m.set_str("hwdec", &hw);
        let af = if self.s.normalize { "@pfnorm:lavfi=[dynaudnorm=f=250:g=15:p=0.9]" } else { "" };
        let _ = m.set_str("af", af);
        let _ = m.set_i64("video-rotate", self.rotate);
    }

    /// Video frame mode (MPC's Video Frame menu) mapped to mpv's scaling options.
    pub fn apply_frame_mode(&self) {
        let Some(m) = &self.mpv else { return };
        let mode = self.s.video_frame.as_str();
        let _ = m.set_flag("keepaspect", self.s.keep_aspect && mode != "stretch");
        let _ = m.set_f64("panscan", if mode == "outside" { 1.0 } else { 0.0 });
        let unscaled = matches!(mode, "half" | "normal" | "double");
        let _ = m.set_str("video-unscaled", if unscaled { "yes" } else { "no" });
        let zoom = match mode {
            "half" => -1.0,
            "double" => 1.0,
            _ => 0.0,
        };
        let _ = m.set_f64("video-zoom", zoom);
    }

    pub fn apply_loop(&self) {
        if let Some(m) = &self.mpv {
            let _ = m.set_str("loop-file", if self.s.loop_mode == "file" { "inf" } else { "no" });
        }
    }

    // ------------------------------------------------------------------
    // Opening

    /// Opens files/folders/URLs/playlists, replacing the playlist.
    pub fn open_paths(&mut self, paths: &[String]) {
        if paths.is_empty() {
            return;
        }
        let (subs, media) = split_subtitles(paths);
        if media.is_empty() {
            // Only subtitles: they belong to the film that is playing.
            self.add_paths(paths, true);
            return;
        }
        let paths = &media;
        let single_local = paths.len() == 1 && Path::new(&paths[0]).is_file() && playlist::is_media(&paths[0]);
        let owner = (single_local || (paths.len() == 1 && playlist::is_url(&paths[0]))).then(|| paths[0].clone());
        self.open_subs = subs.into_iter().map(|s| (owner.clone(), s)).collect();
        self.error_streak = 0;
        self.store_position();
        self.pl.clear();
        self.add_paths(paths, true);
        if single_local && self.s.auto_load_folder && self.pl.len() == 1 {
            // Load the other files of the folder too, so Next/Previous walk through them.
            let p = Path::new(&paths[0]);
            if let Some(dir) = p.parent() {
                let is_audio = playlist::AUDIO_EXTS.contains(&playlist::ext_of(&paths[0]).as_str());
                let sibs: Vec<String> = playlist::scan_folder(dir, false).into_iter().filter(|f| playlist::AUDIO_EXTS.contains(&playlist::ext_of(f).as_str()) == is_audio).collect();
                if sibs.len() > 1 {
                    let target = paths[0].to_lowercase();
                    self.pl.clear();
                    self.pl.extend(sibs.iter().map(|f| Entry::new(f)));
                    let idx = self.pl.entries.iter().position(|e| e.path.to_lowercase() == target).unwrap_or(0);
                    self.refresh_playlist_panel();
                    self.play_index(idx);
                    return;
                }
            }
        }
        self.refresh_playlist_panel();
        if !self.pl.is_empty() {
            let first = if self.pl.shuffle { self.pl.next_index(false).unwrap_or(0) } else { 0 };
            self.play_index(first);
        }
    }

    /// Appends to the playlist. With `quiet`, does not start playback.
    pub fn add_paths(&mut self, paths: &[String], quiet: bool) {
        let was_empty = self.pl.is_empty();
        let (subs, paths) = split_subtitles(paths);
        if !subs.is_empty() {
            if paths.is_empty() && self.st.loaded {
                for s in &subs {
                    self.load_subtitle(s);
                }
            } else if paths.is_empty() && self.st.opening {
                let owner = Some(self.st.path.clone());
                self.open_subs.extend(subs.into_iter().map(|s| (owner.clone(), s)));
            } else if paths.is_empty() {
                self.set_status_msg("Open a video first, then its subtitles");
            } else {
                // Each goes with the video of the same name when that one plays.
                self.open_subs.extend(subs.into_iter().map(|s| (None, s)));
            }
        }
        for p in &paths {
            let path = Path::new(p);
            if path.is_dir() {
                if let Some(items) = playlist::disc_folder_items(path, self.has_bluray()) {
                    self.pl.extend(items.iter().map(|f| Entry::new(f)));
                    continue;
                }
                self.pl.extend(playlist::scan_folder(path, true).iter().map(|f| Entry::new(f)));
            } else if playlist::is_playlist_file(p) && !playlist::is_url(p) {
                match playlist::load_playlist_tree(path) {
                    Ok(items) => self.pl.extend(items.into_iter().map(|(f, t)| Entry { path: f, title: t, duration: None })),
                    Err(e) => self.set_status_msg(&format!("Cannot read playlist: {e}")),
                }
            } else {
                self.pl.add(p);
            }
        }
        self.refresh_playlist_panel();
        if !quiet && was_empty && !self.pl.is_empty() && !self.st.loaded {
            self.play_index(self.pl.next_index(false).unwrap_or(0));
        }
    }

    /// Files another PlayForge process handed over. Explorer starts one process for
    /// each selected file: what arrives right after the last one belongs together.
    pub fn open_handed_over(&mut self, paths: &[String]) {
        let now = Instant::now();
        let together = self.burst.as_ref().is_some_and(|(t, _)| now.duration_since(*t) < BURST);
        if !together {
            self.open_paths(paths);
            self.burst = Some((Instant::now(), paths.to_vec()));
            return;
        }
        let Some((_, mut all)) = self.burst.take() else { return };
        all.extend(paths.iter().cloned());
        let (subs, mut media) = split_subtitles(&all);
        // They arrive in no particular order.
        media.sort_by(|a, b| playlist::natural_cmp(a, b));
        media.dedup();
        let playing = self.pl.current.and_then(|c| self.pl.entries.get(c)).cloned();
        if media.is_empty() || playing.is_none() {
            self.open_paths(&all);
        } else {
            // What plays goes on playing; only the list around it is made again.
            self.pl.clear();
            self.add_paths(&media, true);
            if let Some(e) = playing {
                let i = self.pl.entries.iter().position(|x| x.path.eq_ignore_ascii_case(&e.path)).unwrap_or_else(|| {
                    self.pl.add_entry(e);
                    self.pl.len() - 1
                });
                self.pl.select(i);
            }
            let owner = if media.len() == 1 { Some(self.st.path.clone()) } else { None };
            self.open_subs = subs.into_iter().map(|s| (owner.clone(), s)).collect();
            if self.st.loaded {
                self.add_open_subs();
            }
            self.refresh_playlist_panel();
        }
        self.burst = Some((Instant::now(), all));
    }

    /// Loads the subtitle files that were opened together with this video.
    fn add_open_subs(&mut self) {
        let mut select = true;
        for (owner, sub) in self.open_subs.clone() {
            let mine = match &owner {
                Some(p) => p.eq_ignore_ascii_case(&self.st.path),
                None => names_match(&self.st.path, &sub),
            };
            if !mine {
                continue;
            }
            let there = self.st.tracks.iter().find(|t| t.kind == "sub" && t.external_filename.replace('/', "\\").eq_ignore_ascii_case(&sub.replace('/', "\\"))).map(|t| t.id);
            let Some(m) = &self.mpv else { return };
            match there {
                // mpv found it by itself already.
                Some(id) if select => {
                    let _ = m.set_i64("sid", id);
                }
                Some(_) => {}
                None => {
                    if let Err(e) = m.command(&["sub-add", &sub, if select { "select" } else { "auto" }]) {
                        self.set_status_msg(&format!("Cannot load subtitle: {e}"));
                        continue;
                    }
                }
            }
            select = false;
        }
        self.read_tracks();
    }

    pub fn has_bluray(&self) -> bool {
        self.mpv.as_ref().and_then(|m| m.get_str("protocol-list")).map(|p| p.split(',').any(|x| x == "bd")).unwrap_or(false)
    }

    pub fn play_index(&mut self, idx: usize) {
        let Some(e) = self.pl.entries.get(idx).cloned() else { return };
        self.store_position();
        self.preview_close();
        // Until the new file is loaded there is no position to remember for it.
        self.st.loaded = false;
        self.st.eof = false;
        self.st.pos = 0.0;
        self.st.dur = 0.0;
        self.pl.select(idx);
        self.st.path = e.path.clone();
        self.st.title = e.title.clone().unwrap_or_default();
        self.st.opening = true;
        self.st.error = None;
        self.st.stopped = false;
        self.st.reconfigured_for.clear();
        self.crop = 0.0;
        self.flip_h = false;
        self.flip_v = false;
        self.rotate = 0;
        let resume = if self.s.remember_position && !playlist::is_url(&e.path) { self.hist.resume_position(&e.path) } else { None };
        self.refresh_playlist_panel();
        self.update_title();
        let Some(m) = &self.mpv else {
            self.st.opening = false;
            invalidate(self.video);
            return;
        };
        let _ = m.set_str("start", &resume.map(|p| format!("{p:.3}")).unwrap_or_else(|| "none".into()));
        let _ = m.set_flag("pause", !self.s.autoplay && !self.demo);
        if let Err(err) = m.command(&["loadfile", &e.path, "replace"]) {
            self.st.error = Some(err);
            self.st.opening = false;
        }
        let _ = m.set_str("vf", "");
        if let Some(p) = resume {
            self.set_status_msg(&format!("Resuming at {}", fmt_time(p, false)));
        }
        if !self.demo && self.s.keep_history {
            self.s.add_recent(&e.path);
        }
        invalidate(self.status);
    }

    /// Saves the current position for "resume" (called often and on close).
    pub fn store_position(&mut self) {
        // Stop rewinds; the position from before it was stored then.
        if !self.st.loaded || self.st.stopped || self.st.path.is_empty() || playlist::is_url(&self.st.path) || self.demo || !self.s.keep_history {
            return;
        }
        let pos = if self.st.eof { 0.0 } else { self.st.pos };
        let min = self.s.resume_min_seconds as f64;
        let path = self.st.path.clone();
        self.hist.set_position(&path, if self.s.remember_position { pos } else { 0.0 }, self.st.dur, min);
    }

    pub fn close_file(&mut self) {
        self.store_position();
        self.preview_close();
        if let Some(m) = &self.mpv {
            let _ = m.command(&["stop"]);
        }
        self.st = crate::app::Play { volume: self.st.volume, mute: self.st.mute, speed: 1.0, ..Default::default() };
        self.pl.unselect();
        self.refresh_playlist_panel();
        crate::panels::refresh_all(self);
        self.update_title();
        self.update_smtc();
        invalidate(self.video);
        invalidate(self.seek);
        invalidate(self.status);
        invalidate(self.tools);
    }

    pub fn load_subtitle(&mut self, path: &str) {
        if let Some(m) = &self.mpv {
            match m.command(&["sub-add", path, "select"]) {
                Ok(()) => self.osd(&format!("Subtitle: {}", Entry::new(path).display())),
                Err(e) => self.set_status_msg(&format!("Cannot load subtitle: {e}")),
            }
        }
    }

    pub fn load_audio(&mut self, path: &str) {
        if let Some(m) = &self.mpv {
            match m.command(&["audio-add", path, "select"]) {
                Ok(()) => self.osd(&format!("Audio: {}", Entry::new(path).display())),
                Err(e) => self.set_status_msg(&format!("Cannot load audio: {e}")),
            }
        }
    }

    // ------------------------------------------------------------------
    // Events

    pub fn drain_events(&mut self) {
        self.preview_events();
        let mut n = 0;
        loop {
            let ev = match &self.mpv {
                Some(m) => m.wait_event(0.0),
                None => None,
            };
            let Some(ev) = ev else { break };
            self.on_event(ev);
            n += 1;
            if n > 2000 {
                // Keep the UI responsive; the rest arrives with the next wake-up.
                if let Some(m) = &self.mpv {
                    m.wakeup();
                }
                break;
            }
        }
    }

    fn on_event(&mut self, ev: Event) {
        match ev {
            Event::StartFile => {
                self.st.opening = true;
                self.st.loaded = false;
                self.st.eof = false;
                invalidate(self.status);
            }
            Event::FileLoaded => self.on_file_loaded(),
            Event::EndFile { reason, error } => {
                if reason == mpv::END_ERROR {
                    let msg = format!("Cannot play {}: {}", Entry::new(&self.st.path).display(), mpv::error_string(error));
                    self.st.error = Some(msg.clone());
                    self.st.opening = false;
                    self.st.loaded = false;
                    self.set_status_msg(&msg);
                    invalidate(self.video);
                    // Skip to the next entry, like a playlist should, but not forever:
                    // a playlist of thousands of missing files would keep the player busy.
                    self.error_streak += 1;
                    if self.error_streak >= MAX_ERROR_STREAK {
                        self.set_status_msg(&format!("Stopped: {MAX_ERROR_STREAK} files in a row could not be played"));
                    } else if let Some(next) = self.pl.next_index(false) {
                        if Some(next) != self.pl.current {
                            self.play_index(next);
                        }
                    }
                }
            }
            Event::VideoReconfig => self.on_video_reconfig(),
            Event::PlaybackRestart => {
                self.st.opening = false;
                invalidate(self.status);
            }
            Event::Property { id, value, .. } => self.on_property(id, value),
            Event::Log { level, prefix, text } => {
                if level == "error" || level == "fatal" {
                    eprintln!("[mpv {prefix}] {text}");
                    crate::selftest::note_error(&format!("{prefix}: {}", text.trim()));
                }
            }
            Event::Shutdown => {}
            _ => {}
        }
    }

    fn on_file_loaded(&mut self) {
        self.error_streak = 0;
        self.st.opening = false;
        self.st.loaded = true;
        self.st.eof = false;
        self.st.error = None;
        if let Some(m) = &self.mpv {
            self.st.title = m.get_str("media-title").unwrap_or_default();
            self.st.dur = m.get_f64("duration").unwrap_or(0.0);
            self.st.pos = m.get_f64("time-pos").unwrap_or(0.0);
            self.st.fps = m.get_f64("container-fps").unwrap_or(0.0);
            if let Some(p) = m.get_str("path") {
                if !p.is_empty() {
                    self.st.path = p;
                }
            }
        }
        let (path, title, dur) = (self.st.path.clone(), self.st.title.clone(), self.st.dur);
        if let Some(c) = self.pl.current {
            if let Some(e) = self.pl.entries.get_mut(c) {
                if dur > 0.0 && e.duration != Some(dur) {
                    e.duration = Some(dur);
                    self.pl.touched();
                }
            }
        }
        if !self.demo && self.s.keep_history {
            self.hist.touch(&path, &title);
        }
        self.read_tracks();
        self.add_open_subs();
        self.read_chapters();
        self.update_title();
        self.apply_filters();
        self.apply_frame_mode();
        if self.s.osd_show_filename {
            let name = if title.is_empty() { Entry::new(&path).display() } else { title };
            if let Some(m) = &self.mpv {
                let _ = m.command(&["show-text", &name, "2000"]);
            }
        }
        self.refresh_playlist_panel();
        crate::panels::refresh_all(self);
        self.update_smtc();
        self.update_taskbar_buttons();
        self.apply_on_top();
        crate::demo::on_file_loaded(self);
        invalidate(self.video);
        invalidate(self.seek);
        invalidate(self.tools);
        invalidate(self.status);
    }

    fn on_video_reconfig(&mut self) {
        self.adopt_all_mpv_windows();
        let (w_, h) = match &self.mpv {
            Some(m) => (m.get_i64("dwidth").unwrap_or(0), m.get_i64("dheight").unwrap_or(0)),
            None => (0, 0),
        };
        self.st.vw = w_;
        self.st.vh = h;
        self.st.has_video = w_ > 0 && h > 0;
        if self.st.has_video && self.st.reconfigured_for != self.st.path {
            self.st.reconfigured_for = self.st.path.clone();
            if !self.fullscreen && self.screenshot_out.is_none() {
                match self.s.auto_zoom.as_str() {
                    "50" => self.zoom_window(0.5, false, false),
                    "100" => self.zoom_window(1.0, false, false),
                    "200" => self.zoom_window(2.0, false, false),
                    "fit" => self.zoom_window(0.0, true, false),
                    "fit_larger" => self.zoom_window(0.0, true, true),
                    _ => {}
                }
            }
        }
        self.apply_on_top();
        invalidate(self.video);
    }

    fn on_property(&mut self, id: u64, v: PropValue) {
        match id {
            P_TIME => self.st.pos = v.as_f64().unwrap_or(0.0),
            P_DUR => {
                self.st.dur = v.as_f64().unwrap_or(0.0);
                invalidate(self.seek);
            }
            P_PAUSE => {
                self.st.paused = v.as_bool().unwrap_or(false);
                invalidate(self.tools);
                invalidate(self.status);
                self.apply_on_top();
                self.update_smtc();
                self.update_taskbar_buttons();
            }
            P_VOL => {
                self.st.volume = v.as_f64().unwrap_or(100.0);
                invalidate(self.tools);
            }
            P_MUTE => {
                self.st.mute = v.as_bool().unwrap_or(false);
                invalidate(self.tools);
            }
            P_SPEED => {
                self.st.speed = v.as_f64().unwrap_or(1.0);
                invalidate(self.status);
            }
            P_EOF => {
                let eof = v.as_bool().unwrap_or(false);
                let was = self.st.eof;
                self.st.eof = eof;
                if eof && !was && self.st.loaded {
                    self.on_end_of_file();
                }
            }
            P_IDLE => {
                if v.as_bool().unwrap_or(false) {
                    self.st.loaded = false;
                    self.st.opening = false;
                    self.st.has_video = false;
                    self.mpv_window = HWND::default();
                    invalidate(self.video);
                }
            }
            P_TITLE => {
                if let Some(t) = v.as_str() {
                    self.st.title = t.to_string();
                    self.update_title();
                }
            }
            P_TRACKS => {
                self.read_tracks();
                crate::panels::refresh_all(self);
            }
            P_CHAPTERS => {
                self.read_chapters();
                crate::panels::refresh_all(self);
            }
            P_CHAPTER => {
                if let PropValue::Int(c) = v {
                    self.st.chapter = c;
                }
            }
            P_ABA => {
                self.st.ab_a = v.as_f64();
                invalidate(self.seek);
            }
            P_ABB => {
                self.st.ab_b = v.as_f64();
                invalidate(self.seek);
            }
            P_BUFFER => {
                self.st.buffering = v.as_f64();
            }
            P_PAUSED_CACHE => {
                if !v.as_bool().unwrap_or(false) {
                    self.st.buffering = None;
                }
                invalidate(self.status);
            }
            P_HWDEC => self.st.hwdec = v.as_str().unwrap_or("").to_string(),
            P_SUBTEXT => {
                self.st.sub_text = v.as_str().unwrap_or("").to_string();
                crate::panels::refresh_sub_text(self);
            }
            P_SUBDELAY => self.st.sub_delay = v.as_f64().unwrap_or(0.0),
            P_AUDIODELAY => self.st.audio_delay = v.as_f64().unwrap_or(0.0),
            P_SEEKABLE => self.st.seekable = v.as_bool().unwrap_or(false),
            P_VCODEC => self.st.video_codec = v.as_str().unwrap_or("").to_string(),
            P_ACODEC => self.st.audio_codec = v.as_str().unwrap_or("").to_string(),
            P_DW | P_DH => {}
            _ => {}
        }
    }

    pub fn read_tracks(&mut self) {
        let Some(m) = &self.mpv else { return };
        let mut tracks = Vec::new();
        if let Some(serde_json::Value::Array(arr)) = m.get_json("track-list") {
            for t in arr {
                let g = |k: &str| t.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
                let b = |k: &str| t.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
                let i = |k: &str| t.get(k).and_then(|v| v.as_i64()).unwrap_or(0);
                tracks.push(Track {
                    id: i("id"),
                    kind: g("type"),
                    title: g("title"),
                    lang: g("lang"),
                    codec: g("codec"),
                    selected: b("selected"),
                    external: b("external"),
                    default: b("default"),
                    forced: b("forced"),
                    channels: g("demux-channels"),
                    w: i("demux-w"),
                    h: i("demux-h"),
                    fps: t.get("demux-fps").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    main_selection: t.get("main-selection").and_then(|v| v.as_i64()).unwrap_or(-1),
                    external_filename: g("external-filename"),
                });
            }
        }
        self.st.tracks = tracks;
    }

    pub fn read_chapters(&mut self) {
        let Some(m) = &self.mpv else { return };
        let mut ch = Vec::new();
        if let Some(serde_json::Value::Array(arr)) = m.get_json("chapter-list") {
            for (i, c) in arr.iter().enumerate() {
                let t = c.get("time").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let title = c.get("title").and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or_else(|| format!("Chapter {}", i + 1));
                ch.push((t, title));
            }
        }
        self.st.chapters = ch;
    }

    fn on_end_of_file(&mut self) {
        // Finished: start from the beginning next time.
        if !self.demo && self.s.keep_history && !playlist::is_url(&self.st.path) {
            let p = self.st.path.clone();
            self.hist.set_position(&p, 0.0, self.st.dur, 1.0);
        }
        if self.demo {
            return;
        }
        let wrap = self.s.loop_mode == "playlist";
        match self.s.after_playback.as_str() {
            "next" => {
                if let Some(n) = self.pl.next_index(wrap) {
                    self.play_index(n);
                    return;
                }
                if self.fullscreen && self.s.fs_exit_at_end {
                    self.set_fullscreen(false);
                }
            }
            "close" => self.close_file(),
            "exit" => unsafe {
                let _ = PostMessageW(self.hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
            },
            _ => {
                if self.fullscreen && self.s.fs_exit_at_end {
                    self.set_fullscreen(false);
                }
            }
        }
        invalidate(self.tools);
    }

    pub fn seek_abs(&mut self, t: f64, exact: bool) {
        if !self.st.loaded {
            return;
        }
        if let Some(m) = &self.mpv {
            let t = t.max(0.0);
            let _ = m.command(&["seek", &format!("{t:.3}"), if exact { "absolute+exact" } else { "absolute+keyframes" }]);
            self.st.pos = t;
            if self.st.stopped {
                self.st.stopped = false;
            }
        }
    }

    pub fn seek_rel(&mut self, secs: f64, keyframes: Option<bool>) {
        if !self.st.loaded {
            return;
        }
        let kf = keyframes.unwrap_or(self.s.fast_seek);
        if let Some(m) = &self.mpv {
            let _ = m.command(&["seek", &format!("{secs:.3}"), if kf { "relative+keyframes" } else { "relative+exact" }]);
        }
        let target = (self.st.pos + secs).clamp(0.0, if self.st.dur > 0.0 { self.st.dur } else { f64::MAX });
        let sign = if secs >= 0.0 { "+" } else { "-" };
        let msg = format!("{} ({sign}{})", fmt_time(target, false), fmt_time(secs.abs(), false));
        self.set_status_msg(&msg);
        if self.s.osd_enabled && self.s.osd_bar {
            if let Some(m) = &self.mpv {
                let _ = m.command(&["show-progress"]);
            }
        }
    }
}

/// "1:02:03" / "02:03" (with tenths when `ms`).
pub fn fmt_time(t: f64, ms: bool) -> String {
    let t = if t.is_finite() { t.max(0.0) } else { 0.0 };
    let total = t as u64;
    let (h, m, s) = (total / 3600, (total / 60) % 60, total % 60);
    let mut out = if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m:02}:{s:02}") };
    if ms {
        out.push_str(&format!(".{:03}", ((t - total as f64) * 1000.0) as u64));
    }
    out
}

/// Parses "1:02:03.5", "62:03", "90" or "1h2m3s" into seconds.
pub fn parse_time(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if s.contains(['h', 'm', 's']) && !s.contains(':') {
        let mut total = 0.0;
        let mut num = String::new();
        for ch in s.chars() {
            match ch {
                '0'..='9' | '.' => num.push(ch),
                'h' | 'm' | 's' => {
                    let v: f64 = num.parse().ok()?;
                    total += v * match ch {
                        'h' => 3600.0,
                        'm' => 60.0,
                        _ => 1.0,
                    };
                    num.clear();
                }
                ' ' => {}
                _ => return None,
            }
        }
        if !num.is_empty() {
            total += num.parse::<f64>().ok()?;
        }
        return Some(total);
    }
    let mut total = 0.0;
    for part in s.split(':') {
        let v: f64 = part.trim().parse().ok()?;
        if v < 0.0 {
            return None;
        }
        total = total * 60.0 + v;
    }
    Some(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_formats() {
        assert_eq!(fmt_time(0.0, false), "00:00");
        assert_eq!(fmt_time(3723.5, false), "1:02:03");
        assert_eq!(fmt_time(62.25, true), "01:02.250");
        assert_eq!(parse_time("1:02:03"), Some(3723.0));
        assert_eq!(parse_time("90"), Some(90.0));
        assert_eq!(parse_time("1:30.5"), Some(90.5));
        assert_eq!(parse_time("1h2m3s"), Some(3723.0));
        assert_eq!(parse_time("abc"), None);
        assert_eq!(parse_time(""), None);
    }

    #[test]
    fn subtitles_are_told_apart_and_matched() {
        let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let (subs, media) = split_subtitles(&l(&["C:\\a.mkv", "C:\\a.SRT", "https://x/y.srt", "C:\\b.ass"]));
        assert_eq!(subs, l(&["C:\\a.SRT", "C:\\b.ass"]));
        assert_eq!(media, l(&["C:\\a.mkv", "https://x/y.srt"]));
        assert!(names_match("C:\\Film.mkv", "D:\\film.en.srt"));
        assert!(names_match("C:\\Film.mkv", "C:\\Film.srt"));
        assert!(!names_match("C:\\Ep1.mkv", "C:\\Ep10.srt"));
        assert!(!names_match("C:\\Film.mkv", "C:\\Other.srt"));
    }

    #[test]
    fn colors_for_mpv() {
        assert_eq!(mpv_color("#FF8000"), "#FFFF8000");
        assert_eq!(mpv_color("#80000000"), "#80000000");
    }
}
