/**
 * Translation lookup for the whole UI, plus the language list the menus build
 * from. The mutable locale itself lives in `locale.svelte.ts` (a runes module)
 * and is re-exported here so that every `from "../i18n"` import path — and the
 * `t()` call in it — stays exactly as it was.
 *
 * Reactivity: the active locale is a rune, and `t()` reads it on every call.
 * A read inside a template expression or a `$derived` block (the menu tree in
 * `TopBar.svelte` is the largest one) therefore subscribes, so switching
 * language re-labels menus, OSD, notices, the About dialog and the empty
 * states with no reload. Reads from plain async code — a notice raised in an
 * event handler — return the current value on purpose: that string was
 * produced once and is not a live binding.
 */
import en from "./en.json";
import ar from "./ar.json";
import { activeLocale, isRtlLocale, writeLocale } from "./locale.svelte.ts";

/** Every shipped dictionary. Adding a file here ships a language. */
const dictionaries = { en, ar } as const;

export type Locale = keyof typeof dictionaries;

/**
 * A locale's own name, never translated: a language list reads the same in
 * every UI language. Typed as a full `Record<Locale, …>` so a new dictionary
 * cannot ship without a menu label.
 */
const nativeNames: Record<Locale, string> = { en: "English", ar: "العربية" };

/** Locales with a shipped dictionary, in menu order. */
export const locales: readonly { id: Locale; label: string }[] = (
  Object.keys(nativeNames) as Locale[]
).map((id) => ({ id, label: nativeNames[id] }));

function lookup(dictionary: unknown, key: string): string | undefined {
  let node: unknown = dictionary;
  for (const part of key.split(".")) {
    if (typeof node !== "object" || node === null || !(part in node)) {
      return undefined;
    }
    node = (node as Record<string, unknown>)[part];
  }
  return typeof node === "string" ? node : undefined;
}

/** True when `value` names a shipped dictionary. */
export function isLocale(value: string): value is Locale {
  return Object.prototype.hasOwnProperty.call(dictionaries, value);
}

/** Translate `key` in the active locale, falling back to English. */
export function t(key: string): string {
  const active = activeLocale();
  const dictionary: unknown = isLocale(active) ? dictionaries[active] : dictionaries.en;
  return lookup(dictionary, key) ?? lookup(dictionaries.en, key) ?? key;
}

/**
 * Switches the interface language. An id without a dictionary falls back to
 * English rather than rendering raw keys, so a stale `settings.json` from a
 * future build cannot brick the interface.
 */
export function setLocale(locale: string): void {
  writeLocale(isLocale(locale) ? locale : "en");
}

/** The active locale, validated (`en` when the stored id is unknown). */
export function getLocale(): Locale {
  const active = activeLocale();
  return isLocale(active) ? active : "en";
}

/** Writing direction of the active locale, for `<html dir>`. */
export function direction(): "ltr" | "rtl" {
  return isRtlLocale(activeLocale()) ? "rtl" : "ltr";
}
