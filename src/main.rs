#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]
// Win32 and tiny-skia structs are filled field by field after `Default::default()`.
#![allow(clippy::field_reassign_with_default)]
//! PlayForge: a classic, fast media player for Windows on libmpv.

mod actions;
mod app;
mod assoc;
mod bars;
mod commands;
mod demo;
mod dialogs;
mod history;
mod keys;
mod logo_art;
mod menus;
mod mpv;
mod options;
mod panels;
mod player;
mod playlist;
mod preview;
mod selftest;
mod settings;
mod smtc;
mod taskbar;
mod theme;
mod web;
mod win;

use std::path::PathBuf;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::*;

const USAGE: &str = "PlayForge - a classic media player for Windows

Usage: PlayForge.exe [options] [files, folders or URLs]

  --add                 add the files to the playlist of the running player
  --new                 open a new window even if one is already running
  --fullscreen          start in full screen
  --demo                play self-made demo media (does not touch your settings)
  --screenshot <png>    with --demo: capture the window to a PNG and exit
  --view <name>         what to capture: normal, playlist, panels, stats,
                        minimal, compact, idle, menu, preview, options, keys, or
                        options:<page> (any page of the Options tree)
  --theme <name>        with --demo: system, light or dark
  --selftest [folder]   run the built-in playback self-test on generated media
  --assoc-dry-run       print the registry changes file associations would make
  --register-assoc      register PlayForge for video and audio files (your
                        account only); --unregister-assoc removes that again
  --version             print the version
";

fn attach_console() {
    unsafe {
        let _ = windows::Win32::System::Console::AttachConsole(windows::Win32::System::Console::ATTACH_PARENT_PROCESS);
    }
}

fn absolute(p: &str) -> String {
    if let Some(p) = playlist::file_url_path(p) {
        return p;
    }
    if playlist::is_url(p) {
        return p.to_string();
    }
    let pb = PathBuf::from(p);
    let abs = if pb.is_absolute() { pb } else { std::env::current_dir().map(|d| d.join(&pb)).unwrap_or(pb) };
    abs.to_string_lossy().to_string()
}

/// Hands the files to an already running PlayForge. Returns true if one took them.
fn forward_to_running(files: &[String], add: bool) -> bool {
    let mut after = HWND::default();
    // More than one can be open (--new, --demo); a demo does not take files.
    while let Ok(hwnd) = unsafe { FindWindowExW(None, after, app::MAIN_CLASS, None) } {
        if hwnd.is_invalid() {
            break;
        }
        if hand_over(hwnd, files, add) {
            return true;
        }
        after = hwnd;
    }
    false
}

fn hand_over(hwnd: HWND, files: &[String], add: bool) -> bool {
    unsafe {
        let mut text = String::new();
        if add {
            text.push_str("--add\n");
        }
        for f in files {
            text.push_str(f);
            text.push('\n');
        }
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let cds = COPYDATASTRUCT { dwData: 0x5046, cbData: text.len() as u32, lpData: text.as_ptr() as *mut _ };
        let mut result = 0usize;
        let r = SendMessageTimeoutW(hwnd, WM_COPYDATA, WPARAM(0), LPARAM(&cds as *const _ as isize), SMTO_ABORTIFHUNG, 5000, Some(&mut result));
        // 0: a demo, or a window that is still being made.
        let taken = r.0 != 0 && result != 0;
        if files.is_empty() && taken {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hwnd);
        }
        taken
    }
}

