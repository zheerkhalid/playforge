//! Every player command: stable name (used in settings and the web remote),
//! label (menus and the Keys page) and default key / mouse / app-command.
//! Defaults follow the classic MPC-HC layout so its users feel at home.

macro_rules! commands {
    ($( $v:ident = $name:literal, $label:literal, [$($key:literal),*], $mouse:literal, $app:literal; )*) => {
        #[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[repr(u16)]
        pub enum Cmd { $($v),* }
        pub static COMMANDS: &[CmdDef] = &[ $( CmdDef { cmd: Cmd::$v, name: $name, label: $label, keys: &[$($key),*], mouse: $mouse, app: $app } ),* ];
    };
}

pub struct CmdDef {
    pub cmd: Cmd,
    pub name: &'static str,
    pub label: &'static str,
    pub keys: &'static [&'static str],
    pub mouse: &'static str,
    pub app: &'static str,
}

/// Menu command ids are `CMD_ID_BASE + index`.
pub const CMD_ID_BASE: u16 = 1000;

commands! {
    // File
    QuickOpen = "file.quick_open", "Quick Open File...", ["Ctrl+Q"], "", "";
    OpenFile = "file.open", "Open File...", ["Ctrl+O"], "", "Open";
    OpenFolder = "file.open_folder", "Open Folder...", [], "", "";
    OpenUrl = "file.open_url", "Open URL...", ["Ctrl+U"], "", "";
    OpenDisc = "file.open_disc", "Open Disc Folder (DVD / Blu-ray)...", ["Ctrl+D"], "", "";
    Reopen = "file.reopen", "Reopen File", ["Ctrl+E"], "", "";
    OpenLocation = "file.open_location", "Open File Location", ["Ctrl+Shift+F10"], "", "";
    SavePlaylist = "file.save_playlist", "Save Playlist...", [], "", "";
    AddFiles = "file.add_files", "Add Files to Playlist...", [], "", "";
    LoadSubtitle = "file.load_subtitle", "Load Subtitle...", ["Ctrl+L"], "", "";
    LoadAudio = "file.load_audio", "Load External Audio...", [], "", "";
    SaveImage = "file.save_image", "Save Image...", ["Alt+I"], "", "";
    SaveImageAuto = "file.save_image_auto", "Save Image (Auto)", ["F5"], "", "";
    SaveImageNoSubs = "file.save_image_nosubs", "Save Image Without Subtitles (Auto)", ["Shift+F5"], "", "";
    CopyImage = "file.copy_image", "Copy Image to Clipboard", ["Ctrl+Shift+C"], "", "";
    Properties = "file.properties", "Properties", ["Shift+F10"], "", "";
    ClearRecent = "file.clear_recent", "Clear Recent Files", [], "", "";
    Close = "file.close", "Close", ["Ctrl+C"], "", "Close";
    Exit = "file.exit", "Exit", ["Alt+X"], "", "";

    // View
    ToggleMenu = "view.menu", "Caption && Menu", ["Ctrl+0"], "", "";
    ToggleSeekBar = "view.seekbar", "Seek Bar", ["Ctrl+1"], "", "";
    ToggleControls = "view.controls", "Controls", ["Ctrl+2"], "", "";
    ToggleInfo = "view.info", "Information", ["Ctrl+3"], "", "";
    ToggleStats = "view.statistics", "Statistics", ["Ctrl+4"], "", "";
    ToggleStatus = "view.status", "Status", ["Ctrl+5"], "", "";
    ToggleSubsPanel = "view.subtitles_panel", "Subtitles Panel", ["Ctrl+6"], "", "";
    TogglePlaylist = "view.playlist", "Playlist", ["Ctrl+7"], "", "";
    ToggleNavigation = "view.navigation", "Navigation", ["Ctrl+9"], "", "";
    ViewMinimal = "view.minimal", "Minimal", ["1"], "", "";
    ViewCompact = "view.compact", "Compact", ["2"], "", "";
    ViewNormal = "view.normal", "Normal", ["3"], "", "";
    Fullscreen = "view.fullscreen", "Full Screen", ["Alt+Enter", "F11"], "Left Double Click", "";
    ExitFullscreen = "view.exit_fullscreen", "Exit Full Screen", ["Esc"], "", "";
    Zoom25 = "view.zoom_25", "Zoom 25%", ["Alt+`"], "", "";
    Zoom50 = "view.zoom_50", "Zoom 50%", ["Alt+1"], "", "";
    Zoom100 = "view.zoom_100", "Zoom 100%", ["Alt+2"], "", "";
    Zoom200 = "view.zoom_200", "Zoom 200%", ["Alt+3"], "", "";
    ZoomFit = "view.zoom_fit", "Zoom Auto Fit", ["Alt+4"], "", "";
    ZoomFitLarger = "view.zoom_fit_larger", "Zoom Auto Fit (Larger Only)", ["Alt+5"], "", "";
    FrameHalf = "view.frame_half", "Half Size", [], "", "";
    FrameNormal = "view.frame_normal", "Normal Size", [], "", "";
    FrameDouble = "view.frame_double", "Double Size", [], "", "";
    FrameStretch = "view.frame_stretch", "Stretch to Window", [], "", "";
    FrameInside = "view.frame_inside", "Touch Window From Inside", [], "", "";
    FrameOutside = "view.frame_outside", "Touch Window From Outside", [], "", "";
    KeepAspect = "view.keep_aspect", "Keep Aspect Ratio", [], "", "";
    AspectDefault = "view.aspect_default", "Aspect Ratio: Default", [], "", "";
    Aspect4x3 = "view.aspect_4_3", "Aspect Ratio: 4:3", [], "", "";
    Aspect5x4 = "view.aspect_5_4", "Aspect Ratio: 5:4", [], "", "";
    Aspect16x9 = "view.aspect_16_9", "Aspect Ratio: 16:9", [], "", "";
    Aspect235 = "view.aspect_235", "Aspect Ratio: 2.35:1", [], "", "";
    Aspect185 = "view.aspect_185", "Aspect Ratio: 1.85:1", [], "", "";
    AspectNext = "view.aspect_next", "Next Aspect Ratio", ["Ctrl+Shift+A"], "", "";
    CropNone = "view.crop_none", "Crop: None", [], "", "";
    Crop4x3 = "view.crop_4_3", "Crop to 4:3", [], "", "";
    Crop16x9 = "view.crop_16_9", "Crop to 16:9", [], "", "";
    Crop185 = "view.crop_185", "Crop to 1.85:1", [], "", "";
    Crop235 = "view.crop_235", "Crop to 2.35:1", [], "", "";
    PanLeft = "view.pan_left", "Pan Left", ["Ctrl+Num 4"], "", "";
    PanRight = "view.pan_right", "Pan Right", ["Ctrl+Num 6"], "", "";
    PanUp = "view.pan_up", "Pan Up", ["Ctrl+Num 8"], "", "";
    PanDown = "view.pan_down", "Pan Down", ["Ctrl+Num 2"], "", "";
    PanUpLeft = "view.pan_up_left", "Pan Up-Left", ["Ctrl+Num 7"], "", "";
    PanUpRight = "view.pan_up_right", "Pan Up-Right", ["Ctrl+Num 9"], "", "";
    PanDownLeft = "view.pan_down_left", "Pan Down-Left", ["Ctrl+Num 1"], "", "";
    PanDownRight = "view.pan_down_right", "Pan Down-Right", ["Ctrl+Num 3"], "", "";
    PanCenter = "view.pan_center", "Pan Centre", ["Ctrl+Num 5"], "", "";
    ZoomIn = "view.zoom_in", "Video Frame: Increase Size", ["Num 9"], "", "";
    ZoomOut = "view.zoom_out", "Video Frame: Decrease Size", ["Num 1"], "", "";
    WidthInc = "view.width_inc", "Video Frame: Increase Width", ["Num 6"], "", "";
    WidthDec = "view.width_dec", "Video Frame: Decrease Width", ["Num 4"], "", "";
    HeightInc = "view.height_inc", "Video Frame: Increase Height", ["Num 8"], "", "";
    HeightDec = "view.height_dec", "Video Frame: Decrease Height", ["Num 2"], "", "";
    PanReset = "view.pan_reset", "Video Frame: Reset", ["Num 5"], "", "";
    RotateCw = "view.rotate_cw", "Rotate Clockwise", ["Alt+Num 1"], "", "";
    RotateCcw = "view.rotate_ccw", "Rotate Counter-clockwise", ["Alt+Num 3"], "", "";
    FlipH = "view.flip_h", "Flip Horizontally", ["Alt+Num 4"], "", "";
    FlipV = "view.flip_v", "Flip Vertically", ["Alt+Num 8"], "", "";
    TransformReset = "view.transform_reset", "Reset Rotation and Flip", ["Alt+Num 5"], "", "";
    BrightnessUp = "view.brightness_up", "Brightness +", [], "", "";
    BrightnessDown = "view.brightness_down", "Brightness -", [], "", "";
    ContrastUp = "view.contrast_up", "Contrast +", [], "", "";
    ContrastDown = "view.contrast_down", "Contrast -", [], "", "";
    HueUp = "view.hue_up", "Hue +", [], "", "";
    HueDown = "view.hue_down", "Hue -", [], "", "";
    SaturationUp = "view.saturation_up", "Saturation +", [], "", "";
    SaturationDown = "view.saturation_down", "Saturation -", [], "", "";
    ColorReset = "view.color_reset", "Reset Colour Controls", [], "", "";
    ShadersToggle = "view.shaders_toggle", "Toggle Shaders", ["Ctrl+P"], "", "";
    ShadersSelect = "view.shaders_select", "Select Shaders...", [], "", "";
    OnTopNever = "view.ontop_never", "On Top: Never", [], "", "";
    OnTopAlways = "view.ontop_always", "On Top: Always", [], "", "";
    OnTopPlaying = "view.ontop_playing", "On Top: While Playing", [], "", "";
    OnTopVideo = "view.ontop_video", "On Top: While Playing Video", [], "", "";
    OnTopCycle = "view.ontop_cycle", "On Top (Cycle)", ["Ctrl+A"], "", "";
    ThemeSystem = "view.theme_system", "Theme: Follow Windows", [], "", "";
    ThemeLight = "view.theme_light", "Theme: Light", [], "", "";
    ThemeDark = "view.theme_dark", "Theme: Dark", [], "", "";
    StatsOverlay = "view.stats_overlay", "Statistics Overlay", ["Ctrl+J"], "", "";
    OsdTime = "view.osd_time", "OSD: Show Current Time", ["Ctrl+I"], "", "";
    OsdFileName = "view.osd_filename", "OSD: Show File Name", ["N"], "", "";
    PlayerMenu = "view.player_menu", "Player Menu", ["Menu Key"], "Right Click", "";
    BossKey = "view.boss", "Boss Key (Pause and Minimize)", ["B"], "", "";
    History = "view.history", "Playback History...", ["Ctrl+H"], "", "";
    Options = "view.options", "Options...", ["O"], "", "";

    // Play
    PlayPause = "play.play_pause", "Play/Pause", ["Space"], "Left Click", "Media Play/Pause";
    Play = "play.play", "Play", [], "", "Media Play";
    Pause = "play.pause", "Pause", [], "", "Media Pause";
    Stop = "play.stop", "Stop", ["."], "", "Media Stop";
    FrameStep = "play.frame_step", "Frame Step", ["Ctrl+Right"], "", "";
    FrameStepBack = "play.frame_step_back", "Frame Step Backward", ["Ctrl+Left"], "", "";
    SpeedUp = "play.speed_up", "Increase Rate", ["Ctrl+Up"], "", "Media Fast Forward";
    SpeedDown = "play.speed_down", "Decrease Rate", ["Ctrl+Down"], "", "Media Rewind";
    SpeedReset = "play.speed_reset", "Reset Rate", ["Ctrl+R"], "", "";
    PitchCorrection = "play.pitch_correction", "Pitch Correction", [], "", "";
    AbSetA = "play.ab_set_a", "A-B Repeat: Set A", ["["], "", "";
    AbSetB = "play.ab_set_b", "A-B Repeat: Set B", ["]"], "", "";
    AbClear = "play.ab_clear", "A-B Repeat: Clear", ["\\"], "", "";
    AudioNext = "play.audio_next", "Next Audio Track", ["A"], "", "";
    AudioPrev = "play.audio_prev", "Previous Audio Track", ["Shift+A"], "", "";
    AudioDelayPlus = "play.audio_delay_plus", "Audio Delay +10 ms", ["Num +"], "", "";
    AudioDelayMinus = "play.audio_delay_minus", "Audio Delay -10 ms", ["Num -"], "", "";
    AudioDelayReset = "play.audio_delay_reset", "Reset Audio Delay", ["Num *"], "", "";
    SubNext = "play.sub_next", "Next Subtitle Track", ["S"], "", "";
    SubPrev = "play.sub_prev", "Previous Subtitle Track", ["Shift+S"], "", "";
    SubToggle = "play.sub_toggle", "Show / Hide Subtitles", ["W"], "", "";
    SubDelayPlus = "play.sub_delay_plus", "Subtitle Delay +", ["F2"], "", "";
    SubDelayMinus = "play.sub_delay_minus", "Subtitle Delay -", ["F1"], "", "";
    SubDelayReset = "play.sub_delay_reset", "Reset Subtitle Delay", ["Shift+F1"], "", "";
    SubDelayFinePlus = "play.sub_delay_fine_plus", "Subtitle Delay +100 ms", ["Alt+Page Up"], "", "";
    SubDelayFineMinus = "play.sub_delay_fine_minus", "Subtitle Delay -100 ms", ["Alt+Page Down"], "", "";
    SubSeekPrev = "play.sub_seek_prev", "Go to Previous Subtitle", ["Y"], "", "";
    SubSeekNext = "play.sub_seek_next", "Go to Next Subtitle", ["U"], "", "";
    SubSizeUp = "play.sub_size_up", "Subtitle Size +", ["Ctrl+Num +"], "", "";
    SubSizeDown = "play.sub_size_down", "Subtitle Size -", ["Ctrl+Num -"], "", "";
    SubPosUp = "play.sub_pos_up", "Move Subtitles Up", ["Ctrl+Shift+Num +"], "", "";
    SubPosDown = "play.sub_pos_down", "Move Subtitles Down", ["Ctrl+Shift+Num -"], "", "";
    SecondarySubNext = "play.secondary_sub_next", "Next Secondary Subtitle", ["Ctrl+Shift+S"], "", "";
    SubStyle = "play.sub_style", "Subtitle Style...", [], "", "";
    VideoNext = "play.video_next", "Next Video Track", [], "", "";
    VolumeUp = "play.volume_up", "Volume Up", ["Up"], "Wheel Up", "Volume Up";
    VolumeDown = "play.volume_down", "Volume Down", ["Down"], "Wheel Down", "Volume Down";
    Mute = "play.mute", "Mute", ["Ctrl+M"], "", "Volume Mute";
    VolumeBoostUp = "play.boost_up", "Volume Boost +", [], "", "";
    VolumeBoostDown = "play.boost_down", "Volume Boost -", [], "", "";
    Normalize = "play.normalize", "Normalize Volume", ["Ctrl+N"], "", "";
    DownmixAuto = "play.downmix_auto", "Channels: As in File", [], "", "";
    DownmixStereo = "play.downmix_stereo", "Channels: Stereo (Downmix)", [], "", "";
    DownmixMono = "play.downmix_mono", "Channels: Mono", [], "", "";
    HwDecToggle = "play.hwdec_toggle", "Hardware Decoding", ["Ctrl+Shift+H"], "", "";
    Deinterlace = "play.deinterlace", "Deinterlace", ["Ctrl+Shift+D"], "", "";
    LoopFile = "play.loop_file", "Repeat File", ["Ctrl+Shift+L"], "", "";
    LoopPlaylist = "play.loop_playlist", "Repeat Playlist", [], "", "";
    Shuffle = "play.shuffle", "Shuffle", ["Ctrl+Shift+F"], "", "";
    AfterNothing = "play.after_nothing", "After Playback: Do Nothing", [], "", "";
    AfterNext = "play.after_next", "After Playback: Play Next File", [], "", "";
    AfterClose = "play.after_close", "After Playback: Close", [], "", "";
    AfterExit = "play.after_exit", "After Playback: Exit", [], "", "";

    // Navigate
    Previous = "nav.previous", "Previous", ["Page Up"], "X1 Button", "Media Previous Track";
    Next = "nav.next", "Next", ["Page Down"], "X2 Button", "Media Next Track";
    PrevFile = "nav.prev_file", "Previous File", ["Ctrl+Page Up"], "", "";
    NextFile = "nav.next_file", "Next File", ["Ctrl+Page Down"], "", "";
    PrevChapter = "nav.prev_chapter", "Previous Chapter", [], "", "";
    NextChapter = "nav.next_chapter", "Next Chapter", [], "", "";
    JumpBackSmall = "nav.back_small", "Jump Backward (Small)", [], "", "";
    JumpFwdSmall = "nav.fwd_small", "Jump Forward (Small)", [], "", "";
    JumpBackMedium = "nav.back_medium", "Jump Backward (Medium)", ["Left"], "", "";
    JumpFwdMedium = "nav.fwd_medium", "Jump Forward (Medium)", ["Right"], "", "";
    JumpBackLarge = "nav.back_large", "Jump Backward (Large)", [], "Ctrl+Wheel Down", "";
    JumpFwdLarge = "nav.fwd_large", "Jump Forward (Large)", [], "Ctrl+Wheel Up", "";
    JumpBackKey = "nav.back_keyframe", "Jump Backward (Keyframe)", ["Shift+Left"], "", "";
    JumpFwdKey = "nav.fwd_keyframe", "Jump Forward (Keyframe)", ["Shift+Right"], "", "";
    JumpStart = "nav.start", "Jump to Beginning", ["Home"], "", "";
    GoTo = "nav.goto", "Go To...", ["Ctrl+G"], "", "";

    // Favorites
    FavAdd = "fav.add", "Add to Favorites...", ["Shift+Q"], "", "";
    FavOrganize = "fav.organize", "Organize Favorites...", [], "", "";

    // Help
    HelpKeys = "help.keys", "Keyboard Shortcuts...", [], "", "";
    HelpHome = "help.home", "PlayForge on GitHub", [], "", "";
    HelpDeveloper = "help.developer", "zheer.dev", [], "", "";
    HelpLicenses = "help.licenses", "Licences (libmpv, FFmpeg)...", [], "", "";
    About = "help.about", "About PlayForge...", [], "", "";
}

