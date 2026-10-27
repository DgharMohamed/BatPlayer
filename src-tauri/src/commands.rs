//! Tauri commands: the frontend's only entry point into the player.

use serde::Serialize;
use tauri::{Emitter, Manager, State};

use crate::history::{History, RecentEntry};
use crate::media_scan::{MediaResolve, expand_inputs};
use crate::platform::VideoSurface;
use crate::player::{Player, PlayerError, TrackInfo};
use crate::settings::{Settings, SettingsDoc, SettingsPatch};

type PlayerResult = Result<(), String>;
type TrackResult = Result<TrackInfo, String>;
type ScreenshotResult = Result<String, String>;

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
    if !(url.starts_with("http://") || url.starts_with("https://")) {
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

/// `direction`: +1 steps one frame forward, -1 one frame backward.
#[tauri::command]
pub fn frame_step(direction: i32, player: State<'_, Player>) -> PlayerResult {
    player.frame_step(direction).map_err(map)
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
