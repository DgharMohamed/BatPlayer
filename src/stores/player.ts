/**
 * Frontend playback state, mirrored from the Rust `Player` through the
 * `player-event` channel.
 *
 * Property changes that turn *unavailable* (e.g. `duration` after a `stop`)
 * never reach the frontend — the Rust side drops them — so this store resets
 * aggregate state itself on `startFile` / idle transitions.
 */
import { get, writable } from "svelte/store";

import { t } from "../i18n";
import {
  chapterList,
  checkYtdlp,
  onPlayerEvent,
  seekTo,
  setPaused,
  trackList,
  type ChapterEntry,
  type PlayerEvent,
  type TrackEntry,
} from "../api/player";

/** Nothing is loaded; the idle mark shows and media controls lock. */
export const idle = writable(true);
/** A file is loaded (not necessarily decoding yet). */
export const mediaLoaded = writable(false);
/** mpv's `pause` property: true when playback is momentarily stopped. */
export const paused = writable(true);
export const currentTime = writable(0);
export const duration = writable(0);
/** Buffered/cached playback position (seconds) reported by mpv. */
export const bufferedTime = writable(0);
/** mpv's `volume` property: percent of its maximum (100 by default). */
export const volume = writable(100);
export const muted = writable(false);
export const speed = writable(1);
export const seekable = writable(false);
export const displayTitle = writable("");
/** Absolute path of the file the engine owns, null when nothing is loaded.
 * The resume saver writes back to this file (unknown after a `stop` otherwise). */
export const currentPath = writable<string | null>(null);
/** Playback is parked at the end of the file (`keep-open`). */
export const eofReached = writable(false);
/** True between `start-file` and `file-loaded`. */
export const loading = writable(false);
/** Basename of the file being opened, shown on the loading plate. */
export const loadingName = writable("");

/**
 * Track-menu state, pulled on demand (never polled): the Audio/Subtitle
 * menus read these instead of walking mpv directly. Empty while no file
 * is loaded.
 */
export const audioTracks = writable<TrackEntry[]>([]);
export const subtitleTracks = writable<TrackEntry[]>([]);
export const chapters = writable<ChapterEntry[]>([]);

/**
 * Re-reads tracks and chapters from the engine. Track lists can also
 * mutate under the UI (an external subtitle attached, a track turned off
 * by the file itself), so every refresh trigger lands here instead of
 * trusting mirrors — the pull is the single source of truth.
 */
export async function refreshTracks(): Promise<void> {
  try {
    const list = await trackList();
    audioTracks.set(list.filter((entry) => entry.kind === "audio"));
    subtitleTracks.set(list.filter((entry) => entry.kind === "sub"));
    chapters.set(await chapterList());
  } catch (error) {
    // Without a live session (or while idle) the menus simply stay empty;
    // the next trigger retries.
    console.error("could not read the track list", error);
  }
}

/** Menu state belongs to no file between loads. */
function clearTracksAndChapters(): void {
  audioTracks.set([]);
  subtitleTracks.set([]);
  chapters.set([]);
}

/** Popup notice pinned to the bottom of the stage, or `null` when hidden. */
export const notice = writable<{ kind: "error" | "info"; text: string } | null>(null);

/**
 * Resume slot: exactly one playback position may be waiting for its file to
 * finish loading (opens are serialized through `openMediaPath`, so a FIFO
 * would only carry a stale entry after a failed load).
 *
 * The slot belongs to the *opener*: it is set right before the load and taken
 * by the next `fileLoaded`. It deliberately survives `endFile` and
 * `idle-active`, because replacing a running file emits those for the file
 * being replaced — which at that point is already the one the slot was queued
 * for (that wipe was why a stream reopen started over).
 */
let pendingResume: { path: string; position: number; keepPaused: boolean } | null = null;

/**
 * Queues a resume position to seek to once the file has loaded. `keepPaused`
 * replays a paused session's state: the reopen behind a stream quality change
 * continues the interrupted session instead of starting a fresh play.
 */
export function queueResume(path: string, position: number, keepPaused = false): void {
  pendingResume = { path, position, keepPaused };
  if (position > 0) {
    // Armed here, not on fileLoaded: the replaced stream reports its own 0
    // before the load even starts.
    holdClockUntil(position);
  }
}

/** Cancels any pending `seekable` wait from an earlier resume attempt. */
let cancelPendingSeekWait: (() => void) | null = null;

function clearPendingSeekWait(): void {
  if (cancelPendingSeekWait !== null) {
    const cancel = cancelPendingSeekWait;
    cancelPendingSeekWait = null;
    cancel();
  }
}

