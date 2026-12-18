# BatPlayer

<img src="src-tauri/icons/icon.png" align="right" width="160" alt="BatPlayer app icon">

BatPlayer is a modern, cross-platform media player built with Tauri v2 and
libmpv. It pairs mpv playback with a dark, minimal interface and an
electric-yellow (`#FFD400`) bat-wing accent.

**Project status:** Milestones 1–3 are complete and most of milestone 4 (the
full playlist behaviour — auto-advance, loop, shuffle) already ships. In
progress for 0.2.0: playlist persistence. Landed already: the persisted
settings document with its theme and language switchers, and the Arabic
right-to-left interface; see `docs/next-milestone-plan.md`.

## Contents

- [Features](#features)
- [Technology](#technology)
- [Getting started](#getting-started)
- [Development commands](#development-commands)
- [Verification](#verification)
- [Keyboard shortcuts](#keyboard-shortcuts)
- [Architecture](#architecture)
- [Autotest](#autotest)
- [Project structure](#project-structure)
- [Roadmap](#roadmap)
- [Platform notes](#platform-notes)
- [License](#license)

## Features

- Play video and audio through the libmpv playback engine with hardware
  acceleration.
- Open single files or whole folders (recursively scanned), or drag and drop
  files and folders onto the window to queue them.
- Playlist with auto-advance, loop modes (off / all / one) and shuffled play
  order; files that cannot play are skipped automatically, and the queue
  itself (items, play position, loop and shuffle choices) survives a
  restart.
- Network streaming through the same queue: Media ▸ "Open URL…" takes an
  HTTP(S) URL — a direct stream, or a YouTube link when `yt-dlp` is installed
  and on `PATH` (mpv's built-in `ytdl` hook resolves it). URLs also arrive by
  drag-and-drop, as a launch or "Open with" argument, and through Open Recent;
  they keep their own resume points.
- Network-stream **quality control** in the Video menu: best available (mpv's
  own choice), 1080p, 720p, 480p or a data-saver minimum. The choice is
  remembered; picking one while a link plays reopens that link at the new cap
  and continues from the second it was at — the same position, the same
  play/pause state, and the progress bar stays put while the new stream
  resolves. It reaches mpv as `ytdl-format` (page links resolved by yt-dlp)
  and lowers `hls-bitrate` for the data-saver preset — direct HLS links pick
  their own variant, since mpv cannot cap HLS by resolution.
- Recent-files menu and resume-from-last-position when reopening a file.
- Cycle audio and subtitle tracks, and attach external subtitle files.
- Playback speed from 0.25× to 4× and volume up to 130 % with mute — speed,
  volume and mute persist across restarts.
- Fullscreen mode and frame snapshots, saved to the Pictures folder or one
  chosen from the Video menu.
- Always-on-top mini player mode.
- Dark and light themes plus an English / العربية interface, switched from the
  View menu and stored with the other settings; Arabic flips the whole layout
  to right-to-left.
- Frameless window with custom chrome: VLC-style menus, an on-screen OSD,
  transient notices, a right-click context menu, and control bars that
  auto-hide during playback and stay visible while the pointer or keyboard
  focus rests on them.
- VLC-parity keyboard shortcuts (see the table below) plus mouse-wheel
  volume over the video.
- Windows integration: file associations, "Open with" routed into a single
  running instance, a bilingual (English/Arabic) NSIS installer, and an
  automated release pipeline with SHA-256 verification.
- Cross-platform architecture with per-OS video-surface modules. Windows is
  implemented and verified; the Linux and macOS surfaces are stubs and
  non-Windows builds cannot start yet (tracked as W7 in
  `docs/next-milestone-plan.md`).

## Technology

- **Application:** Tauri v2
- **Backend:** Rust
- **Playback:** libmpv through the `libmpv2` crate
- **Frontend:** TypeScript, Vite, and Svelte 5
- **Theming:** CSS variables

## Getting started

### Prerequisites

All platforms need [Node.js LTS](https://nodejs.org) and stable
[Rust](https://rustup.rs). Windows builds use the MSVC toolchain.

- **Windows:** Install Visual Studio Build Tools with the “Desktop development
  with C++” workload. Install 7-Zip for the mpv fetch script. WebView2 is
  preinstalled on Windows 10 and 11.
- **Linux:** Install the [Tauri prerequisites for your distribution](https://tauri.app/start/prerequisites/)
  and libmpv. For example: `sudo apt install libmpv-dev` (Debian/Ubuntu),
  `sudo dnf install mpv-devel` (Fedora), or `sudo pacman -S mpv` (Arch).
- **macOS:** Install Xcode Command Line Tools with `xcode-select --install`.
  mpv embedding and window transparency have not yet been tested on macOS.

Playing YouTube (and other yt-dlp-backed) links needs
[yt-dlp](https://github.com/yt-dlp/yt-dlp) installed and reachable on `PATH`;
the `ytdl` hook that calls it is built into the bundled mpv library. Direct
HTTP(S) media streams (a file URL, an IPTV stream) need nothing extra. Without
yt-dlp, a page link still opens — it simply fails to resolve, with the failure
shown in the player's notice.

The libmpv DLL and import library are not committed to the repository. On
Windows, fetch them once with the provided script; this downloads an mpv dev
build and generates `mpv.lib` using Visual Studio tools:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/fetch-mpv.ps1
```

On Linux and macOS, use the system libmpv package. The vendored files are only
used on Windows.

### Install dependencies and start the app

```bash
npm install
npm run tauri dev
```

On Windows, run the mpv fetch script before starting the app if you have not
already done so.

## Development commands

```bash
npm run check        # Svelte and TypeScript checks
npm run check:i18n   # Dictionary parity and t() call-site check
npm run build        # Vite production build
npm run tauri build  # Package the application
```

Run Rust commands from `src-tauri/`:

```bash
cargo clippy --all-targets -- -D warnings
cargo fmt
```

Windows NSIS setup builds use BatPlayer-branded installer artwork and the
provided logo for the setup executable and installed app icon. The installer
includes English and Arabic UI languages and the MIT license page. To rebuild
the Windows icon and installer artwork after replacing the source logo, run:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/generate-windows-branding.ps1
```

The source logo is `src-tauri/icons/batplayer-logo-source.png`; generated
icons and NSIS artwork live in `src-tauri/icons/`.

## Verification

Static checks:

```bash
npm run check        # Svelte and TypeScript checks
npm run check:i18n   # Dictionary parity and t() call-site check
cargo fmt --check    # Formatting (run from src-tauri/)
cargo clippy --all-targets -- -D warnings
cargo test           # Unit tests: player, history, settings, media scan
```

Scripted proofs against a running app (Windows only):

```powershell
powershell -ExecutionPolicy Bypass -File scripts/autotest.ps1
powershell -ExecutionPolicy Bypass -File scripts/window-probe.ps1
```

The installer helpers (compile, click-through, association probe) live in
`scripts/installer/`; the release itself ships through
`scripts/publish-release.ps1`.

## Keyboard shortcuts

VLC-parity keys are marked like here (`q`) and behavioral notes live in
`docs/vlc-behavior-reference.md`.

| Key | Action |
| --- | --- |
| `Ctrl+O` | Open a media file (replaces the queue) |
| `Ctrl+L` | Toggle the playlist drawer |
| `Space` / `K` (q: `Space`) | Play or pause |
| `F` / `F11` / double-click video | Toggle fullscreen (`Esc` exits) |
| `←` / `→` | Seek ±10 s (short jump) |
| `Shift+←` / `Shift+→` (q) | Seek ±3 s (extrashort) |
| `Alt+←` / `Alt+→` (q) | Seek ±10 s (same as the plain arrows) |
| `Ctrl+←` / `Ctrl+→` (q) | Seek ±60 s (medium) |
| `Ctrl+Alt+←` / `Ctrl+Alt+→` (q) | Seek ±300 s (long) |
| `↑` / `↓` / `Ctrl+↑` / `Ctrl+↓` (q) | Increase or decrease volume (5 %) |
| `M` (q) | Mute or unmute |
| `N` / `P` (q) | Next / previous item in the queue |
| `L` (q) | Cycle loop: off → loop all → repeat current |
| `R` (q) | Toggle random play order |
| `S` | Stop (the position stays as the resume point) |
| `Shift+S` (q: `Shift+s`) | Save a snapshot to Pictures |
| `E` | Step one frame forward |
| `,` / `.` | Step one frame backward / forward |
| `[` / `]` (q) | Slower / faster (0.25× steps) |
| `+` / `−` (q) | Speed jump of ±1.0× |
| `=` / `Backspace` | Reset speed to 1.0× |
| `A` / `B` (q) / `V` (q) | Cycle audio / audio (VLC) / subtitle track |
| Mouse wheel over video | Volume ±2 % steps (BatPlayer addition) |

Notes: `Esc` while a file is loading cancels the load; otherwise `Esc` leaves
fullscreen. Seek arrows and the speed/frame keys need a loaded file (paused
still counts).

`q:` = the matching default in VLC Media Player 3.0.x, used as the behavioral
reference; plain entries are BatPlayer's own.

## Architecture

BatPlayer renders video in a native child window and layers the Tauri webview
over it. mpv renders into the child window through its `wid` embedding, while
the webview provides the controls and overlays.

```text
┌─ Tauri window ──────────────────────────────┐
│  ┌─ WebView (transparent HTML UI) ───────┐  │
│  │  controls, overlays, idle watermark   │  │
│  ├───────────────────────────────────────┤  │
│  │  ┌─ Native child window (video) ───┐  │  │
│  │  │  mpv renders here via `wid`     │  │  │
│  │  └─────────────────────────────────┘  │  │
│  └───────────────────────────────────────┘  │
└─────────────────────────────────────────────┘
```

- The native child surface is created in `src-tauri/src/platform/`, with a
  module for each OS. It stays at the bottom of the window's z-order and is
  resized to the client area.
- The window is opaque; only the webview is transparent. On Windows,
  window-level transparency uses DWM blur-behind behavior that prevents native
  child windows from compositing correctly. BatPlayer builds the window and
  webview separately with `Window::builder` and `Window::add_child` (Tauri's
  multiwebview API behind the `unstable` feature), applying transparency to
  the webview only.
- mpv runs on its own thread behind a `Player` struct in
  `src-tauri/src/player/`. The UI talks to it through Tauri commands and
  `player-event` property events; it does not access mpv directly.

## Autotest

On Windows, `scripts/autotest.ps1` builds the debug app, plays a generated
2.5-second Y4M test clip (no ffmpeg required), and checks screenshots. It
verifies the captured mpv frame's size, variance, and chroma, then checks that
the app window shows the bat logo, menu bar, play button, and composited video.

Run it with:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/autotest.ps1
```

The following environment variables can also be used for manual debugging:

| Variable | Purpose |
| --- | --- |
| `BATPLAYER_AUTOTEST_SCENE` | Run the in-app scenes (`q2`…`q7`, comma-separated, or `all`); `url:<link>` streams a network link through the normal open pipeline and asserts it loads (needs network, and `yt-dlp` for page links) |
| `BATPLAYER_AUTOTEST_FILE` | Automatically play this media file at startup |
| `BATPLAYER_AUTOTEST_SHOT` | Save an mpv screenshot to this path |
| `BATPLAYER_MPV_LOG` | Write a verbose mpv log to this path |

These hooks are inactive unless configured and are compiled out of release
builds.

## Window probe

`scripts/window-probe.ps1` attaches to a *running* instance and proves the
window-manager behavior of the frameless window through Win32, without touching
the UI: the kept resizable/maximizable/minimizable styles, the drag-resize
ring's edge and corner hit-tests (direct and OS-routed), **real scripted
edge drags** that must engage the OS modal sizing loop and move the window
exactly as far as the cursor, minimize/restore round-trips, maximize landing
on the monitor work area, and the webview plus native surface following an
external Snap-like resize.

```powershell
powershell -ExecutionPolicy Bypass -File scripts/window-probe.ps1
```

## Project structure

```text
src-tauri/
├─ build.rs          # Links libmpv and copies the DLL
├─ src/
│  ├─ main.rs        # Application entry point
│  ├─ lib.rs         # Tauri setup: surface, player, and commands
│  ├─ platform/      # Native video surface per OS
│  ├─ commands.rs    # Tauri commands for playback and media controls
│  ├─ player/        # mpv wrapper, observed properties, and event thread
│  ├─ media_scan.rs  # Expands picked/dropped files and folders into a queue
│  ├─ open_with.rs   # "Open with" boot pull and second-launch forwarding
│  ├─ autotest.rs    # Debug-build environment-variable test hooks
│  ├─ settings.rs    # Persisted settings: audio, playback, locale, theme, paths
│  ├─ playlist.rs    # Persisted queue: items, play position, loop, shuffle
│  └─ history.rs     # Resume positions and recent files
├─ mpv/              # Vendored libmpv files (gitignored; populated by fetch script)
src/
├─ api/              # Typed invoke/listen bindings to Rust commands
├─ components/       # Svelte UI components
├─ stores/           # Playback state, auto-hide, and window flags
├─ i18n/              # Locale files and the reactive locale module
├─ styles/           # CSS variables and global styles
└─ utils/            # Actions, dialogs, media openers, and formatting
scripts/
├─ fetch-mpv.ps1      # Fetches libmpv on Windows
├─ autotest.ps1       # Windows debug-build visual check
└─ window-probe.ps1   # Window-manager responsiveness proof (drag-resize ring,
                      # real edge drags, minimize/maximize/Snap-follow checks)
```

## Roadmap

Detailed tracking lives in `docs/next-milestone-plan.md`.

1. **Skeleton** — Tauri v2 project, transparent webview, and empty native video
   child window. **Complete.**
2. **Playback** — mpv embedding, open/play/seek/volume/fullscreen, and property
   events to the UI. **Complete.**
3. **Full MVP UI and history** — Recent files, resume playback, track menus,
   mini player, and the NSIS installer. **Complete.**
4. **Playlist and settings** — Queue with next/previous, auto-advance, loop and
   shuffle: **complete.** Persisted settings (locale, theme, playback
   defaults) and the theme/language switchers: **complete.** Playlist
   persistence is **in progress for 0.2.0.**
5. **Packaging and CI** — Windows installer and the release pipeline are done.
   Remaining: Linux and macOS packages and CI in this repository.
6. **Polish** — Video adjustments, A-B loop, media info, and Windows SMTC
   media keys. Internationalization (Arabic + RTL): **complete** for 0.2.0.

## Platform notes

- **Windows:** The video surface is a `WS_CHILD` window below the WebView2 host.
  Webview transparency composites the native surface, and resize tracking has
  been verified. Avoid window-level transparency (see [Architecture](#architecture)).
  The surface uses the parent's client rectangle in physical pixels; remaining
  mixed-DPI multi-monitor edge cases are tracked in `docs/next-milestone-plan.md`
  (W6).
- **Linux:** mpv `wid` embedding requires X11 or XWayland. Under Wayland, run
  through XWayland (for example, with `GDK_BACKEND=x11`).
- **macOS:** NSView changes must happen on the main thread. Embedding and
  transparency are currently untested; the native surface is still a stub.

## License

BatPlayer is MIT-licensed; see [LICENSE](LICENSE). From Milestone 2 onward, it
dynamically links libmpv, which is LGPL or GPL depending on the build.
Installer license notices are planned as part of packaging.
