//! Playback history and per-file resume positions (history.json beside the settings).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const MAX_ENTRIES: usize = 500;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct HistEntry {
    pub path: String,
    pub title: String,
    /// Last position in seconds (0 when finished or not worth resuming).
    pub position: f64,
    pub duration: f64,
    /// Unix seconds.
    pub last_played: u64,
    pub plays: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct History {
    pub entries: Vec<HistEntry>,
    #[serde(skip)]
    pub dirty: bool,
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

impl History {
    pub fn path() -> PathBuf {
        crate::settings::settings_dir().join("history.json")
    }

    pub fn load() -> History {
        std::fs::read_to_string(Self::path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&mut self) {
        if !self.dirty {
            return;
        }
        let p = Self::path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, serde_json::to_string(self).unwrap_or_default()).is_ok() && std::fs::rename(&tmp, &p).is_ok() {
            self.dirty = false;
        }
    }

    pub fn get(&self, path: &str) -> Option<&HistEntry> {
        self.entries.iter().find(|e| same(&e.path, path))
    }

    /// Records that `path` started playing (moves it to the top).
    pub fn touch(&mut self, path: &str, title: &str) {
        let mut e = match self.entries.iter().position(|e| same(&e.path, path)) {
            Some(i) => self.entries.remove(i),
            None => HistEntry { path: path.to_string(), ..Default::default() },
        };
        if !title.is_empty() {
            e.title = title.to_string();
        }
        e.last_played = now_secs();
        e.plays += 1;
        self.entries.insert(0, e);
        self.entries.truncate(MAX_ENTRIES);
        self.dirty = true;
    }

    /// Stores the position to resume from. Positions near the start or the end
    /// are stored as 0 (start over next time).
    pub fn set_position(&mut self, path: &str, pos: f64, duration: f64, min_secs: f64) {
        let keep = pos >= min_secs.max(1.0) && (duration <= 0.0 || pos < duration - 10.0_f64.max(duration * 0.02));
        let p = if keep { pos } else { 0.0 };
        if let Some(e) = self.entries.iter_mut().find(|e| same(&e.path, path)) {
            if e.position != p || (duration > 0.0 && e.duration != duration) {
                e.position = p;
                if duration > 0.0 {
                    e.duration = duration;
                }
                self.dirty = true;
            }
        } else {
            self.entries.insert(0, HistEntry { path: path.to_string(), position: p, duration, last_played: now_secs(), plays: 1, ..Default::default() });
            self.dirty = true;
        }
    }

    pub fn resume_position(&self, path: &str) -> Option<f64> {
        self.get(path).map(|e| e.position).filter(|p| *p > 0.0)
    }

    pub fn remove(&mut self, path: &str) {
        self.entries.retain(|e| !same(&e.path, path));
        self.dirty = true;
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resume_rules() {
        let mut h = History::default();
        h.touch("C:\\a.mkv", "A");
        h.set_position("C:\\a.mkv", 300.0, 3600.0, 60.0);
        assert_eq!(h.resume_position("c:\\A.mkv"), Some(300.0));
        // Too early: start over.
        h.set_position("C:\\a.mkv", 20.0, 3600.0, 60.0);
        assert_eq!(h.resume_position("C:\\a.mkv"), None);
        // Near the end: start over.
        h.set_position("C:\\a.mkv", 3595.0, 3600.0, 60.0);
        assert_eq!(h.resume_position("C:\\a.mkv"), None);
        h.touch("C:\\b.mkv", "B");
        assert_eq!(h.entries[0].path, "C:\\b.mkv");
        h.touch("C:\\a.mkv", "");
        assert_eq!(h.entries[0].path, "C:\\a.mkv");
        assert_eq!(h.entries[0].plays, 2);
        assert_eq!(h.entries[0].title, "A");
    }
}
