//! All settings, stored as JSON: next to the EXE when `PlayForge.portable` (or
//! `PlayForge.json`) is there, otherwise in %APPDATA%\PlayForge.

use crate::keys::StoredBinding;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FILE_NAME: &str = "PlayForge.json";
pub const PORTABLE_MARKER: &str = "PlayForge.portable";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct WinPlace {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub maximized: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Shader {
    pub path: String,
    pub enabled: bool,
}

impl Default for Shader {
    fn default() -> Self {
        Shader { path: String::new(), enabled: true }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Favorite {
    pub name: String,
    pub path: String,
    /// Seconds; 0 = from the start.
    pub position: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    // Player
    pub single_instance: bool,
    pub enqueue_from_explorer: bool,
    pub title_mode: String,
    pub on_top: String,
    pub snap_to_edges: bool,
    pub remember_window: bool,
    pub window: WinPlace,
    pub remember_position: bool,
    pub resume_min_seconds: u32,
    pub remember_playlist: bool,
    pub recent_max: u32,
    pub keep_history: bool,
    pub tray_progress: bool,
    pub taskbar_buttons: bool,
    pub smtc: bool,
    pub global_media_keys: bool,
    pub inhibit_sleep: bool,
    pub confirm_exit_during_playback: bool,

    // View / layout
    /// "system" (follow Windows), "light" or "dark".
    pub theme: String,
    pub view: String,
    pub show_menu: bool,
    pub show_seekbar: bool,
    pub show_controls: bool,
    pub show_status: bool,
    pub panel_playlist: bool,
    pub panel_info: bool,
    pub panel_stats: bool,
    pub panel_navigation: bool,
    pub panel_subtitles: bool,
    pub dock_right_width: i32,
    pub dock_bottom_height: i32,
    pub time_remaining: bool,
    pub video_frame: String,
    pub keep_aspect: bool,
    pub aspect_override: String,
    pub show_milliseconds: bool,

    // Logo
    pub logo_mode: String,
    pub logo_file: String,
    pub background_color: String,

    // Web interface
    pub web_enabled: bool,
    pub web_port: u16,
    pub web_lan: bool,
    pub web_token: String,

    // Playback
    pub volume: f64,
    pub mute: bool,
    pub volume_step: f64,
    pub remember_volume: bool,
    pub autoplay: bool,
    pub after_playback: String,
    pub loop_mode: String,
    pub shuffle: bool,
    pub auto_load_folder: bool,
    pub auto_zoom: String,
    pub auto_fit_percent: u32,
    pub speed_step: f64,
    pub pitch_correction: bool,
    pub jump_small_ms: u32,
    pub jump_medium_ms: u32,
    pub jump_large_ms: u32,
    pub fast_seek: bool,
    pub audio_lang: String,
    pub sub_lang: String,

    // Output
    pub vo: String,
    pub gpu_api: String,
    pub hwdec: String,
    pub video_sync: String,
    pub interpolation: bool,
    pub deband: bool,
    pub scale: String,
    pub tone_mapping: String,
    pub hdr_peak_detect: bool,
    pub icc_auto: bool,

    // Shaders
    pub shaders_on: bool,
    pub shaders: Vec<Shader>,
    pub shaders_seeded: bool,

    // Full screen
    pub fs_monitor: String,
    pub fs_on_open: bool,
    pub fs_hide_menu: bool,
    pub fs_hide_controls: bool,
    pub fs_controls_on_hover: bool,
    pub fs_controls_delay_ms: u32,
    pub fs_exit_at_end: bool,
    pub hide_cursor_ms: u32,

    // Subtitles
    pub sub_auto: String,
    pub sub_paths: String,
    pub sub_codepage: String,
    pub sub_delay_step_ms: u32,
    pub sub_fix_timing: bool,
    pub sub_visible: bool,
    pub secondary_sub_top: bool,

    // Default style
    pub sub_font: String,
    pub sub_size: u32,
    pub sub_color: String,
    pub sub_border_color: String,
    pub sub_border: f64,
    pub sub_shadow: f64,
    pub sub_bold: bool,
    pub sub_pos: u32,
    pub sub_margin_y: u32,
    pub sub_back_box: bool,
    pub sub_back_color: String,
    pub sub_override_ass: String,

    // Audio
    pub audio_device: String,
    pub audio_channels: String,
    pub normalize: bool,
    pub volume_max: u32,
    pub audio_delay_step_ms: u32,
    pub audio_exclusive: bool,
    pub audio_file_auto: String,

    // Decoder (internal)
    pub deinterlace: String,
    pub framedrop: String,
    pub hwdec_codecs: String,
    pub cache: String,
    pub cache_secs: u32,
    pub demuxer_max_mb: u32,
    pub network_timeout: u32,

    // OSD
    pub osd_enabled: bool,
    pub osd_font: String,
    pub osd_size: u32,
    pub osd_color: String,
    pub osd_border_color: String,
    pub osd_duration_ms: u32,
    pub osd_bar: bool,
    pub osd_show_filename: bool,

    // Screenshots
    pub screenshot_dir: String,
    pub screenshot_format: String,
    pub screenshot_template: String,
    pub screenshot_jpeg_quality: u32,

    // Tweaks / advanced
    pub extra_mpv_options: String,
    pub log_to_file: bool,
    pub video_click_drags_window: bool,
    pub scroll_seek_on_seekbar: bool,
    pub seekbar_preview_time: bool,
    /// A small picture of that moment above the time (local video files).
    pub seekbar_preview_image: bool,

    // Formats (the extensions the user picked; registration is in assoc.rs)
    pub assoc_exts: Vec<String>,
    pub assoc_context_menu: bool,

    // Keys: only the bindings that differ from the defaults.
    pub keys: BTreeMap<String, StoredBinding>,

    // Remembered state
    pub recent: Vec<String>,
    pub favorites: Vec<Favorite>,
    pub last_playlist: Vec<String>,
    pub last_playlist_index: usize,
    pub last_dir: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            single_instance: true,
            enqueue_from_explorer: false,
            title_mode: "name".into(),
            on_top: "never".into(),
            snap_to_edges: true,
            remember_window: true,
            window: WinPlace::default(),
            remember_position: true,
            resume_min_seconds: 60,
            remember_playlist: false,
            recent_max: 20,
            keep_history: true,
            tray_progress: true,
            taskbar_buttons: true,
            smtc: true,
            global_media_keys: false,
            inhibit_sleep: true,
            confirm_exit_during_playback: false,

            theme: "system".into(),
            view: "normal".into(),
            show_menu: true,
            show_seekbar: true,
            show_controls: true,
            show_status: true,
            panel_playlist: false,
            panel_info: false,
            panel_stats: false,
            panel_navigation: false,
            panel_subtitles: false,
            dock_right_width: 300,
            dock_bottom_height: 170,
            time_remaining: false,
            video_frame: "inside".into(),
            keep_aspect: true,
            aspect_override: String::new(),
            show_milliseconds: false,

            logo_mode: "internal".into(),
            logo_file: String::new(),
            background_color: "#000000".into(),

            web_enabled: false,
            web_port: 13590,
            web_lan: false,
            web_token: String::new(),

            volume: 100.0,
            mute: false,
            volume_step: 5.0,
            remember_volume: true,
            autoplay: true,
            after_playback: "next".into(),
            loop_mode: "off".into(),
            shuffle: false,
            auto_load_folder: true,
            auto_zoom: "fit_larger".into(),
            auto_fit_percent: 75,
            speed_step: 0.0,
            pitch_correction: true,
            jump_small_ms: 1000,
            jump_medium_ms: 5000,
            jump_large_ms: 20000,
            fast_seek: true,
            audio_lang: String::new(),
            sub_lang: String::new(),

            vo: "gpu-next".into(),
            gpu_api: "auto".into(),
            hwdec: "auto-safe".into(),
            video_sync: "audio".into(),
            interpolation: false,
            deband: false,
            scale: "spline36".into(),
            tone_mapping: "auto".into(),
            hdr_peak_detect: true,
            icc_auto: false,

            shaders_on: true,
            shaders: Vec::new(),
            shaders_seeded: false,

            fs_monitor: "current".into(),
            fs_on_open: false,
            fs_hide_menu: true,
            fs_hide_controls: true,
            fs_controls_on_hover: true,
            fs_controls_delay_ms: 1500,
            fs_exit_at_end: false,
            hide_cursor_ms: 2000,

            sub_auto: "fuzzy".into(),
            sub_paths: "subs;Subs;subtitles;Subtitles".into(),
            sub_codepage: "auto".into(),
            sub_delay_step_ms: 500,
            sub_fix_timing: false,
            sub_visible: true,
            secondary_sub_top: true,

            sub_font: "Segoe UI".into(),
            sub_size: 46,
            sub_color: "#FFFFFF".into(),
            sub_border_color: "#000000".into(),
            sub_border: 3.0,
            sub_shadow: 1.0,
            sub_bold: false,
            sub_pos: 100,
            sub_margin_y: 34,
            sub_back_box: false,
            sub_back_color: "#99000000".into(),
            sub_override_ass: "scale".into(),

            audio_device: "auto".into(),
            audio_channels: "auto-safe".into(),
            normalize: false,
            volume_max: 200,
            audio_delay_step_ms: 10,
            audio_exclusive: false,
            audio_file_auto: "no".into(),

            deinterlace: "no".into(),
            framedrop: "vo".into(),
            hwdec_codecs: "h264,vc1,hevc,vp8,vp9,av1,prores".into(),
            cache: "auto".into(),
            cache_secs: 60,
            demuxer_max_mb: 150,
            network_timeout: 30,

            osd_enabled: true,
            osd_font: "Segoe UI".into(),
            osd_size: 30,
            osd_color: "#FFFFFF".into(),
            osd_border_color: "#000000".into(),
            osd_duration_ms: 1500,
            osd_bar: true,
            osd_show_filename: true,

            screenshot_dir: String::new(),
            screenshot_format: "png".into(),
            screenshot_template: "%F_%wH.%wM.%wS.%wT".into(),
            screenshot_jpeg_quality: 92,

            extra_mpv_options: String::new(),
            log_to_file: false,
            video_click_drags_window: true,
            scroll_seek_on_seekbar: true,
            seekbar_preview_time: true,
            seekbar_preview_image: true,

            assoc_exts: Vec::new(),
            assoc_context_menu: true,
            keys: BTreeMap::new(),

            recent: Vec::new(),
            favorites: Vec::new(),
            last_playlist: Vec::new(),
            last_playlist_index: 0,
            last_dir: String::new(),
        }
    }
}

/// Where the settings (and history) live.
/// The shaders shipped with PlayForge (next to the EXE, or ./shaders when run from the source tree).
pub fn bundled_shaders_dir() -> Option<PathBuf> {
    let exe = crate::mpv::exe_dir().join("shaders");
    if exe.is_dir() {
        return Some(exe);
    }
    std::env::current_dir().ok().map(|d| d.join("shaders")).filter(|d| d.is_dir())
}

impl Settings {
    /// Lists the bundled shaders once (unticked) so they show in the Shaders menu.
    pub fn seed_shaders(&mut self) {
        if self.shaders_seeded {
            return;
        }
        let Some(dir) = bundled_shaders_dir() else { return };
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).map(|d| d.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map(|x| x == "glsl" || x == "hook").unwrap_or(false)).collect()).unwrap_or_default();
        files.sort();
        for f in files {
            let p = f.to_string_lossy().to_string();
            if !self.shaders.iter().any(|s| s.path.eq_ignore_ascii_case(&p)) {
                self.shaders.push(Shader { path: p, enabled: false });
            }
        }
        self.shaders_seeded = true;
    }
}

