/**
 * Player actions shared by menus, control bar and keyboard shortcuts.
 *
 * Every action forwards mpv failures to the on-screen notice instead of
 * swallowing them, so bad commands never disappear silently.
 */
import {
  applyStreamQuality,
  changeAudioDelay,
  changeSubDelay,
  cycleAudio,
  cycleSubtitle,
  frameStep,
  jumpChapter,
  playPause,
  screenshot,
  seekBy,
  seekTo,
  setAudioTrack,
  setMute,
  setSpeed,
  setSubtitleTrack,
  setVolume,
  stop,
  type TrackEntry,
} from "../api/player";
import { get } from "svelte/store";
import { t } from "../i18n";
import {
  audioTracks,
  chapters,
  currentPath,
  currentTime,
  duration,
  eofReached,
  idle,
  muted,
  paused,
  refreshTracks,
  showNotice,
  speed,
  subtitleTracks,
  volume,
} from "../stores/player";
import { settings } from "../stores/settings";
import {
  advance,
  loopMode,
  playAt,
  playlistItems,
  playlistOpen,
  setShuffle,
  shuffleEnabled,
  type LoopMode,
} from "../stores/playlist";
import { showOsd } from "../stores/osd";
import { isNetworkUrl, reopenStream, saveCurrentProgress } from "./media";

const VOLUME_MAX = 130;
const SPEED_MIN = 0.25;
const SPEED_MAX = 4;

/* Clamps shared by all volume/speed entry points. */
export function clampVolume(value: number): number {
  return Math.min(VOLUME_MAX, Math.max(0, Math.round(value)));
}

export function clampSpeed(value: number): number {
  return Math.min(SPEED_MAX, Math.max(SPEED_MIN, Math.round(value * 100) / 100));
}

/** Runs a command, surfacing failures through the bottom-bar notice. */
export async function report(action: () => Promise<unknown>): Promise<void> {
  try {
    await action();
  } catch (error) {
    showNotice(String(error));
  }
}

/**
 * Restarts a file parked at the end (`keep-open` pauses at EOF, so a plain
 * unpause would not replay): seek home first, then resume.
 */
function replayFromStart(): Promise<void> {
  return report(async () => {
    await seekTo(0);
    if (get(paused)) {
      await playPause();
    }
  });
}

export function togglePlayPause(): Promise<void> {
  if (get(eofReached)) {
    return replayFromStart();
  }
  // Chrome-free fullscreen hides the paused state, so echo the intended one
  // on the OSD — optimistic, like the volume and mute shortcuts.
  const willPause = !get(paused);
  showOsd(willPause ? { kind: "paused" } : { kind: "playing" });
  return report(playPause);
}

export const stopPlayback = async (): Promise<void> => {
  // Stop counts as an interrupted session for VLC-style resume parity: the
  // position at stop is what the next open continues from.
  await saveCurrentProgress();
  await report(stop);
};

/** Seeks by `seconds` and echoes the expected landing spot on the OSD. */
export function seekRelative(seconds: number): Promise<void> {
  const limit = get(duration) > 0 ? get(duration) : Number.POSITIVE_INFINITY;
  const target = Math.max(0, Math.min(get(currentTime) + seconds, limit));
  showOsd({ kind: "seek", delta: seconds, target });
  return report(() => seekBy(seconds));
}

export const seekAbsolute = (seconds: number): Promise<void> =>
  report(() => seekTo(seconds));

/** Cycles the audio track and reports the new position from the engine. */
export async function cycleAudioTrack(): Promise<void> {
  try {
    const info = await cycleAudio();
    await refreshTracks();
    showOsd({ kind: "audio", ...info });
  } catch (error) {
    showNotice(String(error));
  }
}

export async function cycleSubtitleTrack(): Promise<void> {
  try {
    const info = await cycleSubtitle();
    await refreshTracks();
    showOsd({ kind: "subtitle", ...info });
  } catch (error) {
    showNotice(String(error));
  }
}

