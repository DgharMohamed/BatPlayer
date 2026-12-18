//! Persisted user settings: the audio pair (volume, mute), playback
//! defaults (speed, resume), UI choices (locale, theme) and paths
//! (screenshots), so a session restarts with the choices the user left
//! behind (VLC parity: `volume-save`).
//!
//! One small JSON document in the app-data directory, flushed a short
//! debounce after the last change so dragging a slider never hits the disk
//! hundreds of times through the update thread. Same graceful degradation
//! and temp-swap write as [`crate::history`]: a missing or corrupt document
//! falls back to defaults and IO failures are logged, never fatal.
//!
//! Documents older than 0.2.0 wrote `{ "volume": …, "mute": … }` flat; the
//! reader folds that pair into the new `audio` section on load (the same
//! migration pattern `history.rs` uses for resume fields).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::storage::write_and_swap;

/// How long after the last change the document is rewritten.
const WRITE_DELAY: Duration = Duration::from_millis(400);

/// Volume bounds match mpv's configured range (the frontend clamps to
/// these too); anything outside a saved document falls back to 100 %.
const VOLUME_MAX: f64 = 130.0;
/// Speed bounds match the UI clamp (`src/utils/actions.ts`).
const SPEED_MIN: f64 = 0.25;
const SPEED_MAX: f64 = 4.0;
/// Locales and themes the binary knows; anything else reads as the first
/// entry. Grows with the dictionaries they point at.
const LOCALES: [&str; 2] = ["en", "ar"];
const THEMES: [&str; 2] = ["dark", "light"];
/// Network-stream quality caps offered by the Video menu; anything else
/// reads as "auto" (mpv's own best-quality choice). Grows with the rows in
/// `src/utils/actions.ts`'s `STREAM_QUALITIES`.
const QUALITIES: [&str; 5] = ["auto", "1080", "720", "480", "lowest"];

/// Volume/mute snapshot applied to every fresh mpv instance.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AudioState {
    pub volume: f64,
    pub mute: bool,
}

impl Default for AudioState {
    fn default() -> Self {
        Self {
            volume: 100.0,
            mute: false,
        }
    }
}

/// Playback-wide defaults. `resume_enabled` gates the reopen-time seek to
/// the stored position (recording progress continues either way, so
/// re-enabling later finds the old positions usable). `auto_load_subtitles`
/// seeds mpv's `sub-auto` once at startup (see `player::sub_auto_option`),
/// and `stream_quality` one of [`QUALITIES`], seeding mpv's `ytdl-format`
/// (see `player::stream_quality_format`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PlaybackState {
    pub speed: f64,
    pub resume_enabled: bool,
    pub auto_load_subtitles: bool,
    pub stream_quality: String,
}

impl Default for PlaybackState {
    fn default() -> Self {
        Self {
            speed: 1.0,
            resume_enabled: true,
            auto_load_subtitles: true,
            stream_quality: "auto".to_string(),
        }
    }
}

/// Interface choices. `locale` is one of [`LOCALES`], `theme` one of
/// [`THEMES`]; the store keeps them as normalized strings so a corrupt
/// entry degrades to the default instead of failing the whole document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UxState {
    pub locale: String,
    pub theme: String,
}

impl Default for UxState {
    fn default() -> Self {
        Self {
            locale: "en".to_string(),
            theme: "dark".to_string(),
        }
    }
}

/// Where screenshots land; empty means mpv's default (the Pictures folder,
/// falling back to Downloads).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PathsState {
    pub screenshots: String,
}

/// The whole document the reader stores and the webview edits by section.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingsDoc {
    pub audio: AudioState,
    pub playback: PlaybackState,
    pub ux: UxState,
    pub paths: PathsState,
}

/// A partial update from the webview: only the sections present on the
/// wire replace their stored copy. Audio stays driven by the
/// `set_volume`/`set_mute` commands, which write through with the player.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct SettingsPatch {
    pub audio: Option<AudioState>,
    pub playback: Option<PlaybackState>,
    pub ux: Option<UxState>,
    pub paths: Option<PathsState>,
}

pub struct Settings {
    inner: Arc<Inner>,
    thread: Option<std::thread::JoinHandle<()>>,
}

