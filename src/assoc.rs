//! Opt-in, per-user file associations and Explorer menu entries (HKCU only).
//! Everything is first turned into a list of registry operations, so it can be
//! shown (dry run) before anything is written, and undone exactly.

use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum RegOp {
    /// Set a string value under HKCU\<key> (empty name = the default value).
    SetString { key: String, name: String, value: String },
    DeleteValue { key: String, name: String },
    DeleteTree { key: String },
}

impl fmt::Display for RegOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegOp::SetString { key, name, value } => write!(f, "SET    HKCU\\{key} [{}] = {value}", if name.is_empty() { "(Default)" } else { name }),
            RegOp::DeleteValue { key, name } => write!(f, "DELVAL HKCU\\{key} [{name}]"),
            RegOp::DeleteTree { key } => write!(f, "DELKEY HKCU\\{key}"),
        }
    }
}

const CLASSES: &str = "Software\\Classes";
const APP_KEY: &str = "Software\\PlayForge\\Capabilities";

fn set(key: String, name: &str, value: String) -> RegOp {
    RegOp::SetString { key, name: name.to_string(), value }
}

fn progid(ext: &str) -> String {
    format!("PlayForge.{}", ext.trim_start_matches('.').to_ascii_lowercase())
}

fn kind_of(ext: &str) -> &'static str {
    let e = ext.trim_start_matches('.').to_ascii_lowercase();
    if crate::playlist::AUDIO_EXTS.contains(&e.as_str()) {
        "Audio"
    } else if crate::playlist::PLAYLIST_EXTS.contains(&e.as_str()) {
        "Playlist"
    } else {
        "Video"
    }
}

/// Registry operations that register PlayForge for `exts` (and optionally the
/// Explorer right-click entries). Windows does not let programs make themselves
/// the default player; this makes PlayForge a choice in "Open with" and in
/// Settings > Default apps.
pub fn register_plan(exe: &str, exts: &[String], context_menu: bool) -> Vec<RegOp> {
    let open = format!("\"{exe}\" \"%1\"");
    let add = format!("\"{exe}\" --add \"%1\"");
    let icon = format!("\"{exe}\",0");
    let mut ops = Vec::new();
    let app = format!("{CLASSES}\\Applications\\PlayForge.exe");
    ops.push(set(app.clone(), "FriendlyAppName", "PlayForge".into()));
    ops.push(set(format!("{app}\\DefaultIcon"), "", icon.clone()));
    ops.push(set(format!("{app}\\shell\\open\\command"), "", open.clone()));
    ops.push(set(APP_KEY.to_string(), "ApplicationName", "PlayForge".into()));
    ops.push(set(APP_KEY.to_string(), "ApplicationDescription", "PlayForge media player".into()));
    ops.push(set("Software\\RegisteredApplications".into(), "PlayForge", APP_KEY.into()));
    for ext in exts {
        let e = ext.trim_start_matches('.').to_ascii_lowercase();
        if e.is_empty() || !e.chars().all(|c| c.is_ascii_alphanumeric()) {
            continue;
        }
        let pid = progid(&e);
        let pk = format!("{CLASSES}\\{pid}");
        ops.push(set(pk.clone(), "", format!("{} file ({})", e.to_ascii_uppercase(), kind_of(&e))));
        ops.push(set(format!("{pk}\\DefaultIcon"), "", icon.clone()));
        ops.push(set(format!("{pk}\\shell\\open"), "", "Play with PlayForge".into()));
        ops.push(set(format!("{pk}\\shell\\open\\command"), "", open.clone()));
        ops.push(set(format!("{pk}\\shell\\enqueue"), "", "Add to PlayForge playlist".into()));
        ops.push(set(format!("{pk}\\shell\\enqueue\\command"), "", add.clone()));
        ops.push(set(format!("{CLASSES}\\.{e}\\OpenWithProgids"), &pid, String::new()));
        ops.push(set(format!("{app}\\SupportedTypes"), &format!(".{e}"), String::new()));
        ops.push(set(format!("{APP_KEY}\\FileAssociations"), &format!(".{e}"), pid.clone()));
        if context_menu {
            let sk = format!("{CLASSES}\\SystemFileAssociations\\.{e}\\shell");
            ops.push(set(format!("{sk}\\PlayForge.Play"), "", "Play with PlayForge".into()));
            ops.push(set(format!("{sk}\\PlayForge.Play"), "Icon", icon.clone()));
            ops.push(set(format!("{sk}\\PlayForge.Play\\command"), "", open.clone()));
            ops.push(set(format!("{sk}\\PlayForge.Enqueue"), "", "Add to PlayForge playlist".into()));
            ops.push(set(format!("{sk}\\PlayForge.Enqueue"), "Icon", icon.clone()));
            ops.push(set(format!("{sk}\\PlayForge.Enqueue\\command"), "", add.clone()));
        }
    }
    if context_menu {
        let dk = format!("{CLASSES}\\Directory\\shell\\PlayForge.Play");
        ops.push(set(dk.clone(), "", "Play with PlayForge".into()));
        ops.push(set(dk.clone(), "Icon", icon));
        ops.push(set(format!("{dk}\\command"), "", open));
    }
    ops
}