unsafe extern "system" fn veh(info: *mut windows::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS) -> i32 {
    let rec = &*(*info).ExceptionRecord;
    let code = rec.ExceptionCode.0 as u32;
    if code == 0xC0000005 || code == 0xC00000FD || code == 0xC0000409 || code == 0xC000041D {
        eprintln!("EXCEPTION {code:X} at {:?}
{}", rec.ExceptionAddress, std::backtrace::Backtrace::force_capture());
    }
    0
}

fn main() {
    if std::env::var("PLAYFORGE_VEH").is_ok() {
        unsafe {
            windows::Win32::System::Diagnostics::Debug::AddVectoredExceptionHandler(1, Some(veh));
        }
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut opts = app::StartOptions::default();
    let mut new_window = false;
    let mut selftest_dir: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--help" | "-h" | "/?" => {
                attach_console();
                println!("{USAGE}");
                return;
            }
            "--version" => {
                attach_console();
                println!("PlayForge {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--probe" => {
                attach_console();
                match mpv::ensure_loaded() {
                    Ok(p) => println!("libmpv: {}", p.display()),
                    Err(e) => println!("libmpv: {e}"),
                }
                if let Ok(m) = mpv::Mpv::new(&[("vo", "null".into()), ("ao", "null".into())]) {
                    println!("mpv {}", m.get_str("mpv-version").unwrap_or_default());
                    println!("{}", m.get_str("ffmpeg-version").unwrap_or_default());
                }
                return;
            }
            "--assoc-dry-run" => {
                attach_console();
                let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
                use std::io::Write;
                let mut out = std::io::stdout().lock();
                let _ = writeln!(out, "Dry run: nothing is written. Registering every supported type would do:");
                for op in assoc::register_plan(&exe, &assoc::all_exts(), true) {
                    let _ = writeln!(out, "  {op}");
                }
                let _ = writeln!(out, "\nRemoving PlayForge's registrations would do:");
                for op in assoc::unregister_plan(&assoc::all_exts()) {
                    let _ = writeln!(out, "  {op}");
                }
                return;
            }
            // Used by the installer's optional task and by its uninstaller.
            "--register-assoc" | "--unregister-assoc" => {
                attach_console();
                let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
                let all = assoc::all_exts();
                let mut ops = assoc::unregister_plan(&all);
                if a == "--register-assoc" {
                    let media: Vec<String> = all.iter().filter(|e| !playlist::PLAYLIST_EXTS.contains(&e.as_str())).cloned().collect();
                    ops.extend(assoc::register_plan(&exe, &media, true));
                    let mut s = settings::Settings::load();
                    s.assoc_exts = media;
                    let _ = s.save();
                }
                let r = assoc::apply(&ops);
                if let Err(e) = &r {
                    eprintln!("{e}");
                }
                std::process::exit(if r.is_ok() { 0 } else { 1 });
            }
            "--add" | "/add" => opts.add = true,
            "--new" => new_window = true,
            "--fullscreen" | "/fullscreen" => opts.fullscreen = true,
            "--demo" => opts.demo = true,
            "--screenshot" => {
                i += 1;
                opts.screenshot = args.get(i).map(|p| PathBuf::from(absolute(p)));
                opts.demo = true;
            }
            "--theme" => {
                i += 1;
                opts.theme = args.get(i).cloned();
            }
            "--view" => {
                i += 1;
                opts.screenshot_view = args.get(i).cloned().unwrap_or_default();
            }
            "--selftest" => {
                let dir = args.get(i + 1).filter(|n| !n.starts_with("--")).map(|d| PathBuf::from(absolute(d)));
                if dir.is_some() {
                    i += 1;
                }
                selftest_dir = Some(dir.unwrap_or_else(|| std::env::temp_dir().join("PlayForge-selftest")));
                opts.demo = true;
            }
            _ if a.starts_with("--") => {}
            _ => opts.files.push(absolute(a)),
        }
        i += 1;
    }
    if let Some(dir) = &selftest_dir {
        attach_console();
        std::env::set_var("PLAYFORGE_DEMO_DIR", dir);
        selftest::begin(dir.clone());
    } else if opts.screenshot.is_some() {
        attach_console();
    }

    // One player: hand files to the running window (like MPC's default).
    let mut _mutex = None;
    if !opts.demo && !new_window {
        let single = settings::Settings::load().single_instance;
        if single {
            // Explorer starts one process for every selected file at the same moment:
            // all but the first wait until that one has its window.
            let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
            loop {
                let m = unsafe { CreateMutexW(None, false, w!("Local\\PlayForge.SingleInstance")) };
                let exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
                if !exists {
                    _mutex = m.ok();
                    break;
                }
                if forward_to_running(&opts.files, opts.add) {
                    return;
                }
                if std::time::Instant::now() > until {
                    _mutex = m.ok();
                    break;
                }
                if let Ok(h) = m {
                    let _ = unsafe { CloseHandle(h) };
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
    }

    let code = app::App::run(opts);
    if selftest_dir.is_some() {
        std::process::exit(selftest::failures() as i32);
    }
    std::process::exit(code);
}
