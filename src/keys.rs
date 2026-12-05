//! Key, mouse and app-command triggers: names, parsing, formatting and the
//! binding table (defaults from commands.rs plus the user's overrides).

use crate::commands::{Cmd, COMMANDS};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MOD_CTRL: u8 = 1;
pub const MOD_ALT: u8 = 2;
pub const MOD_SHIFT: u8 = 4;

/// A keyboard trigger: modifiers plus a Windows virtual-key code.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Hotkey {
    pub mods: u8,
    pub vk: u16,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MouseButton {
    LeftClick,
    LeftDbl,
    Middle,
    Right,
    X1,
    X2,
    WheelUp,
    WheelDown,
    WheelLeft,
    WheelRight,
}

pub const MOUSE_NAMES: [(MouseButton, &str); 10] = [
    (MouseButton::LeftClick, "Left Click"),
    (MouseButton::LeftDbl, "Left Double Click"),
    (MouseButton::Middle, "Middle Click"),
    (MouseButton::Right, "Right Click"),
    (MouseButton::X1, "X1 Button"),
    (MouseButton::X2, "X2 Button"),
    (MouseButton::WheelUp, "Wheel Up"),
    (MouseButton::WheelDown, "Wheel Down"),
    (MouseButton::WheelLeft, "Wheel Left"),
    (MouseButton::WheelRight, "Wheel Right"),
];

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MouseTrigger {
    pub mods: u8,
    pub button: MouseButton,
}

/// WM_APPCOMMAND codes (from winuser.h) with readable names.
pub const APP_COMMANDS: [(u32, &str); 24] = [
    (1, "Browser Back"),
    (2, "Browser Forward"),
    (3, "Browser Refresh"),
    (4, "Browser Stop"),
    (7, "Browser Home"),
    (8, "Volume Mute"),
    (9, "Volume Down"),
    (10, "Volume Up"),
    (11, "Media Next Track"),
    (12, "Media Previous Track"),
    (13, "Media Stop"),
    (14, "Media Play/Pause"),
    (16, "Launch Media Select"),
    (22, "Bass Down"),
    (24, "Bass Up"),
    (29, "Open"),
    (30, "Close"),
    (31, "Save"),
    (46, "Media Play"),
    (47, "Media Pause"),
    (48, "Media Record"),
    (49, "Media Fast Forward"),
    (50, "Media Rewind"),
    (51, "Media Channel Up"),
];

pub fn app_command_name(code: u32) -> Option<&'static str> {
    APP_COMMANDS.iter().find(|(c, _)| *c == code).map(|(_, n)| *n)
}

pub fn app_command_code(name: &str) -> Option<u32> {
    APP_COMMANDS.iter().find(|(_, n)| n.eq_ignore_ascii_case(name.trim())).map(|(c, _)| *c)
}

