<div align="center">

<img src="docs/assets/playforge-icon.png" alt="PlayForge logo" width="128" height="128" />

# PlayForge

### The classic media player, rebuilt. Plays everything, gets out of your way.

A fast, native media player for Windows, written in **Rust** on the **libmpv** engine.
The familiar classic layout (menu, seek bar, controls, status bar and docked panels), a deep options tree and **every key remappable**.

<p>
  <img alt="Platform" src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6?style=for-the-badge&logo=windows11&logoColor=white" />
  <img alt="Rust" src="https://img.shields.io/badge/Rust-stable-B7410E?style=for-the-badge&logo=rust&logoColor=white" />
  <img alt="License" src="https://img.shields.io/badge/License-MIT-E02F7A?style=for-the-badge" />
  <img alt="Commands" src="https://img.shields.io/badge/commands-178-FF8A3D?style=for-the-badge" />
  <img alt="Tests" src="https://img.shields.io/badge/tests-43%20%2B%2049%20self--test-2EA44F?style=for-the-badge" />
</p>

<p>
  <img alt="Engine libmpv" src="https://img.shields.io/badge/engine-libmpv%20(LGPL)-691F69?style=flat-square&logo=mpv&logoColor=white" />
  <img alt="FFmpeg" src="https://img.shields.io/badge/decoders-FFmpeg-007808?style=flat-square&logo=ffmpeg&logoColor=white" />
  <img alt="Win32" src="https://img.shields.io/badge/UI-native%20Win32-4F6BFF?style=flat-square" />
  <img alt="RTL subtitles" src="https://img.shields.io/badge/subtitles-Kurdish%20%C2%B7%20Arabic%20RTL-1F6FE0?style=flat-square" />
  <img alt="Made by Zheer Khalid" src="https://img.shields.io/badge/made%20by-Zheer%20Khalid-E02F7A?style=flat-square" />
</p>

