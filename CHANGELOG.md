# Changelog

All notable changes to PlayForge are listed here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the version numbers follow [Semantic Versioning](https://semver.org/).

## [1.1.2] - 2026-12-19

### Security
- Updated dependencies: security fixes. serde_json 1.0.157 (RUSTSEC-2026-0649, RUSTSEC-2026-0650, RUSTSEC-2026-0659); yanked serde versions replaced.

### Changed
- The build no longer writes into the source folder: `docs/assets/playforge-icon.png` is only refreshed when `FORGE_WRITE_DOCS_ICON` is set.
- Code tidied for the current Rust linter (clippy); no change in behaviour.

## [1.1.1] - 2026-12-06

### Fixed
- **High Contrast is respected.** When Windows' High Contrast is on, PlayForge no longer uses its own dark or light colours: the seek bar, controls, status bar, panel captions, tooltips and key boxes are painted with the system colours (button face and text, window, highlight, grey text), the dark title bar, dark menus and the custom-drawn dark menu bar are turned off, and Windows draws the menus in the High Contrast colours. This applies whatever the Theme setting is. Before, *Follow Windows* could pick the dark theme under High Contrast, and the light theme drew near-black glyphs and status text on a black High Contrast face.
- Turning High Contrast on or off, or changing the system colours, while PlayForge is open now repaints it at once (`WM_SETTINGCHANGE` for High Contrast and `WM_SYSCOLORCHANGE` are handled, and the latter is passed on to the panel lists). Before, the playlist and other lists kept the old colours until the theme was changed.

### Changed
- The undocumented uxtheme.dll functions used for dark menus are now cast through named, fully annotated function types (`SetPreferredAppMode`, `AllowDarkModeForWindow`, `FlushMenuThemes`, `RefreshImmersiveColorPolicyState`).
- Unit tests: 36 (High Contrast always wins over the Theme setting; the High Contrast palette is built only from system colours, including hover, pressed and checked toolbar buttons).

## [1.1.0] - 2026-12-06

### Added
- **Light and dark themes.** A new *Theme* setting (Options > Player > Appearance, and View > Theme): *Follow Windows* (the default), *Light* or *Dark*. It applies at once, without a restart, and *Follow Windows* switches by itself when the Windows app mode changes.
- The dark theme covers the whole app: the title bar, the menu bar and every menu (including right-click menus), the seek bar, controls and status bar, the docked panels and their lists and scroll bars, the tooltips, the Options tree and its pages, and the other dialogs (Go To, Open URL, History, Favorites, About, Properties). Windows' own message boxes and file pickers keep Windows' look.
- Dark toolbar: a charcoal bar with white glyphs; the active button (Play while playing, Pause, Mute) is a white rounded square with a dark glyph; the volume wedge and seek track are charcoal with the blue fill.
- `--theme light|dark|system` for `--demo` runs and `--view menu` (the View menu open) for window screenshots.
- Self-test: 39 checks (switching the theme live and checking the title bar and the playlist colours).

### Changed
- Light theme: the toolbar glyphs have softly rounded corners, and the active button is a rounded blue face with a thin border instead of a sunken square.

## [1.0.1] - 2026-12-06

### Security
- **Playlists can no longer hand mpv unsafe protocols.** Entries such as `av://lavfi:...`, `lavfi://`, `edl://`, `memory://` or `fd://` inside an .m3u / .m3u8 / .pls file are dropped (only local files and network, disc and `ytdl://` addresses are kept). mpv's own `load-unsafe-playlists`, `load-scripts` and `input-ipc-server` are now set explicitly to off as well.
- **Web remote: requests are bounded.** A request may be at most 16 KB and must arrive within 5 seconds, so a client on the network can no longer make the player grow its memory without limit with an endless header line, or hold the remote by sending a byte every few seconds.
- **No second dialog on top of an open one.** Commands that open a window (Options, Open, About, Go To...) are ignored while a dialog is open. Before, the web remote, the taskbar buttons or media keys could open a second Options dialog inside the first, which left the first one without its state.

### Fixed
- A playlist with a very large number of entries (300 000) froze the player: each entry reshuffled the whole list. Entries are now added in one step, and one playlist file adds at most 100 000 entries (files over 32 MB are refused).
- Playlists that include other playlists are now expanded in place; a playlist that lists itself or two playlists that include each other no longer play nothing.
- A run of files that cannot be opened no longer keeps the player busy skipping through thousands of entries: it stops after 25 in a row and says so.
- The playlist panel is no longer rebuilt from scratch every time a file starts; only the "now playing" mark moves.
- Files sent from Explorer to the running player are opened after the hand-over is answered, so a slow folder scan can no longer make the second process give up and open another window.
- Settings saved with a byte-order mark (Notepad, PowerShell) were silently reset to the defaults and overwritten on exit. They are read now, and an unreadable settings file is kept as `PlayForge.json.bad`.
- One damaged entry in `history.json` (or a BOM) no longer loses the whole history and every resume position; impossible positions are ignored.

### Added
- `--view options:<page>` captures any page of the Options tree.
- Self-test: 36 checks (a hostile playlist and a long run of unplayable files).

## [1.0.0] - 2026-12-06

First release.

### Added
- **Playback on libmpv** (LGPL build, loaded at run time from `libmpv-2.dll`): every format FFmpeg reads, hardware decoding with safe fallback, `gpu-next` rendering, HDR tone mapping, ICC profiles, scaling, debanding and smooth motion.
- **Classic layout** in native Win32: menu bar (File, View, Play, Navigate, Favorites, Help), seek bar with chapter ticks and A-B markers, control bar with a volume wedge (amber above 100%), status bar with state, details and a click-to-switch elapsed / remaining time.
- **Docked panels**: Playlist, Navigation (chapters), Information, Statistics (live) and Subtitles; resizable with splitters.
- **Views**: Minimal, Compact and Normal; caption and menu toggle; full screen on a chosen monitor with the menu and controls hidden and shown when the mouse reaches the bottom; the logo screen when idle.
- **178 commands** with classic default keys, mouse actions and media keys. The **Keys** page finds conflicts, resets one or all bindings, and captures any key combination.
- **Options tree** with 18 pages (Player, Formats, Keys, Logo, Web Interface, Screenshots, Playback, Output, Shaders, Full Screen, Subtitles, Default Style, Audio, Decoder, OSD, Miscellaneous, Advanced). OK / Cancel / Apply; export, import and reset; settings in one JSON file in `%APPDATA%\PlayForge`, or next to the EXE in portable mode.
- **Playlist**: shuffle, repeat file or playlist, M3U / M3U8 / PLS load and save, sort, drag and drop, the rest of a folder added automatically, DVD and Blu-ray folders, URLs.
- **Resume** where you stopped in each file, **recent files**, searchable **history**, **favorites** with positions.
- **Video**: zoom and auto-zoom, pan, aspect ratio and crop presets, rotate and flip, deinterlace, colour controls, frame step forward and back, A-B repeat, speed with pitch correction, screenshots (PNG, JPEG, WebP, clipboard), always-on-top modes, snapping to screen edges.
- **GLSL shaders**: five included (sharpen, vibrance, grayscale, night warm, vignette) and any mpv user shader.
- **Subtitles** through libass, which shapes Kurdish, Arabic and other right-to-left scripts; secondary subtitles; style, size, position, delay and encoding.
- **Audio**: tracks, delay, boost to 1000%, normalising, output device, downmix, exclusive mode.
- **Windows integration**: media keys, the Windows media controls (SMTC), taskbar progress and Previous / Play-Pause / Next buttons in the taskbar preview, a single player window that takes files from Explorer, an optional **per-user file association** with a preview (dry run) of every registry change and a full undo.
- **Web remote**: a phone-friendly page and JSON API; off by default, this PC only unless the network is allowed, then protected by an access token; cross-site requests are refused.
- **Properties** window, Go To (time or frame), Open URL (with `yt-dlp` for web pages), About and licences.
- `--demo` (generated media, settings untouched), `--demo --screenshot`, `--selftest` (34 end-to-end checks on generated media) and `--assoc-dry-run`.
- Installer (file types off by default), portable ZIP and the bare EXE.

[1.1.1]: https://github.com/zheerkhalid/playforge/releases/tag/v1.1.1
[1.1.0]: https://github.com/zheerkhalid/playforge/releases/tag/v1.1.0
[1.0.1]: https://github.com/zheerkhalid/playforge/releases/tag/v1.0.1
[1.0.0]: https://github.com/zheerkhalid/playforge/releases/tag/v1.0.0
