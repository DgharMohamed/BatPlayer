/**
 * The settings document as a Svelte store, pulled from Rust at boot and
 * patched back through `api/settings` whenever a choice changes.
 *
 * One owner of the stored appearance: locale and theme land on `<html>`
 * here, so every component reads the document instead of touching the DOM.
 */
import { get, writable } from "svelte/store";

import { getSettings, patchSettings, type SettingsPatch, type SettingsDoc } from "../api/settings";

/** The persisted document; `null` before the boot pull resolves. */
export const settings = writable<SettingsDoc | null>(null);

/** Applies the persisted appearance to the document root once. */
function applyAppearance(doc: SettingsDoc): void {
  const root = document.documentElement;
  // The RTL flag arrives with the Arabic dictionary; for now only the
  // language and palette attributes are set.
  root.lang = doc.ux.locale;
  root.dataset.theme = doc.ux.theme;
}

/**
 * Boot pull. Failures only cost the restore-on-restart conveniences and
 * are visible in the console; the player keeps running on defaults.
 */
export async function bindSettings(): Promise<void> {
  const doc = await getSettings();
  settings.set(doc);
  applyAppearance(doc);
}

/** Replaces one whole section. The UI calls this with complete sections. */
export function saveSection<K extends keyof SettingsPatch>(
  section: K,
  value: NonNullable<SettingsPatch[K]>,
  apply: (doc: SettingsDoc) => void = () => {},
): void {
  const current = get(settings);
  if (current === null) {
    return;
  }
  const next = { ...current, [section]: value };
  settings.set(next);
  apply(next);
  void patchSettings({ [section]: value } as SettingsPatch).catch((error: unknown) => {
    console.error("Could not save the settings", error);
  });
}

/** Convenience: switches the theme and applies it immediately. */
export function setTheme(theme: string): void {
  saveSection("ux", { ...currentUx(), theme }, applyAppearance);
}

/** Convenience: switches the interface language and applies it. */
export function setLocale(locale: string): void {
  saveSection("ux", { ...currentUx(), locale }, applyAppearance);
}

function currentUx(): SettingsDoc["ux"] {
  // The store is non-null whenever the switchers are reachable from the
  // UI; fall back to the defaults rather than crashing without settings.
  return get(settings)?.ux ?? { locale: "en", theme: "dark" };
}
