//! `--selftest [folder]`: opens the real player window on media it renders
//! itself (in the given folder), drives it through its own commands and checks
//! the results through mpv properties. Prints a report, writes
//! selftest-report.txt and exits with the number of failures.

use crate::app::App;
use crate::commands::Cmd;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

static ACTIVE: AtomicBool = AtomicBool::new(false);
static FAILS: AtomicUsize = AtomicUsize::new(0);
static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());
static MPV_ERRORS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// mpv error messages seen while the self-test runs.
pub fn note_error(line: &str) {
    if active() {
        if let Ok(mut v) = MPV_ERRORS.lock() {
            v.push(line.to_string());
        }
    }
}

fn mpv_errors() -> Vec<String> {
    MPV_ERRORS.lock().map(|v| v.clone()).unwrap_or_default()
}
static mut RUN: Option<Run> = None;

type Act = fn(&mut App, &mut f64);
type Check = fn(&App, f64) -> Result<(), String>;

struct Step {
    name: &'static str,
    act: Act,
    check: Check,
    timeout_ms: u64,
}

struct Run {
    dir: PathBuf,
    idx: usize,
    acted: Option<Instant>,
    mem: f64,
    started: Instant,
    last_err: String,
}

pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

pub fn failures() -> usize {
    FAILS.load(Ordering::Relaxed)
}

/// Prints to the console the program was started from (if any) and keeps the line.
pub fn console(line: &str) {
    println!("{line}");
    if let Ok(mut l) = LINES.lock() {
        l.push(line.to_string());
    }
}

pub fn begin(dir: PathBuf) {
    ACTIVE.store(true, Ordering::Relaxed);
    console(&format!("PlayForge {} self-test, media in {}", env!("CARGO_PKG_VERSION"), dir.display()));
    unsafe {
        let p = &raw mut RUN;
        *p = Some(Run { dir, idx: 0, acted: None, mem: 0.0, started: Instant::now(), last_err: String::new() });
    }
}

fn run() -> &'static mut Run {
    unsafe {
        let p = &raw mut RUN;
        (*p).as_mut().expect("self-test state")
    }
}

pub fn fail_setup(a: &mut App, e: &str) {
    if !active() {
        return;
    }
    FAILS.fetch_add(1, Ordering::Relaxed);
    console(&format!("FAIL  media generation: {e}"));
    finish(a);
}

fn m(a: &App) -> Result<&crate::mpv::Mpv, String> {
    a.mpv.as_ref().ok_or_else(|| "mpv is not loaded".to_string())
}

fn f(a: &App, p: &str) -> Result<f64, String> {
    m(a)?.get_f64(p).ok_or_else(|| format!("{p} unavailable"))
}

fn s(a: &App, p: &str) -> Result<String, String> {
    m(a)?.get_str(p).ok_or_else(|| format!("{p} unavailable"))
}

fn near(v: f64, want: f64, tol: f64, what: &str) -> Result<(), String> {
    if (v - want).abs() <= tol {
        Ok(())
    } else {
        Err(format!("{what} is {v:.3}, expected {want:.3}"))
    }
}

fn ends(a: &App, name: &str) -> Result<(), String> {
    if a.st.loaded && a.st.path.ends_with(name) && !a.st.opening {
        Ok(())
    } else {
        Err(format!("playing {:?}, expected {name}", a.st.path))
    }
}

fn track_id(a: &App, kind: &str, lang: &str) -> Option<i64> {
    a.st.tracks.iter().find(|t| t.kind == kind && t.lang == lang).map(|t| t.id)
}

fn noop(_: &mut App, _: &mut f64) {}

/// Entries in mpv's glsl-shaders list.
fn shader_count(a: &App) -> Result<usize, String> {
    let v = s(a, "glsl-shaders")?;
    // Path lists use ';' as the separator on Windows.
    Ok(if v.trim().is_empty() { 0 } else { v.split(';').count() })
}