pub fn settings_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("PLAYFORGE_SETTINGS_DIR") {
        return PathBuf::from(d);
    }
    let exe = crate::mpv::exe_dir();
    if exe.join(PORTABLE_MARKER).exists() || exe.join(FILE_NAME).exists() {
        return exe;
    }
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| exe.clone());
    base.join("PlayForge")
}

/// Reads and parses a file of ours. A file that is there but cannot be used is
/// copied to `<name>.json.bad` first, because a new one is saved over it later.
pub fn read_kept<T>(path: &Path, parse: impl Fn(&str) -> Option<T>) -> Option<T> {
    let mut read = std::fs::read(path);
    for _ in 0..10 {
        // Held for a moment by a virus scanner or another PlayForge.
        match &read {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                std::thread::sleep(std::time::Duration::from_millis(50));
                read = std::fs::read(path);
            }
            _ => break,
        }
    }
    let bytes = read.ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let v = parse(&text);
    if v.is_none() || matches!(text, std::borrow::Cow::Owned(_)) {
        let _ = std::fs::copy(path, path.with_extension("json.bad"));
    }
    v
}

pub fn is_portable() -> bool {
    settings_dir() == crate::mpv::exe_dir()
}

pub fn settings_path() -> PathBuf {
    settings_dir().join(FILE_NAME)
}

