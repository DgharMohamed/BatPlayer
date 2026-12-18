//! mpv playback engine.
//!
//! All libmpv access lives behind [`Player`]: the Tauri command layer talks
//! only to this struct, and the UI only sees the emitted
//! [`PlayerEvent`]s. libmpv's client API is thread-safe, so commands call
//! into the shared [`Mpv`] handle directly while a dedicated thread pumps
//! `mpv_wait_event` and forwards property changes to the webview.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

use libmpv2::events::{Event, PropertyData};
use libmpv2::{Format, Mpv, MpvInitializer, mpv_end_file_reason};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::settings::AudioState;

/// Maximum rate for `time-pos` updates pushed to the frontend (30 fps).
const TIME_POS_MIN_INTERVAL: Duration = Duration::from_millis(33);

#[derive(Debug, thiserror::Error)]
pub enum PlayerError {
    #[error("mpv error: {0}")]
    Mpv(#[from] libmpv2::Error),

    #[error("failed to start the mpv event loop: {0}")]
    EventLoop(String),

    #[error("no suitable screenshot folder was found")]
    NoScreenshotDir,
}

/// Event pushed to the frontend on the `player-event` channel.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PlayerEvent {
    /// An observed property changed. `value` is a number, boolean or string.
    Property {
        name: String,
        value: serde_json::Value,
    },
    /// A new file started loading.
    StartFile,
    /// The file finished loading, including audio-track information.
    FileLoaded {
        #[serde(rename = "audioTracks")]
        audio_tracks: TrackInfo,
        #[serde(rename = "audioVolume")]
        audio_volume: f64,
        #[serde(rename = "audioMuted")]
        audio_muted: bool,
    },
    /// Playback of the current file ended; `error` is set when it failed.
    EndFile { error: Option<String> },
}

/// Where a track cycle landed: the 1-based position of the now-current track
/// among the tracks of that type, and how many of that type the file has.
/// `current` is 0 when the type is switched off (or the file has none).
#[derive(Clone, Copy, Debug, Serialize)]
pub struct TrackInfo {
    pub current: u32,
    pub total: u32,
}

/// One selectable track of the loaded file, pulled by the track menus.
/// Video tracks are deliberately not produced: the player always renders
/// them and there is no sane reason to switch them off per-track.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TrackEntry {
    /// mpv's 1-based track id, the value `set_track` writes back.
    pub id: u32,
    /// "audio" or "sub" (mpv's track type).
    pub kind: String,
    pub title: Option<String>,
    pub language: Option<String>,
    pub codec: Option<String>,
    /// Attached externally ("Add subtitle file…" or `sub-auto`), so the
    /// menu can mark where the row came from.
    pub external: bool,
    pub default: bool,
    /// Currently playing track of its type; exactly one per kind (or none
    /// when the type is switched off).
    pub selected: bool,
}

/// One chapter of the loaded file, in file order with its start time.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ChapterEntry {
    pub title: Option<String>,
    /// Seconds from the start of the file.
    pub time: f64,
}

pub struct Player {
    mpv: Arc<Mpv>,
    shutdown: Arc<AtomicBool>,
    event_thread: Option<std::thread::JoinHandle<()>>,
}

