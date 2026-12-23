//! The playlist: entries, current index, shuffle order, M3U/PLS reading and
//! writing, folder scanning and the media-extension lists.

use std::path::{Path, PathBuf};

pub const VIDEO_EXTS: &[&str] = &[
    "3g2", "3gp", "amv", "asf", "avi", "divx", "dv", "evo", "f4v", "flv", "h264", "h265", "hevc", "ivf", "m1v", "m2t", "m2ts", "m2v", "m4v", "mjpeg", "mk3d", "mkv", "mov", "mp4", "mpe", "mpeg", "mpg", "mpv",
    "mts", "mxf", "nut", "ogm", "ogv", "qt", "rm", "rmvb", "tod", "trp", "ts", "tts", "vob", "vro", "webm", "wmv", "wtv", "y4m", "av1",
];
pub const AUDIO_EXTS: &[&str] = &[
    "aac", "ac3", "aif", "aifc", "aiff", "alac", "amr", "ape", "au", "caf", "dff", "dsf", "dts", "eac3", "flac", "m4a", "m4b", "mka", "mlp", "mp1", "mp2", "mp3", "mpa", "mpc", "oga", "ogg", "opus", "ra", "spx",
    "thd", "tta", "w64", "wav", "weba", "wma", "wv",
];
pub const PLAYLIST_EXTS: &[&str] = &["m3u", "m3u8", "pls", "cue"];
pub const SUB_EXTS: &[&str] = &["srt", "ass", "ssa", "vtt", "sub", "sup", "idx", "smi", "lrc", "txt"];

pub fn ext_of(p: &str) -> String {
    Path::new(p).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

pub fn is_media(p: &str) -> bool {
    let e = ext_of(p);
    VIDEO_EXTS.contains(&e.as_str()) || AUDIO_EXTS.contains(&e.as_str())
}

pub fn is_playlist_file(p: &str) -> bool {
    let e = ext_of(p);
    PLAYLIST_EXTS.contains(&e.as_str()) && e != "cue"
}

pub fn is_subtitle(p: &str) -> bool {
    SUB_EXTS.contains(&ext_of(p).as_str()) && ext_of(p) != "txt"
}

/// The most entries one playlist file (with the playlists it includes) may add.
pub const MAX_PLAYLIST_ENTRIES: usize = 100_000;
/// Playlist files larger than this are refused (a real one is a few hundred KB).
pub const MAX_PLAYLIST_BYTES: u64 = 32 * 1024 * 1024;
/// How deep playlists may include other playlists.
pub const MAX_PLAYLIST_DEPTH: usize = 8;

/// Protocols a playlist file may point at. Anything else (`av://`, `lavfi://`,
/// `edl://`, `memory://`, `fd://`...) is what mpv calls an unsafe playlist entry:
/// it can build filter graphs or read arbitrary data, so it is dropped.
const PLAYLIST_SCHEMES: &[&str] = &["http", "https", "rtmp", "rtmps", "rtsp", "rtsps", "rtp", "udp", "mms", "mmsh", "mmst", "srt", "ftp", "smb", "ytdl", "bd", "bluray", "dvd", "file"];

/// The `scheme` of "scheme://..." (lower case), if the text starts with one.
pub fn url_scheme(p: &str) -> Option<String> {
    let (scheme, _) = p.trim().split_once("://")?;
    let mut chars = scheme.chars();
    let first = chars.next()?;
    // One letter is a drive ("C://x" is a path, not a protocol).
    (scheme.len() > 1 && first.is_ascii_alphabetic() && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))).then(|| scheme.to_ascii_lowercase())
}

/// True when a line from a playlist file may be handed to mpv.
pub fn playlist_entry_allowed(p: &str) -> bool {
    match url_scheme(p) {
        None => true,
        Some(s) => PLAYLIST_SCHEMES.contains(&s.as_str()),
    }
}

pub fn is_url(p: &str) -> bool {
    let l = p.to_ascii_lowercase();
    ["http://", "https://", "rtmp://", "rtsp://", "rtp://", "udp://", "mms://", "srt://", "ftp://", "av://", "bd://", "bluray://", "dvd://", "smb://", "ytdl://"].iter().any(|s| l.starts_with(s))
}

/// "Natural" ordering: "ep2" sorts before "ep10"; case-insensitive.
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut ai, mut bi) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(c) = ai.peek().copied().filter(char::is_ascii_digit) {
                    na.push(c);
                    ai.next();
                }
                let mut nb = String::new();
                while let Some(c) = bi.peek().copied().filter(char::is_ascii_digit) {
                    nb.push(c);
                    bi.next();
                }
                let (ta, tb) = (na.trim_start_matches('0'), nb.trim_start_matches('0'));
                let o = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
            }
            (Some(x), Some(y)) => {
                let o = x.to_lowercase().cmp(y.to_lowercase());
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
                ai.next();
                bi.next();
            }
        }
    }
}

