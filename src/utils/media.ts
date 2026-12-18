/**
 * OS file pickers and the "open something" actions shared by menus,
 * shortcuts and drag-and-drop.
 */
import { open } from "@tauri-apps/plugin-dialog";
import { get } from "svelte/store";

import {
  MEDIA_EXTENSIONS,
  SUBTITLE_EXTENSIONS,
  addSubtitleFile,
  loadFile,
  resolveMediaPaths,
  savePosition,
  setPaused,
} from "../api/player";
import type { MediaResolve } from "../api/player";
import { t } from "../i18n";
import { playPaths } from "../stores/playlist";
import {
  clearResume,
  currentPath,
  currentTime,
  duration,
  idle,
  loadingName,
  queueResume,
  refreshTracks,
  showNotice,
} from "../stores/player";
import { formatTime } from "./time";

function baseName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

const SUPPORTED_URL_PROTOCOLS = new Set([
  "http:",
  "https:",
  "rtsp:",
  "rtsps:",
  "rtmp:",
  "rtmps:",
  "mms:",
]);

/** Trims whitespace and surrounding quotes/angle brackets from pasted URLs. */
export function normalizeUrlInput(raw: string): string {
  let cleaned = raw.trim();
  if (
    cleaned.length >= 2 &&
    ((cleaned.startsWith('"') && cleaned.endsWith('"')) ||
      (cleaned.startsWith("'") && cleaned.endsWith("'")) ||
      (cleaned.startsWith("<") && cleaned.endsWith(">")))
  ) {
    cleaned = cleaned.slice(1, -1).trim();
  }
  // Auto-upgrade bare web video URLs missing a scheme.
  if (
    cleaned &&
    !cleaned.includes("://") &&
    !/\s/.test(cleaned) &&
    /^(www\.|youtu\.be\/|(m\.)?youtube\.com\/|vimeo\.com\/|dailymotion\.com\/|twitch\.tv\/|kick\.com\/|x\.com\/|twitter\.com\/|reddit\.com\/|tiktok\.com\/)/i.test(
      cleaned,
    )
  ) {
    cleaned = `https://${cleaned}`;
  }
  return cleaned;
}

/**
 * Extracts and validates one or more unique network URLs from arbitrary pasted
 * text (newline-, space-, or comma-separated, quoted, or wrapped in `<...>`).
 */
export function parseMediaUrls(raw: string): string[] {
  const tokens = raw.split(/[\r\n\s,]+/).filter(Boolean);
  const seen = new Set<string>();
  const urls: string[] = [];
  for (const token of tokens) {
    // Strip trailing punctuation often copied from chat/articles.
    const trimmed = token.replace(/[);.]+$/, "");
    const candidate = normalizeUrlInput(trimmed);
    if (isNetworkUrl(candidate) && !seen.has(candidate)) {
      seen.add(candidate);
      urls.push(candidate);
    }
  }
  return urls;
}

/** True when a URL looks like a direct media/stream file rather than a page. */
export function isDirectStreamUrl(url: string): boolean {
  try {
    const parsed = new URL(normalizeUrlInput(url));
    const protocol = parsed.protocol.toLowerCase();
    if (protocol !== "http:" && protocol !== "https:") {
      return true;
    }
    const pathname = parsed.pathname.toLowerCase();
    if (pathname.endsWith(".m3u8") || pathname.endsWith(".mpd") || pathname.endsWith(".m3u")) {
      return true;
    }
    return MEDIA_EXTENSIONS.some((ext) => pathname.endsWith(`.${ext}`));
  } catch {
    return false;
  }
}

/** Short label (hostname or protocol) for showing a URL preview badge. */
export function urlHostBadge(url: string): string {
  try {
    const parsed = new URL(normalizeUrlInput(url));
    return parsed.hostname.replace(/^www\./i, "") || parsed.protocol.replace(/:$/, "");
  } catch {
    return url;
  }
}

/**
 * True when `path` is a valid network stream URL. Validates both protocol
 * and a non-empty hostname via `new URL`, matching the stream protocols mpv
 * can open (HTTP(S), RTSP(S), RTMP(S), MMS).
 */
export function isNetworkUrl(path: string): boolean {
  const candidate = normalizeUrlInput(path);
  if (!candidate || !candidate.includes("://")) {
    return false;
  }
  try {
    const parsed = new URL(candidate);
    return (
      SUPPORTED_URL_PROTOCOLS.has(parsed.protocol.toLowerCase()) &&
      parsed.hostname.length > 0
    );
  } catch {
    return false;
  }
}