impl Player {
    /// Creates the mpv instance rendering into the native `wid` surface and
    /// starts the event-loop thread. `audio` applies the persisted volume
    /// and mute before the first event reaches the frontend, `speed` restores
    /// the saved playback speed the same way, and `sub_auto` seeds mpv's
    /// `sub-auto` from the persisted `playback.autoLoadSubtitles` setting.
    pub fn new(
        wid: i64,
        app: AppHandle,
        audio: AudioState,
        speed: f64,
        sub_auto: bool,
        stream_quality: &str,
    ) -> Result<Self, PlayerError> {
        let mpv = Mpv::with_initializer(|init: MpvInitializer| {
            configure(init, wid, sub_auto, stream_quality)?;
            Ok(())
        })?;

        let mpv = Arc::new(mpv);

        // Only set what differs from mpv's defaults; a no-op set fires a
        // property event for nothing, which would wake the frontend during
        // startup for no visible change.
        let default_audio = AudioState::default();
        if audio.volume != default_audio.volume
            && let Err(err) = mpv.set_property("volume", audio.volume)
        {
            eprintln!("failed to restore the saved volume: {err}");
        }
        if audio.mute
            && let Err(err) = mpv.set_property("mute", audio.mute)
        {
            eprintln!("failed to restore the saved mute state: {err}");
        }
        // Speed is not file-local in mpv, so one set here persists across
        // every file this instance plays until the user changes it.
        let default_speed = 1.0;
        if speed != default_speed
            && let Err(err) = mpv.set_property("speed", speed)
        {
            eprintln!("failed to restore the saved speed: {err}");
        }

        // Observed properties → frontend. ids are stable per property.
        for (id, (name, format)) in (1u64..).zip([
            ("time-pos", Format::Double),
            ("duration", Format::Double),
            ("demuxer-cache-time", Format::Double),
            ("pause", Format::Flag),
            ("volume", Format::Double),
            ("mute", Format::Flag),
            ("speed", Format::Double),
            ("eof-reached", Format::Flag),
            ("seekable", Format::Flag),
            ("idle-active", Format::Flag),
            ("media-title", Format::String),
        ]) {
            mpv.observe_property(name, format, id)?;
        }

        let shutdown = Arc::new(AtomicBool::new(false));
        let thread_shutdown = Arc::clone(&shutdown);
        let thread_mpv = Arc::clone(&mpv);
        let event_thread = std::thread::Builder::new()
            .name("mpv-events".into())
            .spawn(move || event_loop(thread_mpv, thread_shutdown, app))
            .map_err(|err| PlayerError::EventLoop(err.to_string()))?;

        Ok(Self {
            mpv,
            shutdown,
            event_thread: Some(event_thread),
        })
    }

    pub fn load_file(&self, path: &str) -> Result<(), PlayerError> {
        self.mpv.command("loadfile", &[path])?;
        // A freshly opened file always auto-plays. `pause` is sticky in mpv
        // (keep-open leaves it set at end of file), so clear it explicitly;
        // when it was already false no change event fires, hence the matching
        // `paused` sync on `fileLoaded` in the frontend.
        self.mpv.set_property("pause", false)?;
        Ok(())
    }

    pub fn stop(&self) -> Result<(), PlayerError> {
        self.mpv.command("stop", &[])?;
        Ok(())
    }

    pub fn play_pause(&self) -> Result<(), PlayerError> {
        let paused: bool = self.mpv.get_property("pause")?;
        self.mpv.set_property("pause", !paused)?;
        Ok(())
    }

    /// Writes the pause state instead of toggling it. A reopen that has to
    /// come back paused needs this: `play_pause` flips whichever way the
    /// engine happens to be, and `load_file` clears the sticky pause.
    pub fn set_paused(&self, paused: bool) -> Result<(), PlayerError> {
        self.mpv.set_property("pause", paused)?;
        Ok(())
    }

    pub fn seek_to(&self, seconds: f64) -> Result<(), PlayerError> {
        if !seconds.is_finite() {
            return Ok(());
        }
        self.mpv
            .command("seek", &[&seconds.max(0.0).to_string(), "absolute"])?;
        Ok(())
    }

    pub fn seek_by(&self, seconds: f64) -> Result<(), PlayerError> {
        if !seconds.is_finite() {
            return Ok(());
        }
        self.mpv.command("seek", &[&seconds.to_string()])?;
        Ok(())
    }

    pub fn set_volume(&self, volume: f64) -> Result<(), PlayerError> {
        self.mpv.set_property("volume", volume)?;
        Ok(())
    }