/// Does this folder link (junction, symbolic link) lead to a folder it is inside of?
fn leads_up(link: &Path) -> bool {
    match (std::fs::canonicalize(link), link.parent().map(std::fs::canonicalize)) {
        (Ok(target), Some(Ok(parent))) => parent.starts_with(&target),
        _ => true,
    }
}

/// Media files in a folder (not recursive), naturally sorted.
pub fn scan_folder(dir: &Path, recursive: bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut dirs = vec![dir.to_path_buf()];
    while let Some(d) = dirs.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        let mut files = Vec::new();
        let mut subdirs = Vec::new();
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                // A link back to a folder above would be walked again and again.
                if recursive && !(e.file_type().is_ok_and(|t| t.is_symlink()) && leads_up(&p)) {
                    subdirs.push(p);
                }
            } else {
                let s = p.to_string_lossy().to_string();
                if is_media(&s) {
                    files.push(s);
                }
            }
        }
        files.sort_by(|a, b| natural_cmp(a, b));
        out.extend(files);
        subdirs.sort_by(|a, b| natural_cmp(&b.to_string_lossy(), &a.to_string_lossy()));
        dirs.extend(subdirs);
    }
    out
}

/// The path in a `file:` address (`file:///C:/My%20Films/a.mkv`,
/// `file://server/share/a.mkv`); None for anything else.
pub fn file_url_path(l: &str) -> Option<String> {
    if url_scheme(l).as_deref() != Some("file") {
        return None;
    }
    let rest = l.trim().split_once("://")?.1;
    let to_path = |s: &str| {
        let s = s.replace('/', "\\");
        match s.strip_prefix('\\') {
            Some(local) => local.to_string(),
            None => match s.strip_prefix("localhost\\") {
                Some(local) => local.to_string(),
                None => format!("\\\\{s}"),
            },
        }
    };
    let b = rest.as_bytes();
    let hex = |i: usize| b.get(i).and_then(|c| (*c as char).to_digit(16)).map(|d| d as u8);
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match (b[i], hex(i + 1), hex(i + 2)) {
            (b'%', Some(h), Some(l)) => {
                out.push(h * 16 + l);
                i += 3;
            }
            (c, ..) => {
                out.push(c);
                i += 1;
            }
        }
    }
    let raw = to_path(rest);
    let decoded = String::from_utf8(out).map(|s| to_path(&s)).unwrap_or_else(|_| raw.clone());
    // Some programs write the name as it is, with a real "%20" in it.
    Some(if decoded != raw && !Path::new(&decoded).exists() && Path::new(&raw).exists() { raw } else { decoded })
}

/// Resolves a playlist line relative to the playlist's folder.
fn resolve(base: &Path, line: &str) -> String {
    let l = line.trim();
    if is_url(l) || url_scheme(l).is_some_and(|s| s != "file") {
        return l.to_string();
    }
    let l = file_url_path(l).unwrap_or_else(|| l.to_string());
    let p = Path::new(&l);
    if p.is_absolute() {
        l
    } else {
        base.join(p).to_string_lossy().to_string()
    }
}

/// Reads .m3u/.m3u8/.pls text into (path, title) entries.
pub fn parse_playlist(text: &str, base: &Path, ext: &str) -> Vec<(String, Option<String>)> {
    let text = text.trim_start_matches('\u{feff}');
    let mut out = Vec::new();
    if ext == "pls" {
        let mut files: Vec<(u32, String)> = Vec::new();
        let mut titles: std::collections::HashMap<u32, String> = Default::default();
        for line in text.lines() {
            let line = line.trim();
            let lower = line.to_ascii_lowercase();
            if let Some(rest) = lower.strip_prefix("file") {
                if let Some(eq) = rest.find('=') {
                    if let Ok(n) = rest[..eq].parse::<u32>() {
                        files.push((n, resolve(base, &line[4 + eq + 1..])));
                    }
                }
            } else if let Some(rest) = lower.strip_prefix("title") {
                if let Some(eq) = rest.find('=') {
                    if let Ok(n) = rest[..eq].parse::<u32>() {
                        titles.insert(n, line[5 + eq + 1..].to_string());
                    }
                }
            }
        }
        files.sort_by_key(|(n, _)| *n);
        for (n, f) in files {
            if out.len() >= MAX_PLAYLIST_ENTRIES {
                break;
            }
            if playlist_entry_allowed(&f) {
                out.push((f, titles.remove(&n)));
            }
        }
    } else {
        let mut title: Option<String> = None;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if let Some(info) = line.strip_prefix("#EXTINF:") {
                title = info.split_once(',').map(|(_, t)| t.trim().to_string()).filter(|t| !t.is_empty());
                continue;
            }
            if line.starts_with('#') {
                continue;
            }
            let entry = (resolve(base, line), title.take());
            if !playlist_entry_allowed(&entry.0) {
                continue;
            }
            out.push(entry);
            if out.len() >= MAX_PLAYLIST_ENTRIES {
                break;
            }
        }
    }
    out
}

