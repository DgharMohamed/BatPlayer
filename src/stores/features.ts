/**
 * Advanced playback features store:
 * - A–B Loop (`ab-loop-a` / `ab-loop-b`)
 * - Video controls (aspect ratio, rotation, brightness, contrast, saturation, gamma)
 * - Subtitle styling (scale, vertical position, color, background opacity)
 * - Audio EQ presets + loudness normalization
 * - Per-file bookmarks persisted in localStorage
 * - M3U / M3U8 playlist import & export
 */
import { open, save } from "@tauri-apps/plugin-dialog";
import { get, writable } from "svelte/store";
import { readTextFile, setMpvOption, writeTextFile } from "../api/player";
import { t } from "../i18n";
import { currentPath, currentTime, showNotice } from "./player";
import { playPaths, playlistItems } from "./playlist";

// --- A–B Loop --------------------------------------------------------------
export const abLoopA = writable<number | null>(null);
export const abLoopB = writable<number | null>(null);

export async function setLoopA(time = get(currentTime)): Promise<void> {
  const val = Math.max(0, time);
  abLoopA.set(val);
  await setMpvOption("ab-loop-a", String(val)).catch((e) => showNotice(String(e), "error"));
}

export async function setLoopB(time = get(currentTime)): Promise<void> {
  const a = get(abLoopA);
  const val = Math.max(a !== null ? a + 0.1 : 0, time);
  abLoopB.set(val);
  await setMpvOption("ab-loop-b", String(val)).catch((e) => showNotice(String(e), "error"));
}

export async function clearAbLoop(): Promise<void> {
  abLoopA.set(null);
  abLoopB.set(null);
  await Promise.all([
    setMpvOption("ab-loop-a", "no"),
    setMpvOption("ab-loop-b", "no"),
  ]).catch(() => {});
}

// Clear A–B loop when switching files
currentPath.subscribe(() => {
  if (get(abLoopA) !== null || get(abLoopB) !== null) {
    void clearAbLoop();
  }
});

// --- Video Controls --------------------------------------------------------
export const aspectRatio = writable("no");
export const videoRotate = writable(0);
export const videoBrightness = writable(0);
export const videoContrast = writable(0);
export const videoSaturation = writable(0);
export const videoGamma = writable(0);

export function applyAspectRatio(ratio: string): void {
  aspectRatio.set(ratio);
  void setMpvOption("video-aspect-override", ratio).catch(() => {});
}

export function applyRotation(deg: number): void {
  videoRotate.set(deg);
  void setMpvOption("video-rotate", String(deg)).catch(() => {});
}

export function applyVideoColor(
  prop: "brightness" | "contrast" | "saturation" | "gamma",
  value: number,
): void {
  if (prop === "brightness") videoBrightness.set(value);
  if (prop === "contrast") videoContrast.set(value);
  if (prop === "saturation") videoSaturation.set(value);
  if (prop === "gamma") videoGamma.set(value);
  void setMpvOption(prop, String(value)).catch(() => {});
}

export function resetVideoControls(): void {
  applyAspectRatio("no");
  applyRotation(0);
  applyVideoColor("brightness", 0);
  applyVideoColor("contrast", 0);
  applyVideoColor("saturation", 0);
  applyVideoColor("gamma", 0);
}

// --- Subtitle Styling ------------------------------------------------------
export const subScale = writable(1);
export const subPos = writable(100);
export const subColor = writable("#FFFFFF");
export const subBackOpacity = writable(0);

function alphaHex(opacityPercent: number): string {
  const byte = Math.round((Math.min(100, Math.max(0, opacityPercent)) / 100) * 255);
  return byte.toString(16).padStart(2, "0").toUpperCase();
}

export function applySubScale(scale: number): void {
  subScale.set(scale);
  void setMpvOption("sub-scale", String(scale)).catch(() => {});
}

export function applySubPos(pos: number): void {
  subPos.set(pos);
  void setMpvOption("sub-pos", String(pos)).catch(() => {});
}

export function applySubColor(hex: string): void {
  subColor.set(hex);
  void setMpvOption("sub-color", hex).catch(() => {});
}

export function applySubBackOpacity(opacity: number): void {
  subBackOpacity.set(opacity);
  void setMpvOption("sub-back-color", `#${alphaHex(opacity)}000000`).catch(() => {});
}

export function resetSubStyle(): void {
  applySubScale(1);
  applySubPos(100);
  applySubColor("#FFFFFF");
  applySubBackOpacity(0);
}