    pub fn set_mute(&self, mute: bool) -> Result<(), PlayerError> {
        self.mpv.set_property("mute", mute)?;
        Ok(())
    }

    pub fn set_speed(&self, speed: f64) -> Result<(), PlayerError> {
        self.mpv.set_property("speed", speed)?;
        Ok(())
    }

    /// Applies a stream-quality preset to mpv. The option is read when a
    /// stream starts loading, so an already-open link keeps the quality it
    /// was opened with until the frontend reopens it (the Video menu does
    /// exactly that). `set` is used instead of `set_property` so the value
    /// travels as the plain string mpv expects.
    pub fn set_stream_quality(&self, quality: &str) -> Result<(), PlayerError> {
        self.mpv
            .command("set", &["ytdl-format", stream_quality_format(quality)])?;
        self.mpv
            .command("set", &["hls-bitrate", hls_bitrate_option(quality)])?;
        Ok(())
    }

    /// Cycles the audio track; the result says where it landed.
    pub fn cycle_audio(&self) -> Result<TrackInfo, PlayerError> {
        self.mpv.command("cycle", &["audio"])?;
        Ok(track_info(&self.mpv, "aid", "audio"))
    }

    /// Cycles the subtitle track; the result says where it landed.
    pub fn cycle_subtitle(&self) -> Result<TrackInfo, PlayerError> {
        self.mpv.command("cycle", &["sub"])?;
        Ok(track_info(&self.mpv, "sid", "sub"))
    }

    pub fn add_subtitle_file(&self, path: &str) -> Result<(), PlayerError> {
        self.mpv.command("sub-add", &[path, "select"])?;
        Ok(())
    }

    /// Reads the selectable audio and subtitle tracks of the loaded file,
    /// in mpv's track order. An empty list means the file carries none of
    /// the kind (the menus show only their explicit "Off" row then).
    pub fn track_list(&self) -> Vec<TrackEntry> {
        let count = self
            .mpv
            .get_property::<i64>("track-list/count")
            .unwrap_or(0);
        let mut entries = Vec::new();
        for index in 0..count {
            let base = format!("track-list/{index}");
            let Ok(kind) = self.mpv.get_property::<String>(&format!("{base}/type")) else {
                // A half-readable slot (list mutated mid-walk) is skipped;
                // the next pull reports the settled state.
                continue;
            };
            if kind != "audio" && kind != "sub" {
                continue;
            }
            let Ok(id) = self.mpv.get_property::<i64>(&format!("{base}/id")) else {
                continue;
            };
            entries.push(TrackEntry {
                id: id.clamp(0, u32::MAX as i64) as u32,
                kind,
                title: self
                    .mpv
                    .get_property::<String>(&format!("{base}/title"))
                    .ok(),
                language: self
                    .mpv
                    .get_property::<String>(&format!("{base}/lang"))
                    .ok(),
                codec: self
                    .mpv
                    .get_property::<String>(&format!("{base}/codec"))
                    .ok(),
                external: self
                    .mpv
                    .get_property::<bool>(&format!("{base}/external"))
                    .unwrap_or(false),
                default: self
                    .mpv
                    .get_property::<bool>(&format!("{base}/default"))
                    .unwrap_or(false),
                selected: self
                    .mpv
                    .get_property::<bool>(&format!("{base}/selected"))
                    .unwrap_or(false),
            });
        }
        entries
    }

    /// Reads the chapters of the loaded file in file order; empty when the
    /// file has no chapter list.
    pub fn chapter_list(&self) -> Vec<ChapterEntry> {
        let count = self
            .mpv
            .get_property::<i64>("chapter-list/count")
            .unwrap_or(0);
        let mut chapters = Vec::new();
        for index in 0..count {
            let base = format!("chapter-list/{index}");
            chapters.push(ChapterEntry {
                title: self
                    .mpv
                    .get_property::<String>(&format!("{base}/title"))
                    .ok(),
                time: self
                    .mpv
                    .get_property::<f64>(&format!("{base}/time"))
                    .unwrap_or(0.0),
            });
        }
        chapters
    }