impl Settings {
    pub fn load() -> Settings {
        Self::load_from(&settings_path())
    }

    pub fn load_from(path: &Path) -> Settings {
        read_kept(path, |text| Self::from_json(text).ok()).unwrap_or_default()
    }

    /// Reads settings JSON, keeping defaults for anything missing.
    pub fn from_json(text: &str) -> Result<Settings, String> {
        // Editors such as older Notepad and PowerShell 5 save UTF-8 with a BOM.
        let text = text.trim_start_matches('\u{feff}');
        let mut s: Settings = serde_json::from_str(text).map_err(|e| e.to_string())?;
        s.sanitize();
        Ok(s)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&settings_path())
    }

    /// Writes atomically (temp file + rename) so a crash never leaves half a file.
    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, self.to_json()).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }

    /// Clamps values a hand-edited file might have broken.
    pub fn sanitize(&mut self) {
        self.volume = self.volume.clamp(0.0, 1000.0);
        self.volume_max = self.volume_max.clamp(100, 1000);
        self.volume_step = self.volume_step.clamp(0.5, 50.0);
        self.speed_step = self.speed_step.clamp(0.0, 1.0);
        self.recent_max = self.recent_max.min(100);
        self.dock_right_width = self.dock_right_width.clamp(120, 1200);
        self.dock_bottom_height = self.dock_bottom_height.clamp(80, 900);
        self.sub_size = self.sub_size.clamp(8, 200);
        self.sub_pos = self.sub_pos.min(150);
        self.osd_size = self.osd_size.clamp(8, 200);
        self.auto_fit_percent = self.auto_fit_percent.clamp(10, 100);
        for v in [&mut self.jump_small_ms, &mut self.jump_medium_ms, &mut self.jump_large_ms] {
            *v = (*v).clamp(10, 3_600_000);
        }
        if self.web_port < 1024 {
            self.web_port = 13590;
        }
        self.recent.truncate(self.recent_max as usize);
        self.theme = crate::theme::ThemePref::parse(&self.theme).as_str().to_string();
    }

    pub fn add_recent(&mut self, path: &str) {
        if !self.keep_history || self.recent_max == 0 {
            return;
        }
        self.recent.retain(|p| !p.eq_ignore_ascii_case(path));
        self.recent.insert(0, path.to_string());
        self.recent.truncate(self.recent_max as usize);
    }
}

