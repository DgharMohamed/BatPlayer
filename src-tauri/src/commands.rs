//! Tauri commands: the frontend's only entry point into the player.

use serde::Serialize;
use tauri::{Emitter, Manager, State};

use crate::history::{History, RecentEntry};
use crate::media_scan::{MediaResolve, expand_inputs};
use crate::platform::VideoSurface;
use crate::player::{ChapterEntry, Player, PlayerError, TrackEntry, TrackInfo};
use crate::playlist::{Playlist, PlaylistDoc};
use crate::settings::{Settings, SettingsDoc, SettingsPatch};

type PlayerResult = Result<(), String>;
type TrackResult = Result<TrackInfo, String>;
type ScreenshotResult = Result<String, String>;
type OffsetResult = Result<f64, String>;

/// Reserves space for the right-side playlist so it never covers the video.
#[tauri::command]
pub fn set_playlist_dock(
    width: f64,
    app: tauri::AppHandle,
    surface: State<'_, VideoSurface>,
) -> Result<(), String> {
    let surface = surface.inner().clone();
    app.run_on_main_thread(move || {
        if let Err(err) = surface.set_playlist_width(width) {
            eprintln!("failed to resize video for playlist dock: {err}");
        }
    })
    .map_err(|err| err.to_string())
}

/// Opens an absolute `http://`/`https://` URL in the user's default browser
/// via the OS shell. Used by the About dialog's external links. Anything
/// that is not an http(s) URL is refused so we never shell-execute local
/// paths or arbitrary schemes from the webview.
#[tauri::command]
pub fn open_external(url: String) -> Result<(), String> {
    let lower = url.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Err(format!("refusing to open non-http(s) url: {url}"));
    }

    // `explorer` hands the URL to the default browser without the
    // cmd.exe quoting pitfalls of `start`; no console window is spawned.
    #[cfg(target_os = "windows")]
    let spawned = std::process::Command::new("explorer").arg(&url).spawn();

    #[cfg(target_os = "macos")]
    let spawned = std::process::Command::new("open").arg(&url).spawn();

    #[cfg(target_os = "linux")]
    let spawned = std::process::Command::new("xdg-open").arg(&url).spawn();

    match spawned {
        Ok(_) => Ok(()),
        Err(err) => Err(format!("failed to open url: {err}")),
    }
}

/// Checks whether `yt-dlp` is available on `PATH` and returns its version
/// string when found. Used by the Open URL dialog and network error hints.
#[tauri::command]
pub fn check_ytdlp() -> Option<String> {
    let mut cmd = std::process::Command::new("yt-dlp");
    cmd.arg("--version")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!version.is_empty()).then_some(version)
}

/// Reads plain Unicode text directly from the OS clipboard without triggering
/// WebView2's browser clipboard permission prompt.
#[tauri::command]
pub fn read_clipboard_text() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::HGLOBAL;
        use windows::Win32::System::DataExchange::{
            CloseClipboard, GetClipboardData, OpenClipboard,
        };
        use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};

        const CF_UNICODETEXT: u32 = 13;
        unsafe {
            if OpenClipboard(None).is_err() {
                return None;
            }
            let result = (|| {
                let handle = GetClipboardData(CF_UNICODETEXT).ok()?;
                let ptr = GlobalLock(HGLOBAL(handle.0)) as *const u16;
                if ptr.is_null() {
                    return None;
                }
                let mut len = 0usize;
                while *ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                let text = String::from_utf16_lossy(slice);
                let _ = GlobalUnlock(HGLOBAL(handle.0));
                Some(text)
            })();
            let _ = CloseClipboard();
            result
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

/// Writes plain Unicode text directly to the OS clipboard without triggering
/// WebView2's browser clipboard permission prompt.
#[tauri::command]
pub fn write_clipboard_text(text: String) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::{GlobalFree, HANDLE};
        use windows::Win32::System::DataExchange::{
            CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
        };
        use windows::Win32::System::Memory::{
            GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock,
        };

        const CF_UNICODETEXT: u32 = 13;
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = wide.len() * std::mem::size_of::<u16>();

        unsafe {
            OpenClipboard(None).map_err(|err| err.to_string())?;
            let result = (|| {
                EmptyClipboard().map_err(|err| err.to_string())?;
                let mem = GlobalAlloc(GMEM_MOVEABLE, bytes).map_err(|err| err.to_string())?;
                let dst = GlobalLock(mem) as *mut u16;
                if dst.is_null() {
                    let _ = GlobalFree(Some(mem));
                    return Err("GlobalLock returned null".to_string());
                }
                std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
                let _ = GlobalUnlock(mem);
                if SetClipboardData(CF_UNICODETEXT, Some(HANDLE(mem.0))).is_err() {
                    let _ = GlobalFree(Some(mem));
                    return Err("SetClipboardData failed".to_string());
                }
                Ok(())
            })();
            let _ = CloseClipboard();
            result
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = text;
        Err("clipboard not implemented on this platform".to_string())
    }
}

