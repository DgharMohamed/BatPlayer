/**
 * Textual menu data for the VLC-style top bar.
 *
 * Entries are plain data so the component renders them uniformly and
 * can rebuild the tree reactively when the playback state (`hasMedia`,
 * `muted`, `fullscreen`) flips.
 */
import { locales, t } from "../../i18n";
import type { RecentEntry } from "../../api/history";
import type { ChapterEntry, TrackEntry } from "../../api/player";
import type { LoopMode } from "../../stores/playlist";
import { STREAM_QUALITIES, trackName } from "../../utils/actions";
import { displayName } from "../../utils/media";
import { formatTime } from "../../utils/time";

export interface MenuCallbacks {
  openFile(): void;
  openFolder(): void;
  openUrl(): void;
  openRecent(path: string): void;
  clearRecent(): void;
  exit(): void;
  playPause(): void;
  stop(): void;
  previous(): void;
  next(): void;
  loopPlaylist(): void;
  repeatCurrent(): void;
  toggleRandom(): void;
  seekBy(seconds: number): void;
  frameStep(direction: 1 | -1): void;
  changeSpeed(delta: number): void;
  resetSpeed(): void;
  changeVolume(delta: number): void;
  toggleMute(): void;
  cycleAudio(): void;
  toggleFullscreen(): void;
  snapshot(): void;
  cycleSubtitle(): void;
  attachSubtitle(): void;
  /** Selects a track by mpv id; `null` switches the type off. */
  selectAudio(id: number | null): void;
  selectSubtitle(id: number | null): void;
  /** Shifts timing by `delta` seconds (VLC-style desync rows). */
  changeSubDelay(delta: number): void;
  changeAudioDelay(delta: number): void;
  /** Jumps to the chapter at its pull index. */
  jumpChapter(index: number): void;
  togglePlaylist(): void;
  /** Applies a network-stream quality cap (an id of `STREAM_QUALITIES`). */
  setStreamQuality(quality: string): void;
  setTheme(theme: string): void;
  setLocale(locale: string): void;
  chooseScreenshotFolder(): void;
  about(): void;
}

export interface MenuState {
  hasMedia: boolean;
  muted: boolean;
  fullscreen: boolean;
  /** Loop mode of the queue ("off"/"all"/"one"). */
  loop: LoopMode;
  /** VLC "random" play order state. */
  shuffle: boolean;
  /** Playlist drawer visibility. */
  playlistOpen: boolean;
  /** Stored appearance: "dark"/"light" and the active dictionary id. */
  theme: string;
  locale: string;
  /** Stored network-stream quality cap (`STREAM_QUALITIES`). */
  streamQuality: string;
  /** Selectable tracks/chapters of the loaded file (empty before/after). */
  audioTracks: TrackEntry[];
  subtitleTracks: TrackEntry[];
  chapters: ChapterEntry[];
  /** Recently opened paths, newest first (may be empty). */
  recentFiles: RecentEntry[];
}

export type MenuEntry =
  | {
      kind: "item";
      label: string;
      hint?: string;
      action: () => void;
      disabled?: boolean;
      /** Checked entries render a check mark and report via aria-checked. */
      checked?: boolean;
    }
  | { kind: "separator" };

export interface MenuDefinition {
  id: string;
  label: string;
  items: MenuEntry[];
}

/** Caption rows and disabled checks share one inert action. */
function noop(): void {}


/**
 * Flat "Open Recent" section: a caption row, the newest files (clicking
 * one reopens and re-records it) and the "Clear" action. Rendered only
 * when the list is non-empty.
 */
function recentItems(entries: RecentEntry[], a: MenuCallbacks): MenuEntry[] {
  return [
    {
      kind: "item",
      label: t("menu.openRecent"),
      disabled: true,
      action: (): void => {},
    },
    ...entries.map((entry) => ({
      kind: "item" as const,
      label: displayName(entry.path),
      action: () => a.openRecent(entry.path),
    })),
    { kind: "item", label: t("menu.clearRecentFiles"), action: a.clearRecent },
  ];
}

/**
 * Track selection section, the VLC way: the rows sit straight in the
 * Audio/Subtitle menus as radio entries — a caption, one row per track
 * (checked on the selected one) and an explicit "Off" row. `off` is only
 * rendered when the file has any track of the kind: a file with no audio
 * carries no meaningful "Off" choice.
 */
