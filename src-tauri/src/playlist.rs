//! Persisted queue: the playlist panel's items, the playing position in
//! it, and the queue-wide loop/shuffle modes, so the queue survives a
//! restart (VLC parity: sessions keep the last playlist).
//!
//! Same shape as [`crate::settings`]: one small JSON document in the
//! app-data directory, flushed a short debounce after the last change —
//! a queue of five-thousand rows is per user action one snapshot write,
//! never one disk write per store. Same graceful degradation and
//! temp-swap write as [`crate::history`]: a missing or corrupt document
//! starts empty and IO failures are logged, never fatal.
//!
//! Policy decisions, on the record:
//! - Missing files stay in the queue instead of being pruned on read
//!   (unlike the recency list `history.rs` keeps): queue rows are user
//!   intent, and a playlist on a removable drive can come back. Playback
//!   still *skips* unplayable items with the "skipped" notice, so a
//!   missing row is discoverable at play time.
//! - The shuffled order (the pool) is NOT persisted; it is a derived,
//!   random order, rebuilt when shuffle is on. What matters across a
//!   restart is the queue, the mode, and where playback sat.
//! - Restoring rebuilds the panel without autoplay; the queue's restored
//!   highlight is exactly where playback left the list.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::storage::write_and_swap;

/// Queue cap, matching the folder scanner's cap (`media_scan`): a larger
/// queue cannot be built through any supported path, so a bigger document
/// means corruption, and the tail is dropped with a log.
const MAX_QUEUE: usize = 5000;

/// How long after the last change the document is rewritten.
const WRITE_DELAY: Duration = Duration::from_millis(400);

/// Loop modes, stored as lowercase strings and validated on read so a
/// hand-edited document degrades to "off" like settings values do.
const LOOP_MODES: [&str; 3] = ["off", "all", "one"];

/// The document the reader stores and the webview writes back whole.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PlaylistDoc {
    /// Queue items in play order, as absolute media paths.
    pub items: Vec<String>,
    /// Position of the playing item; `-1` when nothing in the queue plays
    /// (stopped, cleared, or freshly restored without autoplay).
    pub index: i32,
    /// "off" | "all" | "one".
    pub loop_mode: String,
    /// Whether shuffled play order is on (the shuffled order itself is
    /// never written; it is random by definition).
    pub shuffle_enabled: bool,
}

pub struct Playlist {
    inner: Arc<Inner>,
    thread: Option<std::thread::JoinHandle<()>>,
}

struct Inner {
    file: PathBuf,
    doc: Mutex<PlaylistDoc>,
    /// Flush deadline of a pending change; `None` when there is none. A
    /// separate mutex keeps the writers free of the write-side Condvar.
    schedule: Mutex<Schedule>,
    changed: Condvar,
}

#[derive(Default)]
struct Schedule {
    due: Option<Instant>,
    shutdown: bool,
}

impl Playlist {
    /// Loads the queue document under `data_dir`, creating the directory
    /// if needed, and starts the debounced writer thread. A missing or
    /// corrupt document starts from the defaults (an empty queue).
    pub fn open(data_dir: &Path) -> Self {
        if let Err(err) = fs::create_dir_all(data_dir) {
            eprintln!("failed to create the app-data directory: {err}");
        }
        let inner = Arc::new(Inner {
            file: data_dir.join("playlist.json"),
            doc: Mutex::new(Self::read(&data_dir.join("playlist.json"))),
            schedule: Mutex::new(Schedule::default()),
            changed: Condvar::new(),
        });
        // The thread only ever calls `flush(&inner)`; its handle keeps
        // shutdown orderly. A failed spawn is a non-fatal edge case — writes
        // fall back to inline flushes without the debounce.
        let writer_inner = Arc::clone(&inner);
        let thread = match std::thread::Builder::new()
            .name("playlist-writer".into())
            .spawn(move || writer(writer_inner))
        {
            Ok(thread) => Some(thread),
            Err(err) => {
                eprintln!("failed to start the playlist writer: {err}");
                None
            }
        };
        Self { inner, thread }
    }