struct Inner {
    file: PathBuf,
    doc: Mutex<SettingsDoc>,
    /// Flush deadline of a pending change; `None` when there is none. A
    /// separate mutex keeps the setters free of the write-side Condvar.
    schedule: Mutex<Schedule>,
    changed: Condvar,
}

#[derive(Default)]
struct Schedule {
    due: Option<Instant>,
    shutdown: bool,
}

impl Settings {
    /// Loads the settings document under `data_dir`, creating the directory
    /// if needed, and starts the debounced writer thread. A missing or
    /// corrupt document starts from the defaults.
    pub fn open(data_dir: &Path) -> Self {
        if let Err(err) = fs::create_dir_all(data_dir) {
            eprintln!("failed to create the app-data directory: {err}");
        }
        let inner = Arc::new(Inner {
            file: data_dir.join("settings.json"),
            doc: Mutex::new(Self::read(&data_dir.join("settings.json"))),
            schedule: Mutex::new(Schedule::default()),
            changed: Condvar::new(),
        });
        // The thread only ever calls `flush(&inner)`; its handle keeps
        // shutdown orderly. A failed spawn is a non-fatal edge case — writes
        // fall back to inline flushes without the debounce.
        let writer_inner = Arc::clone(&inner);
        let thread = match std::thread::Builder::new()
            .name("settings-writer".into())
            .spawn(move || writer(writer_inner))
        {
            Ok(thread) => Some(thread),
            Err(err) => {
                eprintln!("failed to start the settings writer: {err}");
                None
            }
        };
        Self { inner, thread }
    }

    /// Reads the document. A document that parses as JSON keeps every
    /// section it defines (per-section `serde(default)`), and the flat
    /// volume/mute pair of a pre-0.2.0 document migrates into `audio`.
    fn read(file: &Path) -> SettingsDoc {
        let body = match fs::read_to_string(file) {
            Ok(body) => body,
            Err(_) => return SettingsDoc::default(),
        };
        let value = match serde_json::from_str::<serde_json::Value>(&body) {
            Ok(value) => value,
            Err(err) => {
                eprintln!("failed to parse the settings: {err}");
                return SettingsDoc::default();
            }
        };
        let mut doc = match serde_json::from_value::<SettingsDoc>(value.clone()) {
            Ok(doc) => doc,
            Err(err) => {
                eprintln!("the settings document is malformed: {err}");
                return SettingsDoc::default();
            }
        };
        if value.get("audio").is_none() {
            // Legacy pair: fold the flat fields into the audio section.
            if let Some(volume) = value.get("volume").and_then(|v| v.as_f64()) {
                doc.audio.volume = volume;
            }
            if let Some(mute) = value.get("mute").and_then(|m| m.as_bool()) {
                doc.audio.mute = mute;
            }
        }
        sanitize(&mut doc);
        doc
    }

    /// The whole document for the webview's boot pull.
    pub fn document(&self) -> SettingsDoc {
        lock(&self.inner.doc).clone()
    }

    /// The playback defaults, read before the first file loads.
    pub fn playback(&self) -> PlaybackState {
        lock(&self.inner.doc).playback.clone()
    }

    /// The path overrides.
    pub fn paths(&self) -> PathsState {
        lock(&self.inner.doc).paths.clone()
    }

    /// Applies a partial patch: present sections replace their stored copy.
    /// A section that equals the stored one schedules no write, so repeated
    /// webview patches never touch the disk for nothing.
    pub fn patch(&self, patch: SettingsPatch) {
        let mut doc = lock(&self.inner.doc);
        let mut changed = false;
        if let Some(mut audio) = patch.audio {
            audio.volume = sanitize_volume(audio.volume);
            if audio != doc.audio {
                doc.audio = audio;
                changed = true;
            }
        }
        if let Some(mut playback) = patch.playback {
            playback.speed = sanitize_speed(playback.speed);
            normalize_quality(&mut playback.stream_quality);
            if playback != doc.playback {
                doc.playback = playback;
                changed = true;
            }
        }
        if let Some(mut ux) = patch.ux {
            normalize_ux(&mut ux);
            if ux != doc.ux {
                doc.ux = ux;
                changed = true;
            }
        }
        if let Some(paths) = patch.paths
            && paths != doc.paths
        {
            doc.paths = paths;
            changed = true;
        }
        drop(doc);
        if changed {
            self.schedule_flush();
        }
    }