/**
 * Flat display name for a URL (playlist row, loading plate, recent list):
 * the last path segment when it names a file, otherwise the site itself.
 * A "page" link carries a routing word instead of a file — `…/watch?v=x`
 * would otherwise be labelled "watch" in every list it appears in.
 */
export function urlDisplayName(url: string): string {
  try {
    const parsed = new URL(url);
    const segment = parsed.pathname.split("/").filter(Boolean).pop() ?? "";
    if (!segment.includes(".")) {
      return parsed.hostname.replace(/^www\./i, "");
    }
    return segment;
  } catch {
    return baseName(url);
  }
}

/** Reveals the display name of a playable path, file or URL alike. */
export function displayName(path: string): string {
  return isNetworkUrl(path) ? urlDisplayName(path) : baseName(path);
}

/**
 * True when `path` names one of the media formats the player accepts.
 * Network URLs stream regardless of their "extension" (a YouTube page has
 * none), except external-subtitle-style deflate endings, which keep the
 * attach-instead-of-play rule through `openMediaPath`.
 */
export function isMediaPath(path: string): boolean {
  const lower = path.toLowerCase();
  if (SUBTITLE_EXTENSIONS.some((extension) => lower.endsWith(`.${extension}`))) {
    return false;
  }
  if (isNetworkUrl(path)) {
    return true;
  }
  return MEDIA_EXTENSIONS.some((extension) => lower.endsWith(`.${extension}`));
}

/** True when `path` names one of the subtitle formats `sub-add` accepts. */
function isSubtitlePath(path: string): boolean {
  const lower = path.toLowerCase();
  return SUBTITLE_EXTENSIONS.some((extension) => lower.endsWith(`.${extension}`));
}

/** Attaches a subtitle file to the loaded media, reporting the outcome inline. */
export async function attachSubtitlePath(path: string): Promise<void> {
  const name = baseName(path);
  try {
    await addSubtitleFile(path);
    showNotice(`${name} — ${t("notices.subtitleAttached")}`, "info");
    // The attached file is a new track row (external) in the Subtitle menu.
    void refreshTracks();
  } catch (error) {
    showNotice(`${name}: ${String(error)}`, "error");
  }
}

/**
 * Records the loaded file's progress for resume-on-reopen. A `null` current
 * path (nothing open) or an idle engine short-circuits; failures are
 * swallowed on purpose — a missed save costs one resume window at worst.
 */
export async function saveCurrentProgress(): Promise<void> {
  const path = get(currentPath);
  if (path === null || get(idle)) {
    return;
  }
  try {
    await savePosition(path, get(currentTime), get(duration));
  } catch {
    // Best-effort by design (see above).
  }
}

/** Periodic progress save while a file is loaded (resume parity with VLC). */
const PROGRESS_SAVE_INTERVAL_MS = 5000;

/** Starts the periodic saver; returns its cleanup. */
export function startProgressSaver(): () => void {
  const timer = setInterval(() => void saveCurrentProgress(), PROGRESS_SAVE_INTERVAL_MS);
  return () => clearInterval(timer);
}

/**
 * Opens a media file through the Rust player, reporting failures inline.
 * Subtitle files attach to the playing media instead of being "played".
 * The outgoing file's progress is recorded first, while its playback state
 * is still recoverable; after `load_file` the engine forgets time-pos.
 */
export async function openMediaPath(path: string): Promise<void> {
  if (isSubtitlePath(path)) {
    if (get(idle)) {
      showNotice(t("notices.subtitleNeedsMedia"), "info");
      return;
    }
    await attachSubtitlePath(path);
    return;
  }

  const name = displayName(path);
  await saveCurrentProgress();
  loadingName.set(name);
  // The opener owns the resume slot: nothing may survive this load.
  clearResume();
  try {
    const resume = await loadFile(path);
    currentPath.set(path);
    // Reopened files resume like VLC's `qt-continue`: the exact point was
    // normalized and stored Rust-side with every progress save.
    if (resume.position > 0) {
      queueResume(path, resume.position);
      showNotice(`${t("notices.resumedAt")} ${formatTime(resume.position)}`, "info");
    }
  } catch (error) {
    showNotice(`${name}: ${String(error)}`, "error");
  }
}