/// Operations that remove everything `register_plan` may have written for `exts`.
pub fn unregister_plan(exts: &[String]) -> Vec<RegOp> {
    let mut ops = Vec::new();
    for ext in exts {
        let e = ext.trim_start_matches('.').to_ascii_lowercase();
        if e.is_empty() || !e.chars().all(|c| c.is_ascii_alphanumeric()) {
            continue;
        }
        let pid = progid(&e);
        ops.push(RegOp::DeleteTree { key: format!("{CLASSES}\\{pid}") });
        ops.push(RegOp::DeleteValue { key: format!("{CLASSES}\\.{e}\\OpenWithProgids"), name: pid });
        ops.push(RegOp::DeleteTree { key: format!("{CLASSES}\\SystemFileAssociations\\.{e}\\shell\\PlayForge.Play") });
        ops.push(RegOp::DeleteTree { key: format!("{CLASSES}\\SystemFileAssociations\\.{e}\\shell\\PlayForge.Enqueue") });
    }
    ops.push(RegOp::DeleteTree { key: format!("{CLASSES}\\Directory\\shell\\PlayForge.Play") });
    ops.push(RegOp::DeleteTree { key: format!("{CLASSES}\\Applications\\PlayForge.exe") });
    ops.push(RegOp::DeleteValue { key: "Software\\RegisteredApplications".into(), name: "PlayForge".into() });
    ops.push(RegOp::DeleteTree { key: "Software\\PlayForge".into() });
    ops
}

/// All extensions PlayForge offers to register.
pub fn all_exts() -> Vec<String> {
    let mut v: Vec<String> = crate::playlist::VIDEO_EXTS.iter().chain(crate::playlist::AUDIO_EXTS).chain(&["m3u", "m3u8", "pls"]).map(|s| s.to_string()).collect();
    v.sort();
    v.dedup();
    v
}

/// Writes the operations to HKCU, then tells Explorer that associations changed.
#[cfg(windows)]
pub fn apply(ops: &[RegOp]) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::*;
    use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let mut errors = Vec::new();
    for op in ops {
        unsafe {
            match op {
                RegOp::SetString { key, name, value } => {
                    let mut hk = HKEY::default();
                    let k = w(key);
                    let r = RegCreateKeyExW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), 0, None, REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut hk, None);
                    if r.is_err() {
                        errors.push(format!("{op}: {r:?}"));
                        continue;
                    }
                    let n = w(name);
                    let v = w(value);
                    let bytes = std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 2);
                    let r = RegSetValueExW(hk, PCWSTR(n.as_ptr()), 0, REG_SZ, Some(bytes));
                    if r.is_err() {
                        errors.push(format!("{op}: {r:?}"));
                    }
                    let _ = RegCloseKey(hk);
                }
                RegOp::DeleteValue { key, name } => {
                    let k = w(key);
                    let n = w(name);
                    let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()));
                }
                RegOp::DeleteTree { key } => {
                    let k = w(key);
                    let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()));
                    let _ = RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()));
                }
            }
        }
    }
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

/// Is PlayForge currently registered for `ext` (per-user)?
#[cfg(windows)]
pub fn is_registered(ext: &str) -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::*;
    let key: Vec<u16> = format!("{CLASSES}\\{}\\shell\\open\\command", progid(ext)).encode_utf16().chain(std::iter::once(0)).collect();
    let mut hk = HKEY::default();
    let ok = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), 0, KEY_READ, &mut hk) }.is_ok();
    if ok {
        unsafe {
            let _ = RegCloseKey(hk);
        }
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_is_hkcu_only_and_reversible() {
        let exts = vec!["mkv".to_string(), ".MP3".to_string(), "bad ext".to_string()];
        let reg = register_plan("C:\\Apps\\PlayForge\\PlayForge.exe", &exts, true);
        let text: Vec<String> = reg.iter().map(|o| o.to_string()).collect();
        assert!(text.iter().all(|t| t.contains("HKCU\\Software\\")));
        assert!(text.iter().any(|t| t.contains("Classes\\PlayForge.mkv\\shell\\open\\command") && t.contains("\"%1\"")));
        assert!(text.iter().any(|t| t.contains("Classes\\.mp3\\OpenWithProgids [PlayForge.mp3]")));
        assert!(text.iter().any(|t| t.contains("SystemFileAssociations\\.mkv\\shell\\PlayForge.Play")));
        assert!(!text.iter().any(|t| t.contains("bad ext")));
        // Never touches the user's choice or other programs' keys.
        assert!(!text.iter().any(|t| t.contains("UserChoice")));
        let un = unregister_plan(&exts);
        for op in &reg {
            if let RegOp::SetString { key, name, .. } = op {
                let covered = un.iter().any(|u| match u {
                    RegOp::DeleteTree { key: k } => key == k || key.starts_with(&format!("{k}\\")),
                    RegOp::DeleteValue { key: k, name: n } => key == k && name == n,
                    _ => false,
                });
                assert!(covered, "not undone: {key} [{name}]");
            }
        }
    }

    #[test]
    fn without_context_menu() {
        let reg = register_plan("C:\\PlayForge.exe", &["mp4".to_string()], false);
        assert!(!reg.iter().any(|o| o.to_string().contains("SystemFileAssociations")));
        assert!(!reg.iter().any(|o| o.to_string().contains("Directory\\shell")));
    }
}
