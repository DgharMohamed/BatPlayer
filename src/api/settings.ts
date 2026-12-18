/**
 * Thin, typed bindings to the settings commands. The webview pulls the
 * whole document once at boot and patches it back section by section;
 * audio keeps its own cheaper path (`set_volume`/`set_mute` write player
 * and settings together in Rust).
 */
import { invoke } from "@tauri-apps/api/core";

/** Interface choices. `locale` is a dictionary key, `theme` a palette key. */
export type UxState = {
  locale: string;
  theme: string;
};

/** The whole persisted document, mirroring `src-tauri/src/settings.rs`. */
export type SettingsDoc = {
  audio: { volume: number; mute: boolean };
  playback: {
    /** Speed scale restored at startup and persisted on every change. */
    speed: number;
    /** Whether reopening a file seeks to its stored resume point. */
    resumeEnabled: boolean;
    autoLoadSubtitles: boolean;
    /**
     * Network-stream quality cap; an id from `STREAM_QUALITIES`
     * (`src/utils/actions.ts`), applied to mpv as `ytdl-format`.
     */
    streamQuality: string;
  };
  ux: UxState;
  paths: { screenshots: string };
};

/**
 * The document the app runs on before — or without — a persisted one: the
 * boot pull failing (unreadable file, browser preview with no settings
 * backend) must not leave the UI without defaults. Mirrors the `Default`
 * impls in `src-tauri/src/settings.rs`.
 */
export const DEFAULT_SETTINGS: SettingsDoc = {
  audio: { volume: 100, mute: false },
  playback: {
    speed: 1,
    resumeEnabled: true,
    autoLoadSubtitles: true,
    streamQuality: "auto",
  },
  ux: { locale: "en", theme: "dark" },
  paths: { screenshots: "" },
};

/** A partial update: only the sections present are applied in Rust. */
export type SettingsPatch = Partial<{
  audio: SettingsDoc["audio"];
  playback: SettingsDoc["playback"];
  ux: SettingsDoc["ux"];
  paths: SettingsDoc["paths"];
}>;

/** Reads the whole settings document (boot pull). */
export const getSettings = (): Promise<SettingsDoc> => invoke("get_settings");

/**
 * Patches the document. A patch section replaces the whole stored section,
 * so send complete sections, never single fields.
 */
export const patchSettings = (patch: SettingsPatch): Promise<void> =>
  invoke("set_settings", { patch });