    /// Selects an audio track by id, or switches the whole type off (`None`
    /// maps to mpv's `aid no`). The menus re-pull the list afterwards, so
    /// the `selected` flags stay the single source of truth.
    pub fn select_audio(&self, id: Option<u32>) -> Result<(), PlayerError> {
        let value = match id {
            Some(id) => id.to_string(),
            None => "no".to_string(),
        };
        self.mpv.command("set", &["aid", &value])?;
        Ok(())
    }

    /// Selects a subtitle track by id, or switches the type off (`None`
    /// maps to mpv's `sid no`).
    pub fn select_subtitle(&self, id: Option<u32>) -> Result<(), PlayerError> {
        let value = match id {
            Some(id) => id.to_string(),
            None => "no".to_string(),
        };
        self.mpv.command("set", &["sid", &value])?;
        Ok(())
    }

    /// Shifts subtitle timing by `delta` seconds (positive: subs show
    /// later) and reports the engine's resulting offset for the OSD.
    pub fn change_sub_delay(&self, delta: f64) -> Result<f64, PlayerError> {
        self.mpv
            .command("add", &["sub-delay", &format!("{delta:+}")])?;
        Ok(self.mpv.get_property::<f64>("sub-delay").unwrap_or(0.0))
    }

    /// Shifts audio timing the same way (positive: audio arrives later,
    /// i.e. it is pushed ahead of the subtitles).
    pub fn change_audio_delay(&self, delta: f64) -> Result<f64, PlayerError> {
        self.mpv
            .command("add", &["audio-delay", &format!("{delta:+}")])?;
        Ok(self.mpv.get_property::<f64>("audio-delay").unwrap_or(0.0))
    }

    /// Jumps to the chapter at `index` (0-based, matching the pull order).
    /// mpv clamps out-of-range values itself.
    pub fn jump_chapter(&self, index: u32) -> Result<(), PlayerError> {
        self.mpv.command("set", &["chapter", &index.to_string()])?;
        Ok(())
    }

    /// `direction` is +1 for forward, -1 for backward.
    pub fn frame_step(&self, direction: i32) -> Result<(), PlayerError> {
        let cmd = if direction >= 0 {
            "frame-step"
        } else {
            "frame-back-step"
        };
        self.mpv.command(cmd, &[])?;
        Ok(())
    }

    /// Sets any string-typed mpv property from an allowlisted UI control
    /// (video/audio/subtitle adjustments and A–B loop points).
    pub fn set_mpv_option(&self, name: &str, value: &str) -> Result<(), PlayerError> {
        const ALLOWED: &[&str] = &[
            "video-aspect-override",
            "video-rotate",
            "brightness",
            "contrast",
            "saturation",
            "gamma",
            "sub-scale",
            "sub-pos",
            "sub-color",
            "sub-back-color",
            "af",
            "ab-loop-a",
            "ab-loop-b",
        ];
        if !ALLOWED.contains(&name) {
            return Err(PlayerError::EventLoop(format!(
                "unsupported player option: {name}"
            )));
        }
        self.mpv.command("set", &[name, value])?;
        Ok(())
    }

    pub fn screenshot(&self, folder: &std::path::Path) -> Result<std::path::PathBuf, PlayerError> {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or_default();
        let path = folder.join(format!("batplayer-{stamp}.png"));
        self.dump_screenshot(&path)?;
        Ok(path)
    }

    /// Saves a snapshot of the currently decoded frame to an exact path.
    ///
    /// `screenshot-to-file` writes the *video frame*, not the window
    /// composite, so it also serves the end-to-end checks in
    /// `scripts/autotest.ps1` and the `autotest` module.
    pub(crate) fn dump_screenshot(&self, path: &std::path::Path) -> Result<(), PlayerError> {
        let path_str = path.to_string_lossy().into_owned();
        self.mpv.command("screenshot-to-file", &[&path_str])?;
        Ok(())
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if let Some(thread) = self.event_thread.take() {
            let _ = thread.join();
        }
    }
}

