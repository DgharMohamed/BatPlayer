/**
 * The settings document as a Svelte store, pulled from Rust at boot and
 * patched back through `api/settings` whenever a choice changes.
 *
 * One owner of the stored appearance: locale and theme land on `<html>`
 * here, so every component reads the document instead of touching the DOM.
 */
import { get, writable } from "svelte/store";
import { open } from "@tauri-apps/plugin-dialog";

import {
  DEFAULT_SETTINGS,
  getSettings,
  patchSettings,
  type SettingsPatch,
  type SettingsDoc,
} from "../api/settings";
import { direction, getLocale, setLocale as setI18nLocale, t } from "../i18n";
import { showNotice } from "./player";

/** The persisted document; `null` before the boot pull resolves. */
export const settings = writable<SettingsDoc | null>(null);

/**
 * Applies the persisted appearance in one place: the translation layer first,
 * then the document root (language, writing direction, palette). Every
 * surface reflects the choice on the next render, so switching language needs
 * no reload — and the validated locale means a stale `settings.json` with an
 * unknown id falls back to English instead of setting `lang="xx"` on <html>.
 */
function applyAppearance(doc: SettingsDoc): void {
  setI18nLocale(doc.ux.locale);
  const root = document.documentElement;
  root.lang = getLocale();
  root.dir = direction();
  root.dataset.theme = doc.ux.theme;
}

/**
 * Applies a user-driven appearance change through a cross-fade when the
 * runtime has the View Transitions API: menus, bars and the drawer swap
 * over 240ms instead of hard-flipping every color, and the native video
 * below keeps showing through the transparent page. Boot applies directly
 * (nothing to cross-fade from on first paint), and reduced motion skips
 * the snapshot entirely — the swap stays instant there.
 */
function applyAppearanceWithTransition(doc: SettingsDoc): void {
  const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const start = (
    document as Document & {
      startViewTransition?: (update: () => void) => unknown;
    }
  ).startViewTransition;
  if (!start || reducedMotion) {
    applyAppearance(doc);
    return;
  }
  start.call(document, () => applyAppearance(doc));
}

/**
 * Boot pull. Failures only cost the restore-on-restart conveniences and
 * are visible in the console; the player keeps running on defaults.
 */
export async function bindSettings(): Promise<void> {
  try {
    const doc = await getSettings();
    settings.set(doc);
    applyAppearance(doc);
  } catch (error) {
    // Boot must continue: the player works on the document defaults.
    console.error("Could not load the settings", error);
  }
}

/**
 * Replaces one whole section. The UI calls this with complete sections.
 *
 * A failed or not-yet-landed boot pull falls back to the defaults instead of
 * returning early: the choice still applies for this session, so an
 * appearance switcher can never be a dead control, and only the persistence
 * is lost (the patch below reports its own failure).
 */
export function saveSection<K extends keyof SettingsPatch>(
  section: K,
  value: NonNullable<SettingsPatch[K]>,
  apply: (doc: SettingsDoc) => void = () => {},
): void {
  const current = get(settings) ?? DEFAULT_SETTINGS;
  const next = { ...current, [section]: value };
  settings.set(next);
  apply(next);
  void patchSettings({ [section]: value } as SettingsPatch).catch((error: unknown) => {
    console.error("Could not save the settings", error);
  });
}

/** Convenience: switches the theme and applies it immediately. */
export function setTheme(theme: string): void {
  saveSection("ux", { ...currentUx(), theme }, applyAppearanceWithTransition);
}

/** Convenience: switches the interface language and applies it. */
export function setLocale(locale: string): void {
  saveSection("ux", { ...currentUx(), locale }, applyAppearanceWithTransition);
}

/**
 * Asks for a screenshot folder and persists it. Dismissing the picker (the
 * `null` result) changes nothing; a picker failure gets the same notice as
 * every other failed dialog.
 */
export async function chooseScreenshotFolder(): Promise<void> {
  try {
    const picked = await open({
      directory: true,
      multiple: false,
      title: t("menu.screenshotFolder"),
    });
    if (typeof picked !== "string") {
      return;
    }
    saveSection("paths", { screenshots: picked });
    showNotice(`${t("notices.screenshotFolder")} ${picked}`, "info");
  } catch (error) {
    console.error("Could not open the screenshot folder picker", error);
    showNotice(t("notices.pickerFailed"), "error");
  }
}

function currentUx(): SettingsDoc["ux"] {
  // The store is non-null whenever the switchers are reachable from the UI;
  // fall back to the defaults rather than crashing without settings.
  return get(settings)?.ux ?? DEFAULT_SETTINGS.ux;
}