function trackRows(
  kind: "audio" | "sub",
  entries: TrackEntry[],
  withOff: boolean,
  a: MenuCallbacks,
): MenuEntry[] {
  const select = (id: number | null): (() => void) =>
    kind === "audio" ? (): void => a.selectAudio(id) : (): void => a.selectSubtitle(id);
  return [
    { kind: "item", label: t(kind === "audio" ? "menu.audioTrackList" : "menu.subtitleTrackList"), disabled: true, action: noop },
    ...(withOff || entries.length > 0
      ? [
          ...entries.map((entry) => ({
            kind: "item" as const,
            label: trackName(entry),
            checked: entry.selected,
            action: select(entry.id),
          })),
          ...(withOff
            ? [
                {
                  kind: "item" as const,
                  label: t("menu.trackOff"),
                  checked: !entries.some((entry) => entry.selected),
                  action: select(null),
                },
              ]
            : []),
        ]
      : []),
  ];
}

/**
 * The chapter rows appended to the Playback menu: a caption plus one row
 * per chapter — its title, or its start time when the file names nothing.
 */
function chapterRows(chapters: ChapterEntry[], a: MenuCallbacks): MenuEntry[] {
  if (chapters.length === 0) {
    return [];
  }
  return [
    { kind: "item", label: t("menu.chapters"), disabled: true, action: noop },
    ...chapters.map((chapter, index) => ({
      kind: "item" as const,
      label: chapter.title?.trim() || formatTime(chapter.time),
      hint: formatTime(chapter.time),
      action: () => a.jumpChapter(index),
    })),
  ];
}