/// Names of the frontend playlist scenes requested through
/// `BATPLAYER_AUTOTEST_SCENE` (comma-separated). Empty in normal runs,
/// which keeps the scene module in `src/autotest/scenes.ts` dormant.
#[tauri::command]
pub fn autotest_scene_names() -> Vec<String> {
    let raw = if cfg!(debug_assertions) {
        std::env::var("BATPLAYER_AUTOTEST_SCENE").unwrap_or_default()
    } else {
        String::new()
    };
    raw.split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(String::from)
        .collect()
}

/// Relays one scene assertion line to stderr as `autotest: scene: ...` for
/// `scripts/autotest.ps1` to parse. Release builds swallow it — this is the
/// debug harness's only write path (see `src/autotest/scenes.ts`).
#[tauri::command]
pub fn autotest_log(line: String) {
    if cfg!(debug_assertions) {
        eprintln!("autotest: scene: {line}");
    }
}

fn map(err: PlayerError) -> String {
    err.to_string()
}

/// Notifies the webview that the history list changed, so the File menu
/// re-renders. Failures only leave a stale menu until the next change.
fn notify_history_changed(app: &tauri::AppHandle) {
    if let Err(err) = app.emit("history-changed", ()) {
        eprintln!("failed to notify the history change: {err}");
    }
}

/// The stored resume point of the file about to play, returned by
/// `load_file`. The frontend seeks here once the file finishes loading.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct ResumeHint {
    pub position: f64,
    pub duration: f64,
}

/// Expands drag-dropped or dialog-picked inputs (files and folders) into a
/// flat, sorted media-file queue for the playlist. A pure scan: it touches
/// no player state and reports no errors — unreadable inputs are skipped
/// and truncation is flagged on [`MediaResolve::truncated`].
#[tauri::command]
pub fn resolve_media_paths(paths: Vec<String>) -> MediaResolve {
    expand_inputs(&paths)
}

#[tauri::command]
pub fn load_file(
    path: String,
    app: tauri::AppHandle,
    player: State<'_, Player>,
    history: State<'_, History>,
    settings: State<'_, Settings>,
) -> Result<ResumeHint, String> {
    // Read before any state changes: this is the progress of *previous*
    // sessions of `path`, not of the one starting now. With resume off
    // (playback.resumeEnabled) the file plays from the start; progress
    // keeps being recorded either way, so re-enabling picks up later.
    let (position, duration) = if settings.playback().resume_enabled {
        history.resume_point(&path)
    } else {
        (0.0, 0.0)
    };
    player.load_file(&path).map_err(map)?;
    // A successful load bumps the file to the top of "Open Recent" —
    // whoever triggered it (dialog, drag-and-drop, recent entry).
    history.record(&path);
    notify_history_changed(&app);
    Ok(ResumeHint { position, duration })
}

/// Periodic and per-navigation progress save for resume-on-reopen. Fire and
/// forget: a failed save costs at most a resume window, never an error.
#[tauri::command]
pub fn save_position(path: String, position: f64, duration: f64, history: State<'_, History>) {
    history.update_position(&path, position, duration);
}

/// The newest first list shown under File ▸ "Open Recent".
#[tauri::command]
pub fn recent_files(history: State<'_, History>) -> Vec<RecentEntry> {
    history.recent()
}