/// Reads the position of the current audio/subtitle track. `selector` is
/// mpv's `aid`/`sid`; anything that is not a positive number ("no", "auto")
/// counts as switched off.
fn track_info(mpv: &Mpv, selector: &str, kind: &str) -> TrackInfo {
    let current = match mpv.get_property::<String>(selector) {
        Ok(text) => text.parse::<i64>().unwrap_or(0),
        Err(_) => mpv.get_property::<i64>(selector).unwrap_or(0),
    };
    let count = mpv.get_property::<i64>("track-list/count").unwrap_or(0);
    let mut total = 0u32;
    let mut position = 0u32;
    for index in 0..count {
        let entry = format!("track-list/{index}");
        let matches_kind = mpv
            .get_property::<String>(&format!("{entry}/type"))
            .is_ok_and(|value| value == kind);
        if !matches_kind {
            continue;
        }
        total += 1;
        if current > 0
            && mpv
                .get_property::<i64>(&format!("{entry}/id"))
                .is_ok_and(|id| id == current)
        {
            position = total;
        }
    }
    TrackInfo {
        current: position,
        total,
    }
}

/// The `sub-auto` value behind `playback.autoLoadSubtitles`: on loads the
/// fuzzier same-directory match, off loads nothing on its own.
fn sub_auto_option(enabled: bool) -> &'static str {
    if enabled { "fuzzy" } else { "no" }
}

/// mpv's own default `ytdl-format`, the string its ytdl hook hands to
/// `yt-dlp` when nothing overrides it (observed on the bundled library).
/// "auto" restores exactly this, so the menu's default row is mpv's
/// behavior rather than a second-best imitation of it.
const YTDL_FORMAT_DEFAULT: &str = "bestvideo*+bestaudio/bestvideo+bestaudio/best";

/// Maps a stored `playback.streamQuality` id to the `ytdl-format` mpv
/// passes to `yt-dlp` for page links (YouTube and the like). Every preset
/// keeps an audio track attached and falls back to a combined stream, so a
/// capped choice can never end up video-only. Direct HTTP(S)/HLS links
/// pick their own variant — see `hls_bitrate_option` for what applies
/// there. Unknown ids read as "auto", the same way the settings store
/// normalizes them.
pub fn stream_quality_format(quality: &str) -> &'static str {
    match quality {
        "1080" => "bestvideo*[height<=1080]+bestaudio/best[height<=1080]/bestvideo+bestaudio/best",
        "720" => "bestvideo*[height<=720]+bestaudio/best[height<=720]/bestvideo+bestaudio/best",
        "480" => "bestvideo*[height<=480]+bestaudio/best[height<=480]/bestvideo+bestaudio/best",
        // Data saver: the smallest streams the site offers.
        "lowest" => "worstvideo*+worstaudio/worst",
        _ => YTDL_FORMAT_DEFAULT,
    }
}

/// The HLS counterpart, for direct `*.m3u8` links: mpv takes `"min"`, `"max"`,
/// or a target bitrate cap in bits/sec.
fn hls_bitrate_option(quality: &str) -> &'static str {
    match quality {
        "1080" => "6000000",
        "720" => "3000000",
        "480" => "1500000",
        "lowest" => "min",
        _ => "max",
    }
}

