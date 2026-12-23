//! The menu bar and the right-click menu (the same tree). Every popup is filled
//! when it opens, so checks, hotkey texts and the dynamic lists are always current.

use crate::actions::*;
use crate::app::App;
use crate::commands::{def, menu_id, Cmd};
use crate::win::*;
use std::cell::RefCell;
use std::collections::HashMap;
use windows::core::PCWSTR;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Kind {
    File,
    Recent,
    View,
    Presets,
    Zoom,
    VideoFrame,
    Aspect,
    Crop,
    PanScan,
    Colour,
    Shaders,
    OnTop,
    Theme,
    Play,
    Repeat,
    Rate,
    Audio,
    Subtitles,
    Secondary,
    VideoTrack,
    Volume,
    Device,
    After,
    Navigate,
    Chapters,
    PlaylistItems,
    Favorites,
    Help,
    Context,
}

thread_local! {
    static KINDS: RefCell<HashMap<isize, Kind>> = RefCell::new(HashMap::new());
}

fn register(h: HMENU, k: Kind) {
    KINDS.with(|m| {
        m.borrow_mut().insert(h.0 as isize, k);
    });
}

fn kind_of(h: HMENU) -> Option<Kind> {
    KINDS.with(|m| m.borrow().get(&(h.0 as isize)).copied())
}

fn sub(h: HMENU, title: &str, k: Kind) {
    unsafe {
        let p = CreatePopupMenu().unwrap_or_default();
        register(p, k);
        // A placeholder so Windows shows the arrow; replaced when it opens.
        let _ = AppendMenuW(p, MF_GRAYED, 0, windows::core::w!("(empty)"));
        let t = wide(title);
        let _ = AppendMenuW(h, MF_POPUP, p.0 as usize, PCWSTR(t.as_ptr()));
    }
}

fn sep(h: HMENU) {
    unsafe {
        let _ = AppendMenuW(h, MF_SEPARATOR, 0, None);
    }
}

fn raw(h: HMENU, id: u16, text: &str, checked: bool, radio: bool, enabled: bool) {
    let t = wide(text);
    let mut flags = MF_STRING;
    if checked {
        flags |= MF_CHECKED;
    }
    if !enabled {
        flags |= MF_GRAYED;
    }
    unsafe {
        let _ = AppendMenuW(h, flags, id as usize, PCWSTR(t.as_ptr()));
        if radio {
            let mii = MENUITEMINFOW { cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_FTYPE, fType: MFT_RADIOCHECK, ..Default::default() };
            let _ = SetMenuItemInfoW(h, id as u32, false, &mii);
        }
    }
}

/// Escapes '&' for a menu label taken from a file name or title.
fn esc(s: &str) -> String {
    let s = s.replace('&', "&&");
    if s.chars().count() > 70 {
        let mut t: String = s.chars().take(67).collect();
        t.push('…');
        t
    } else {
        s
    }
}

fn item(a: &App, h: HMENU, cmd: Cmd) {
    let (checked, radio, enabled) = state(a, cmd);
    let mut text = def(cmd).label.to_string();
    if let Some(k) = a.km.menu_text(cmd) {
        text = format!("{text}\t{k}");
    }
    raw(h, menu_id(cmd), &text, checked, radio, enabled);
}

fn items(a: &App, h: HMENU, cmds: &[Cmd]) {
    for c in cmds {
        item(a, h, *c);
    }
}