/** Drops a resume that never got its file (the opener owns the slot). */
export function clearResume(): void {
  pendingResume = null;
  clearPendingSeekWait();
  releaseClockHold();
}

/**
 * Position a resume is heading to while the clock is held there. The engine
 * reports its own 0 for the stream being replaced (before the seek lands, and
 * not at all while paused), so the bar would otherwise flash back to the start
 * of a reopen.
 */
let resumeHold: number | null = null;
let resumeHoldTimer: ReturnType<typeof setTimeout> | undefined;

/** Holds the clock at `position` until the engine reports it (or 6s pass). */
function holdClockUntil(position: number): void {
  resumeHold = position;
  if (resumeHoldTimer !== undefined) {
    clearTimeout(resumeHoldTimer);
  }
  // Bounded: a resume that never lands must not freeze the clock.
  resumeHoldTimer = setTimeout(() => {
    resumeHold = null;
  }, 6000);
}

/** Releases the clock hold (the resume is over, one way or the other). */
function releaseClockHold(): void {
  resumeHold = null;
  if (resumeHoldTimer !== undefined) {
    clearTimeout(resumeHoldTimer);
    resumeHoldTimer = undefined;
  }
}

/** Subscribers to end-of-file: the playlist advances from here. */
const endFileListeners = new Set<(error: string | null) => void>();

/** Registers a listener for the `end-file` boundary; returns the unlisten. */
export function onEndFile(listener: (error: string | null) => void): () => void {
  endFileListeners.add(listener);
  return () => endFileListeners.delete(listener);
}

/** Applies the queued resume position, waiting for seekability if needed. */
function applyResume(position: number): void {
  clearPendingSeekWait();
  const perform = async (): Promise<void> => {
    try {
      await seekTo(position);
    } catch (error) {
      // The file plays unresumed rather than failing the open.
      releaseClockHold();
      showNotice(String(error), "error");
    }
  };
  if (get(seekable)) {
    void perform();
    return;
  }
  // Streams report `seekable` around file-loaded; try briefly, then start
  // from the beginning like an unresumable web stream would.
  let giveUp: ReturnType<typeof setTimeout> | undefined;
  const unsubscribe = seekable.subscribe((value) => {
    if (!value) return;
    clearPendingSeekWait();
    void perform();
  });
  giveUp = setTimeout(() => {
    clearPendingSeekWait();
    // Unresumable stream: let the real position (from the start) show again.
    releaseClockHold();
  }, 3000);
  cancelPendingSeekWait = () => {
    if (giveUp !== undefined) {
      clearTimeout(giveUp);
      giveUp = undefined;
    }
    unsubscribe();
  };
}