/// Virtual-key names. The first name for a code is the one shown.
const VK_NAMES: &[(u16, &str)] = &[
    (0x08, "Backspace"),
    (0x09, "Tab"),
    (0x0D, "Enter"),
    (0x13, "Pause Key"),
    (0x14, "Caps Lock"),
    (0x1B, "Esc"),
    (0x20, "Space"),
    (0x21, "Page Up"),
    (0x22, "Page Down"),
    (0x23, "End"),
    (0x24, "Home"),
    (0x25, "Left"),
    (0x26, "Up"),
    (0x27, "Right"),
    (0x28, "Down"),
    (0x2C, "Print Screen"),
    (0x2D, "Insert"),
    (0x2E, "Delete"),
    (0x5D, "Menu Key"),
    (0x60, "Num 0"),
    (0x61, "Num 1"),
    (0x62, "Num 2"),
    (0x63, "Num 3"),
    (0x64, "Num 4"),
    (0x65, "Num 5"),
    (0x66, "Num 6"),
    (0x67, "Num 7"),
    (0x68, "Num 8"),
    (0x69, "Num 9"),
    (0x6A, "Num *"),
    (0x6B, "Num +"),
    (0x6D, "Num -"),
    (0x6E, "Num ."),
    (0x6F, "Num /"),
    (0x70, "F1"),
    (0x71, "F2"),
    (0x72, "F3"),
    (0x73, "F4"),
    (0x74, "F5"),
    (0x75, "F6"),
    (0x76, "F7"),
    (0x77, "F8"),
    (0x78, "F9"),
    (0x79, "F10"),
    (0x7A, "F11"),
    (0x7B, "F12"),
    (0x90, "Num Lock"),
    (0x91, "Scroll Lock"),
    (0xA6, "Browser Back Key"),
    (0xA7, "Browser Forward Key"),
    (0xAD, "Volume Mute Key"),
    (0xAE, "Volume Down Key"),
    (0xAF, "Volume Up Key"),
    (0xB0, "Media Next"),
    (0xB1, "Media Prev"),
    (0xB2, "Media Stop"),
    (0xB3, "Media Play/Pause"),
    (0xBA, ";"),
    (0xBB, "="),
    (0xBC, ","),
    (0xBD, "-"),
    (0xBE, "."),
    (0xBF, "/"),
    (0xC0, "`"),
    (0xDB, "["),
    (0xDC, "\\"),
    (0xDD, "]"),
    (0xDE, "'"),
    // Aliases accepted when reading.
    (0x0D, "Return"),
    (0x1B, "Escape"),
    (0x21, "PgUp"),
    (0x22, "PgDn"),
    (0x2E, "Del"),
    (0x2D, "Ins"),
    (0xBB, "Plus"),
    (0xBD, "Minus"),
    (0xBE, "Period"),
    (0xBC, "Comma"),
];

pub fn vk_name(vk: u16) -> String {
    if let Some((_, n)) = VK_NAMES.iter().find(|(c, _)| *c == vk) {
        return (*n).to_string();
    }
    match vk {
        0x30..=0x39 | 0x41..=0x5A => char::from(vk as u8).to_string(),
        _ => format!("Key 0x{vk:02X}"),
    }
}

pub fn vk_from_name(name: &str) -> Option<u16> {
    let n = name.trim();
    if n.len() == 1 {
        let c = n.chars().next()?.to_ascii_uppercase();
        if c.is_ascii_digit() || c.is_ascii_uppercase() {
            return Some(c as u16);
        }
    }
    if let Some((c, _)) = VK_NAMES.iter().find(|(_, s)| s.eq_ignore_ascii_case(n)) {
        return Some(*c);
    }
    if let Some(hex) = n.strip_prefix("Key 0x").or_else(|| n.strip_prefix("key 0x")) {
        return u16::from_str_radix(hex, 16).ok();
    }
    None
}

fn mods_prefix(mods: u8) -> String {
    let mut s = String::new();
    if mods & MOD_CTRL != 0 {
        s.push_str("Ctrl+");
    }
    if mods & MOD_ALT != 0 {
        s.push_str("Alt+");
    }
    if mods & MOD_SHIFT != 0 {
        s.push_str("Shift+");
    }
    s
}

/// Splits "Ctrl+Shift+Num +" into modifiers and the rest. A trailing "+" key is kept.
fn split_mods(text: &str) -> (u8, String) {
    let mut mods = 0u8;
    let mut rest = text.trim();
    loop {
        let lower = rest.to_ascii_lowercase();
        let take = if lower.starts_with("ctrl+") {
            Some((MOD_CTRL, 5))
        } else if lower.starts_with("control+") {
            Some((MOD_CTRL, 8))
        } else if lower.starts_with("alt+") {
            Some((MOD_ALT, 4))
        } else if lower.starts_with("shift+") {
            Some((MOD_SHIFT, 6))
        } else {
            None
        };
        match take {
            Some((m, n)) if rest.len() > n => {
                mods |= m;
                rest = &rest[n..];
            }
            _ => break,
        }
    }
    (mods, rest.to_string())
}

impl Hotkey {
    pub fn new(mods: u8, vk: u16) -> Hotkey {
        Hotkey { mods, vk }
    }
    pub fn parse(text: &str) -> Option<Hotkey> {
        let (mods, rest) = split_mods(text);
        let rest = if rest == "+" { "Plus".to_string() } else { rest };
        vk_from_name(&rest).map(|vk| Hotkey { mods, vk })
    }
}

impl std::fmt::Display for Hotkey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}", mods_prefix(self.mods), vk_name(self.vk))
    }
}