    /// Updates either half of the audio state and schedules a flush. `None`
    /// leaves a value untouched, so each command sends only what it knows.
    pub fn set_audio(&self, volume: Option<f64>, mute: Option<bool>) {
        let volume = volume.map(sanitize_volume);
        let mut doc = lock(&self.inner.doc);
        let changed = volume.is_some_and(|v| v != doc.audio.volume)
            || mute.is_some_and(|m| m != doc.audio.mute);
        if let Some(volume) = volume {
            doc.audio.volume = volume;
        }
        if let Some(mute) = mute {
            doc.audio.mute = mute;
        }
        drop(doc);
        if changed {
            self.schedule_flush();
        }
    }

    /// Persists the playback speed the `set_speed` command just applied.
    pub fn set_playback_speed(&self, speed: f64) {
        let speed = sanitize_speed(speed);
        let mut doc = lock(&self.inner.doc);
        if doc.playback.speed == speed {
            return;
        }
        doc.playback.speed = speed;
        drop(doc);
        self.schedule_flush();
    }

    /// Persists the network-stream quality the `set_stream_quality` command
    /// just applied to mpv. An unknown id is stored as the default instead
    /// of a value the next session could not use.
    pub fn set_stream_quality(&self, quality: &str) {
        let mut quality = quality.to_string();
        normalize_quality(&mut quality);
        let mut doc = lock(&self.inner.doc);
        if doc.playback.stream_quality == quality {
            return;
        }
        doc.playback.stream_quality = quality;
        drop(doc);
        self.schedule_flush();
    }

    /// Schedules the debounced write; the inline fallback for a writer
    /// thread that failed to spawn keeps every change durable.
    fn schedule_flush(&self) {
        if self.thread.is_none() {
            // No writer thread (failed spawn): keep saving, just every time.
            flush(&self.inner);
            return;
        }
        let mut schedule = lock(&self.inner.schedule);
        schedule.due = Some(Instant::now() + WRITE_DELAY);
        self.inner.changed.notify_all();
    }

    /// Rewrites the document now (used on drop): last changes are not lost
    /// to a pending debounce at exit.
    fn flush_now(&self) {
        // Mirrors the writer's shutdown path, for the inline fallback.
        flush(&self.inner);
    }
}