    /// Reads the queue document. A document that parses keeps its four
    /// fields (`serde(default)` fills anything missing) and lands through
    /// [`sanitize`]; a missing file is a normal first run (no log), while
    /// a corrupt one is logged like the settings reader does.
    fn read(file: &Path) -> PlaylistDoc {
        let parsed = match fs::read_to_string(file) {
            Ok(body) => match serde_json::from_str::<PlaylistDoc>(&body) {
                Ok(doc) => Some(doc),
                Err(err) => {
                    eprintln!("failed to parse the persisted queue: {err}");
                    None
                }
            },
            // A missing file is a normal first run: nothing to log here.
            Err(_) => None,
        };
        sanitize(parsed.unwrap_or_default())
    }

    /// The whole document for the webview's boot pull.
    pub fn document(&self) -> PlaylistDoc {
        lock(&self.inner.doc).clone()
    }

    /// Replaces the stored document with the webview's snapshot (the UI
    /// owns the mutations; Rust only stores). A document identical to the
    /// stored one schedules no write, so the four store-subscription fires
    /// per user action cost one save, not four.
    pub fn replace(&self, input: PlaylistDoc) {
        let doc = sanitize(input);
        let mut stored = lock(&self.inner.doc);
        if *stored == doc {
            return;
        }
        *stored = doc;
        drop(stored);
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
}

impl Drop for Playlist {
    fn drop(&mut self) {
        {
            let mut schedule = lock(&self.inner.schedule);
            schedule.shutdown = true;
            self.inner.changed.notify_all();
        }
        if self.thread.is_none() {
            // Mirrors the writer's shutdown path, for the inline fallback.
            flush(&self.inner);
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
            // PlaylistDoc serialization cannot actually fail, but the Result
            // return keeps the writing path honest.
            eprintln!("failed to serialize the queue: {err}");
            return;
        }
    };
    drop(doc);
    let temp = inner.file.with_extension("json.tmp");
    write_and_swap("the queue", &temp, &inner.file, body);
}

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

/// Recovers from a poisoned lock like history and settings do: the queue
/// may briefly lag, but the player stays up.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Brings any stored or written-back document into representable shape: the
/// queue cap, an in-range index and a known loop mode. Paths are never
/// rewritten here — Windows, POSIX and network paths are all legal queue
/// entries.
fn sanitize(mut doc: PlaylistDoc) -> PlaylistDoc {
    if doc.items.len() > MAX_QUEUE {
        eprintln!("the persisted queue exceeded its cap; dropping the tail");
        doc.items.truncate(MAX_QUEUE);
    }
    // The playing position must sit inside the queue or at -1 (nothing
    // plays). A queue that shrank below a saved index parks at -1, which
    // is exactly how the drawer shows an idle queue.
    let count = doc.items.len() as i32;
    if doc.index < -1 || doc.index >= count {
        doc.index = -1;
    }
    if !LOOP_MODES.contains(&doc.loop_mode.as_str()) {
        doc.loop_mode = String::from("off");
    }
    doc
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "batplayer-playlist-test-{}-{}-{tag}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |dur| u64::try_from(dur.as_millis()).unwrap_or(0))
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Test-side file read: the parsed document, if the file is readable.
    fn read_doc_from(dir: &Path) -> Option<PlaylistDoc> {
        let body = fs::read_to_string(dir.join("playlist.json")).ok()?;
        serde_json::from_str(&body).ok()
    }

    /// Builder for the common shape: paths plus a play position.
    fn doc(items: &[&str], index: i32) -> PlaylistDoc {
        PlaylistDoc {
            items: items.iter().map(|item| item.to_string()).collect(),
            index,
            loop_mode: "off".to_string(),
            shuffle_enabled: false,
        }
    }

    #[test]
    fn a_missing_document_starts_empty() {
        let dir = scratch("missing");
        let playlist = Playlist::open(&dir);
        let stored = playlist.document();
        assert!(stored.items.is_empty());
        assert_eq!(stored.index, -1);
        assert_eq!(stored.loop_mode, "off");
        assert!(!stored.shuffle_enabled);
    }

    #[test]
    fn a_corrupt_document_starts_empty() {
        let dir = scratch("corrupt");
        fs::write(dir.join("playlist.json"), "{ not json").unwrap();
        let playlist = Playlist::open(&dir);
        let stored = playlist.document();
        assert!(stored.items.is_empty());
        assert_eq!(stored.index, -1);
        assert_eq!(stored.loop_mode, "off");
    }

    #[test]
    fn a_replacement_round_trips_after_the_debounce() {
        let dir = scratch("round-trip");
        {
            let playlist = Playlist::open(&dir);
            playlist.replace(PlaylistDoc {
                loop_mode: "all".to_string(),
                shuffle_enabled: true,
                ..doc(&["C:\\a.mkv", "C:\\b.mp3"], 1)
            });
            // Nothing is written yet: the debounce is pending.
            assert_eq!(read_doc_from(&dir), None);
        }
        // Drop flushed the pending change synchronously.
        let reopened = Playlist::open(&dir);
        let stored = reopened.document();
        assert_eq!(stored.items, vec!["C:\\a.mkv", "C:\\b.mp3"]);
        assert_eq!(stored.index, 1);
        assert_eq!(stored.loop_mode, "all");
        assert!(stored.shuffle_enabled);
    }

    /// A write-back identical to what is stored schedules no flush: the
    /// four store subscriptions per user action cost one save, not four.
    #[test]
    fn an_identical_replacement_writes_nothing() {
        let dir = scratch("no-op");
        {
            let playlist = Playlist::open(&dir);
            playlist.replace(PlaylistDoc::default());
        }
        assert!(!dir.join("playlist.json").exists());
    }

    #[test]
    fn replace_normalizes_the_webviews_document() {
        let dir = scratch("replace-normalize");
        {
            let playlist = Playlist::open(&dir);
            playlist.replace(PlaylistDoc {
                items: vec!["C:\\a.mkv".to_string()],
                index: 5,
                loop_mode: "sometimes".to_string(),
                shuffle_enabled: false,
            });
        }
        let reopened = Playlist::open(&dir);
        let stored = reopened.document();
        assert_eq!(stored.items, vec!["C:\\a.mkv"]);
        // One item, so index 5 is out of range: nothing plays…
        assert_eq!(stored.index, -1);
        // …and an unknown loop mode reads as off.
        assert_eq!(stored.loop_mode, "off");
    }

    /// A saved index deeper than a shrunken queue parks at -1 instead of
    /// addressing an item that no longer exists.
    #[test]
    fn an_index_beyond_the_queue_parks_at_minus_one() {
        let dir = scratch("index-clamp");
        fs::write(
            dir.join("playlist.json"),
            r#"{"items": ["C:\\a.mkv", "C:\\b.mp3"], "index": 7}"#,
        )
        .unwrap();
        let playlist = Playlist::open(&dir);
        let stored = playlist.document();
        assert_eq!(stored.items.len(), 2);
        assert_eq!(stored.index, -1);
    }

    /// The cap matches the folder scanner's; entries beyond it — and an
    /// index parked in the dropped tail — are gone after the restore.
    #[test]
    fn an_oversized_queue_loses_its_tail() {
        let dir = scratch("oversized");
        let mut saved = PlaylistDoc {
            loop_mode: "all".to_string(),
            index: (MAX_QUEUE + 3) as i32,
            ..PlaylistDoc::default()
        };
        for number in 0..(MAX_QUEUE + 20) {
            saved.items.push(format!("C:\\{number}.mp3"));
        }
        fs::write(
            dir.join("playlist.json"),
            serde_json::to_string(&saved).unwrap(),
        )
        .unwrap();
        let playlist = Playlist::open(&dir);
        let stored = playlist.document();
        assert_eq!(stored.items.len(), MAX_QUEUE);
        // The saved index sat beyond the cap: nothing plays after restore.
        assert_eq!(stored.index, -1);
        // The rest of the document still survives the clipping.
        assert_eq!(stored.loop_mode, "all");
    }

    /// A hand-edited loop mode degrades to "off"; the rest of the document
    /// keeps its fields.
    #[test]
    fn an_unknown_loop_mode_degrades_to_off() {
        let dir = scratch("loop-mode");
        fs::write(
            dir.join("playlist.json"),
            r#"{"items": [], "index": -1, "loopMode": "twice", "shuffleEnabled": true}"#,
        )
        .unwrap();
        let playlist = Playlist::open(&dir);
        let stored = playlist.document();
        assert_eq!(stored.loop_mode, "off");
        assert!(stored.shuffle_enabled);
    }
}