/// Text of a playlist file: UTF-8, UTF-16 with a byte order mark, or else the
/// code page Windows uses for old programs.
fn decode_text(b: &[u8]) -> String {
    let utf16 = |f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b[2..].as_chunks::<2>().0.iter().map(|p| f(*p)).collect::<Vec<u16>>());
    if b.starts_with(&[0xFF, 0xFE]) {
        return utf16(u16::from_le_bytes);
    }
    if b.starts_with(&[0xFE, 0xFF]) {
        return utf16(u16::from_be_bytes);
    }
    if let Ok(s) = std::str::from_utf8(b) {
        return s.to_string();
    }
    use windows::Win32::Globalization::{MultiByteToWideChar, CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS};
    let mut w = vec![0u16; b.len()];
    let n = unsafe { MultiByteToWideChar(CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), b, Some(&mut w)) };
    if n > 0 {
        String::from_utf16_lossy(&w[..n as usize])
    } else {
        b.iter().map(|&c| c as char).collect()
    }
}

pub fn load_playlist_file(path: &Path) -> Result<Vec<(String, Option<String>)>, String> {
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > MAX_PLAYLIST_BYTES {
        return Err(format!("the file is too large for a playlist ({} MB)", size / (1024 * 1024)));
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let text = decode_text(&bytes);
    let base = path.parent().unwrap_or(Path::new("."));
    Ok(parse_playlist(&text, base, &ext_of(&path.to_string_lossy())))
}

/// Reads a playlist and, in place, the local playlists it includes, so every
/// entry is a playable item. Cycles (a.m3u -> b.m3u -> a.m3u, or a playlist
/// listing itself) are skipped, nesting stops at `MAX_PLAYLIST_DEPTH` and the
/// result is capped at `MAX_PLAYLIST_ENTRIES`.
pub fn load_playlist_tree(path: &Path) -> Result<Vec<(String, Option<String>)>, String> {
    fn key(p: &Path) -> String {
        std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().to_lowercase()
    }
    fn walk(path: &Path, depth: usize, stack: &mut Vec<String>, out: &mut Vec<(String, Option<String>)>) -> Result<(), String> {
        let items = load_playlist_file(path)?;
        stack.push(key(path));
        for (p, t) in items {
            if out.len() >= MAX_PLAYLIST_ENTRIES {
                break;
            }
            if !is_url(&p) && is_playlist_file(&p) {
                let inner = Path::new(&p);
                if depth + 1 >= MAX_PLAYLIST_DEPTH || stack.contains(&key(inner)) || !inner.is_file() {
                    continue;
                }
                // A broken included playlist is skipped; the rest still loads.
                let _ = walk(inner, depth + 1, stack, out);
                continue;
            }
            out.push((p, t));
        }
        stack.pop();
        Ok(())
    }
    let mut out = Vec::new();
    walk(path, 0, &mut Vec::new(), &mut out)?;
    Ok(out)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub path: String,
    pub title: Option<String>,
    pub duration: Option<f64>,
}

impl Entry {
    pub fn new(path: &str) -> Entry {
        Entry { path: path.to_string(), title: None, duration: None }
    }
    pub fn display(&self) -> String {
        if let Some(t) = &self.title {
            return t.clone();
        }
        if is_url(&self.path) {
            return self.path.clone();
        }
        Path::new(&self.path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| self.path.clone())
    }
}

#[derive(Clone, Debug, Default)]
pub struct Playlist {
    pub entries: Vec<Entry>,
    pub current: Option<usize>,
    pub shuffle: bool,
    /// Play order when shuffled (indexes into `entries`).
    order: Vec<usize>,
    seed: u64,
    /// Where in `order` the playing entry was when it was removed from the list,
    /// so Next goes on from there instead of from the top.
    gap: Option<usize>,
    /// Bumped by every change to `entries`, so views can tell when to rebuild.
    pub gen: u64,
}

impl Playlist {
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.unselect();
        self.order.clear();
        self.gen += 1;
    }

    /// Nothing is playing any more; Next starts at the top again.
    pub fn unselect(&mut self) {
        self.current = None;
        self.gap = None;
    }

    pub fn add(&mut self, path: &str) {
        self.add_entry(Entry::new(path));
    }

    pub fn add_entry(&mut self, e: Entry) {
        self.extend(std::iter::once(e));
    }

    /// Appends many entries with one reshuffle (adding one by one and
    /// reshuffling each time is quadratic: minutes for a big playlist).
    pub fn extend(&mut self, items: impl IntoIterator<Item = Entry>) {
        let start = self.entries.len();
        self.entries.extend(items);
        if self.entries.len() == start {
            return;
        }
        self.gen += 1;
        self.order.extend(start..self.entries.len());
        if self.shuffle {
            // Mix the new entries into what is still to come; what was already
            // played stays played.
            let from = self.pos_in_order().map(|p| p + 1).or(self.gap).unwrap_or(0);
            self.mix(from);
        }
    }

    /// Records a change made directly to `entries` (a duration, a title).
    pub fn touched(&mut self) {
        self.gen += 1;
    }

    pub fn remove(&mut self, idx: usize) {
        if idx >= self.entries.len() {
            return;
        }
        self.entries.remove(idx);
        self.gen += 1;
        let pos = self.order.iter().position(|&i| i == idx).unwrap_or(0);
        self.order.remove(pos);
        for i in self.order.iter_mut().filter(|i| **i > idx) {
            *i -= 1;
        }
        match self.current {
            Some(c) if c == idx => {
                self.current = None;
                self.gap = Some(pos);
            }
            Some(c) if c > idx => self.current = Some(c - 1),
            Some(_) => {}
            None => self.gap = self.gap.map(|g| if pos < g { g - 1 } else { g }),
        }
    }

    /// Moves an entry up (-1) or down (+1); returns its new index.
    pub fn move_entry(&mut self, idx: usize, delta: i32) -> usize {
        let n = self.entries.len();
        if idx >= n {
            return idx;
        }
        let to = (idx as i64 + delta as i64).clamp(0, n as i64 - 1) as usize;
        if to == idx {
            return idx;
        }
        let e = self.entries.remove(idx);
        self.entries.insert(to, e);
        self.gen += 1;
        let moved = |c: usize| {
            if c == idx {
                to
            } else if idx < c && to >= c {
                c - 1
            } else if idx > c && to <= c {
                c + 1
            } else {
                c
            }
        };
        self.current = self.current.map(moved);
        if self.shuffle {
            for i in self.order.iter_mut() {
                *i = moved(*i);
            }
        }
        to
    }

    pub fn sort_by_name(&mut self) {
        let cur = self.current.map(|c| self.entries[c].path.clone());
        self.entries.sort_by(|a, b| natural_cmp(&a.display(), &b.display()));
        self.gen += 1;
        self.current = cur.and_then(|p| self.entries.iter().position(|e| e.path == p));
        self.reshuffle();
    }

    pub fn set_shuffle(&mut self, on: bool) {
        if on == self.shuffle {
            return;
        }
        self.shuffle = on;
        self.reshuffle();
    }

    /// Makes `idx` the playing entry. When shuffled, an entry picked from further
    /// on moves up to here, so that the ones in between still come.
    pub fn select(&mut self, idx: usize) {
        let here = self.pos_in_order().map(|p| p + 1).or(self.gap).unwrap_or(0);
        if let Some(q) = self.order.iter().position(|&i| i == idx).filter(|&q| self.shuffle && q > here) {
            self.order[here..=q].rotate_right(1);
        }
        self.current = Some(idx);
        self.gap = None;
    }

    fn reshuffle(&mut self) {
        self.order = (0..self.entries.len()).collect();
        self.gap = None;
        if self.shuffle {
            self.mix(0);
            // The playing entry comes first: whatever is before it in the order
            // would never be played.
            if let Some(p) = self.pos_in_order() {
                self.order.swap(0, p);
            }
        }
    }

    /// Shuffles `order[from..]`.
    fn mix(&mut self, from: usize) {
        if self.seed == 0 {
            self.seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7) | 1;
        }
        let from = from.min(self.order.len());
        let part = &mut self.order[from..];
        let mut x = self.seed;
        for i in (1..part.len()).rev() {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let j = (x % (i as u64 + 1)) as usize;
            part.swap(i, j);
        }
        self.seed = x;
    }

    fn pos_in_order(&self) -> Option<usize> {
        self.current.and_then(|c| self.order.iter().position(|&i| i == c))
    }

    /// The index after the current one, in play order. `wrap` repeats the list.
    pub fn next_index(&self, wrap: bool) -> Option<usize> {
        if self.entries.is_empty() {
            return None;
        }
        match self.pos_in_order() {
            None => match self.gap {
                Some(g) if g >= self.order.len() => wrap.then(|| self.order[0]),
                g => Some(self.order[g.unwrap_or(0)]),
            },
            Some(p) if p + 1 < self.order.len() => Some(self.order[p + 1]),
            Some(_) => wrap.then(|| self.order[0]),
        }
    }

    pub fn prev_index(&self, wrap: bool) -> Option<usize> {
        if self.entries.is_empty() {
            return None;
        }
        match self.pos_in_order() {
            None => match self.gap {
                Some(0) => wrap.then(|| *self.order.last().unwrap()),
                Some(g) => Some(self.order[g.min(self.order.len()) - 1]),
                None => self.order.first().copied(),
            },
            Some(0) => wrap.then(|| *self.order.last().unwrap()),
            Some(p) => Some(self.order[p - 1]),
        }
    }

    pub fn current_entry(&self) -> Option<&Entry> {
        self.current.and_then(|c| self.entries.get(c))
    }

    pub fn to_m3u(&self) -> String {
        let mut s = String::from("#EXTM3U\r\n");
        for e in &self.entries {
            let secs = e.duration.map(|d| d.round() as i64).unwrap_or(-1);
            s.push_str(&format!("#EXTINF:{},{}\r\n{}\r\n", secs, one_line(&e.display()), e.path));
        }
        s
    }

    pub fn to_pls(&self) -> String {
        let mut s = String::from("[playlist]\r\n");
        for (i, e) in self.entries.iter().enumerate() {
            let n = i + 1;
            s.push_str(&format!("File{n}={}\r\nTitle{n}={}\r\n", e.path, one_line(&e.display())));
            if let Some(d) = e.duration {
                s.push_str(&format!("Length{n}={}\r\n", d.round() as i64));
            }
        }
        s.push_str(&format!("NumberOfEntries={}\r\nVersion=2\r\n", self.entries.len()));
        s
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = if ext_of(&path.to_string_lossy()) == "pls" { self.to_pls() } else { self.to_m3u() };
        // UTF-8 with BOM for .m3u (players read it as UTF-8); .m3u8 and .pls without.
        let mut bytes = Vec::new();
        if ext_of(&path.to_string_lossy()) == "m3u" {
            bytes.extend_from_slice(b"\xEF\xBB\xBF");
        }
        bytes.extend_from_slice(text.as_bytes());
        // Through a temporary file: a full disk must not cost the old playlist.
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, path)).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })
    }
}