/// (checked, radio, enabled) for a command.
fn state(a: &App, cmd: Cmd) -> (bool, bool, bool) {
    use Cmd::*;
    let loaded = a.st.loaded;
    let video = loaded && a.st.has_video;
    let s = &a.s;
    match cmd {
        ToggleMenu => (s.show_menu && s.view == "normal", false, true),
        ToggleSeekBar => (s.show_seekbar, false, true),
        ToggleControls => (s.show_controls, false, true),
        ToggleStatus => (s.show_status, false, true),
        ToggleInfo => (s.panel_info, false, true),
        ToggleStats => (s.panel_stats, false, true),
        ToggleSubsPanel => (s.panel_subtitles, false, true),
        TogglePlaylist => (s.panel_playlist, false, true),
        ToggleNavigation => (s.panel_navigation, false, true),
        ViewMinimal => (s.view == "minimal", true, true),
        ViewCompact => (s.view == "compact", true, true),
        ViewNormal => (s.view == "normal", true, true),
        Fullscreen => (a.fullscreen, false, true),
        Zoom25 | Zoom50 | Zoom100 | Zoom200 | ZoomFit | ZoomFitLarger => (false, false, video && !a.fullscreen),
        FrameHalf => (s.video_frame == "half", true, true),
        FrameNormal => (s.video_frame == "normal", true, true),
        FrameDouble => (s.video_frame == "double", true, true),
        FrameStretch => (s.video_frame == "stretch", true, true),
        FrameInside => (s.video_frame == "inside", true, true),
        FrameOutside => (s.video_frame == "outside", true, true),
        KeepAspect => (s.keep_aspect, false, true),
        AspectDefault => (s.aspect_override.is_empty(), true, true),
        Aspect4x3 => (s.aspect_override == "4:3", true, true),
        Aspect5x4 => (s.aspect_override == "5:4", true, true),
        Aspect16x9 => (s.aspect_override == "16:9", true, true),
        Aspect235 => (s.aspect_override == "2.35:1", true, true),
        Aspect185 => (s.aspect_override == "1.85:1", true, true),
        CropNone => (a.crop == 0.0, true, video),
        Crop4x3 => ((a.crop - 4.0 / 3.0).abs() < 0.01, true, video),
        Crop16x9 => ((a.crop - 16.0 / 9.0).abs() < 0.01, true, video),
        Crop185 => ((a.crop - 1.85).abs() < 0.01, true, video),
        Crop235 => ((a.crop - 2.35).abs() < 0.01, true, video),
        FlipH => (a.flip_h, false, video),
        FlipV => (a.flip_v, false, video),
        ShadersToggle => (s.shaders_on && s.shaders.iter().any(|x| x.enabled), false, true),
        OnTopNever => (s.on_top == "never", true, true),
        OnTopAlways => (s.on_top == "always", true, true),
        OnTopPlaying => (s.on_top == "playing", true, true),
        OnTopVideo => (s.on_top == "video", true, true),
        ThemeSystem => (s.theme == "system", true, true),
        ThemeLight => (s.theme == "light", true, true),
        ThemeDark => (s.theme == "dark", true, true),
        PlayPause | Play => (loaded && !a.st.paused && !a.st.stopped, false, true),
        Pause => (loaded && a.st.paused, false, loaded),
        Stop => (a.st.stopped, false, loaded),
        PitchCorrection => (s.pitch_correction, false, true),
        LoopFile => (s.loop_mode == "file", false, true),
        LoopPlaylist => (s.loop_mode == "playlist", false, true),
        Shuffle => (s.shuffle, false, true),
        Mute => (a.st.mute, false, true),
        Normalize => (s.normalize, false, true),
        DownmixAuto => (s.audio_channels.starts_with("auto"), true, true),
        DownmixStereo => (s.audio_channels == "stereo", true, true),
        DownmixMono => (s.audio_channels == "mono", true, true),
        HwDecToggle => (s.hwdec != "no", false, true),
        Deinterlace => (s.deinterlace == "yes", false, true),
        SubToggle => (s.sub_visible, false, true),
        AfterNothing => (s.after_playback == "nothing", true, true),
        AfterNext => (s.after_playback == "next", true, true),
        AfterClose => (s.after_playback == "close", true, true),
        AfterExit => (s.after_playback == "exit", true, true),
        Reopen => (false, false, a.pl.current.is_some() || !s.recent.is_empty()),
        Properties | OpenLocation | Close | LoadSubtitle | LoadAudio | GoTo | FavAdd | StatsOverlay | OsdTime | OsdFileName => (false, false, loaded),
        SaveImage | SaveImageAuto | SaveImageNoSubs | CopyImage | FrameStep | FrameStepBack => (false, false, video),
        SavePlaylist => (false, false, !a.pl.is_empty()),
        Previous | Next | PrevFile | NextFile => (false, false, !a.pl.is_empty() || loaded),
        ClearRecent => (false, false, !s.recent.is_empty()),
        _ => (false, false, true),
    }
}

pub fn build_menubar(a: &App) -> HMENU {
    unsafe {
        let bar = CreateMenu().unwrap_or_default();
        for (t, k) in [("&File", Kind::File), ("&View", Kind::View), ("&Play", Kind::Play), ("&Navigate", Kind::Navigate), ("F&avorites", Kind::Favorites), ("&Help", Kind::Help)] {
            sub(bar, t, k);
        }
        let _ = a;
        bar
    }
}