/// The full settings document, the boot pull the webview makes once. Audio
/// keeps its own cheaper path: `set_volume`/`set_mute` write player and
/// settings in one call.
#[tauri::command]
pub fn get_settings(settings: State<'_, Settings>) -> SettingsDoc {
    settings.document()
}

/// Applies a partial patch from the webview: only the sections present on
/// the wire replace their stored copy. Missing fields inside a present
/// section fail deserialization loudly in debug, so the store cannot
/// silently drop a field it forgot to fill.
#[tauri::command]
pub fn set_settings(patch: SettingsPatch, settings: State<'_, Settings>) {
    settings.patch(patch);
}

/// The persisted queue document, the boot pull the webview makes once. The
/// webview owns the mutations; this command is the read side only.
#[tauri::command]
pub fn get_playlist(playlist: State<'_, Playlist>) -> PlaylistDoc {
    playlist.document()
}

/// Replaces the stored queue with the webview's snapshot. The webview owns
/// the queue mutations and writes the whole document back after each one;
/// dedupe and the debounced disk write live in the `Playlist` state.
#[tauri::command]
pub fn save_playlist(doc: PlaylistDoc, playlist: State<'_, Playlist>) {
    playlist.replace(doc);
}

#[tauri::command]
pub fn clear_history(app: tauri::AppHandle, history: State<'_, History>) {
    history.clear();
    notify_history_changed(&app);
}

#[tauri::command]
pub fn play_pause(player: State<'_, Player>) -> PlayerResult {
    player.play_pause().map_err(map)
}

#[tauri::command]
pub fn set_paused(paused: bool, player: State<'_, Player>) -> PlayerResult {
    player.set_paused(paused).map_err(map)
}

#[tauri::command]
pub fn stop(player: State<'_, Player>) -> PlayerResult {
    player.stop().map_err(map)
}

#[tauri::command]
pub fn seek_to(seconds: f64, player: State<'_, Player>) -> PlayerResult {
    player.seek_to(seconds).map_err(map)
}

#[tauri::command]
pub fn seek_by(seconds: f64, player: State<'_, Player>) -> PlayerResult {
    player.seek_by(seconds).map_err(map)
}

#[tauri::command]
pub fn set_volume(
    volume: f64,
    player: State<'_, Player>,
    settings: State<'_, Settings>,
) -> PlayerResult {
    player.set_volume(volume).map_err(map)?;
    settings.set_audio(Some(volume), None);
    Ok(())
}

#[tauri::command]
pub fn set_mute(
    mute: bool,
    player: State<'_, Player>,
    settings: State<'_, Settings>,
) -> PlayerResult {
    player.set_mute(mute).map_err(map)?;
    settings.set_audio(None, Some(mute));
    Ok(())
}

#[tauri::command]
pub fn set_speed(
    speed: f64,
    player: State<'_, Player>,
    settings: State<'_, Settings>,
) -> PlayerResult {
    player.set_speed(speed).map_err(map)?;
    // The speed is a user choice: persist it so the next session starts
    // where this one left off (VLC saves it too).
    settings.set_playback_speed(speed);
    Ok(())
}

/// Applies a network-stream quality cap to the player and persists it, the
/// same write-through shape `set_speed` uses. Changing it cannot re-open a
/// running stream from here — the frontend does that, so the queue, loading
/// plate and resume point stay in charge of the reopen.
#[tauri::command]
pub fn set_stream_quality(
    quality: String,
    player: State<'_, Player>,
    settings: State<'_, Settings>,
) -> PlayerResult {
    player.set_stream_quality(&quality).map_err(map)?;
    settings.set_stream_quality(&quality);
    Ok(())
}

#[tauri::command]
pub fn cycle_audio(player: State<'_, Player>) -> TrackResult {
    player.cycle_audio().map_err(map)
}

#[tauri::command]
pub fn cycle_subtitle(player: State<'_, Player>) -> TrackResult {
    player.cycle_subtitle().map_err(map)
}