/**
 * Reopens a network stream in place and continues the session it interrupts —
 * what the Video ▸ Quality swap needs.
 *
 * mpv reads `ytdl-format` when a stream *starts* loading, so a quality change
 * necessarily costs one reload; everything else is carried over: the position
 * measured at the click (not the stored resume point, floored at 5s and up to
 * 5s stale), the play/pause state, and — because the engine keeps decoding
 * the old stream while the new URL resolves — a paused session stays silent
 * through the hand-over.
 */
export async function reopenStream(
  path: string,
  position: number,
  keepPaused: boolean,
): Promise<void> {
  await saveCurrentProgress();
  loadingName.set(displayName(path));
  // The opener owns the resume slot: nothing may survive this load.
  clearResume();
  try {
    queueResume(path, Math.max(0, position), keepPaused);
    await loadFile(path);
    currentPath.set(path);
    if (keepPaused) {
      // `load_file` clears mpv's sticky pause to guarantee the new file plays;
      // with a stream the *old* one keeps playing until the new one opens, so
      // re-pause right away and let the queued resume carry the state over.
      await setPaused(true);
    }
  } catch (error) {
    clearResume();
    showNotice(`${displayName(path)}: ${String(error)}`, "error");
  }
}

/**
 * Opens the file picker and plays the chosen file if one was picked. Media
 * replaces the queue with the file ("play now"); subtitles attach instead.
 */
export async function pickAndOpenMedia(): Promise<void> {
  try {
    const picked = await open({
      multiple: false,
      title: t("dialogs.openMedia"),
      filters: [
        { name: t("dialogs.mediaFiles"), extensions: MEDIA_EXTENSIONS },
        { name: t("dialogs.allFiles"), extensions: ["*"] },
      ],
    });
    if (typeof picked === "string") {
      if (isSubtitlePath(picked)) {
        await openMediaPath(picked);
      } else {
        playPaths([picked]);
      }
    }
  } catch (error) {
    showNotice(`${t("notices.pickerFailed")}: ${String(error)}`, "error");
  }
}

/**
 * Expands drop/pick inputs — plain files, or whole folders scanned
 * recursively in Rust — into a media queue and plays it ("play now", the
 * same replace-queue rule as every direct open).
 *
 * Returns false when nothing playable was found, so callers can fall back
 * (subtitle drops) or report an empty folder (the folder picker).
 */
export async function playDroppedSources(paths: string[]): Promise<boolean> {
  // Network URLs bypass the local scanner entirely (it verifies files on
  // disk): they queue straight into `playPaths` and stream through mpv.
  const urls = paths.filter(isNetworkUrl);
  const local = paths.filter((path) => !isNetworkUrl(path));

  let resolved: MediaResolve | undefined;
  if (local.length > 0) {
    try {
      resolved = await resolveMediaPaths(local);
    } catch (error) {
      // The scan is Rust-side and pure; a failure here loses the local
      // part of the drop (any queued URLs still play).
      if (urls.length === 0) {
        showNotice(`${t("notices.resolverFailed")}: ${String(error)}`, "error");
        return false;
      }
    }
  }

  const files = [...(resolved?.files ?? []), ...urls];
  if (files.length === 0) {
    return false;
  }
  if (resolved?.truncated) {
    // Huge scans stop at the queue limit in Rust; say so rather than
    // silently dropping the tail of the folder.
    showNotice(t("notices.queueTruncated"), "info");
  }
  playPaths(files);
  return true;
}

/**
 * Opens the folder picker and queues every media file inside, recursively.
 * A folder without playable media reports inline instead of queueing
 * nothing quietly.
 */
export async function pickAndOpenFolder(): Promise<void> {
  try {
    const picked = await open({
      multiple: false,
      directory: true,
      title: t("dialogs.openFolder"),
    });
    if (typeof picked === "string") {
      const queued = await playDroppedSources([picked]);
      if (!queued) {
        showNotice(t("notices.folderEmpty"), "info");
      }
    }
  } catch (error) {
    showNotice(`${t("notices.pickerFailed")}: ${String(error)}`, "error");
  }
}

/** Opens the subtitle picker and attaches the chosen file to the player. */
export async function pickAndAttachSubtitle(): Promise<void> {
  try {
    const picked = await open({
      multiple: false,
      title: t("dialogs.openSubtitle"),
      filters: [
        { name: t("dialogs.subtitleFiles"), extensions: SUBTITLE_EXTENSIONS },
        { name: t("dialogs.allFiles"), extensions: ["*"] },
      ],
    });
    if (typeof picked === "string") {
      await attachSubtitlePath(picked);
    }
  } catch (error) {
    showNotice(`${t("notices.pickerFailed")}: ${String(error)}`, "error");
  }
}