/** The flat label a track row and its OSD share: title, else language,
 * else codec, else the raw mpv id. */
export function trackName(entry: TrackEntry): string {
  return (
    entry.title?.trim() || entry.language?.trim() || entry.codec?.trim() || `# ${entry.id}`
  );
}

/**
 * Selects an audio track by id (`null` switches the audio off), then
 * re-pulls so the menus and the OSD report the settled state.
 */
export async function selectAudioTrack(id: number | null): Promise<void> {
  try {
    await setAudioTrack(id);
    await refreshTracks();
    const selected = get(audioTracks).find((entry) => entry.selected);
    const label = selected ? trackName(selected) : t("osd.off");
    showOsd({ kind: "text", text: `${t("osd.audio")} — ${label}` });
  } catch (error) {
    showNotice(String(error));
  }
}

/** Selects a subtitle track by id (`null` switches subs off), OSD after. */
export async function selectSubtitleTrack(id: number | null): Promise<void> {
  try {
    await setSubtitleTrack(id);
    await refreshTracks();
    const selected = get(subtitleTracks).find((entry) => entry.selected);
    const label = selected ? trackName(selected) : t("osd.off");
    showOsd({ kind: "text", text: `${t("osd.subtitle")} — ${label}` });
  } catch (error) {
    showNotice(String(error));
  }
}

/** Formats an engine offset the way the OSD reads it: “+0.5s”. */
function formatOffset(offset: number): string {
  const sign = offset > 0 ? "+" : offset < 0 ? "−" : "";
  return `${sign}${Math.abs(offset).toFixed(1)}s`;
}

/** Steps subtitle timing by `delta` seconds; the OSD names the new offset. */
export async function shiftSubDelay(delta: number): Promise<void> {
  try {
    const offset = await changeSubDelay(delta);
    showOsd({ kind: "text", text: `${t("osd.subDelay")} ${formatOffset(offset)}` });
  } catch (error) {
    showNotice(String(error));
  }
}

/** Steps audio timing; same shape as the subtitle half. */
export async function shiftAudioDelay(delta: number): Promise<void> {
  try {
    const offset = await changeAudioDelay(delta);
    showOsd({ kind: "text", text: `${t("osd.audioDelay")} ${formatOffset(offset)}` });
  } catch (error) {
    showNotice(String(error));
  }
}

/**
 * Network-stream quality caps, from best to smallest (a BatPlayer
 * extension: VLC only carries a preferred-resolution preference, with no
 * per-stream menu). Each id is both a `playback.streamQuality` value and
 * the suffix of its `menu.quality_*` label.
 */
export const STREAM_QUALITIES = ["auto", "1080", "720", "480", "lowest"] as const;
export type StreamQuality = (typeof STREAM_QUALITIES)[number];

/**
 * Applies a quality cap and persists it (the Rust command writes the player
 * option and the settings document together, the way `set_speed` does).
 *
 * mpv reads the format string when a stream starts loading, so a link that is
 * already open keeps the quality it was opened with: the action reopens it
 * through `reopenStream`, which continues from the position measured here —
 * not from the stored resume point, which is floored at 5s and lags the
 * periodic saver.
 */
export async function selectStreamQuality(quality: string): Promise<void> {
  try {
    await applyStreamQuality(quality);
  } catch (error) {
    showNotice(String(error), "error");
    return;
  }
  // The command wrote through to Rust; mirror it so the menu's check mark
  // and the next playback-section patch keep the new value.
  settings.update((doc) =>
    doc === null
      ? doc
      : { ...doc, playback: { ...doc.playback, streamQuality: quality } },
  );
  const opened = get(currentPath);
  if (opened !== null && isNetworkUrl(opened) && !get(idle)) {
    // Read the session before the reload: the live clock is the accurate
    // position, and a paused stream must not come back playing.
    const position = get(currentTime);
    const wasPaused = get(paused);
    showOsd({
      kind: "text",
      text: `${t("osd.quality")} — ${t(`menu.quality_${quality}`)}`,
    });
    await reopenStream(opened, position, wasPaused);
  }
}