/// Commands that open a window of their own (file pickers, dialogs, the menu).
/// While one is already open they are ignored: they can still arrive then from
/// the web remote, the taskbar, media keys or another process.
pub fn opens_dialog(cmd: Cmd) -> bool {
    use Cmd::*;
    matches!(
        cmd,
        QuickOpen | OpenFile | AddFiles | OpenFolder | OpenDisc | OpenUrl | SavePlaylist | LoadSubtitle | LoadAudio | SaveImage | Properties | ShadersSelect | PlayerMenu | History | Options | SubStyle | GoTo | FavAdd | FavOrganize | HelpKeys | HelpLicenses | About
    )
}

pub fn def(cmd: Cmd) -> &'static CmdDef {
    &COMMANDS[cmd as usize]
}

pub fn menu_id(cmd: Cmd) -> u16 {
    CMD_ID_BASE + cmd as u16
}

pub fn from_menu_id(id: u16) -> Option<Cmd> {
    id.checked_sub(CMD_ID_BASE).and_then(|i| COMMANDS.get(i as usize)).map(|d| d.cmd)
}

pub fn from_name(name: &str) -> Option<Cmd> {
    COMMANDS.iter().find(|d| d.name == name).map(|d| d.cmd)
}

/// The group a command belongs to, from its name ("play.stop" -> "Play").
pub fn group(cmd: Cmd) -> &'static str {
    match def(cmd).name.split('.').next().unwrap_or("") {
        "file" => "File",
        "view" => "View",
        "play" => "Play",
        "nav" => "Navigate",
        "fav" => "Favorites",
        "help" => "Help",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_consistent() {
        let mut names = std::collections::HashSet::new();
        for (i, d) in COMMANDS.iter().enumerate() {
            assert_eq!(d.cmd as usize, i);
            assert!(names.insert(d.name), "duplicate {}", d.name);
            assert_eq!(from_menu_id(menu_id(d.cmd)), Some(d.cmd));
            assert_eq!(from_name(d.name), Some(d.cmd));
            assert!(!group(d.cmd).is_empty());
        }
        assert!(COMMANDS.len() > 150);
    }

    #[test]
    fn dialog_commands_are_known() {
        for c in [Cmd::Options, Cmd::OpenFile, Cmd::About, Cmd::GoTo, Cmd::HelpKeys, Cmd::SubStyle] {
            assert!(opens_dialog(c), "{}", def(c).name);
        }
        for c in [Cmd::PlayPause, Cmd::Stop, Cmd::Next, Cmd::VolumeUp, Cmd::Exit, Cmd::Fullscreen] {
            assert!(!opens_dialog(c), "{}", def(c).name);
        }
    }
}
