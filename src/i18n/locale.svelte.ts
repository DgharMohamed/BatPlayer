/**
 * The one mutable piece of the i18n layer: the active dictionary id.
 *
 * It lives in its own `*.svelte.ts` module because it is a rune. A plain
 * module variable would answer lookups correctly but never re-render: for
 * Svelte 5 to subscribe a template expression or a `$derived` block to the
 * language, the read has to hit reactive state *during* that evaluation.
 *
 * `index.ts` re-exports this module, so every `from "../i18n"` import site
 * keeps working unchanged. The entry point imports it with an explicit
 * `.svelte.ts` extension on purpose: Vite compiles the file as a runes module
 * because of that exact name, and it does not guess it from
 * `resolve.extensions`.
 */

/** Locales written right to left (base subtags; `ar-EG` counts as Arabic). */
const RTL_LANGUAGES = new Set(["ar", "fa", "he", "ur"]);

/** Reactive holder: the id of the dictionary `t()` reads. */
const state = $state({ locale: "en" });

/** Active dictionary id. Read inside reactive code, it subscribes. */
export function activeLocale(): string {
  return state.locale;
}

/** Writes the active dictionary id; `index.ts` validates before calling. */
export function writeLocale(locale: string): void {
  state.locale = locale;
}

/** True when a locale id is written right to left. */
export function isRtlLocale(locale: string): boolean {
  return RTL_LANGUAGES.has(locale.split(/[-_]/)[0].toLowerCase());
}