fn steps() -> Vec<Step> {
    vec![
        Step {
            name: "opens the generated film",
            act: noop,
            check: |a, _| {
                ends(a, "demo-film.mkv")?;
                near(a.st.dur, 30.0, 0.6, "duration")?;
                if a.st.has_video { Ok(()) } else { Err("no video yet".into()) }
            },
            timeout_ms: 90_000,
        },
        Step {
            name: "reads tracks and chapters",
            act: |a, _| {
                if let Some(m) = &a.mpv {
                    let _ = m.set_flag("pause", true);
                }
            },
            check: |a, _| {
                let count = |k: &str| a.st.tracks.iter().filter(|t| t.kind == k).count();
                if count("video") != 1 || count("audio") != 2 || count("sub") < 2 {
                    return Err(format!("tracks v{} a{} s{}", count("video"), count("audio"), count("sub")));
                }
                // The self-test must stay silent.
                if s(a, "current-ao")? != "null" {
                    return Err("audio output is not the null one".into());
                }
                if a.st.chapters.len() != 3 || a.st.chapters[1].1 != "Middle" {
                    return Err(format!("chapters {:?}", a.st.chapters));
                }
                Ok(())
            },
            timeout_ms: 5000,
        },
        Step {
            name: "seeks to 0:20 exactly",
            act: |a, _| a.seek_abs(20.0, true),
            check: |a, _| near(f(a, "time-pos")?, 20.0, 0.05, "time-pos"),
            timeout_ms: 5000,
        },
        Step {
            name: "frame step forward",
            act: |a, mem| {
                *mem = a.mpv.as_ref().and_then(|m| m.get_f64("estimated-frame-number")).unwrap_or(-1.0);
                a.exec(Cmd::FrameStep);
            },
            check: |a, mem| {
                if !m(a)?.get_flag("pause").unwrap_or(false) {
                    return Err("not paused after the step".into());
                }
                near(f(a, "estimated-frame-number")?, mem + 1.0, 0.1, "frame number")
            },
            timeout_ms: 4000,
        },
        Step {
            name: "frame step back",
            act: |a, mem| {
                *mem = a.mpv.as_ref().and_then(|m| m.get_f64("estimated-frame-number")).unwrap_or(-1.0);
                a.exec(Cmd::FrameStepBack);
            },
            check: |a, mem| near(f(a, "estimated-frame-number")?, mem - 1.0, 0.1, "frame number"),
            timeout_ms: 5000,
        },
        Step {
            name: "medium jump forward (+5 s)",
            act: |a, mem| {
                a.seek_abs(8.0, true);
                *mem = 8.0;
            },
            check: |a, _| near(f(a, "time-pos")?, 8.0, 0.05, "time-pos"),
            timeout_ms: 4000,
        },
        Step {
            name: "medium jump lands at 0:13",
            act: |a, _| a.exec(Cmd::JumpFwdMedium),
            check: |a, _| near(f(a, "time-pos")?, 13.0, 0.08, "time-pos"),
            timeout_ms: 4000,
        },
        Step {
            name: "Kurdish (RTL) subtitle shows the right line",
            act: |a, _| {
                if let (Some(id), Some(m)) = (track_id(a, "sub", "kur"), &a.mpv) {
                    let _ = m.set_i64("sid", id);
                }
            },
            check: |a, _| {
                let t = s(a, "sub-text")?;
                let want = crate::demo::ku_line_at(13.0);
                if t.trim() == want { Ok(()) } else { Err(format!("sub-text {t:?}, expected {want:?}")) }
            },
            timeout_ms: 4000,
        },
        Step {
            name: "next chapter",
            act: |a, _| a.exec(Cmd::NextChapter),
            check: |a, _| {
                let c = m(a)?.get_i64("chapter").unwrap_or(-1);
                if c == 2 { Ok(()) } else { Err(format!("chapter {c}, expected 2")) }
            },
            timeout_ms: 4000,
        },
        Step {
            name: "switch audio track (Kurdish -> English)",
            act: |a, mem| {
                *mem = a.mpv.as_ref().and_then(|m| m.get_i64("aid")).unwrap_or(0) as f64;
                a.exec(Cmd::AudioNext);
            },
            check: |a, mem| {
                let aid = m(a)?.get_i64("aid").unwrap_or(0);
                if aid as f64 == mem {
                    return Err(format!("aid still {aid}"));
                }
                let lang = s(a, "current-tracks/audio/lang")?;
                if lang == "eng" { Ok(()) } else { Err(format!("audio language {lang}")) }
            },
            timeout_ms: 4000,
        },
        Step {
            name: "cycle subtitles",
            act: |a, mem| {
                *mem = a.mpv.as_ref().and_then(|m| m.get_i64("sid")).unwrap_or(0) as f64;
                a.exec(Cmd::SubNext);
            },
            check: |a, mem| {
                let sid = m(a)?.get_str("sid").unwrap_or_default();
                if sid != (mem as i64).to_string() { Ok(()) } else { Err(format!("sid still {sid}")) }
            },
            timeout_ms: 4000,
        },
        Step {
            name: "external Arabic subtitle file",
            act: |a, _| {
                let p = run().dir.join("demo-arabic.srt").to_string_lossy().to_string();
                a.load_subtitle(&p);
                a.seek_abs(12.0, true);
            },
            check: |a, _| {
                let t = s(a, "sub-text")?;
                let want = "الترجمة العربية تُكتب من اليمين إلى اليسار";
                if t.trim() == want { Ok(()) } else { Err(format!("sub-text {t:?}")) }
            },
            timeout_ms: 5000,
        },
        Step {
            name: "secondary subtitle (Kurdish under Arabic)",
            act: |a, _| {
                if let (Some(id), Some(m)) = (track_id(a, "sub", "kur"), &a.mpv) {
                    let _ = m.set_i64("secondary-sid", id);
                }
                // While paused, a newly chosen track shows after a refresh seek.
                a.seek_abs(12.0, true);
            },
            check: |a, _| {
                let t = s(a, "secondary-sub-text")?;
                let want = crate::demo::ku_line_at(12.0);
                if t.trim() == want { Ok(()) } else { Err(format!("secondary-sub-text {t:?}")) }
            },
            timeout_ms: 4000,
        },
        Step {
            name: "subtitle delay +500 ms",
            act: |a, _| {
                if let Some(m) = &a.mpv {
                    let _ = m.set_str("secondary-sid", "no");
                }
                a.exec(Cmd::SubDelayPlus);
            },
            check: |a, _| near(f(a, "sub-delay")?, 0.5, 0.001, "sub-delay"),
            timeout_ms: 3000,
        },
        Step {
            name: "speed up with pitch correction",
            act: |a, _| {
                a.exec(Cmd::SubDelayReset);
                a.exec(Cmd::SpeedUp);
            },
            check: |a, _| {
                near(f(a, "speed")?, 2.0, 0.001, "speed")?;
                if m(a)?.get_flag("audio-pitch-correction").unwrap_or(false) { Ok(()) } else { Err("pitch correction off".into()) }
            },
            timeout_ms: 3000,
        },
        Step {
            name: "speed reset",
            act: |a, _| a.exec(Cmd::SpeedReset),
            check: |a, _| near(f(a, "speed")?, 1.0, 0.001, "speed"),
            timeout_ms: 3000,
        },
        Step {
            name: "A-B repeat points",
            act: |a, _| {
                a.seek_abs(5.0, true);
                a.st.pos = 5.0;
                a.exec(Cmd::AbSetA);
                a.seek_abs(7.0, true);
                a.st.pos = 7.0;
                a.exec(Cmd::AbSetB);
            },
            check: |a, _| {
                near(f(a, "ab-loop-a")?, 5.0, 0.05, "ab-loop-a")?;
                near(f(a, "ab-loop-b")?, 7.0, 0.05, "ab-loop-b")
            },
            timeout_ms: 4000,
        },
        Step {
            name: "A-B clear, volume up and mute",
            act: |a, mem| {
                a.exec(Cmd::AbClear);
                *mem = a.mpv.as_ref().and_then(|m| m.get_f64("volume")).unwrap_or(0.0);
                a.exec(Cmd::VolumeDown);
                a.exec(Cmd::Mute);
            },
            check: |a, mem| {
                if s(a, "ab-loop-a")? != "no" {
                    return Err("A-B loop still set".into());
                }
                let v = f(a, "volume")?;
                if v >= mem {
                    return Err(format!("volume {v} did not go down from {mem}"));
                }
                if m(a)?.get_flag("mute") == Some(true) { Ok(()) } else { Err("not muted".into()) }
            },
            timeout_ms: 3000,
        },
        Step {
            name: "rotate, flip, zoom and reset",
            act: |a, _| {
                a.exec(Cmd::Mute);
                a.exec(Cmd::RotateCw);
                a.exec(Cmd::FlipH);
                a.exec(Cmd::ZoomIn);
            },
            check: |a, _| {
                let r = m(a)?.get_i64("video-rotate").unwrap_or(0);
                let vf = s(a, "vf")?;
                let z = f(a, "video-zoom")?;
                if r == 90 && vf.contains("hflip") && z > 0.0 { Ok(()) } else { Err(format!("rotate {r}, vf {vf}, zoom {z}")) }
            },
            timeout_ms: 3000,
        },
        Step {
            name: "transform reset",
            act: |a, _| {
                a.exec(Cmd::TransformReset);
                a.exec(Cmd::PanReset);
            },
            check: |a, _| {
                let r = m(a)?.get_i64("video-rotate").unwrap_or(-1);
                let vf = s(a, "vf")?;
                let z = f(a, "video-zoom")?;
                if r == 0 && !vf.contains("flip") && z == 0.0 { Ok(()) } else { Err(format!("rotate {r}, vf {vf}, zoom {z}")) }
            },
            timeout_ms: 3000,
        },
        Step {
            name: "bundled GLSL shaders compile and run",
            act: |a, mem| {
                if let Ok(mut v) = MPV_ERRORS.lock() {
                    v.clear();
                }
                a.s.shaders_seeded = false;
                a.s.shaders.clear();
                a.s.seed_shaders();
                for sh in a.s.shaders.iter_mut() {
                    sh.enabled = true;
                }
                *mem = a.s.shaders.len() as f64;
                a.s.shaders_on = true;
                a.apply_shaders();
                a.seek_abs(12.5, true);
            },
            check: |a, mem| {
                if mem < 5.0 {
                    return Err(format!("{mem} bundled shaders found"));
                }
                let list = shader_count(a)?;
                if list as f64 != mem {
                    return Err(format!("glsl-shaders has {list} entries"));
                }
                let errs = mpv_errors();
                if !errs.is_empty() {
                    return Err(errs.join(" | "));
                }
                near(f(a, "time-pos")?, 12.5, 0.05, "time-pos")
            },
            timeout_ms: 4000,
        },
        Step {
            name: "shaders off again",
            act: |a, _| a.exec(Cmd::ShadersToggle),
            check: |a, _| {
                let n = shader_count(a)?;
                let errs = mpv_errors();
                if !errs.is_empty() {
                    return Err(errs.join(" | "));
                }
                if n == 0 { Ok(()) } else { Err(format!("{n} shaders still on")) }
            },
            timeout_ms: 3000,
        },
        Step {
            name: "picture above the seek bar, main film untouched",
            act: |a, mem| {
                *mem = a.mpv.as_ref().and_then(|m| m.get_f64("time-pos")).unwrap_or(-1.0);
                crate::demo::hover_seek_bar(a, 25.0);
                crate::demo::hover_seek_bar(a, 2.0);
                crate::demo::hover_seek_bar(a, 21.0);
            },
            check: |a, mem| {
                let (visible, t) = a.preview_shown().ok_or("no preview")?;
                if !visible {
                    return Err("preview not visible".into());
                }
                // The nearest keyframe before 0:21; the first wishes are overtaken.
                if !(12.0..=21.1).contains(&t) {
                    return Err(format!("preview shows {t:.2}"));
                }
                near(f(a, "time-pos")?, mem, 0.01, "time-pos")
            },
            timeout_ms: 15000,
        },
        Step {
            name: "the picture goes away with the mouse",
            act: |a, _| unsafe {
                SendMessageW(a.seek, 0x02A3, WPARAM(0), LPARAM(0));
            },
            check: |a, _| if unsafe { IsWindowVisible(a.preview.wnd) }.as_bool() { Err("still visible".into()) } else { Ok(()) },
            timeout_ms: 1000,
        },
        Step {
            name: "screenshot to file",
            act: |a, _| {
                a.s.screenshot_dir = run().dir.join("shots").to_string_lossy().to_string();
                let _ = std::fs::remove_dir_all(&a.s.screenshot_dir);
                a.exec(Cmd::SaveImageAuto);
            },
            check: |a, _| {
                let n = std::fs::read_dir(&a.s.screenshot_dir).map(|d| d.filter_map(|e| e.ok()).filter(|e| e.metadata().map(|m| m.len() > 10_000).unwrap_or(false)).count()).unwrap_or(0);
                if n == 1 { Ok(()) } else { Err(format!("{n} images in {}", a.s.screenshot_dir)) }
            },
            timeout_ms: 6000,
        },
        Step {
            name: "Minimal view hides the menu and bars",
            act: |a, _| a.exec(Cmd::ViewMinimal),
            check: |a, _| {
                let menu = unsafe { GetMenu(a.hwnd) };
                if menu.is_invalid() && !a.seekbar_shown() && !a.controls_shown() { Ok(()) } else { Err("menu or bars still shown".into()) }
            },
            timeout_ms: 2000,
        },
        Step {
            name: "Normal view restores them",
            act: |a, _| a.exec(Cmd::ViewNormal),
            check: |a, _| {
                let menu = unsafe { GetMenu(a.hwnd) };
                if !menu.is_invalid() && a.seekbar_shown() && a.controls_shown() && a.status_shown() { Ok(()) } else { Err("menu or bars missing".into()) }
            },
            timeout_ms: 2000,
        },
        Step {
            name: "dark theme applies live (title bar, lists, bars)",
            act: |a, _| a.exec(Cmd::ThemeDark),
            check: |a, _| theme_check(a, true),
            timeout_ms: 2000,
        },
        Step {
            name: "light theme applies live",
            act: |a, _| a.exec(Cmd::ThemeLight),
            check: |a, _| theme_check(a, false),
            timeout_ms: 2000,
        },
        Step {
            name: "Follow Windows uses the Windows app mode",
            act: |a, _| a.exec(Cmd::ThemeSystem),
            check: |a, _| theme_check(a, !crate::theme::windows_apps_light()),
            timeout_ms: 2000,
        },
        Step {
            name: "full screen covers the monitor",
            act: |a, _| a.exec(Cmd::Fullscreen),
            check: |a, _| {
                let r = crate::win::window_rect(a.hwnd);
                let want = crate::app::fullscreen_rect(a);
                if a.fullscreen && r.left == want.left && r.top == want.top && r.right == want.right && r.bottom == want.bottom { Ok(()) } else { Err(format!("window {r:?}, monitor {want:?}")) }
            },
            timeout_ms: 3000,
        },
        Step {
            name: "leave full screen",
            act: |a, _| a.exec(Cmd::Fullscreen),
            check: |a, _| if !a.fullscreen && unsafe { !GetMenu(a.hwnd).is_invalid() } { Ok(()) } else { Err("still full screen".into()) },
            timeout_ms: 3000,
        },
        Step {
            name: "double-click goes full screen without pausing",
            act: |a, _| {
                if let Some(m) = &a.mpv {
                    let _ = m.set_flag("pause", false);
                }
                a.st.paused = false;
                double_click(a);
            },
            check: |a, _| if a.fullscreen && m(a)?.get_flag("pause") == Some(false) { Ok(()) } else { Err(format!("full screen {}, paused {:?}", a.fullscreen, m(a)?.get_flag("pause"))) },
            timeout_ms: 3000,
        },
        Step {
            name: "and back",
            act: |a, _| double_click(a),
            check: |a, _| if !a.fullscreen && m(a)?.get_flag("pause") == Some(false) { Ok(()) } else { Err("still full screen or paused".into()) },
            timeout_ms: 3000,
        },
        Step {
            name: "plays to the end",
            act: |a, _| a.seek_abs(29.5, true),
            check: |a, _| if a.st.eof { Ok(()) } else { Err("not at the end".into()) },
            timeout_ms: 5000,
        },
        Step {
            name: "Play at the end starts over",
            act: |a, _| a.exec(Cmd::Play),
            check: |a, _| {
                let t = f(a, "time-pos")?;
                if t < 5.0 && m(a)?.get_flag("pause") == Some(false) { Ok(()) } else { Err(format!("at {t:.2}, paused {:?}", m(a)?.get_flag("pause"))) }
            },
            timeout_ms: 3000,
        },
        Step {
            name: "playlist: next file",
            act: |a, _| a.exec(Cmd::NextFile),
            check: |a, _| {
                ends(a, "demo-bars.mp4")?;
                if a.pl.entries.len() == 3 { Ok(()) } else { Err(format!("{} playlist entries", a.pl.entries.len())) }
            },
            timeout_ms: 8000,
        },
        Step {
            name: "playlist: audio-only file",
            act: |a, _| a.exec(Cmd::NextFile),
            check: |a, _| {
                ends(a, "demo-tone.mka")?;
                if a.st.has_video { Err("audio file reports video".into()) } else { Ok(()) }
            },
            timeout_ms: 8000,
        },
        Step {
            name: "Stop keeps the file open at 0:00",
            act: |a, _| a.exec(Cmd::Stop),
            check: |a, _| {
                if !a.st.loaded || !a.st.stopped {
                    return Err("not stopped".into());
                }
                near(f(a, "time-pos")?, 0.0, 0.05, "time-pos")
            },
            timeout_ms: 3000,
        },
        Step {
            name: "Close unloads the file",
            act: |a, _| a.exec(Cmd::Close),
            check: |a, _| if !a.st.loaded && s(a, "idle-active")? == "yes" { Ok(()) } else { Err("still loaded".into()) },
            timeout_ms: 3000,
        },
        Step {
            name: "Reopen File after Close",
            act: |a, _| {
                a.s.recent = vec![run().dir.join("demo-bars.mp4").to_string_lossy().to_string()];
                a.exec(Cmd::Reopen);
            },
            check: |a, _| ends(a, "demo-bars.mp4"),
            timeout_ms: 8000,
        },
        Step {
            name: "a film and its subtitle file opened together",
            act: |a, _| {
                let d = run().dir.clone();
                a.open_paths(&["demo-arabic.srt", "demo-bars.mp4"].map(|n| d.join(n).to_string_lossy().to_string()));
            },
            check: |a, _| {
                ends(a, "demo-bars.mp4")?;
                let subs: Vec<_> = a.st.tracks.iter().filter(|t| t.kind == "sub").collect();
                if a.pl.len() == 1 && subs.len() == 1 && subs[0].selected && subs[0].external_filename.ends_with("demo-arabic.srt") { Ok(()) } else { Err(format!("{} entries, subtitles {subs:?}", a.pl.len())) }
            },
            timeout_ms: 8000,
        },
        Step {
            name: "files selected together in Explorer make one playlist",
            act: |a, _| {
                a.burst = None;
                for n in ["demo-film.mkv", "demo-tone.mka", "demo-arabic.srt", "demo-bars.mp4"] {
                    let p = run().dir.join(n).to_string_lossy().to_string();
                    a.open_handed_over(&[p]);
                }
            },
            check: |a, _| {
                ends(a, "demo-film.mkv")?;
                let names: Vec<String> = a.pl.entries.iter().map(|e| e.display()).collect();
                if names == ["demo-bars.mp4", "demo-film.mkv", "demo-tone.mka"] && a.pl.current == Some(1) { Ok(()) } else { Err(format!("playlist {names:?}, current {:?}", a.pl.current)) }
            },
            timeout_ms: 8000,
        },
        Step {
            name: "Next after the playing entry was removed",
            act: |a, _| {
                a.pl.remove(1);
                a.exec(Cmd::NextFile);
            },
            check: |a, _| ends(a, "demo-tone.mka"),
            timeout_ms: 8000,
        },
        Step {
            name: "hostile playlist: self-include, cycles, unsafe protocols, broken files",
            act: |a, _| {
                let d = run().dir.clone();
                let _ = std::fs::write(d.join("broken.mkv"), vec![0x1Au8; 4096]);
                let _ = std::fs::write(d.join("inner.m3u"), "hostile.m3u\ndemo-bars.mp4\n");
                let _ = std::fs::write(d.join("hostile.m3u"), "#EXTM3U\nhostile.m3u\nav://lavfi:testsrc\nedl://demo-film.mkv,0,1\nlavfi://anullsrc\nbroken.mkv\nmissing.mkv\ninner.m3u\ndemo-tone.mka\n");
                a.open_paths(&[d.join("hostile.m3u").to_string_lossy().to_string()]);
            },
            check: |a, _| {
                let names: Vec<String> = a.pl.entries.iter().map(|e| e.display()).collect();
                if names != ["broken.mkv", "missing.mkv", "demo-bars.mp4", "demo-tone.mka"] {
                    return Err(format!("playlist {names:?}"));
                }
                // The two broken entries are skipped; the first good one plays.
                ends(a, "demo-bars.mp4")?;
                if a.st.loaded { Ok(()) } else { Err("not loaded yet".into()) }
            },
            timeout_ms: 15000,
        },
        Step {
            name: "a long run of unplayable files stops skipping",
            act: |a, _| {
                let d = run().dir.clone();
                let mut text = String::new();
                for i in 0..crate::player::MAX_ERROR_STREAK + 10 {
                    text.push_str(&format!("gone-{i}.mkv\n"));
                }
                text.push_str("demo-tone.mka\n");
                let _ = std::fs::write(d.join("dead.m3u"), text);
                a.open_paths(&[d.join("dead.m3u").to_string_lossy().to_string()]);
            },
            check: |a, _| {
                let want = crate::player::MAX_ERROR_STREAK as usize - 1;
                if a.error_streak == crate::player::MAX_ERROR_STREAK && a.pl.current == Some(want) && !a.st.loaded {
                    Ok(())
                } else {
                    Err(format!("streak {} at entry {:?}, loaded {}", a.error_streak, a.pl.current, a.st.loaded))
                }
            },
            timeout_ms: 20000,
        },
        Step {
            name: "every menu fills (including dynamic ones)",
            act: noop,
            check: |a, _| {
                fn walk(owner: HWND, menu: HMENU, depth: u32, total: &mut usize, empty: &mut Vec<String>) {
                    unsafe {
                        SendMessageW(owner, WM_INITMENUPOPUP, WPARAM(menu.0 as usize), LPARAM(0));
                        let n = GetMenuItemCount(menu);
                        if n <= 0 {
                            empty.push(format!("level {depth}"));
                        }
                        for i in 0..n.max(0) {
                            *total += 1;
                            let sub = GetSubMenu(menu, i);
                            if !sub.is_invalid() && depth < 4 {
                                walk(owner, sub, depth + 1, total, empty);
                            }
                        }
                    }
                }
                let bar = unsafe { GetMenu(a.hwnd) };
                if bar.is_invalid() {
                    return Err("no menu bar".into());
                }
                let (mut total, mut empty) = (0usize, Vec::new());
                let tops = unsafe { GetMenuItemCount(bar) };
                for i in 0..tops {
                    let sub = unsafe { GetSubMenu(bar, i) };
                    walk(a.hwnd, sub, 1, &mut total, &mut empty);
                }
                if tops != 6 {
                    return Err(format!("{tops} top-level menus"));
                }
                if total < 150 {
                    return Err(format!("only {total} menu items"));
                }
                if empty.is_empty() { Ok(()) } else { Err(format!("{} empty popups", empty.len())) }
            },
            timeout_ms: 1000,
        },
        Step {
            name: "default keys have no conflicts",
            act: noop,
            check: |_, _| {
                let c = crate::keys::KeyMap::defaults().conflicts();
                if c.is_empty() { Ok(()) } else { Err(format!("{c:?}")) }
            },
            timeout_ms: 500,
        },
        Step {
            name: "file associations (dry run, HKCU only)",
            act: noop,
            check: |_, _| {
                let plan = crate::assoc::register_plan("C:\\PlayForge\\PlayForge.exe", &crate::assoc::all_exts(), true);
                if plan.is_empty() {
                    return Err("empty plan".into());
                }
                if plan.iter().all(|op| op.to_string().starts_with("HKCU\\") || op.to_string().contains("HKCU\\")) { Ok(()) } else { Err("plan touches more than HKCU".into()) }
            },
            timeout_ms: 500,
        },
    ]
}