fn configure(
    init: MpvInitializer,
    wid: i64,
    sub_auto: bool,
    stream_quality: &str,
) -> Result<(), libmpv2::Error> {
    // Render into the native video surface; the transparent webview above it
    // carries the HTML controls.
    init.set_option("wid", wid)?;
    // Stay alive without a file; pause at end-of-file instead of unloading.
    init.set_option("idle", true)?;
    init.set_option("keep-open", true)?;
    // BatPlayer ships its own UI: no mpv OSD/controller or default keys.
    init.set_option("osc", false)?;
    init.set_option("input-default-bindings", false)?;
    init.set_option("input-vo-keyboard", false)?;
    // Hardware decoding with the safest API selection.
    init.set_option("hwdec", "auto-safe")?;
    // External subtitle auto-load is an explicit choice, never mpv's
    // default: `autoLoadSubtitles` on loads the fuzzier same-directory
    // match, off loads nothing on its own (attached files always stay
    // available via the Subtitle menu).
    init.set_option("sub-auto", sub_auto_option(sub_auto).to_string())?;
    // Network-stream quality: the persisted cap is applied before the first
    // load, so an "Open URL…" right after startup already honors it.
    init.set_option(
        "ytdl-format",
        stream_quality_format(stream_quality).to_string(),
    )?;
    init.set_option(
        "hls-bitrate",
        hls_bitrate_option(stream_quality).to_string(),
    )?;
    // Generous read-ahead cache for smoother HTTP/HLS/yt-dlp playback.
    init.set_option("cache", true)?;
    init.set_option("demuxer-max-bytes", "150MiB".to_string())?;
    init.set_option("demuxer-readahead-secs", 30i64)?;
    init.set_option("ytdl-raw-options", "ignore-errors=".to_string())?;
    // Optional end-to-end diagnostics hook (scripts/autotest.ps1).
    if let Ok(log_file) = std::env::var("BATPLAYER_MPV_LOG")
        && !log_file.is_empty()
    {
        init.set_option("msg-level", "all=v".to_string())?;
        init.set_option("log-file", log_file)?;
    }
    Ok(())
}