impl Drop for Settings {
    fn drop(&mut self) {
        {
            let mut schedule = lock(&self.inner.schedule);
            schedule.shutdown = true;
            self.inner.changed.notify_all();
        }
        if self.thread.is_none() {
            self.flush_now();
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Wakes when a change is scheduled, waits out the debounce (fresh changes
/// push the deadline) and rewrites the document. One pending flush at a
/// time; failures collapse to logging, the next change retries.
fn writer(inner: Arc<Inner>) {
    let mut schedule = lock(&inner.schedule);
    loop {
        if schedule.shutdown {
            // Save a change queued within the last debounce window.
            if schedule.due.take().is_some() {
                flush(&inner);
            }
            return;
        }
        match schedule.due {
            None => {
                schedule = wait_inner(&inner, schedule);
            }
            Some(due) => {
                let now = Instant::now();
                if now >= due {
                    schedule.due = None;
                    drop(schedule);
                    flush(&inner);
                    schedule = lock(&inner.schedule);
                } else {
                    schedule = wait_deadline(&inner, schedule, due - now);
                }
            }
        }
    }
}

fn flush(inner: &Inner) {
    let doc = lock(&inner.doc);
    let body = match serde_json::to_string_pretty(&*doc) {
        Ok(body) => body,
        Err(err) => {
            // SettingsDoc serialization cannot actually fail, but the Result
            // return keeps the writing path honest.
            eprintln!("failed to serialize the settings: {err}");
            return;
        }
    };
    drop(doc);
    let temp = inner.file.with_extension("json.tmp");
    write_and_swap("the settings", &temp, &inner.file, body);
}

/// Recovers from a poisoned lock like history does: the settings may
/// briefly lag, but the player stays up.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Waits for the next change; recovers from a poisoned lock like history.
fn wait_inner<'a>(
    inner: &'a Inner,
    schedule: MutexGuard<'a, Schedule>,
) -> MutexGuard<'a, Schedule> {
    inner
        .changed
        .wait(schedule)
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn wait_deadline<'a>(
    inner: &'a Inner,
    schedule: MutexGuard<'a, Schedule>,
    timeout: Duration,
) -> MutexGuard<'a, Schedule> {
    match inner.changed.wait_timeout(schedule, timeout) {
        Ok((guard, _)) => guard,
        Err(poisoned) => poisoned.into_inner().0,
    }
}

/// Clamps a stored or patched volume into mpv's configured range; anything
/// wild reads as the default.
fn sanitize_volume(volume: f64) -> f64 {
    if volume.is_finite() && (0.0..=VOLUME_MAX).contains(&volume) {
        volume
    } else {
        AudioState::default().volume
    }
}

/// Clamps a stored or patched speed into the UI's range; anything wild
/// reads as the default.
fn sanitize_speed(speed: f64) -> f64 {
    if speed.is_finite() && (SPEED_MIN..=SPEED_MAX).contains(&speed) {
        speed
    } else {
        1.0
    }
}

/// Normalizes the stream-quality id, the same way `normalize_ux` guards
/// locale and theme: an unknown value degrades to "auto".
fn normalize_quality(quality: &mut String) {
    if !QUALITIES.contains(&quality.as_str()) {
        *quality = PlaybackState::default().stream_quality;
    }
}

/// Normalizes locale/theme to known values, so hand-edited documents and
/// future renames degrade to a working choice instead of a broken UI.
fn normalize_ux(ux: &mut UxState) {
    if !LOCALES.contains(&ux.locale.as_str()) {
        ux.locale = UxState::default().locale;
    }
    if !THEMES.contains(&ux.theme.as_str()) {
        ux.theme = UxState::default().theme;
    }
}

/// Applies the numeric sanity rules to a doc read from disk. Patches go
/// through the same functions at their section.
fn sanitize(doc: &mut SettingsDoc) {
    doc.audio.volume = sanitize_volume(doc.audio.volume);
    doc.playback.speed = sanitize_speed(doc.playback.speed);
    normalize_quality(&mut doc.playback.stream_quality);
    normalize_ux(&mut doc.ux);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "batplayer-settings-test-{}-{}-{tag}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |dur| u64::try_from(dur.as_millis()).unwrap_or(0))
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Test-side file read: the parsed audio volume, if the document is
    /// readable (nested shape as written by this module).
    fn read_volume_from(dir: &Path) -> Option<f64> {
        let body = fs::read_to_string(dir.join("settings.json")).ok()?;
        let parsed: SettingsDoc = serde_json::from_str(&body).ok()?;
        Some(parsed.audio.volume)
    }

    #[test]
    fn a_missing_document_starts_from_defaults() {
        let dir = scratch("defaults");
        let settings = Settings::open(&dir);
        assert_eq!(settings.document().audio, AudioState::default());
        assert_eq!(settings.document().playback, PlaybackState::default());
    }

    #[test]
    fn a_corrupt_document_starts_from_defaults() {
        let dir = scratch("corrupt");
        fs::write(dir.join("settings.json"), "{ not json").unwrap();
        let settings = Settings::open(&dir);
        assert_eq!(settings.document().audio, AudioState::default());
    }

    #[test]
    fn flushes_changes_after_the_debounce() {
        let dir = scratch("debounce");
        {
            let settings = Settings::open(&dir);
            settings.set_audio(Some(72.0), None);
            // Not written yet: the debounce is pending.
            assert_eq!(read_volume_from(&dir), None);
        }
        // Drop flushed the pending change synchronously.
        assert_eq!(read_volume_from(&dir).as_ref(), Some(&72.0));

        let reopened = Settings::open(&dir);
        assert_eq!(reopened.document().audio.volume, 72.0);
    }

    #[test]
    fn dropping_without_changes_writes_no_document() {
        let dir = scratch("noop");
        {
            let settings = Settings::open(&dir);
            // Same values as the defaults: nothing to save.
            settings.set_audio(Some(100.0), None);
            settings.set_audio(None, Some(false));
        }
        assert!(!dir.join("settings.json").exists());
    }

    /// The pair written by 0.1.1 sits flat at the top level; it migrates
    /// into the audio section while everything else stays at defaults.
    #[test]
    fn a_legacy_flat_document_migrates() {
        let dir = scratch("legacy");
        fs::write(
            dir.join("settings.json"),
            r#"{"volume": 80.0, "mute": true}"#,
        )
        .unwrap();
        let settings = Settings::open(&dir);
        let audio = settings.document().audio;
        assert_eq!(audio.volume, 80.0);
        assert!(audio.mute);
        assert_eq!(settings.document().playback, PlaybackState::default());
        assert_eq!(settings.document().ux, UxState::default());
    }

    /// Each section parses independently: a partial document keeps what it
    /// declares and defaults the rest.
    #[test]
    fn a_partial_document_keeps_its_sections() {
        let dir = scratch("partial");
        fs::write(
            dir.join("settings.json"),
            r#"{"ux": {"theme": "light", "locale": "ar"}}"#,
        )
        .unwrap();
        let settings = Settings::open(&dir);
        assert_eq!(settings.document().audio, AudioState::default());
        assert_eq!(settings.document().ux.theme, "light");
        assert_eq!(settings.document().ux.locale, "ar");
    }

    #[test]
    fn out_of_range_values_renormalize() {
        let dir = scratch("out-of-range");
        fs::write(
            dir.join("settings.json"),
            r#"{"audio": {"volume": 999.0}, "playback": {"speed": 12.0, "resumeEnabled": false}, "ux": {"locale": "xx", "theme": "blue"}}"#,
        )
        .unwrap();
        let settings = Settings::open(&dir);
        assert_eq!(
            settings.document().audio.volume,
            AudioState::default().volume
        );
        assert!(!settings.document().playback.resume_enabled);
        assert_eq!(settings.document().playback.speed, 1.0);
        assert_eq!(settings.document().ux.locale, "en");
        assert_eq!(settings.document().ux.theme, "dark");
    }

    #[test]
    fn playback_speed_persists() {
        let dir = scratch("speed");
        {
            let settings = Settings::open(&dir);
            settings.set_playback_speed(1.5);
        }
        let reopened = Settings::open(&dir);
        assert_eq!(reopened.document().playback.speed, 1.5);
    }

    #[test]
    fn stream_quality_persists_and_normalizes() {
        let dir = scratch("quality");
        {
            let settings = Settings::open(&dir);
            assert_eq!(settings.document().playback.stream_quality, "auto");
            settings.set_stream_quality("720");
            assert_eq!(settings.document().playback.stream_quality, "720");
            // An id this build does not know must not survive into the file.
            settings.set_stream_quality("1080p-ultra");
            assert_eq!(settings.document().playback.stream_quality, "auto");
            settings.set_stream_quality("480");
        }
        let reopened = Settings::open(&dir);
        assert_eq!(reopened.document().playback.stream_quality, "480");
    }

    #[test]
    fn patch_replaces_whole_sections() {
        let dir = scratch("patch");
        {
            let settings = Settings::open(&dir);
            settings.patch(SettingsPatch {
                ux: Some(UxState {
                    locale: "en".to_string(),
                    theme: "light".to_string(),
                }),
                ..SettingsPatch::default()
            });
        }
        let reopened = Settings::open(&dir);
        assert_eq!(reopened.document().ux.theme, "light");
        assert_eq!(reopened.document().playback, PlaybackState::default());
    }

    /// A patch carrying the stored values must not schedule a write.
    #[test]
    fn an_identical_patch_writes_nothing() {
        let dir = scratch("patch-noop");
        {
            let settings = Settings::open(&dir);
            settings.patch(SettingsPatch {
                audio: Some(AudioState::default()),
                ..SettingsPatch::default()
            });
        }
        assert!(!dir.join("settings.json").exists());
    }

    #[test]
    fn the_document_round_trips_every_section() {
        let dir = scratch("document");
        {
            let settings = Settings::open(&dir);
            settings.set_audio(Some(55.0), None);
            settings.set_playback_speed(2.0);
            settings.patch(SettingsPatch {
                paths: Some(PathsState {
                    screenshots: "D:\\shots".to_string(),
                }),
                ..SettingsPatch::default()
            });
        }
        let reopened = Settings::open(&dir);
        let doc = reopened.document();
        assert_eq!(doc.audio.volume, 55.0);
        assert_eq!(doc.playback.speed, 2.0);
        assert_eq!(doc.paths.screenshots, "D:\\shots");
    }
}