/// A title as one line: a line break inside it would become a bogus entry.
fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// For a DVD or Blu-ray folder: what to play. Returns the files (DVD: the VOBs of
/// the longest title set; Blu-ray: `bd://` when supported, else the largest .m2ts).
pub fn disc_folder_items(dir: &Path, bluray_protocol: bool) -> Option<Vec<String>> {
    let root = if dir.file_name().map(|n| n.eq_ignore_ascii_case("VIDEO_TS") || n.eq_ignore_ascii_case("BDMV")).unwrap_or(false) { dir.parent()?.to_path_buf() } else { dir.to_path_buf() };
    let vts = root.join("VIDEO_TS");
    if vts.is_dir() {
        // Group VTS_nn_k.VOB (k >= 1) by title set nn, take the largest set.
        let mut sets: std::collections::BTreeMap<String, (u64, Vec<PathBuf>)> = Default::default();
        for e in std::fs::read_dir(&vts).ok()?.flatten() {
            let name = e.file_name().to_string_lossy().to_ascii_uppercase();
            if name.starts_with("VTS_") && name.ends_with(".VOB") && !name.ends_with("_0.VOB") && name.len() >= 12 {
                let set = name[4..6].to_string();
                let size = e.metadata().map(|m| m.len()).unwrap_or(0);
                let ent = sets.entry(set).or_default();
                ent.0 += size;
                ent.1.push(e.path());
            }
        }
        let (_, (_, mut files)) = sets.into_iter().max_by_key(|(_, (sz, _))| *sz)?;
        files.sort();
        return Some(files.into_iter().map(|p| p.to_string_lossy().to_string()).collect());
    }
    let stream = root.join("BDMV").join("STREAM");
    if stream.is_dir() {
        if bluray_protocol {
            return Some(vec![format!("bd://longest/{}", root.to_string_lossy())]);
        }
        let best = std::fs::read_dir(&stream).ok()?.flatten().filter(|e| e.path().extension().map(|x| x.eq_ignore_ascii_case("m2ts")).unwrap_or(false)).max_by_key(|e| e.metadata().map(|m| m.len()).unwrap_or(0))?;
        return Some(vec![best.path().to_string_lossy().to_string()]);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_sort() {
        let mut v = vec!["ep10.mkv", "Ep2.mkv", "ep1.mkv", "ep02b.mkv"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(v, vec!["ep1.mkv", "Ep2.mkv", "ep02b.mkv", "ep10.mkv"]);
    }

    #[test]
    fn m3u_and_pls_parse() {
        let base = Path::new("C:\\Media");
        let m3u = "\u{feff}#EXTM3U\n#EXTINF:12,First clip\nclip1.mp4\n\nhttps://example.com/a.m3u8\nD:\\x\\y.mkv\n";
        let v = parse_playlist(m3u, base, "m3u");
        assert_eq!(v.len(), 3);
        assert_eq!(v[0], ("C:\\Media\\clip1.mp4".to_string(), Some("First clip".to_string())));
        assert_eq!(v[1].0, "https://example.com/a.m3u8");
        assert_eq!(v[2].0, "D:\\x\\y.mkv");
        let pls = "[playlist]\nFile2=b.mp3\nFile1=a.mp3\nTitle1=Song A\nNumberOfEntries=2\n";
        let v = parse_playlist(pls, base, "pls");
        assert_eq!(v[0], ("C:\\Media\\a.mp3".to_string(), Some("Song A".to_string())));
        assert_eq!(v[1].0, "C:\\Media\\b.mp3");
    }

    #[test]
    fn save_round_trip() {
        let mut pl = Playlist::default();
        pl.add("C:\\Media\\a b.mp4");
        pl.add("https://example.com/live.m3u8");
        pl.add("C:\\Media\\کوردی.mkv");
        let dir = std::env::temp_dir().join(format!("pf-pl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for ext in ["m3u", "m3u8", "pls"] {
            let p = dir.join(format!("t.{ext}"));
            pl.save(&p).unwrap();
            let back: Vec<String> = load_playlist_file(&p).unwrap().into_iter().map(|(p, _)| p).collect();
            assert_eq!(back, pl.entries.iter().map(|e| e.path.clone()).collect::<Vec<_>>(), "{ext}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn navigation_shuffle_and_moves() {
        let mut pl = Playlist::default();
        for i in 0..5 {
            pl.add(&format!("f{i}.mp4"));
        }
        assert_eq!(pl.next_index(false), Some(0));
        pl.current = Some(4);
        assert_eq!(pl.next_index(false), None);
        assert_eq!(pl.next_index(true), Some(0));
        pl.current = Some(0);
        assert_eq!(pl.prev_index(false), None);
        assert_eq!(pl.prev_index(true), Some(4));
        pl.set_shuffle(true);
        // Shuffled order still visits every entry exactly once.
        let mut seen = vec![pl.order[0]];
        pl.current = Some(pl.order[0]);
        while let Some(n) = pl.next_index(false) {
            seen.push(n);
            pl.current = Some(n);
        }
        seen.sort();
        assert_eq!(seen, vec![0, 1, 2, 3, 4]);
        pl.set_shuffle(false);
        pl.current = Some(2);
        assert_eq!(pl.move_entry(2, -1), 1);
        assert_eq!(pl.current, Some(1));
        pl.remove(0);
        assert_eq!(pl.current, Some(0));
        assert_eq!(pl.entries[0].path, "f2.mp4");
    }

    #[test]
    fn next_goes_on_after_the_playing_entry_was_removed() {
        let mut pl = Playlist::default();
        pl.extend((0..5).map(|i| Entry::new(&format!("f{i}.mp4"))));
        pl.current = Some(2);
        pl.remove(2);
        assert_eq!(pl.current, None);
        let name = |pl: &Playlist, i: Option<usize>| i.map(|i| pl.entries[i].path.clone());
        assert_eq!(name(&pl, pl.next_index(false)).as_deref(), Some("f3.mp4"));
        assert_eq!(name(&pl, pl.prev_index(false)).as_deref(), Some("f1.mp4"));
        // Removing an earlier entry too keeps the place.
        pl.remove(0);
        assert_eq!(name(&pl, pl.next_index(false)).as_deref(), Some("f3.mp4"));
        // The last one removed: the list is over.
        pl.current = Some(2);
        pl.remove(2);
        assert_eq!(pl.next_index(false), None);
        assert_eq!(pl.next_index(true), Some(0));
        // After Close, Next starts at the top.
        pl.unselect();
        assert_eq!(pl.next_index(false), Some(0));
    }

    #[test]
    fn shuffle_misses_nothing_and_repeats_nothing() {
        let play_rest = |pl: &mut Playlist| {
            let mut names = vec![pl.entries[pl.current.unwrap()].path.clone()];
            while let Some(n) = pl.next_index(false) {
                pl.current = Some(n);
                names.push(pl.entries[n].path.clone());
            }
            names
        };
        for round in 0..20 {
            let mut pl = Playlist::default();
            pl.extend((0..8).map(|i| Entry::new(&format!("{i}"))));
            pl.current = Some(5);
            pl.set_shuffle(true);
            let mut seen = play_rest(&mut pl);
            seen.sort();
            assert_eq!(seen.len(), 8, "round {round}: entries before the playing one were skipped");
            // Adding, removing and moving halfway keeps played entries played.
            pl.unselect();
            pl.set_shuffle(false);
            pl.set_shuffle(true);
            pl.select(3);
            let mut played = vec!["3".to_string()];
            for k in 0..3 {
                // The second one is picked by hand from the end of the list.
                let next = if k == 1 { *pl.order.last().unwrap() } else { pl.next_index(false).unwrap() };
                pl.select(next);
                played.push(pl.entries[pl.current.unwrap()].path.clone());
            }
            pl.add("new");
            pl.move_entry(0, 1);
            let gone = (0..pl.len()).find(|&i| !played.contains(&pl.entries[i].path) && pl.entries[i].path != "new").unwrap();
            pl.remove(gone);
            let mut all: Vec<String> = played[..3].to_vec();
            all.extend(play_rest(&mut pl));
            assert_eq!(all.len(), 8, "{all:?}");
            all.sort();
            all.dedup();
            assert_eq!(all.len(), 8, "something was played twice");
        }
    }

    #[test]
    fn file_addresses_and_encodings() {
        assert_eq!(file_url_path("file:///C:/My%20Films/%DA%A9%D9%88%D8%B1%D8%AF%DB%8C.mkv").as_deref(), Some("C:\\My Films\\کوردی.mkv"));
        assert_eq!(file_url_path("FILE://localhost/D:/a.mkv").as_deref(), Some("D:\\a.mkv"));
        assert_eq!(file_url_path("file://nas/films/a.mkv").as_deref(), Some("\\\\nas\\films\\a.mkv"));
        assert_eq!(file_url_path("file:///C:/100%.mkv").as_deref(), Some("C:\\100%.mkv"));
        assert_eq!(file_url_path("C:\\a.mkv"), None);
        let text = "#EXTM3U\r\nفیلم.mkv\r\n";
        let le: Vec<u8> = [0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect();
        let be: Vec<u8> = [0xFE, 0xFF].into_iter().chain(text.encode_utf16().flat_map(u16::to_be_bytes)).collect();
        assert_eq!(decode_text(&le), text);
        assert_eq!(decode_text(&be), text);
        assert_eq!(decode_text(text.as_bytes()), text);
        // Old single-byte text still gives one entry per line.
        assert_eq!(decode_text(b"caf\xE9.mp3\r\nb.mp3").lines().count(), 2);
    }

    #[test]
    fn titles_with_line_breaks_stay_one_entry() {
        let mut pl = Playlist::default();
        pl.add_entry(Entry { path: "C:\\a.mkv".into(), title: Some("One\r\nC:\\evil.mkv".into()), duration: None });
        for (text, ext) in [(pl.to_m3u(), "m3u"), (pl.to_pls(), "pls")] {
            assert_eq!(parse_playlist(&text, Path::new("C:\\"), ext).len(), 1, "{ext}");
        }
    }

    #[test]
    fn folder_links_that_lead_up_are_not_followed() {
        let dir = std::env::temp_dir().join(format!("pf-loop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::create_dir_all(dir.join("other")).unwrap();
        std::fs::write(dir.join("sub").join("a.mp4"), b"x").unwrap();
        std::fs::write(dir.join("other").join("b.mp4"), b"x").unwrap();
        let link = |l: PathBuf, t: PathBuf| std::process::Command::new("cmd").arg("/c").arg("mklink").arg("/J").arg(l).arg(t).output().unwrap().status.success();
        assert!(link(dir.join("sub").join("up"), dir.clone()));
        // A link to somewhere else still counts.
        assert!(link(dir.join("sub").join("side"), dir.join("other")));
        let names: Vec<String> = scan_folder(&dir, true).iter().map(|p| Path::new(p).strip_prefix(&dir).unwrap().to_string_lossy().to_string()).collect();
        let _ = std::fs::remove_dir(dir.join("sub").join("up"));
        let _ = std::fs::remove_dir(dir.join("sub").join("side"));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(names, vec!["other\\b.mp4", "sub\\a.mp4", "sub\\side\\b.mp4"]);
    }

    #[test]
    fn playlists_cannot_smuggle_unsafe_protocols() {
        let base = Path::new("C:\\Media");
        let m3u = "av://lavfi:testsrc\nlavfi://anullsrc\nedl://C:/x.mkv,0,5\nmemory://abc\nfd://3\nAV://lavfi:x\nclip.mp4\nhttps://example.com/a.mp4\nfile:///D:/v/b.mkv\nytdl://abc\n";
        let v: Vec<String> = parse_playlist(m3u, base, "m3u").into_iter().map(|(p, _)| p).collect();
        assert_eq!(v, vec!["C:\\Media\\clip.mp4", "https://example.com/a.mp4", "D:\\v\\b.mkv", "ytdl://abc"]);
        let pls = "[playlist]\nFile1=av://lavfi:testsrc\nFile2=a.mp3\n";
        let v: Vec<String> = parse_playlist(pls, base, "pls").into_iter().map(|(p, _)| p).collect();
        assert_eq!(v, vec!["C:\\Media\\a.mp3"]);
        assert_eq!(url_scheme("C://x.mkv"), None);
        assert_eq!(url_scheme("HTTP://x").as_deref(), Some("http"));
    }

    #[test]
    fn nested_and_recursive_playlists() {
        let dir = std::env::temp_dir().join(format!("pf-nest-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        // self.m3u lists itself; a.m3u and b.m3u include each other; outer includes all.
        std::fs::write(dir.join("self.m3u"), "self.m3u\none.mp4\n").unwrap();
        std::fs::write(dir.join("a.m3u"), "b.m3u\na.mp4\n").unwrap();
        std::fs::write(dir.join("b.m3u"), "a.m3u\nb.mp4\n").unwrap();
        std::fs::write(dir.join("sub").join("inner.pls"), "[playlist]\nFile1=deep.mp4\n").unwrap();
        std::fs::write(dir.join("outer.m3u8"), "self.m3u\na.m3u\nsub\\inner.pls\nmissing.m3u\nlast.mp4\n").unwrap();
        let names = |p: &str| -> Vec<String> { load_playlist_tree(&dir.join(p)).unwrap().into_iter().map(|(p, _)| Path::new(&p).file_name().unwrap().to_string_lossy().to_string()).collect() };
        assert_eq!(names("self.m3u"), vec!["one.mp4"]);
        assert_eq!(names("a.m3u"), vec!["b.mp4", "a.mp4"]);
        assert_eq!(names("outer.m3u8"), vec!["one.mp4", "b.mp4", "a.mp4", "deep.mp4", "last.mp4"]);
        // A huge playlist is capped, and a playlist file that is far too large is refused.
        let big: String = (0..MAX_PLAYLIST_ENTRIES + 500).map(|i| format!("f{i}.mp4\n")).collect();
        std::fs::write(dir.join("big.m3u"), big).unwrap();
        assert_eq!(load_playlist_tree(&dir.join("big.m3u")).unwrap().len(), MAX_PLAYLIST_ENTRIES);
        let f = std::fs::File::create(dir.join("huge.m3u")).unwrap();
        f.set_len(MAX_PLAYLIST_BYTES + 1).unwrap();
        drop(f);
        assert!(load_playlist_tree(&dir.join("huge.m3u")).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn adding_many_entries_is_fast() {
        // One by one used to reshuffle the whole list each time (quadratic).
        let t0 = std::time::Instant::now();
        let mut pl = Playlist::default();
        for i in 0..200_000 {
            pl.add(&format!("f{i}.mp4"));
        }
        pl.set_shuffle(true);
        pl.extend((0..100_000).map(|i| Entry::new(&format!("g{i}.mp4"))));
        assert!(t0.elapsed() < std::time::Duration::from_secs(5), "{:?}", t0.elapsed());
        assert_eq!(pl.order.len(), 300_000);
        let gen = pl.gen;
        pl.remove(0);
        assert!(pl.gen > gen);
        // Unshuffled order stays the entry order.
        let mut q = Playlist::default();
        q.extend((0..5).map(|i| Entry::new(&format!("{i}"))));
        q.add("5");
        assert_eq!(q.order, vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn extensions() {
        assert!(is_media("x.MKV") && is_media("a.flac") && !is_media("a.srt"));
        assert!(is_subtitle("a.ass") && !is_subtitle("a.txt"));
        assert!(is_playlist_file("a.m3u8") && is_url("https://x") && !is_url("C:\\x"));
    }
}