fn clear(h: HMENU) {
    unsafe {
        while GetMenuItemCount(h) > 0 {
            let _ = DeleteMenu(h, 0, MF_BYPOSITION);
        }
    }
    // Forget popups that no longer exist.
    KINDS.with(|m| m.borrow_mut().retain(|k, _| unsafe { IsMenu(HMENU(*k as *mut _)).as_bool() }));
}

pub fn on_init_popup(a: &mut App, h: HMENU) {
    if let Some(k) = kind_of(h) {
        clear(h);
        fill(a, h, k);
    }
}

fn tracks(a: &App, h: HMENU, kind: &str, base: u16, with_off: bool, current: Option<i64>) {
    let list: Vec<&crate::app::Track> = a.st.tracks.iter().filter(|t| t.kind == kind).collect();
    if with_off {
        raw(h, base, "Off", current.is_none(), true, a.st.loaded);
    }
    if list.is_empty() && !with_off {
        raw(h, 0, "(none)", false, false, false);
    }
    for t in list {
        let sel = current == Some(t.id);
        raw(h, base + t.id.clamp(0, RANGE as i64) as u16, &esc(&t.label()), sel, true, true);
    }
}

fn fill(a: &mut App, h: HMENU, k: Kind) {
    use Cmd::*;
    match k {
        Kind::File => {
            items(a, h, &[QuickOpen, OpenFile, OpenFolder, OpenUrl, OpenDisc]);
            sub(h, "Recent &Files", Kind::Recent);
            items(a, h, &[Reopen, Close]);
            sep(h);
            items(a, h, &[AddFiles, SavePlaylist]);
            sep(h);
            items(a, h, &[SaveImage, SaveImageAuto, SaveImageNoSubs, CopyImage]);
            sep(h);
            items(a, h, &[LoadSubtitle, LoadAudio]);
            sep(h);
            items(a, h, &[Properties, OpenLocation]);
            sep(h);
            item(a, h, Exit);
        }
        Kind::Recent => {
            items(a, h, &[History, ClearRecent]);
            sep(h);
            if a.s.recent.is_empty() {
                raw(h, 0, "(empty)", false, false, false);
            }
            for (i, p) in a.s.recent.iter().enumerate().take(RANGE as usize) {
                let label = format!("&{} {}", (i + 1) % 10, esc(&crate::playlist::Entry::new(p).display()));
                raw(h, RECENT_BASE + i as u16, &label, false, false, true);
            }
        }
        Kind::View => {
            items(a, h, &[ToggleMenu, ToggleSeekBar, ToggleControls, ToggleInfo, ToggleStats, ToggleStatus, ToggleSubsPanel, TogglePlaylist, ToggleNavigation]);
            sub(h, "Pre&sets", Kind::Presets);
            sep(h);
            item(a, h, Fullscreen);
            sub(h, "&Zoom", Kind::Zoom);
            sep(h);
            sub(h, "&Video Frame", Kind::VideoFrame);
            sub(h, "&Pan && Scan", Kind::PanScan);
            sub(h, "&Colour Controls", Kind::Colour);
            sub(h, "S&haders", Kind::Shaders);
            sep(h);
            items(a, h, &[StatsOverlay, OsdTime, OsdFileName]);
            sep(h);
            sub(h, "On &Top", Kind::OnTop);
            sub(h, "Th&eme", Kind::Theme);
            items(a, h, &[History, Options]);
        }
        Kind::Presets => items(a, h, &[ViewMinimal, ViewCompact, ViewNormal]),
        Kind::Zoom => items(a, h, &[Zoom25, Zoom50, Zoom100, Zoom200, ZoomFit, ZoomFitLarger]),
        Kind::VideoFrame => {
            items(a, h, &[FrameHalf, FrameNormal, FrameDouble, FrameStretch, FrameInside, FrameOutside]);
            sep(h);
            item(a, h, KeepAspect);
            sub(h, "&Aspect Ratio", Kind::Aspect);
            sub(h, "C&rop", Kind::Crop);
        }
        Kind::Aspect => {
            items(a, h, &[AspectDefault, Aspect4x3, Aspect5x4, Aspect16x9, Aspect235, Aspect185]);
            sep(h);
            item(a, h, AspectNext);
        }
        Kind::Crop => items(a, h, &[CropNone, Crop4x3, Crop16x9, Crop185, Crop235]),
        Kind::PanScan => {
            items(a, h, &[ZoomIn, ZoomOut, WidthInc, WidthDec, HeightInc, HeightDec]);
            sep(h);
            items(a, h, &[PanLeft, PanRight, PanUp, PanDown, PanCenter]);
            sep(h);
            items(a, h, &[RotateCw, RotateCcw, FlipV, FlipH, TransformReset]);
            sep(h);
            item(a, h, PanReset);
        }
        Kind::Colour => items(a, h, &[BrightnessUp, BrightnessDown, ContrastUp, ContrastDown, HueUp, HueDown, SaturationUp, SaturationDown, ColorReset]),
        Kind::Shaders => {
            item(a, h, ShadersToggle);
            sep(h);
            if a.s.shaders.is_empty() {
                raw(h, 0, "(no shaders added)", false, false, false);
            }
            for (i, s) in a.s.shaders.iter().enumerate().take(RANGE as usize) {
                let name = std::path::Path::new(&s.path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                raw(h, SHADER_BASE + i as u16, &esc(&name), s.enabled, false, a.s.shaders_on);
            }
            sep(h);
            item(a, h, ShadersSelect);
        }
        Kind::OnTop => items(a, h, &[OnTopNever, OnTopAlways, OnTopPlaying, OnTopVideo]),
        Kind::Theme => items(a, h, &[ThemeSystem, ThemeLight, ThemeDark]),
        Kind::Play => {
            items(a, h, &[PlayPause, Stop, FrameStep, FrameStepBack]);
            sep(h);
            sub(h, "&Repeat", Kind::Repeat);
            sub(h, "Playback &Rate", Kind::Rate);
            sep(h);
            sub(h, "&Audio", Kind::Audio);
            sub(h, "&Subtitles", Kind::Subtitles);
            sub(h, "Secondar&y Subtitles", Kind::Secondary);
            sub(h, "&Video Track", Kind::VideoTrack);
            sep(h);
            sub(h, "V&olume", Kind::Volume);
            sep(h);
            items(a, h, &[HwDecToggle, Deinterlace]);
            sep(h);
            sub(h, "A&fter Playback", Kind::After);
        }
        Kind::Repeat => {
            items(a, h, &[LoopFile, LoopPlaylist, Shuffle]);
            sep(h);
            items(a, h, &[AbSetA, AbSetB, AbClear]);
        }
        Kind::Rate => {
            for (i, sp) in SPEEDS.iter().enumerate() {
                raw(h, SPEED_BASE + i as u16, &format!("{sp:.2}x"), (a.st.speed - sp).abs() < 0.001, true, true);
            }
            sep(h);
            items(a, h, &[SpeedDown, SpeedUp, SpeedReset, PitchCorrection]);
        }
        Kind::Audio => {
            let cur = a.st.tracks.iter().find(|t| t.kind == "audio" && t.selected).map(|t| t.id);
            tracks(a, h, "audio", AUDIO_BASE, false, cur);
            sep(h);
            items(a, h, &[AudioNext, AudioPrev, LoadAudio]);
            sep(h);
            items(a, h, &[AudioDelayPlus, AudioDelayMinus, AudioDelayReset]);
        }
        Kind::Subtitles => {
            let cur = a.st.tracks.iter().find(|t| t.kind == "sub" && t.selected && t.main_selection != 1).map(|t| t.id);
            tracks(a, h, "sub", SUB_BASE, true, cur);
            sep(h);
            items(a, h, &[SubToggle, SubNext, SubPrev, LoadSubtitle]);
            sep(h);
            items(a, h, &[SubDelayPlus, SubDelayMinus, SubDelayReset, SubSeekPrev, SubSeekNext]);
            sep(h);
            items(a, h, &[SubSizeUp, SubSizeDown, SubPosUp, SubPosDown, SubStyle]);
        }
        Kind::Secondary => {
            let cur = a.mpv.as_ref().and_then(|m| m.get_i64("secondary-sid"));
            tracks(a, h, "sub", SUB2_BASE, true, cur);
        }
        Kind::VideoTrack => {
            let cur = a.st.tracks.iter().find(|t| t.kind == "video" && t.selected).map(|t| t.id);
            tracks(a, h, "video", VIDEO_BASE, false, cur);
        }
        Kind::Volume => {
            items(a, h, &[VolumeUp, VolumeDown, Mute]);
            sep(h);
            items(a, h, &[VolumeBoostUp, VolumeBoostDown, Normalize]);
            sep(h);
            items(a, h, &[DownmixAuto, DownmixStereo, DownmixMono]);
            sep(h);
            sub(h, "Audio &Device", Kind::Device);
        }
        Kind::Device => {
            for (i, (name, desc)) in a.audio_devices().iter().enumerate().take(RANGE as usize) {
                raw(h, DEVICE_BASE + i as u16, &esc(desc), *name == a.s.audio_device, true, true);
            }
        }
        Kind::After => items(a, h, &[AfterNothing, AfterNext, AfterClose, AfterExit]),
        Kind::Navigate => {
            items(a, h, &[Previous, Next, PrevFile, NextFile, GoTo]);
            sep(h);
            items(a, h, &[JumpBackSmall, JumpFwdSmall, JumpBackMedium, JumpFwdMedium, JumpBackLarge, JumpFwdLarge, JumpBackKey, JumpFwdKey, JumpStart]);
            sep(h);
            items(a, h, &[PrevChapter, NextChapter]);
            sub(h, "&Chapters", Kind::Chapters);
            sub(h, "P&laylist", Kind::PlaylistItems);
        }
        Kind::Chapters => {
            if a.st.chapters.is_empty() {
                raw(h, 0, "(no chapters)", false, false, false);
            }
            for (i, (t, name)) in a.st.chapters.iter().enumerate().take(RANGE as usize) {
                let label = format!("{}  {}", crate::player::fmt_time(*t, false), esc(name));
                raw(h, CHAPTER_BASE + i as u16, &label, a.st.chapter == i as i64, true, true);
            }
        }
        Kind::PlaylistItems => {
            if a.pl.is_empty() {
                raw(h, 0, "(empty)", false, false, false);
            }
            for (i, e) in a.pl.entries.iter().enumerate().take(100) {
                raw(h, PLAYLIST_BASE + i as u16, &esc(&e.display()), a.pl.current == Some(i), true, true);
            }
            sep(h);
            items(a, h, &[TogglePlaylist, SavePlaylist]);
        }
        Kind::Favorites => {
            items(a, h, &[FavAdd, FavOrganize]);
            sep(h);
            if a.s.favorites.is_empty() {
                raw(h, 0, "(none)", false, false, false);
            }
            for (i, f) in a.s.favorites.iter().enumerate().take(RANGE as usize) {
                let mut label = esc(&f.name);
                if f.position > 0.0 {
                    label = format!("{label}\t{}", crate::player::fmt_time(f.position, false));
                }
                raw(h, FAV_BASE + i as u16, &label, false, false, true);
            }
        }
        Kind::Help => {
            item(a, h, HelpKeys);
            sep(h);
            items(a, h, &[HelpHome, HelpDeveloper, HelpLicenses]);
            sep(h);
            item(a, h, About);
        }
        Kind::Context => {
            items(a, h, &[PlayPause, Stop]);
            sep(h);
            sub(h, "&File", Kind::File);
            sub(h, "&View", Kind::View);
            sub(h, "&Play", Kind::Play);
            sub(h, "&Navigate", Kind::Navigate);
            sub(h, "F&avorites", Kind::Favorites);
            sub(h, "&Help", Kind::Help);
            sep(h);
            sub(h, "A&udio", Kind::Audio);
            sub(h, "&Subtitles", Kind::Subtitles);
            sub(h, "Video &Frame", Kind::VideoFrame);
            sep(h);
            items(a, h, &[Fullscreen, Properties, Options]);
            sep(h);
            item(a, h, Exit);
        }
    }
}

pub fn show_context_menu(a: &mut App) {
    unsafe {
        let m = CreatePopupMenu().unwrap_or_default();
        register(m, Kind::Context);
        fill(a, m, Kind::Context);
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        a.show_cursor(true);
        let _ = SetForegroundWindow(a.hwnd);
        let _ = TrackPopupMenu(m, TPM_RIGHTBUTTON | TPM_LEFTALIGN, pt.x, pt.y, 0, a.hwnd, None);
        let _ = DestroyMenu(m);
    }
    clear_stale();
}

fn clear_stale() {
    KINDS.with(|m| m.borrow_mut().retain(|k, _| unsafe { IsMenu(HMENU(*k as *mut _)).as_bool() }));
}