impl MouseTrigger {
    pub fn parse(text: &str) -> Option<MouseTrigger> {
        let (mods, rest) = split_mods(text);
        MOUSE_NAMES.iter().find(|(_, n)| n.eq_ignore_ascii_case(rest.trim())).map(|(b, _)| MouseTrigger { mods, button: *b })
    }
}

impl std::fmt::Display for MouseTrigger {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = MOUSE_NAMES.iter().find(|(b, _)| *b == self.button).map(|(_, n)| *n).unwrap_or("?");
        write!(f, "{}{}", mods_prefix(self.mods), name)
    }
}

/// The user's binding for one command, as stored in the settings file.
/// Empty strings mean "none"; a missing entry means "the default".
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(default)]
pub struct StoredBinding {
    pub keys: Vec<String>,
    pub mouse: String,
    pub app: String,
}

/// A resolved binding.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Binding {
    pub keys: Vec<Hotkey>,
    pub mouse: Option<MouseTrigger>,
    pub app: Option<u32>,
}

impl Binding {
    pub fn to_stored(&self) -> StoredBinding {
        StoredBinding {
            keys: self.keys.iter().map(|k| k.to_string()).collect(),
            mouse: self.mouse.map(|m| m.to_string()).unwrap_or_default(),
            app: self.app.and_then(app_command_name).unwrap_or("").to_string(),
        }
    }
    pub fn from_stored(s: &StoredBinding) -> Binding {
        Binding {
            keys: s.keys.iter().filter_map(|k| Hotkey::parse(k)).collect(),
            mouse: if s.mouse.trim().is_empty() { None } else { MouseTrigger::parse(&s.mouse) },
            app: if s.app.trim().is_empty() { None } else { app_command_code(&s.app) },
        }
    }
}

pub fn default_binding(cmd: Cmd) -> Binding {
    let d = crate::commands::def(cmd);
    Binding {
        keys: d.keys.iter().filter_map(|k| Hotkey::parse(k)).collect(),
        mouse: if d.mouse.is_empty() { None } else { MouseTrigger::parse(d.mouse) },
        app: if d.app.is_empty() { None } else { app_command_code(d.app) },
    }
}

/// The live table of bindings for every command.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyMap {
    pub bindings: Vec<(Cmd, Binding)>,
}

impl KeyMap {
    pub fn defaults() -> KeyMap {
        KeyMap { bindings: COMMANDS.iter().map(|d| (d.cmd, default_binding(d.cmd))).collect() }
    }

    /// Defaults with the stored overrides applied (unknown command names are ignored).
    pub fn from_overrides(over: &BTreeMap<String, StoredBinding>) -> KeyMap {
        let mut km = KeyMap::defaults();
        for (cmd, b) in km.bindings.iter_mut() {
            if let Some(s) = over.get(crate::commands::def(*cmd).name) {
                *b = Binding::from_stored(s);
            }
        }
        km
    }

    /// Only the bindings that differ from the defaults, keyed by command name.
    pub fn overrides(&self) -> BTreeMap<String, StoredBinding> {
        let mut m = BTreeMap::new();
        for (cmd, b) in &self.bindings {
            if *b != default_binding(*cmd) {
                m.insert(crate::commands::def(*cmd).name.to_string(), b.to_stored());
            }
        }
        m
    }

    pub fn get(&self, cmd: Cmd) -> Option<&Binding> {
        self.bindings.iter().find(|(c, _)| *c == cmd).map(|(_, b)| b)
    }

    pub fn set(&mut self, cmd: Cmd, b: Binding) {
        if let Some(slot) = self.bindings.iter_mut().find(|(c, _)| *c == cmd) {
            slot.1 = b;
        }
    }

    pub fn by_key(&self, k: Hotkey) -> Option<Cmd> {
        self.bindings.iter().find(|(_, b)| b.keys.contains(&k)).map(|(c, _)| *c)
    }

    pub fn by_mouse(&self, m: MouseTrigger) -> Option<Cmd> {
        self.bindings.iter().find(|(_, b)| b.mouse == Some(m)).map(|(c, _)| *c)
    }

    pub fn by_app(&self, code: u32) -> Option<Cmd> {
        self.bindings.iter().find(|(_, b)| b.app == Some(code)).map(|(c, _)| *c)
    }