/**
 * Jumps to the chapter at its pull index and names it on the OSD; the
 * seek reuses mpv's `chapter` property, which clamps out-of-range values.
 */
export async function walkChapter(index: number): Promise<void> {
  const entry = get(chapters)[index];
  try {
    await jumpChapter(index);
    if (entry) {
      const name = entry.title?.trim() || `#${index + 1}`;
      showOsd({ kind: "text", text: `${t("osd.chapter")} — ${name}` });
    }
  } catch (error) {
    showNotice(String(error));
  }
}

export function toggleMute(): Promise<void> {
  const next = !get(muted);
  // Unmuting is the interesting half: show the level that comes back.
  showOsd(
    next ? { kind: "muted" } : { kind: "volume", value: get(volume) },
  );
  return report(() => setMute(next));
}

/** Bumps volume by `delta`, clamped to mpv's configured range. */
export function stepVolume(delta: number): Promise<void> {
  const target = clampVolume(get(volume) + delta);
  showOsd({ kind: "volume", value: target });
  return report(() => setVolume(target));
}

/** Scales playback speed by +/− `delta`, clamped and rounded to 0.01. */
export function stepSpeed(delta: number): Promise<void> {
  const target = clampSpeed(get(speed) + delta);
  showOsd({ kind: "speed", speed: target });
  return report(() => setSpeed(target));
}

export function resetSpeed(): Promise<void> {
  showOsd({ kind: "speed", speed: 1 });
  return report(() => setSpeed(1));
}

export const stepFrame = (direction: 1 | -1): Promise<void> =>
  report(() => frameStep(direction));

/** Saves a snapshot into the user's Pictures folder and says where it went. */
export async function takeSnapshot(): Promise<void> {
  try {
    showNotice(await screenshot(), "info");
  } catch (error) {
    showNotice(String(error));
  }
}

/* Queue navigation & playlist modes (VLC's n/p/l/r). Kept out of the playlist
 * store so shortcuts share one OSD echo path. */
export async function nextTrack(): Promise<void> {
  const target = advance(1);
  if (target === null) {
    return;
  }
  announceTrack(t("osd.next"), target);
  await playAt(target);
}

export async function prevTrack(): Promise<void> {
  const target = advance(-1);
  if (target === null) {
    return;
  }
  announceTrack(t("osd.previous"), target);
  await playAt(target);
}

/** OSD echo naming the item the cursor jumped to. */
function announceTrack(prefix: string, target: number): void {
  const name = get(playlistItems)[target]?.name ?? "";
  showOsd({
    kind: "text",
    text: name === "" ? prefix : `${prefix} — ${name}`,
  });
}

const LOOP_CYCLE: LoopMode[] = ["off", "all", "one"];

/** Keyboard `l`: steps through off → loop-all → repeat-one → off. */
export function cycleLoop(): void {
  const nextMode = LOOP_CYCLE[(LOOP_CYCLE.indexOf(get(loopMode)) + 1) % LOOP_CYCLE.length]!;
  loopMode.set(nextMode);
  showOsd({ kind: "loop", mode: nextMode });
}

/** (Menu toggles compute the target mode themselves.) */
export function setLoopMode(mode: LoopMode): void {
  if (get(loopMode) === mode) {
    return;
  }
  loopMode.set(mode);
  showOsd({ kind: "loop", mode });
}

/** Toggles random play; the store keeps the shuffled pool consistent. */
export function toggleShuffle(): void {
  const next = !get(shuffleEnabled);
  setShuffle(next);
  showOsd({ kind: "random", enabled: next });
}

/** Toggles the playlist drawer (no OSD: the panel itself is the feedback). */
export function togglePlaylist(): void {
  playlistOpen.update((open) => !open);
}