fn event_loop(mpv: Arc<Mpv>, shutdown: Arc<AtomicBool>, app: AppHandle) {
    let mut last_time_pos = Instant::now()
        .checked_sub(TIME_POS_MIN_INTERVAL)
        .unwrap_or_else(Instant::now);
    let mut last_error: Option<String> = None;

    while !shutdown.load(Ordering::Relaxed) {
        // The timeout doubles as the shutdown check interval.
        let Some(event) = mpv.wait_event(0.5) else {
            continue;
        };
        let payload = match event {
            Ok(Event::LogMessage { text, .. }) => {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    last_error = Some(trimmed.to_string());
                }
                continue;
            }
            Ok(Event::PropertyChange { name, change, .. }) => {
                let value = match change {
                    PropertyData::Double(v) => serde_json::Value::from(v),
                    PropertyData::Int64(v) => serde_json::Value::from(v),
                    PropertyData::Flag(v) => serde_json::Value::from(v),
                    PropertyData::Str(v) | PropertyData::OsdStr(v) => serde_json::Value::from(v),
                };
                // time-pos and demuxer-cache-time arrive frequently; throttle
                // the event traffic to the frontend.
                if name == "time-pos" || name == "demuxer-cache-time" {
                    let now = Instant::now();
                    if name == "time-pos" {
                        if now.duration_since(last_time_pos) < TIME_POS_MIN_INTERVAL {
                            continue;
                        }
                        last_time_pos = now;
                    }
                }
                PlayerEvent::Property {
                    name: name.to_string(),
                    value,
                }
            }
            Ok(Event::StartFile) => {
                last_error = None;
                PlayerEvent::StartFile
            }
            Ok(Event::FileLoaded) => PlayerEvent::FileLoaded {
                audio_tracks: track_info(&mpv, "aid", "audio"),
                audio_volume: mpv.get_property("volume").unwrap_or(100.0),
                audio_muted: mpv.get_property("mute").unwrap_or(false),
            },
            Ok(Event::EndFile(reason)) => {
                let error = if reason == mpv_end_file_reason::Error {
                    Some(
                        last_error
                            .take()
                            .unwrap_or_else(|| "the file could not be played".to_string()),
                    )
                } else {
                    last_error = None;
                    None
                };
                PlayerEvent::EndFile { error }
            }
            Ok(_) => continue,
            Err(_) => continue,
        };
        if let Err(err) = app.emit("player-event", &payload) {
            eprintln!("failed to emit a player event: {err}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_events_serialize_with_camel_case_tags() {
        let json = serde_json::to_string(&PlayerEvent::Property {
            name: "pause".into(),
            value: serde_json::Value::from(true),
        })
        .expect("serialization is plain JSON");
        assert_eq!(json, r#"{"type":"property","name":"pause","value":true}"#);
    }

    #[test]
    fn stream_quality_presets_map_to_ytdl_formats() {
        // Unknown ids and "auto" are mpv's own default, not a guess.
        assert_eq!(stream_quality_format("auto"), YTDL_FORMAT_DEFAULT);
        assert_eq!(stream_quality_format("1080p-ultra"), YTDL_FORMAT_DEFAULT);
        for (quality, cap) in [("1080", 1080), ("720", 720), ("480", 480)] {
            let format = stream_quality_format(quality);
            assert!(format.contains(&format!("[height<={cap}]")));
            // A capped choice still brings audio and a combined fallback.
            assert!(format.contains("+bestaudio"));
            assert!(format.ends_with("/bestvideo+bestaudio/best"));
        }
        assert_eq!(
            stream_quality_format("lowest"),
            "worstvideo*+worstaudio/worst"
        );
        // HLS bitrate caps align with each quality preset.
        assert_eq!(hls_bitrate_option("lowest"), "min");
        assert_eq!(hls_bitrate_option("auto"), "max");
        assert_eq!(hls_bitrate_option("1080"), "6000000");
        assert_eq!(hls_bitrate_option("720"), "3000000");
        assert_eq!(hls_bitrate_option("480"), "1500000");
    }

    #[test]
    fn track_info_serializes_plain_fields() {
        let json = serde_json::to_string(&TrackInfo {
            current: 2,
            total: 3,
        })
        .expect("serialization is plain JSON");
        assert_eq!(json, r#"{"current":2,"total":3}"#);
    }

    #[test]
    fn track_entries_serialize_the_menu_fields() {
        let json = serde_json::to_string(&TrackEntry {
            id: 2,
            kind: "sub".into(),
            title: Some("Eng subs".into()),
            language: Some("en".into()),
            codec: Some("subrip".into()),
            external: true,
            default: false,
            selected: true,
        })
        .expect("serialization is plain JSON");
        assert_eq!(
            json,
            r#"{"id":2,"kind":"sub","title":"Eng subs","language":"en","codec":"subrip","external":true,"default":false,"selected":true}"#
        );
    }

    /// The nullability the menus rely on: untouched metadata reads as null
    /// rather than an empty string, so a later "use language, else codec"
    /// chain can distinguish the two.
    #[test]
    fn track_entries_keep_absent_metadata_null() {
        let json = serde_json::to_string(&TrackEntry {
            id: 4,
            kind: "audio".into(),
            title: None,
            language: None,
            codec: None,
            external: false,
            default: true,
            selected: false,
        })
        .expect("serialization is plain JSON");
        assert_eq!(
            json,
            r#"{"id":4,"kind":"audio","title":null,"language":null,"codec":null,"external":false,"default":true,"selected":false}"#
        );
    }

    #[test]
    fn chapter_entries_serialize_time_and_title() {
        let json = serde_json::to_string(&ChapterEntry {
            title: None,
            time: 91.5,
        })
        .expect("serialization is plain JSON");
        assert_eq!(json, r#"{"title":null,"time":91.5}"#);
    }

    /// The startup mapping of `playback.autoLoadSubtitles`: on keeps the
    /// fuzzier same-directory match, off loads nothing on its own.
    #[test]
    fn sub_auto_setting_maps_fuzzy_or_off() {
        assert_eq!(sub_auto_option(true), "fuzzy");
        assert_eq!(sub_auto_option(false), "no");
    }
}