    /// The first key of a command, formatted for a menu ("Ctrl+O").
    pub fn menu_text(&self, cmd: Cmd) -> Option<String> {
        self.get(cmd).and_then(|b| b.keys.first()).map(|k| k.to_string())
    }

    /// Commands sharing a trigger: each entry is (trigger text, commands).
    pub fn conflicts(&self) -> Vec<(String, Vec<Cmd>)> {
        let mut by: BTreeMap<String, Vec<Cmd>> = BTreeMap::new();
        for (cmd, b) in &self.bindings {
            for k in &b.keys {
                by.entry(k.to_string()).or_default().push(*cmd);
            }
            if let Some(m) = b.mouse {
                by.entry(m.to_string()).or_default().push(*cmd);
            }
            if let Some(a) = b.app {
                by.entry(format!("App: {}", app_command_name(a).unwrap_or("?"))).or_default().push(*cmd);
            }
        }
        by.into_iter()
            .filter_map(|(k, mut v)| {
                v.dedup();
                (v.len() > 1).then_some((k, v))
            })
            .collect()
    }

    /// Does `cmd` share any of its triggers with another command?
    pub fn has_conflict(&self, cmd: Cmd) -> bool {
        self.conflicts().iter().any(|(_, v)| v.contains(&cmd))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_format_round_trip() {
        for s in ["Ctrl+O", "Space", "Alt+Enter", "Ctrl+Shift+Right", "Num +", "Ctrl+Num 5", "F11", "[", ".", "Shift+F10", "Page Up"] {
            let k = Hotkey::parse(s).unwrap_or_else(|| panic!("{s}"));
            assert_eq!(k.to_string(), s);
        }
        assert_eq!(Hotkey::parse("ctrl+o"), Hotkey::parse("Ctrl+O"));
        assert_eq!(Hotkey::parse("PgDn").unwrap().vk, 0x22);
        assert_eq!(Hotkey::parse("Ctrl++").unwrap(), Hotkey::new(MOD_CTRL, 0xBB));
        assert!(Hotkey::parse("Ctrl+Nope").is_none());
    }

    #[test]
    fn mouse_and_app_names() {
        let m = MouseTrigger::parse("Ctrl+Wheel Up").unwrap();
        assert_eq!(m, MouseTrigger { mods: MOD_CTRL, button: MouseButton::WheelUp });
        assert_eq!(m.to_string(), "Ctrl+Wheel Up");
        assert_eq!(app_command_code("Media Play/Pause"), Some(14));
        assert_eq!(app_command_name(11), Some("Media Next Track"));
    }

    #[test]
    fn defaults_have_no_conflicts() {
        let km = KeyMap::defaults();
        let c = km.conflicts();
        assert!(c.is_empty(), "default conflicts: {c:?}");
    }

    #[test]
    fn every_default_trigger_parses() {
        for d in COMMANDS {
            for k in d.keys {
                assert!(Hotkey::parse(k).is_some(), "{}: key {k}", d.name);
            }
            assert!(d.mouse.is_empty() || MouseTrigger::parse(d.mouse).is_some(), "{}: mouse {}", d.name, d.mouse);
            assert!(d.app.is_empty() || app_command_code(d.app).is_some(), "{}: app {}", d.name, d.app);
        }
    }

    #[test]
    fn overrides_round_trip_and_conflict_detection() {
        let mut km = KeyMap::defaults();
        assert!(km.overrides().is_empty());
        let space = Hotkey::parse("Space").unwrap();
        let pp = km.by_key(space).expect("space bound");
        // Bind Space to Stop as well: a conflict appears.
        let mut b = km.get(Cmd::Stop).unwrap().clone();
        b.keys = vec![space];
        km.set(Cmd::Stop, b);
        assert!(km.has_conflict(Cmd::Stop));
        assert!(km.has_conflict(pp));
        let over = km.overrides();
        assert_eq!(over.len(), 1);
        let back = KeyMap::from_overrides(&over);
        assert_eq!(back, km);
        // Reset to defaults clears it.
        assert!(KeyMap::from_overrides(&BTreeMap::new()).conflicts().is_empty());
    }
}