/** Menu definitions in classic player (VLC) order. */
export function buildMenus(state: MenuState, a: MenuCallbacks): MenuDefinition[] {
  const {
    hasMedia,
    muted,
    fullscreen,
    loop,
    shuffle,
    playlistOpen,
    recentFiles,
    theme,
    locale,
    streamQuality,
    audioTracks,
    subtitleTracks,
    chapters: chapterList,
  } = state;

  return [
    {
      id: "media",
      label: t("menus.media"),
      items: [
        { kind: "item", label: t("menu.openFile"), hint: "Ctrl+O", action: a.openFile },
        // VLC's Media ▸ "Open Folder…" queues the folder's media; this
        // build's verifiable config carries no default hotkey for it, so
        // the entry ships without a hint rather than a guessed key.
        { kind: "item", label: t("menu.openFolder"), action: a.openFolder },
        { kind: "item", label: t("menu.openUrl"), action: a.openUrl },
        ...(recentFiles.length > 0 ? recentItems(recentFiles, a) : []),
        { kind: "separator" },
        { kind: "item", label: t("menu.exit"), hint: "Alt+F4", action: a.exit },
      ],
    },
    {
      id: "playback",
      label: t("menus.playback"),
      items: [
        {
          kind: "item",
          label: t("menu.playPause"),
          hint: "Space",
          disabled: !hasMedia,
          action: a.playPause,
        },
        {
          kind: "item",
          label: t("menu.stop"),
          hint: "S",
          disabled: !hasMedia,
          action: a.stop,
        },
        { kind: "separator" },
        {
          kind: "item",
          label: t("menu.previous"),
          hint: "P",
          action: a.previous,
        },
        {
          kind: "item",
          label: t("menu.next"),
          hint: "N",
          action: a.next,
        },
        { kind: "separator" },
        {
          kind: "item",
          label: t("menu.loopPlaylist"),
          hint: "L (cycles)",
          checked: loop === "all",
          action: a.loopPlaylist,
        },
        {
          kind: "item",
          label: t("menu.repeatCurrent"),
          hint: "L (cycles)",
          checked: loop === "one",
          action: a.repeatCurrent,
        },
        {
          kind: "item",
          label: t("menu.random"),
          hint: "R",
          checked: shuffle,
          action: a.toggleRandom,
        },
        { kind: "separator" },
        {
          kind: "item",
          label: t("menu.seekBackward"),
          hint: "Shift+Left",
          disabled: !hasMedia,
          action: () => a.seekBy(-3),
        },
        {
          kind: "item",
          label: t("menu.seekForward"),
          hint: "Shift+Right",
          disabled: !hasMedia,
          action: () => a.seekBy(3),
        },
        {
          kind: "item",
          label: t("menu.frameBack"),
          disabled: !hasMedia,
          action: () => a.frameStep(-1),
        },
        {
          kind: "item",
          label: t("menu.frameStep"),
          hint: "E",
          disabled: !hasMedia,
          action: () => a.frameStep(1),
        },
        ...chapterRows(hasMedia ? chapterList : [], a),
        { kind: "separator" },
        {
          kind: "item",
          label: t("menu.speedDown"),
          hint: "[ or -",
          disabled: !hasMedia,
          action: () => a.changeSpeed(-0.25),
        },
        {
          kind: "item",
          label: t("menu.speedUp"),
          hint: "] or +",
          disabled: !hasMedia,
          action: () => a.changeSpeed(+0.25),
        },
        {
          kind: "item",
          label: t("menu.resetSpeed"),
          hint: "=",
          disabled: !hasMedia,
          action: a.resetSpeed,
        },
      ],
    },
    {
      id: "audio",
      label: t("menus.audio"),
      items: [
        {
          kind: "item",
          label: t("menu.volumeUp"),
          hint: "Ctrl+Up",
          disabled: !hasMedia,
          action: () => a.changeVolume(5),
        },
        {
          kind: "item",
          label: t("menu.volumeDown"),
          hint: "Ctrl+Down",
          disabled: !hasMedia,
          action: () => a.changeVolume(-5),
        },
        {
          kind: "item",
          label: t(muted ? "menu.unmute" : "menu.mute"),
          hint: "M",
          disabled: !hasMedia,
          action: a.toggleMute,
        },
        { kind: "separator" },
        ...trackRows("audio", audioTracks, hasMedia, a),
        { kind: "separator" },
        {
          kind: "item",
          label: t("menu.audioTrack"),
          hint: "B",
          disabled: !hasMedia,
          action: a.cycleAudio,
        },
        {
          kind: "item",
          label: t("menu.audioDelayLater"),
          disabled: !hasMedia,
          action: () => a.changeAudioDelay(0.1),
        },
        {
          kind: "item",
          label: t("menu.audioDelayEarlier"),
          disabled: !hasMedia,
          action: () => a.changeAudioDelay(-0.1),
        },
      ],
    },
    {
      id: "video",
      label: t("menus.video"),
      items: [
        {
          kind: "item",
          label: t(fullscreen ? "menu.leaveFullscreen" : "menu.fullscreen"),
          hint: "F",
          action: a.toggleFullscreen,
        },
        { kind: "separator" },
        {
          kind: "item",
          label: t("menu.snapshot"),
          hint: "Shift+S",
          disabled: !hasMedia,
          action: a.snapshot,
        },
        { kind: "item", label: t("menu.screenshotFolder"), action: a.chooseScreenshotFolder },
        { kind: "separator" },
        // Stream quality (BatPlayer extension, not VLC parity): radio rows
        // built from the shipped preset list, so adding a preset is a
        // one-line change in `utils/actions.ts` plus its label key.
        { kind: "item", label: t("menu.quality"), disabled: true, action: noop },
        ...STREAM_QUALITIES.map((quality) => ({
          kind: "item" as const,
          label: t(`menu.quality_${quality}`),
          checked: streamQuality === quality,
          action: () => a.setStreamQuality(quality),
        })),
      ],
    },
    {
      id: "view",
      label: t("menus.view"),
      items: [
        {
          kind: "item",
          label: t("menu.playlist"),
          hint: "Ctrl+L",
          checked: playlistOpen,
          action: a.togglePlaylist,
        },
        { kind: "separator" },
        { kind: "item", label: t("menu.appearance"), disabled: true, action: noop },
        {
          kind: "item",
          label: t("menu.themeDark"),
          checked: theme === "dark",
          action: () => a.setTheme("dark"),
        },
        {
          kind: "item",
          label: t("menu.themeLight"),
          checked: theme === "light",
          action: () => a.setTheme("light"),
        },
        { kind: "separator" },
        // Labels stay in their own language, and the list is built from the
        // shipped dictionaries: shipping a new `src/i18n/<id>.json` adds its
        // row here with no change to this file.
        { kind: "item", label: t("menu.language"), disabled: true, action: noop },
        ...locales.map((choice) => ({
          kind: "item" as const,
          label: choice.label,
          checked: locale === choice.id,
          action: () => a.setLocale(choice.id),
        })),
      ],
    },
    {
      id: "subtitle",
      label: t("menus.subtitle"),
      items: [
        {
          kind: "item",
          label: t("menu.subtitleTrack"),
          hint: "V",
          disabled: !hasMedia,
          action: a.cycleSubtitle,
        },
        {
          kind: "item",
          label: t("menu.loadSubtitle"),
          disabled: !hasMedia,
          action: a.attachSubtitle,
        },
        { kind: "separator" },
        ...trackRows("sub", subtitleTracks, hasMedia, a),
        { kind: "separator" },
        {
          kind: "item",
          label: t("menu.subDelayLater"),
          disabled: !hasMedia,
          action: () => a.changeSubDelay(0.5),
        },
        {
          kind: "item",
          label: t("menu.subDelayEarlier"),
          disabled: !hasMedia,
          action: () => a.changeSubDelay(-0.5),
        },
      ],
    },
    {
      id: "help",
      label: t("menus.help"),
      items: [{ kind: "item", label: t("menu.about"), action: a.about }],
    },
  ];
}