pub fn step(a: &mut App) {
    let list = steps();
    let r = run();
    let Some(st) = list.get(r.idx) else {
        finish(a);
        return;
    };
    let acted = match r.acted {
        Some(t) => t,
        None => {
            (st.act)(a, &mut r.mem);
            let now = Instant::now();
            r.acted = Some(now);
            r.last_err.clear();
            return;
        }
    };
    match (st.check)(a, r.mem) {
        Ok(()) if acted.elapsed() > Duration::from_millis(150) => {
            console(&format!("PASS  {}", st.name));
            r.idx += 1;
            r.acted = None;
        }
        Ok(()) => {}
        Err(e) => {
            r.last_err = e;
            if acted.elapsed() > Duration::from_millis(st.timeout_ms) {
                FAILS.fetch_add(1, Ordering::Relaxed);
                console(&format!("FAIL  {}: {}", st.name, r.last_err));
                r.idx += 1;
                r.acted = None;
            }
        }
    }
}

/// The messages of a double click, sent to our own video window only.
fn double_click(a: &App) {
    let at = LPARAM(20 | (20 << 16));
    for msg in [WM_LBUTTONDOWN, WM_LBUTTONUP, WM_LBUTTONDBLCLK, WM_LBUTTONUP] {
        unsafe {
            SendMessageW(a.video, msg, WPARAM(0), at);
        }
    }
}