// --- Audio Equalizer & Normalization ---------------------------------------
export type EqPreset = "flat" | "voice" | "bass" | "cinema";

export const eqPreset = writable<EqPreset>("flat");
export const audioNormalize = writable(false);

const EQ_FILTERS: Record<EqPreset, string> = {
  flat: "",
  voice: "equalizer=f=1000:width_type=o:width=1:g=4,equalizer=f=3000:width_type=o:width=1:g=3,equalizer=f=120:width_type=o:width=1:g=-3",
  bass: "equalizer=f=60:width_type=o:width=1:g=6,equalizer=f=150:width_type=o:width=1:g=4",
  cinema: "equalizer=f=80:width_type=o:width=1:g=4,equalizer=f=3500:width_type=o:width=1:g=3,equalizer=f=12000:width_type=o:width=1:g=2",
};

function syncAudioFilters(): void {
  const filters: string[] = [];
  const eq = EQ_FILTERS[get(eqPreset)];
  if (eq) filters.push(`lavfi=[${eq}]`);
  if (get(audioNormalize)) filters.push("lavfi=[dynaudnorm]");
  void setMpvOption("af", filters.join(",")).catch((err) =>
    showNotice(String(err), "error"),
  );
}

export function applyEqPreset(preset: EqPreset): void {
  eqPreset.set(preset);
  syncAudioFilters();
}

export function applyAudioNormalize(enabled: boolean): void {
  audioNormalize.set(enabled);
  syncAudioFilters();
}

// --- Bookmarks (per file, persisted in localStorage) -----------------------
export interface Bookmark {
  id: string;
  time: number;
  label: string;
}

const BOOKMARKS_KEY = "batplayer.bookmarks.v1";

function loadAllBookmarks(): Record<string, Bookmark[]> {
  try {
    const raw = localStorage.getItem(BOOKMARKS_KEY);
    return raw ? (JSON.parse(raw) as Record<string, Bookmark[]>) : {};
  } catch {
    return {};
  }
}

function saveAllBookmarks(data: Record<string, Bookmark[]>): void {
  try {
    localStorage.setItem(BOOKMARKS_KEY, JSON.stringify(data));
  } catch {
    // Best-effort storage.
  }
}

export const allBookmarks = writable<Record<string, Bookmark[]>>(loadAllBookmarks());

export function addBookmark(path: string, time: number, label: string): void {
  const cleanLabel = label.trim() || t("settingsDialog.bookmarkDefault");
  allBookmarks.update((map) => {
    const list = [...(map[path] ?? []), { id: `${Date.now()}`, time, label: cleanLabel }];
    list.sort((a, b) => a.time - b.time);
    const next = { ...map, [path]: list };
    saveAllBookmarks(next);
    return next;
  });
}

export function removeBookmark(path: string, id: string): void {
  allBookmarks.update((map) => {
    const list = (map[path] ?? []).filter((b) => b.id !== id);
    const next = { ...map, [path]: list };
    saveAllBookmarks(next);
    return next;
  });
}

// --- M3U / M3U8 Import & Export --------------------------------------------
export async function importM3uPlaylist(): Promise<void> {
  try {
    const picked = await open({
      multiple: false,
      filters: [{ name: "M3U Playlist", extensions: ["m3u", "m3u8"] }],
    });
    if (typeof picked !== "string") return;
    const content = await readTextFile(picked);
    const entries = content
      .split(/\r?\n/)
      .map((line) => line.trim())
      .filter((line) => line !== "" && !line.startsWith("#"));
    if (entries.length === 0) {
      showNotice(t("settingsDialog.m3uEmpty"), "info");
      return;
    }
    playPaths(entries);
    showNotice(`${entries.length} ${t("settingsDialog.m3uImported")}`, "info");
  } catch (err) {
    showNotice(String(err), "error");
  }
}

export async function exportM3uPlaylist(): Promise<void> {
  const items = get(playlistItems);
  if (items.length === 0) {
    showNotice(t("settingsDialog.m3uEmpty"), "info");
    return;
  }
  try {
    const target = await save({
      defaultPath: "batplayer-playlist.m3u",
      filters: [{ name: "M3U Playlist", extensions: ["m3u"] }],
    });
    if (!target) return;
    const lines = ["#EXTM3U"];
    for (const item of items) {
      lines.push(`#EXTINF:-1,${item.name}`);
      lines.push(item.path);
    }
    await writeTextFile(target, `${lines.join("\n")}\n`);
    showNotice(`${t("settingsDialog.m3uExported")}: ${target}`, "info");
  } catch (err) {
    showNotice(String(err), "error");
  }
}