[**Features**](#-features) ·
[**Screenshots**](#%EF%B8%8F-screenshots) ·
[**Download**](#-download) ·
[**Shortcuts**](#%EF%B8%8F-shortcuts) ·
[**Build**](#%EF%B8%8F-build-from-source) ·
[**Changelog**](CHANGELOG.md) ·
[**Developer**](#-developer)

<img src="docs/screenshots/main.png" alt="PlayForge playing a video with Kurdish subtitles" width="860" />

</div>

---

## ✨ Features

<table>
<tr>
<td width="50%" valign="top">

### 🎬 Plays everything
- Every format FFmpeg reads: MKV, MP4, AVI, MOV, WebM, TS, M2TS, WMV, FLV, MP3, FLAC, Opus, AAC, WAV and more (87 file types)
- **Hardware decoding** (D3D11VA, NVDEC, DXVA2, Vulkan) with safe automatic fallback
- HDR tone mapping, ICC colour profiles, high-quality scaling, debanding, smooth motion
- Streams and URLs (http, https, rtsp, rtmp, udp; web pages with `yt-dlp`)
- DVD and Blu-ray **folders** (main title), opened from **File > Open Disc Folder**
- Drag and drop files and folders, recent files, **resume where you stopped** per file

</td>
<td width="50%" valign="top">

### 🖥️ The classic layout
- Menu bar (File, View, Play, Navigate, Favorites, Help), seek bar with chapter ticks and a **picture of the scene under the mouse**, control bar with volume, status bar
- Docked **Playlist**, **Navigation** (chapters), **Information**, **Statistics** and **Subtitles** panels
- **Minimal / Compact / Normal** views (`1` `2` `3`), caption and menu toggle (`Ctrl+0`)
- Full screen on any monitor, menu and controls hidden and shown on hover
- Right-click on the video for the whole menu tree
- The idle logo screen; your own logo image if you like
- **Light and dark themes**: follow Windows, or pick one in **View > Theme** or **Options > Player**; switches at once. Dark covers the title bar, menus, panels, lists, scroll bars and dialogs

</td>
</tr>
<tr>
<td valign="top">

### 🎞️ Video tools
- Zoom 25-200%, auto fit, pan, stretch, aspect ratio override, **crop** to 4:3 / 16:9 / 1.85 / 2.35
- Rotate, flip, deinterlace, brightness / contrast / hue / saturation
- **GLSL shaders** (5 included, plus any mpv shader such as FSRCNNX or Anime4K)
- Frame step forward **and back**, A-B repeat, speed with **pitch correction**
- Screenshots (PNG, JPEG, WebP) with or without subtitles, or to the clipboard
- Always on top (never / always / while playing / while playing video), snap to screen edges, auto-zoom when a video opens

</td>
<td valign="top">

### 🔤 Subtitles and audio
- External and embedded subtitles: SRT, ASS/SSA, WebVTT, PGS, VobSub
- **libass** shapes **Kurdish, Arabic and other right-to-left scripts** correctly
- **Secondary subtitles** (two languages at once), style, size, position, delay (`F1` `F2`), encoding (codepages, including Windows-1256)
- Audio tracks, delay, **boost up to 1000%**, normalising, output device, downmix to stereo or mono, mute
- Preferred audio and subtitle languages
- Open or drop a video **together with its subtitle file** and both are used

</td>
</tr>
<tr>
<td valign="top">

### ⌨️ Keys your way
- **178 commands**, each with up to two keys, a mouse action and a media key
- A searchable **Keys** page with **conflict detection** (shown in red) and reset per key or all
- Media keys, the Windows media flyout and lock screen (SMTC), and **Play / Previous / Next buttons in the taskbar preview**
- Configurable jump distances (small / medium / large), chapter and file navigation, Go To time or frame (`Ctrl+G`)

</td>
<td valign="top">

### 🧰 Extras
- **Options tree** with 18 pages; settings are one JSON file you can export, import or reset
- **Portable mode**: settings next to the EXE
- Select several files in Explorer and open them: they become **one playlist**
- Properties (`Shift+F10`), live statistics, on-screen messages
- **Favorites** with saved positions, searchable **playback history**
- **Web remote** for your phone: off by default, this PC only unless you allow the network (then a token is required)
- Optional **file associations** and Explorer *Play with PlayForge* / *Add to PlayForge playlist*, per user, with a **preview of every registry change**

</td>
</tr>
</table>

## 🖼️ Screenshots

<table>
<tr>
<td align="center"><img src="docs/screenshots/preview.png" alt="A small picture of the scene above the seek bar" /><br/><sub><b>Seek bar picture</b>: the scene under the mouse, before you jump there</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/screenshots/panels.png" alt="Playlist and Information panels" /><br/><sub><b>Docked panels</b>: playlist and file information beside the video, Kurdish subtitle shown right to left</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/screenshots/dark-panels.png" alt="The dark theme with the playlist and Information panels" /><br/><sub><b>Dark theme</b>: the same window in the dark theme, from the title bar to the lists</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/screenshots/dark-menu.png" alt="The View menu in the dark theme" /><br/><sub><b>Dark menus</b>: the menu bar and every menu follow the theme (View > Theme)</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/screenshots/dark-options.png" alt="Options in the dark theme" /><br/><sub><b>Options, dark</b>: Theme under Player > Appearance (Follow Windows, Light, Dark)</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/screenshots/options.png" alt="Options tree" /><br/><sub><b>Options</b>: the classic tree of pages, applied with OK or Apply</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/screenshots/keys.png" alt="Keys page" /><br/><sub><b>Keys</b>: every command, with key, mouse and media-key bindings and conflict detection</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/screenshots/idle.png" alt="Idle logo screen" /><br/><sub><b>Ready</b>: the logo screen when nothing is playing</sub></td>
</tr>
</table>

## ⌨️ Shortcuts

The defaults follow the classic player's layout; change any of them in **Options > Player > Keys** (`O`).

| Key | What it does | Key | What it does |
|---|---|---|---|
| `Space` / click | Play / pause | `.` | Stop |
| `Ctrl+O` / `Ctrl+Q` | Open file / quick open | `Ctrl+U` | Open URL |
| `Alt+Enter` / double-click | Full screen | `1` `2` `3` | Minimal / Compact / Normal |
| `←` `→` | Jump 5 s (`Shift`: keyframe) | `Ctrl+Wheel` | Jump 20 s |
| `Ctrl+←` `Ctrl+→` | Frame step back / forward | `Ctrl+G` | Go to time or frame |
| `PgUp` `PgDn` | Previous / next chapter or file | `Ctrl+PgUp` `Ctrl+PgDn` | Previous / next file |
| `↑` `↓` / wheel | Volume | `Ctrl+M` | Mute |
| `Ctrl+↑` `Ctrl+↓` `Ctrl+R` | Faster / slower / normal speed | `[` `]` `\` | A-B repeat: set A, set B, clear |
| `A` / `S` | Next audio / subtitle track | `F1` `F2` | Subtitle delay − / + |
| `Alt+I` / `F5` | Save image / save image (auto) | `Shift+F10` | Properties |
| `Ctrl+7` `Ctrl+9` `Ctrl+3` `Ctrl+4` | Playlist, Navigation, Info, Statistics panels | `Ctrl+A` | Stay on top (cycles the modes) |
| `Alt+1`..`Alt+5` | Zoom 50%, 100%, 200%, fit, fit larger | `O` | Options |

## 📥 Download

Get it from the [**latest release**](https://github.com/zheerkhalid/playforge/releases/latest):

| File | What it is |
|---|---|
| `PlayForge-Setup.exe` | Installer with Start Menu and desktop shortcuts and an uninstaller. File types are only registered if you tick that box (off by default) |
| `PlayForge-x.y.z-portable-x64.zip` | Portable: unzip and run. Includes `libmpv-2.dll`, the shaders, and the `PlayForge.portable` marker, so settings stay in that folder |
| `PlayForge.exe` | The bare EXE. **It needs `libmpv-2.dll` in the same folder** (take it from the ZIP); without it PlayForge starts but shows an error instead of playing |

PlayForge plays through **libmpv** (the engine of [mpv](https://mpv.io)), which comes with the installer and the ZIP as a separate, replaceable `libmpv-2.dll`. It is an **LGPL build** (no GPL parts). See [`NOTICE`](NOTICE) for its licence and where to get its source.

To make PlayForge your default player: **Options > Player > Formats**, tick the types and press *Register*, then pick PlayForge in Windows' *Default apps* (Windows does not let programs make themselves the default). *Preview changes* shows every registry value first, and *Remove PlayForge's registrations* undoes them.

## 🏗️ Build from source

Requires Rust (stable, MSVC toolchain) on Windows.

```powershell
git clone https://github.com/zheerkhalid/playforge
cd playforge
# libmpv: downloads the pinned LGPL libmpv-2.dll from the mpv project into .\mpv\
powershell -ExecutionPolicy Bypass -File scripts\fetch-libmpv.ps1
cargo build --release
# -> target\release\PlayForge.exe (finds .\mpv\libmpv-2.dll when run from the repo)
```

### libmpv

`libmpv-2.dll` is not kept in this repository. It is the **mpv project's own LGPL build**, taken from the official mpv release on GitHub at a pinned version and checksum:

| | |
|---|---|
| Release | [mpv v0.42.0](https://github.com/mpv-player/mpv/releases/tag/v0.42.0) |
| File | `libmpv-v0.42.0-x86_64-w64-mingw32-lgpl.zip` (built with `-Dgpl=false`, FFmpeg without GPL parts) |
| SHA-256 of the ZIP | `8e5f77430efc53ef175804ba6618527e3af0448a0dcabf04d3cc72659d1a6fce` |
| SHA-256 of `libmpv-2.dll` | `94fb87247732c59915cd59808bc582e843a71c22214b7b6c1e5563aa8149cef4` |

`scripts\fetch-libmpv.ps1` downloads it into `.\mpv\` and refuses it if either hash differs; `scripts\package.ps1` runs it, and so does the release workflow (`.github/workflows/release.yml`), so the DLL in the published ZIP and installer is exactly this one. To move to a newer mpv release, change the tag and the two hashes at the top of `fetch-libmpv.ps1` and update [`NOTICE`](NOTICE).

The logo and icon are drawn in code at build time (`build.rs` with tiny-skia) and embedded with version info. The C runtime is linked statically. libmpv is loaded at run time (`LoadLibrary`), so the EXE has no link-time dependency on it.

- `cargo test` runs 43 unit tests: key parsing and conflicts, settings, themes, playlists (M3U / PLS / encodings / disc folders), shuffle, history and resume, the association plan (HKCU only, fully reversible), time parsing, and the web remote's host, origin and token checks.
- `PlayForge.exe --selftest <folder>` renders test media with FFmpeg into that folder (a 30 s film with two audio tracks, chapters and Kurdish and English subtitles, a second clip and an audio file), opens the real player window and runs 49 checks through mpv's properties: exact seeking, frame step both ways, jumps, chapters, audio and subtitle switching, the Kurdish and Arabic subtitle text, secondary subtitles, delay, speed and pitch, A-B repeat, volume and mute, rotate / flip / zoom, the bundled shaders compiling, screenshots, views, full screen, the picture above the seek bar, double-click, Play at the end, the playlist, Stop, Close and Reopen, subtitles opened with a film, several files from Explorer, a hostile playlist (self-including, cyclic, unsafe protocols, broken files), a long run of unplayable files, every menu, default keys, the association plan and switching between the light and dark themes. It makes no sound.
- `PlayForge.exe --demo` plays the same generated media (it needs FFmpeg on `PATH`, or falls back to mpv's built-in test pattern). `--demo --screenshot out.png --view panels` saves the window as a PNG (`--theme dark` for the dark theme, `--view menu` with the View menu open); the README screenshots were made this way.
- `PlayForge.exe --assoc-dry-run` prints every registry change file associations would make, without writing anything.
- `scripts\package.ps1` builds the release EXE, the portable ZIP and the installer into `dist\` (it honours `CARGO_TARGET_DIR`). Releases are built and attested by GitHub Actions from the version tag (`.github/workflows/release.yml`).

```
src/
  main.rs       command line, single instance
  app.rs        main window, layout, views, full screen, message loop
  player.rs     libmpv setup, opening files, events, tracks, seeking
  actions.rs    what every command does
  commands.rs   the 178 commands with their default keys
  keys.rs       key / mouse / media-key bindings and conflicts
  menus.rs      menu bar and right-click menu, filled when opened
  bars.rs       seek bar, controls, status bar, logo screen (drawn with tiny-skia)
  theme.rs      light and dark palettes, dark title bar, menus and controls
  preview.rs    the picture above the seek bar (a second, silent mpv)
  panels.rs     playlist, navigation, info, statistics and subtitle panels
  options.rs    the Options tree, Keys, Formats and Shaders pages
  dialogs.rs    Go To, Open URL, Properties, Favorites, History, About
  mpv.rs        libmpv loaded at run time
  settings.rs   JSON settings (%APPDATA%\PlayForge or portable)
  playlist.rs   playlists, folders, DVD / Blu-ray folders
  history.rs    resume positions and history
  assoc.rs      per-user file associations as a reviewable plan
  web.rs        the web remote
  smtc.rs       Windows media controls
  taskbar.rs    taskbar progress and thumbnail buttons
  demo.rs       generated demo media and window screenshots
  selftest.rs   the end-to-end self-test
```

## ⚠️ Known limits

- Windows 10 and 11, 64-bit only. The bare `PlayForge.exe` needs `libmpv-2.dll` beside it (the installer and ZIP include it). The DLL is large (about 120 MB) because it contains FFmpeg and every decoder.
- **No DVD menus**: the LGPL libmpv build has no `dvdnav`, so a DVD folder plays its main title set as files. Blu-ray folders play the longest title without menus. Encrypted discs cannot be played.
- Web pages such as YouTube need `yt-dlp.exe` next to PlayForge or on `PATH`; it is not included.
- No DirectShow filters, madVR or EVR renderers, TV tuner / capture devices or subtitle downloading. Rendering is mpv's `gpu-next` (or `gpu`) output.
- Kurdish and Arabic text inside Windows controls (playlist, panels) is drawn by Windows; on the video it is drawn by libass.
- Tested automatically on generated media only. Not clicked through by hand for this release: the hardware media keys, the taskbar preview buttons and the Windows media flyout, the web remote from a phone on the network, drag and drop and several selected files from Explorer (the handling is tested, the clicks are not), multiple monitors, and the installer (built, not run). File associations were tested only as a dry run; nothing was written to the registry of the development PC.

## 📝 Changelog

See [CHANGELOG.md](CHANGELOG.md) for what was added, changed and fixed in each version.

## 👨‍💻 Developer

<table>
<tr>
<td align="center" width="140">
  <a href="https://zheer.dev">
    <img src="docs/assets/zheer-logo.png" alt="Zheer Khalid logo" width="110" />
  </a>
</td>
<td>

**Designed and developed by [Zheer Khalid](https://zheer.dev)**

🌐 Website: **[zheer.dev](https://zheer.dev)**  
🐙 GitHub: **[@zheerkhalid](https://github.com/zheerkhalid)**  
🧩 Also by Zheer: **[ReelForge](https://github.com/zheerkhalid/reelforge)** (video converter) and **[SnapForge](https://github.com/zheerkhalid/snapforge)** (screen capture)

If PlayForge is your new default player, a ⭐ on the repo is appreciated.

</td>
</tr>
</table>

## 📄 License

MIT © 2026 [Zheer Khalid](https://zheer.dev). See [`LICENSE`](LICENSE).

libmpv and FFmpeg are separate projects under the LGPL and ship as a separate DLL; see [`NOTICE`](NOTICE). PlayForge is an independent player inspired by the classic Windows player layout; it is not affiliated with MPC-HC, MPC-BE or mpv, and contains none of their code, names or artwork.

<div align="center">
<sub>Built with 🦀 Rust and ❤️ by <a href="https://zheer.dev">zheer.dev</a></sub>
</div>