fn finish(a: &mut App) {
    let r = run();
    let total = steps().len();
    console(&format!("{} of {} checks passed in {:.1} s", total.saturating_sub(failures()), total, r.started.elapsed().as_secs_f64()));
    let text = LINES.lock().map(|l| l.join("\r\n")).unwrap_or_default();
    let _ = std::fs::write(r.dir.join("selftest-report.txt"), text);
    unsafe {
        let _ = KillTimer(a.hwnd, crate::app::TIMER_DEMO);
        let _ = PostMessageW(a.hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

/// The theme in use, the main window's title bar and the playlist's colours agree.
fn theme_check(a: &App, dark: bool) -> Result<(), String> {
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWINDOWATTRIBUTE};
    if crate::theme::is_dark() != dark {
        return Err(format!("theme is dark={}, wanted {dark}", crate::theme::is_dark()));
    }
    let mut v = BOOL(0);
    let ok = unsafe { DwmGetWindowAttribute(a.hwnd, DWMWINDOWATTRIBUTE(20), &mut v as *mut BOOL as *mut _, 4) }.is_ok();
    if ok && v.as_bool() != dark {
        return Err(format!("title bar dark={}", v.as_bool()));
    }
    let list = a.panels.iter().find(|p| p.kind == crate::app::PanelKind::Playlist).map(|p| p.list).unwrap_or_default();
    let bk = unsafe { SendMessageW(list, windows::Win32::UI::Controls::LVM_GETBKCOLOR, WPARAM(0), LPARAM(0)).0 as u32 };
    let want = crate::theme::palette().list_bg.cr().0;
    if bk != want {
        return Err(format!("playlist background {bk:06x}, wanted {want:06x}"));
    }
    Ok(())
}