#[tauri::command]
pub fn add_subtitle_file(path: String, player: State<'_, Player>) -> PlayerResult {
    player.add_subtitle_file(&path).map_err(map)
}

/// The selectable audio and subtitle tracks of the loaded file, the pull
/// behind the Audio/Subtitle menu rows. Video tracks are deliberately not
/// produced (see `TrackEntry`). An empty list means the file carries none
/// of the kind.
#[tauri::command]
pub fn track_list(player: State<'_, Player>) -> Vec<TrackEntry> {
    player.track_list()
}

/// The chapters of the loaded file in file order; empty when it has none.
#[tauri::command]
pub fn chapter_list(player: State<'_, Player>) -> Vec<ChapterEntry> {
    player.chapter_list()
}

/// Selects an audio track by its mpv id, or `None` switches the audio off.
#[tauri::command]
pub fn set_audio_track(id: Option<u32>, player: State<'_, Player>) -> PlayerResult {
    player.select_audio(id).map_err(map)
}

/// Selects a subtitle track by its mpv id, or `None` switches subs off.
#[tauri::command]
pub fn set_subtitle_track(id: Option<u32>, player: State<'_, Player>) -> PlayerResult {
    player.select_subtitle(id).map_err(map)
}

/// Shifts subtitle timing by `delta` seconds, resolving with the new
/// offset so the OSD can name it.
#[tauri::command]
pub fn change_sub_delay(delta: f64, player: State<'_, Player>) -> OffsetResult {
    player.change_sub_delay(delta).map_err(map)
}

/// Shifts audio timing the same way, resolving with the new offset.
#[tauri::command]
pub fn change_audio_delay(delta: f64, player: State<'_, Player>) -> OffsetResult {
    player.change_audio_delay(delta).map_err(map)
}

/// Jumps to the chapter at its 0-based index (the pull order).
#[tauri::command]
pub fn jump_chapter(index: u32, player: State<'_, Player>) -> PlayerResult {
    player.jump_chapter(index).map_err(map)
}

/// `direction`: +1 steps one frame forward, -1 one frame backward.
#[tauri::command]
pub fn frame_step(direction: i32, player: State<'_, Player>) -> PlayerResult {
    player.frame_step(direction).map_err(map)
}

/// Applies an allowlisted mpv property (aspect ratio, rotation, picture
/// controls, subtitle styling, audio filters, or A–B loop bounds).
#[tauri::command]
pub fn set_mpv_option(name: String, value: String, player: State<'_, Player>) -> PlayerResult {
    player.set_mpv_option(&name, &value).map_err(map)
}

/// Reads a UTF-8 playlist file (`.m3u` / `.m3u8`) from disk.
#[tauri::command]
pub fn read_text_file(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|err| format!("failed to read file: {err}"))
}

/// Writes a UTF-8 playlist file (`.m3u`) to disk.
#[tauri::command]
pub fn write_text_file(path: String, content: String) -> Result<(), String> {
    std::fs::write(&path, content).map_err(|err| format!("failed to write file: {err}"))
}

/// Saves a screenshot to the configured folder (`paths.screenshots`) when
/// it exists, else to the user's Pictures folder (mpv's default naming
/// convention, Downloads fallback), and returns the written path.
#[tauri::command]
pub fn screenshot(
    app: tauri::AppHandle,
    player: State<'_, Player>,
    settings: State<'_, Settings>,
) -> ScreenshotResult {
    let folder = configured_screenshot_dir(&settings.paths().screenshots)
        .map(Ok)
        .unwrap_or_else(|| app.path().picture_dir())
        .or_else(|_| app.path().download_dir())
        .map_err(|_| map(PlayerError::NoScreenshotDir))?;
    player
        .screenshot(&folder)
        .map(|path| path.to_string_lossy().into_owned())
        .map_err(map)
}

/// The path override only applies when it names a real directory; an empty
/// or missing one falls back to the system folders above.
fn configured_screenshot_dir(configured: &str) -> Option<std::path::PathBuf> {
    if configured.trim().is_empty() {
        return None;
    }
    let path = std::path::PathBuf::from(configured);
    path.is_dir().then_some(path)
}