/// "#RRGGBB" or "#AARRGGBB" -> mpv colour string ("#AARRGGBB" is what mpv takes too).
pub fn parse_color(s: &str) -> Option<(u8, u8, u8, u8)> {
    let h = s.trim().trim_start_matches('#');
    let v = u32::from_str_radix(h, 16).ok()?;
    match h.len() {
        6 => Some(((v >> 16) as u8, (v >> 8) as u8, v as u8, 255)),
        8 => Some(((v >> 16) as u8, (v >> 8) as u8, v as u8, (v >> 24) as u8)),
        _ => None,
    }
}

pub fn format_color(r: u8, g: u8, b: u8, a: u8) -> String {
    if a == 255 {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("#{a:02X}{r:02X}{g:02X}{b:02X}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_round_trip() {
        let s = Settings::default();
        let back = Settings::from_json(&s.to_json()).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn missing_and_bad_values_fall_back() {
        let s = Settings::from_json(r#"{"volume": 5000, "sub_size": 1, "unknown_key": true, "jump_medium_ms": 0}"#).unwrap();
        assert_eq!(s.volume, 1000.0);
        assert_eq!(s.sub_size, 8);
        assert_eq!(s.jump_medium_ms, 10);
        assert_eq!(s.hwdec, "auto-safe");
        assert!(Settings::from_json("not json").is_err());
    }

    #[test]
    fn save_and_load_file() {
        let dir = std::env::temp_dir().join(format!("pf-settings-{}", std::process::id()));
        let p = dir.join(FILE_NAME);
        let mut s = Settings::default();
        s.volume = 42.0;
        s.add_recent("C:\\a.mkv");
        s.add_recent("C:\\b.mkv");
        s.add_recent("c:\\A.MKV");
        s.save_to(&p).unwrap();
        let back = Settings::load_from(&p);
        assert_eq!(back.volume, 42.0);
        assert_eq!(back.recent, vec!["c:\\A.MKV".to_string(), "C:\\b.mkv".to_string()]);
        // Saved with a BOM by another editor: still read, not reset to defaults.
        let text = std::fs::read_to_string(&p).unwrap();
        std::fs::write(&p, format!("\u{feff}{text}")).unwrap();
        assert_eq!(Settings::load_from(&p).volume, 42.0);
        // Unreadable: defaults, and the damaged file is kept beside it.
        std::fs::write(&p, "{ broken").unwrap();
        assert_eq!(Settings::load_from(&p).volume, Settings::default().volume);
        assert_eq!(std::fs::read_to_string(p.with_extension("json.bad")).unwrap(), "{ broken");
        // One damaged byte: the rest of the settings still counts, and a copy is kept.
        let mut bytes = text.replace("b.mkv", "?.mkv").into_bytes();
        let at = bytes.iter().position(|&b| b == b'?').unwrap();
        bytes[at] = 0xE9;
        std::fs::write(&p, &bytes).unwrap();
        assert_eq!(Settings::load_from(&p).volume, 42.0);
        assert_eq!(std::fs::read(p.with_extension("json.bad")).unwrap(), bytes);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn theme_setting() {
        // Default: follow Windows.
        assert_eq!(Settings::default().theme, "system");
        // Older settings files have no theme: follow Windows.
        assert_eq!(Settings::from_json("{}").unwrap().theme, "system");
        assert_eq!(Settings::from_json(r#"{"theme": "dark"}"#).unwrap().theme, "dark");
        assert_eq!(Settings::from_json(r#"{"theme": "LIGHT"}"#).unwrap().theme, "light");
        // Unknown values fall back.
        assert_eq!(Settings::from_json(r#"{"theme": "neon"}"#).unwrap().theme, "system");
        // Saved and loaded again.
        let dir = std::env::temp_dir().join(format!("pf-theme-{}", std::process::id()));
        let p = dir.join(FILE_NAME);
        for t in ["dark", "light", "system"] {
            let s = Settings { theme: t.into(), ..Default::default() };
            s.save_to(&p).unwrap();
            assert!(std::fs::read_to_string(&p).unwrap().contains(&format!("\"theme\": \"{t}\"")));
            assert_eq!(Settings::load_from(&p).theme, t);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn colors() {
        assert_eq!(parse_color("#FF8000"), Some((255, 128, 0, 255)));
        assert_eq!(parse_color("#80FF8000"), Some((255, 128, 0, 128)));
        assert_eq!(format_color(255, 128, 0, 128), "#80FF8000");
        assert_eq!(parse_color("nope"), None);
    }
}