/** True for `http(s)://` links whose final segment names no file (a "page"). */
function isPageStyleUrl(path: string): boolean {
  if (!/^https?:\/\//i.test(path)) {
    return false;
  }
  const tail = (path.split(/[?#]/)[0] ?? "").split("/").filter(Boolean).pop() ?? "";
  return !tail.includes(".");
}

/** Cached `yt-dlp` availability probe (undefined = not checked yet). */
let ytdlpAvailable: boolean | undefined;

async function ensureYtdlpChecked(): Promise<boolean> {
  if (ytdlpAvailable === undefined) {
    try {
      ytdlpAvailable = (await checkYtdlp()) !== null;
    } catch {
      ytdlpAvailable = false;
    }
  }
  return ytdlpAvailable;
}

/**
 * Extends a load failure with the actionable cause for page-style network
 * links only when `yt-dlp` is not found on `PATH`.
 */
async function failureNotice(error: string): Promise<string> {
  const path = get(currentPath);
  if (path !== null && isPageStyleUrl(path)) {
    const hasYtdlp = await ensureYtdlpChecked();
    if (!hasYtdlp) {
      return `${error} — ${t("notices.networkHint")}`;
    }
  }
  return error;
}

/** Applies a single `player-event` payload to the stores. */
export function handlePlayerEvent(event: PlayerEvent): void {
  if (event.type === "property") {
    const value = event.value;
    switch (event.name) {
      case "time-pos": {
        const position = Number(value);
        if (resumeHold !== null) {
          // Everything reported before the queued file's own `fileLoaded`
          // belongs to the stream being replaced (its 0 included); afterwards
          // the hold lasts until the engine reaches the seek target.
          if (pendingResume !== null || position < resumeHold - 0.5) {
            break;
          }
          releaseClockHold();
        }
        currentTime.set(position);
        break;
      }
      case "duration":
        duration.set(Number(value));
        break;
      case "demuxer-cache-time":
        bufferedTime.set(Number(value));
        break;
      case "pause":
        paused.set(Boolean(value));
        break;
      case "volume":
        volume.set(Number(value));
        break;
      case "mute":
        muted.set(Boolean(value));
        break;
      case "speed":
        speed.set(Number(value));
        break;
      case "eof-reached":
        eofReached.set(Boolean(value));
        break;
      case "seekable":
        seekable.set(Boolean(value));
        break;
      case "idle-active":
        // mpv parked without a file: back to the idle mark.
        if (Boolean(value)) {
          idle.set(true);
          mediaLoaded.set(false);
          loading.set(false);
          paused.set(true);
          eofReached.set(false);
          currentTime.set(0);
          duration.set(0);
          bufferedTime.set(0);
          seekable.set(false);
          displayTitle.set("");
          currentPath.set(null);
          releaseClockHold();
          clearTracksAndChapters();
        } else {
          idle.set(false);
        }
        break;
      case "media-title":
        displayTitle.set(String(value));
        break;
    }
    return;
  }

  if (event.type === "startFile") {
    loading.set(true);
    mediaLoaded.set(false);
    // A queued resume belongs to the file that is starting: refresh it to where
    // the picture actually got (a network stream keeps playing while the new
    // URL resolves) and hold the clock there instead of zeroing it. With no
    // resume queued the file really does start at zero.
    if (pendingResume !== null) {
      if (pendingResume.path === get(currentPath)) {
        pendingResume.position = Math.max(pendingResume.position, get(currentTime));
      }
      holdClockUntil(pendingResume.position);
    } else {
      currentTime.set(0);
      duration.set(0);
      bufferedTime.set(0);
    }
    eofReached.set(false);
    // The new file's menus start empty; fileLoaded fills them.
    clearTracksAndChapters();
    return;
  }

  if (event.type === "fileLoaded") {
    loading.set(false);
    mediaLoaded.set(true);
    idle.set(false);
    // The queued resume is consumed here: this event is the file it was
    // queued for (the slot has no other consumer).
    const resume = pendingResume;
    pendingResume = null;
    // A freshly opened file always auto-plays; mpv emits no `pause` change
    // when it was already false, so sync the mirror here too. A reopen that
    // must stay paused knows better: `pause` survived the load.
    paused.set(resume?.keepPaused ?? false);
    // The event carries the engine's real audio state: a persisted mute or
    // volume is applied in Rust before the webview binds, so no property
    // event ever reaches these stores and the controls would disagree.
    muted.set(event.audioMuted);
    volume.set(event.audioVolume);
    notice.set(null);
    if (event.audioTracks.total === 0) {
      showNotice(t("notices.noAudioTrack"), "info");
    }
    // Track/chapter menus are a pull, not an observed property: read once
    // per file, then again after everything that can change the list.
    void refreshTracks();
    if (resume !== null) {
      if (resume.keepPaused) {
        // Written, not toggled: a toggle would flip the wrong way whenever the
        // load itself cleared the engine's pause state.
        void setPaused(true).catch((error: unknown) => showNotice(String(error), "error"));
      }
      // The bar goes to the resume point now: a paused seek emits no new
      // `time-pos`, so waiting for one would leave the clock at the start.
      currentTime.set(resume.position);
      holdClockUntil(resume.position);
      applyResume(resume.position);
    }
    return;
  }

  // endFile: with `keep-open`, a clean end of file only surfaces here. Note
  // that replacing a running file emits this for the *outgoing* one, so the
  // resume slot is left alone (see `pendingResume`).
  loading.set(false);
  const { error } = event;
  if (error) {
    void failureNotice(error).then((message) => showNotice(message, "error"));
  }
  for (const listener of [...endFileListeners]) {
    listener(error);
  }
}

/** Subscribes the stores to the `player-event` channel. Returns unlisten. */
export function bindPlayerEvents(): Promise<() => void> {
  return onPlayerEvent(handlePlayerEvent);
}

// Give diagnostic messages enough time to read, especially when a file starts
// playing immediately after it loads.
const NOTICE_ERROR_MS = 15000;
const NOTICE_INFO_MS = 8000;

let noticeTimer: ReturnType<typeof setTimeout> | undefined;

/** Shows a transient notice; errors stay a little longer so they read well. */
export function showNotice(text: string, kind: "error" | "info" = "info"): void {
  notice.set({ kind, text });
  if (noticeTimer) {
    clearTimeout(noticeTimer);
  }
  noticeTimer = setTimeout(
    () => notice.set(null),
    kind === "error" ? NOTICE_ERROR_MS : NOTICE_INFO_MS,
  );
}
