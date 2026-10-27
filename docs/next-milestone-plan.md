# BatPlayer — Next Milestone Plan

> **Date:** October 26, 2026
> **Baseline:** v0.1.1 (code audit of the working tree, not the README)
> **Revised:** October 27, 2026 — W1 and W2 have since been implemented in the
> working tree (still uncommitted). This revision re-bases the plan on that
> state instead of re-planning finished work.
> **Scope:** what to build next, in which order, with the risks spelled out
> **Paths** in this document are relative to the repository root.

---

## 1. Where the project actually stands

The README says "Milestone 2 of 6 is complete". The code says otherwise: history,
resume, playlist, loop/shuffle, persisted audio, mini player, "Open with",
the custom NSIS installer and the release pipeline all ship already. What is
*actually* missing splits into four kinds of gap:

| # | Gap | Evidence |
| --- | --- | --- |
| G1 | Documentation is behind the code and its shortcut table is wrong | `README.md` status/roadmap/keys vs `src/App.svelte` — **closed in the working tree, §1.1** |
| G2 | The app remembers only volume/mute — no locale, theme, or queue | `src-tauri/src/settings.rs`, `src/stores/playlist.ts` — **closed for locale/theme/speed/paths; queue still memory-only** |
| G3 | The UI is English-only although the installer offers Arabic | `src/i18n/en.json` (135 keys, single locale) |
| G4 | No track *selection* UI, no chapters, no subtitle sync, no media info | `src/components/topbar/menus.ts` offers cycling only |
| G5 | Linux/macOS surfaces are stubs, **and their builds cannot even start** | `src-tauri/src/platform/{linux,macos}.rs`; `build.rs` panics on any non-Windows host |
| G6 | No CI in this repo | no `.github/` at the root |

G5 is worse than the README admits. `build.rs` requires
`src-tauri/mpv/libmpv-2.dll` **and** `mpv.lib` and panics otherwise, on every
platform, and always emits `rustc-link-search=native=…/mpv`. The README tells
Linux/macOS users to use the system libmpv package. As written, that path
cannot work — which also blocks any Ubuntu CI job.

### 1.1 State of the working tree (October 27, 2026)

G1 and G2 are no longer gaps — they were closed after the audit and are sitting
uncommitted in the checkout:

| Area | Change | Evidence |
| --- | --- | --- |
| Docs (G1) | README rewritten: status, features, shortcut table, verification section | `README.md` (+114 lines) |
| Settings (G2) | Four-section document (`audio`, `playback`, `ux`, `paths`), partial `set_settings` patch, 0.1.1 flat-document migration, 7 new tests | `src-tauri/src/settings.rs` (+427), `src-tauri/src/commands.rs` |
| Settings UI plumbing | Boot pull, section patch, `<html lang>`/`data-theme` application, light palette | `src/api/settings.ts`, `src/stores/settings.ts`, `src/styles/variables.css`, `src/App.svelte` |
| Playback defaults | Volume, mute, speed restored before the first mpv event; `resumeEnabled` honoured on load; screenshot folder override | `src-tauri/src/player/mod.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/commands.rs` |

**Verified this session:** `npm run check` → 0 errors, 3 warnings;
`cargo test` → **33 passed** (was 26). Nothing else was checked; the installer,
`scripts/autotest.ps1` and the window probe were not run.

**Immediate consequence:** the first action of the milestone is not a feature.
It is a review-and-commit of this uncommitted block (nine modified files, two
new ones), because the shared checkout now carries work that no branch records.

**What W2 still owes** (three gaps, all frontend):
1. No UI reaches `setTheme`/`setLocale`/`paths.screenshots` — the capabilities
   are wired but unreachable, so nothing persists in practice except through
   accidental defaults.
2. Components still hardcode dark `rgba()` panels (notice, mini player,
   context menu) — the light palette is a token swap that only half the UI
   respects. `variables.css` says so in a comment; it must be finished before
   the theme is user-visible.
3. `playback.autoLoadSubtitles` is stored but not applied; that wiring belongs
   to W5 (`sub-auto`).

---

## 2. Goals and explicit non-goals

**Goal of the next milestone (0.2.0) — "Settings & Language":** make BatPlayer
remember its own state and speak the languages its installer already speaks,
and stop the documentation from lying. Concretely: one settings document that
owns locale, theme and playback defaults; Arabic UI with live switching and
correct RTL; the queue surviving a restart; a README that matches the binary.

**Non-goals for 0.2.0:**
- Cross-platform surfaces and CI (deferred to 0.4.0; see W7).
- Track selection menus, chapters, subtitle sync (0.3.0; see W5).
- Video adjustments, A-B loop, media info, SMTC media keys (0.4.0; see W6).
- Any change to the installer unless the branding source changes.

**Standing principles** (already true in this codebase — keep them):
Windows-first with honest platform notes; VLC 3.0.x as the behavioural
reference (`docs/vlc-behavior-reference.md`); every persisted document
degrades gracefully and is written atomically through
`src-tauri/src/storage.rs`; every user-visible outcome has an automated check
in `scripts/`.

---

## 3. Workstreams at a glance

| # | Workstream | Release | Size | Depends on | Status |
| --- | --- | --- | --- | --- | --- |
| W1 | Documentation truth pass | 0.2.0 | S | — | landed, uncommitted |
| W2 | Settings foundation | 0.2.0 | M | — | landed, 3 frontend gaps |
| W2b | Settings surface: switchers + light-theme audit | 0.2.0 | S | W2 | **next** |
| W3 | i18n foundation + Arabic + RTL | 0.2.0 | L | W2 | not started |
| W4 | Playlist persistence | 0.2.0 | M | W2 | not started |
| W5 | Track selection & subtitle control | 0.3.0 | L | — | not started |
| W6 | Windows integration polish | 0.3.0 | M | — | not started |
| W7 | Cross-platform build fix, surfaces, CI | 0.4.0 | XL | — | not started |

Sizes are rough, single-developer: S ≈ half a day, M ≈ 1–2 days, L ≈ 3–4 days,
XL ≈ a week or more with access to the target OS.

**Sequencing rule:** W2 landed first inside 0.2.0 because W3 (locale) and W4
(queue) both persist into the settings document it defines. The live rule now
is: commit the landed block, make its capabilities reachable (W2b), then build
on it. W7.1 must precede any CI work, otherwise every Ubuntu job dies in
`build.rs`.

---

## 4. W1 — Documentation truth pass (S, 0.2.0) — **landed**

**Status:** implemented in the working tree (`README.md`, uncommitted). The
tasks below are kept as the record of what the pass covered; only the
acceptance review remains.

**Why:** the shortcut table is wrong in a way that trains users to press the
wrong keys, and the status/roadmap lines hide finished work.

**Tasks**
1. `README.md` → status line: state that milestones 1–3 plus most of 4 are
   done, and list what remains.
2. `README.md` → Feature list: add recent files + resume, playlist with
   loop/shuffle, mini player, persisted audio, "Open with"/file associations,
   single-instance, installer and release pipeline.
3. `README.md` → keyboard table: reconcile every row against
   `src/App.svelte` (`onKeydown`) and `src/components/topbar/menus.ts`
   (menu hints). Known corrections:
   - plain `←`/`→` is ±10 s (VLC short jump), not ±5 s;
   - `Shift+←/→` is ±3 s, `Ctrl+←/→` is ±60 s, `Ctrl+Alt+←/→` is ±300 s;
   - `S` = stop, `Shift+S` = snapshot (the README has these swapped);
   - `E` = step one frame forward, not a stop alias;
   - `=` **and** `Backspace` reset speed; `+`/`-` jump a whole 1.0×;
   - `a` and `b` both cycle the audio track; `,`/`.` step frames.
4. `README.md` → roadmap: mark item 3 complete, split item 4 into
   "done" (queue behaviour) and "remaining" (persistence, settings), and point
   item 6's i18n at this milestone.
5. Add a short "Verification" section listing the real commands:
   `npm run check`, `cargo fmt`, `cargo clippy --all-targets -- -D warnings`,
   `cargo test`, `scripts/autotest.ps1`, `scripts/window-probe.ps1`.

**Acceptance:** every shortcut in the README table pressed once in the app
does what the table says, and no roadmap line claims unfinished work as done
(or vice versa).

---

## 5. W2 — Settings foundation (M, 0.2.0) — **landed**

**Status:** the document shape, patch API, migration, frontend store, restored
speed/resume/screenshot folder and the light palette all exist and are covered
by tests (see §1.1). What remains is §5.6, not the foundation.

**Why:** `settings.rs` already has the right machinery — a JSON document in the
app-data directory, a debounced writer thread, atomic swaps, graceful
degradation, and tests. Today it stores two numbers. Nothing else in the app
can remember a choice, so every later feature (locale, theme, screenshot
folder, resume behaviour) has nowhere to land.

**Tasks**
1. Grow the document shape, keeping one file and one writer:
   ```jsonc
   {
     "audio":    { "volume": 100.0, "mute": false },
     "playback": { "speed": 1.0, "resumeEnabled": true, "autoLoadSubtitles": true },
     "ux":       { "locale": "en", "theme": "dark" },
     "paths":    { "screenshots": "" }
   }
   ```
   Every section needs `#[serde(default)]` so an existing `settings.json`
   containing only `{ "volume": …, "mute": … }` keeps loading (the same
   migration pattern `history.rs` uses for resume fields).
2. Add commands: `get_settings` (boot pull, one call, no per-key chatter) and
   `set_settings` (partial patch: only the fields the caller knows). Keep the
   audio fields wired through the existing `set_volume`/`set_mute` commands.
3. Frontend: a single `src/stores/settings.ts` that boots from `get_settings`,
   exposes the document, and writes patches back. Anything that shows a
   persisted choice — volume, mute, speed, locale, theme — reads from it.
4. Apply the screenshot folder setting in the `screenshot` command
   (`app.path().picture_dir()` fallback stays the default).
5. Theme: keep CSS variables (`src/styles/variables.css`) as the single source
   and add a light set behind a `data-theme` attribute on `<html>`.

**Acceptance**
- Restart restores volume, mute, speed, locale, theme and screenshot folder.
- A settings document from 0.1.1 loads unchanged; a corrupt or partial one
  falls back per-section to defaults (new `cargo test` cases mirroring the
  existing ones in `settings.rs`).
- `cargo test` and `cargo clippy --all-targets -- -D warnings` are clean.

**Risks:** low. The writer is already debounced, so slider drags stay cheap.
The changed-comparison is section-wide in the landed code (`patch` compares
each section before scheduling a flush), which is what the risk called for.

### 5.6 W2b — Settings surface (S) — the only W2 work left

1. Put the three unreachable choices behind UI: View ▸ Theme (Dark/Light) and
   View ▸ Language (English/العربية) wired to `setTheme`/`setLocale`, plus a
   screenshot-folder row in About (or a Preferences dialog if one appears).
   `MenuEntry` supports `checked`, so the theme/language items fit as mutual
   exclusion checks without new menu machinery.
2. Finish the light palette: replace the hardcoded dark `rgba()` panels in
   `App.svelte` (`.notice`, mini-player chrome), `PlaylistPanel.svelte` and
   the context menu with tokens; then review every surface in light mode.

**Acceptance:** switching theme and language from the menu survives a restart;
no panel stays dark-on-black in light mode; `npm run check` clean.

---

## 6. W3 — i18n foundation, Arabic, RTL (L, 0.2.0)

**Why:** the installer asks the user to choose Arabic and then the app opens in
English. The dictionary is static (`let current` in `src/i18n/index.ts`), so
nothing can switch at runtime.

**Tasks**
1. Make the locale reactive without touching ~20 import sites:
   move the mutable locale into a runes module
   (`src/i18n/locale.svelte.ts` using `$state`) and keep `src/i18n/index.ts`
   as a thin re-export plus `t()`. Verify that `t()` reads actually track in
   Svelte 5 (the read must happen during template/derived evaluation — it does
   for `buildMenus`, which runs inside `$derived.by` in `TopBar.svelte`; check
   each remaining call site). If directory resolution to
   `index.svelte.ts` fights Vite, rename the module explicitly and update
   imports instead.
2. Add `src/i18n/ar.json` with all 135 keys of `en.json`, translated as UI
   Arabic (not literal), keeping the existing product words: BatPlayer,
   Tauri, libmpv, and every keyboard hint stay Latin.
3. Key-parity check: a small `scripts/check-i18n.mjs` (plus an
   `npm run check:i18n` script) that fails when a key exists in one dictionary
   and not the other. Run it in the same breath as `npm run check`.
4. Locale plumbing: `get_settings` supplies the initial locale; the language
   switch writes `ux.locale`, sets `<html lang>` and `<html dir>`, and the
   whole UI re-renders with no reload.
5. RTL pass. Convert physical CSS to logical properties, then review each
   fixed-position surface in both directions:
   - `src/App.svelte` — `.notice` (left 50% + translateX), `.mini-exit`,
     `.mini-drag-region`;
   - `src/components/Osd.svelte` (top-left) and `SpeedChip.svelte` (top-right)
     — these two should swap sides under RTL or both pin to the inline start;
   - `src/components/topbar/TopBar.svelte` — `padding-left`, the centred
     `.window-title`, and window controls that must stay on the trailing edge
     (they follow the OS window, not the reading direction — decide and
     document);
   - `src/components/PlaylistPanel.svelte` — `right: 0`, `border-left`, the
     left-hand resize grip; keep the dock API width-based
     (`set_playlist_dock` is symmetric, so no Rust change is needed);
   - `src/components/ControlBar.svelte` — `padding`, time label margin.
6. Decide the digits question once: `src/utils/time.ts` and the speed chip
   print Latin digits. Recommendation: keep Latin digits in Arabic (common in
   players, avoids `Intl` churn in the time label and the OSD), and write the
   decision down in the file header.

**Acceptance**
- Switching to Arabic updates menus, OSD, notices, About dialog and empty
  states live, with no reload, and the setting survives a restart.
- Layout review of top bar, control bar, playlist dock, OSD, speed chip,
  loading plate, About dialog and context menu in both directions, at 640×360
  and at maximized size.
- `npm run check:i18n` passes; `npm run check` is clean.
- `scripts/autotest.ps1` still passes (it asserts pixel presence of the bars,
  the logo and the video area — RTL and translation can break those checks).

**Status:** not started. `src/i18n/index.ts` still holds a static `Locale`
union and no Arabic dictionary exists, so `ux.locale` currently only sets
`<html lang>`; `stores/settings.ts` already notes that the `dir` attribute
arrives with this workstream.

**Risks (this is the riskiest workstream of the release)**
- *Fixed-position UI under RTL* (medium/high): many rules are physical; a
  partial conversion leaves elements overlapping. Mitigation: logical
  properties first, then a per-component review with both directions captured.
- *Runes reactivity* (medium): `t()` called from plain modules does not track
  by itself. Mitigation: keep the translation read inside component evaluation
  and verify each of the ~20 call sites once.
- *Translated text length* (low): Arabic strings run longer than English in
  buttons and menu rows; check the control bar at 640 px width.

---

## 7. W4 — Playlist persistence (M, 0.2.0)

**Why:** the queue is the one thing users rebuild every session. Today
`src/stores/playlist.ts` lives entirely in memory.

**Tasks**
1. New module `src-tauri/src/playlist.rs` following `history.rs`: a JSON
   document in the app-data dir, atomic write through `storage.rs`,
   `serde(default)` fields, poisoned-mutex recovery, IO failures logged not
   fatal.
2. Persist: `items` (paths), `index`, `loopMode`, `shuffleEnabled`. Do **not**
   persist the shuffle pool — regenerate it on load (`setShuffle` already owns
   that invariant).
3. Commands: `get_playlist` (boot pull) and `save_playlist` (debounced, like
   settings). Save on every mutating operation: play-paths, enqueue, remove,
   clear, loop/shuffle change, index change.
4. Cap the stored queue (e.g. 5,000 entries, matching the scanner's
   `MAX_SCANNED_FILES`) and log the truncation.
5. Missing-file policy — decide explicitly and document it:
   *recommended* keep the entry and mark it in the panel (a queue on a
   removable drive is a real scenario), and skip it at play time with the
   existing "skipped" notice. The cheaper alternative is prune-on-load,
   matching `History::recent`.
6. Restore behaviour: rebuild the panel, do **not** auto-play. Optionally add
   a `playback.restoreLastFile` setting (W2) that reopens the last file paused
   at its stored resume point — off by default.

**Acceptance**
- A ten-item queue with a custom order, loop "all" and shuffle survives a
  restart exactly, including the current-row highlight.
- Removing the playing item, clearing, and reordering-by-replacement all
  persist correctly.
- A corrupt or missing document yields an empty queue.
- A 5,000-item queue loads without a visible stall.
- `cargo test` covers round-trip, cap and corrupt-document cases.

**Risks:** low/medium. The real trap is the interplay with resume: restoring a
queue must not defeat the "direct opens replace the queue" rule the panel
documents today. Write that rule into the module header when implementing.

---

## 8. W5 — Track selection, subtitle control, chapters (L, 0.3.0)

**Why:** today the only way to reach another audio track is to cycle blindly
(`B`), and there is no way to see what the file contains. This is the most
visible gap for real media use.

**Tasks**
1. Rust: a `track_list` command built on mpv's `track-list` (id, type, title,
   lang, codec, external, default/forced) — the same property the existing
   `track_info` helper already walks — plus `set_track(kind, id | "no")`
   writing `aid`/`sid`, and `sub_delay(delta)` / `audio_delay(delta)`.
2. Frontend: audio/subtitle submenus. `MenuEntry` in
   `src/components/topbar/menus.ts` only knows `item`/`separator`, so extend it
   with a section or a nested level and render it in `MenuFlyout.svelte`
   without breaking the roving-focus logic in `TopBar.svelte`.
3. Keep the cycling shortcuts as they are (`a`/`b`, `v`) — the menus add
   selection on top, they do not replace the keyboard.
4. Refresh triggers: the track list must be re-read on `file-loaded`, after
   `sub-add`, and on mpv's track-list change events.
5. Auto-load external subtitles: set `sub-auto` explicitly in
   `configure()` instead of inheriting mpv's default, and surface the choice in
   the settings document (`playback.autoLoadSubtitles`).
6. Chapters (`chapter-list`) as a read-only list plus jump — cheapest useful
   addition once the menu machinery exists.

**Acceptance**
- A multi-track MKV: every audio/subtitle track is selectable by name/language,
  "off" disables the type, and the OSD reports names when available.
- Attaching a subtitle file makes it appear in the menu immediately.
- The Rust track-list mapping is unit-tested (the existing `track_info` has no
  test today — add one for the mapper).
- Menus stay keyboard-navigable (arrows/Home/End/Escape) and do not overflow
  in a 640 px-wide window.

**Risks:** medium. Track lists mutate under the UI (external subtitle added,
track disabled by the file itself), so the refresh triggers are the real work,
not the menu rendering.

---

## 9. W6 — Windows integration polish (M, 0.3.0)

**Why:** these are the things that make a Windows player feel native, and all
of them are cheap now that the plumbing exists.

**Tasks**
1. SMTC media keys + taskbar transport controls (play/pause/next/previous,
   title and artwork). Either the `windows` crate's media features (the crate
   is already a Windows-only dependency with a hand-picked feature list) or a
   dedicated crate such as `souvlaki`, which also opens the MPRIS door for
   Linux later. Pick one, state the reason in a comment.
2. Screenshot folder setting (W2) plus an "Open containing folder" action:
   `open_external` currently refuses anything that is not http(s) on purpose,
   so add a separate command that only reveals a path BatPlayer itself wrote.
3. Multi-monitor/DPI: the README calls out remaining edge cases for the native
   surface on mixed-DPI setups. Reproduce with `scripts/window-probe.ps1`
   (it already drives real edge drags), then fix and extend the probe.
4. "Open with" hardening: verify the association launch and second-instance
   forwarding after an installer run (explorer-side, not just argv).

**Acceptance**
- Media keys work while BatPlayer is the focused player and do not hijack them
  when another player is focused.
- A snapshot reveals correctly in Explorer from a non-default folder.
- `window-probe.ps1` passes on a mixed-DPI multi-monitor arrangement, or the
  remaining case is documented as a known limitation.

**Risks:** medium. SMTC needs the app to own a real media session; a miswired
session makes Windows show a phantom player, which is worse than no
integration. Keep it behind a setting if the first attempt is flaky.

---

## 10. W7 — Cross-platform build fix, real surfaces, CI (XL, 0.4.0)

**Why:** "cross-platform" is currently a README claim, and even the *build* is
Windows-only because of `build.rs`.

**Tasks (in order)**
1. **Unblock non-Windows builds first.** Gate the vendored-file requirement and
   the `rustc-link-search` line in `build.rs` to `cfg(windows)` (or key it off
   the presence of the files), and rely on `libmpv2-sys`'s pkg-config path on
   Unix — which is what the README already promises. Verify with
   `cargo check` on Linux (WSL is enough to prove the build path).
2. **CI in this repo** (`.github/workflows/ci.yml`), three jobs:
   - `windows-latest`: `scripts/fetch-mpv.ps1`, then `npm ci`,
     `npm run check`, `cargo fmt --check`,
     `cargo clippy --all-targets -- -D warnings`, `cargo test`, `npm run build`;
   - `ubuntu-latest`: install `libmpv-dev` (+ Tauri's system deps), then
     `npm run check`, `cargo fmt --check`, `cargo clippy`, `cargo test`;
   - `macos-latest`: compile-only until the surface exists.
   Keep the release pipeline where it is (the BatSoft repo) — CI here gates
   merges, it does not publish.
3. Linux surface: an X11 subwindow of the Tauri window for mpv's `wid`;
   document the XWayland requirement (`GDK_BACKEND=x11`) that is already in the
   README. Wayland-native embedding stays out of scope.
4. macOS surface: an `NSView` child added on the main thread, plus the
   transparency question the README flags as untested.
5. Only after a surface is verified on the real OS, update the README's
   platform notes and the roadmap.

**Acceptance:** CI green on all three platforms; the app launches and plays on
a real Linux X11/XWayland session and on macOS, each verified by someone with
that machine.

**Risks (highest of the whole plan)**
- No access to Linux/macOS hardware from this checkout: you can prove a build,
  not a rendered video. Mitigation: CI proves compilation and tests; treat the
  surfaces as unverified until a human runs them, and never reword the README
  before that.
- `libmpv2-sys` link variance across distributions (pkg-config name, soname).
- CI cost/time: the Windows job downloads mpv and builds Tauri + Vite; cache
  cargo and npm or the job will feel slow enough to be ignored.

---

## 11. Risk register (all workstreams)

| Risk | Impact | Likelihood | Mitigation |
| --- | --- | --- | --- |
| RTL conversion breaks a fixed-position overlay | Medium | High | Logical properties first; per-surface review both directions; screenshot each surface |
| i18n reactivity misses a call site | Medium | Medium | Verify each `t()` site once; parity script; live-switch check across all surfaces |
| Settings patch API skips a flush | Low | Medium | Compare whole sections in the writer; keep the debounce test |
| Restored queue conflicts with "direct opens replace the queue" | Medium | Medium | Document the rule in the new module; test both paths |
| Track list goes stale under the UI | Medium | Medium | Refresh on `file-loaded`, `sub-add` and track-list change; unit-test the mapper |
| SMTC session misbehaves (phantom media session) | Medium | Medium | Keep it toggleable; test with a second player focused |
| Cross-platform work lands unverified | High | High | CI for builds, human verification for rendering, README updated last |
| NSIS installer regressions on any asset change | Medium | Low | `scripts/generate-windows-branding.ps1` + `scripts/installer/compile_prod.ps1` click-through; `INSTALLER_STATUS.md` is the contract |
| `scripts/autotest.ps1` fails after UI/theming work | Medium | Medium | Run it every UI workstream; extend scene assertions, never loosen thresholds |
| Uncommitted work lost on a shared checkout | High | Medium | Commit W1+W2 before opening the next workstream; never `git checkout --` a file you did not write |
| A settings field is stored but has no reachable UI | Low | High | §5.6 closes the three known ones; each new field lands with its control or is not added |
| Release of an already-published version fails by design | Low | Medium | Bump `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` in the milestone PR |
| libmpv LGPL/GPL obligations in a public installer | Low | Low | Installer ships a license page; revisit when bundling changes |

---

## 12. Release checklist (applies to every milestone above)

1. Bump the version in `package.json`, `src-tauri/tauri.conf.json` and
   `src-tauri/Cargo.toml` (Cargo.lock follows).
2. `npm run check` and `npm run build`.
3. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
   `cargo test` (26 unit tests today: player, history, settings, media scan).
4. `powershell -ExecutionPolicy Bypass -File scripts/autotest.ps1`.
5. `powershell -ExecutionPolicy Bypass -File scripts/window-probe.ps1`.
6. `powershell -ExecutionPolicy Bypass -File scripts/installer/compile_prod.ps1`
   and a click-through of the installer (Welcome → progress → Finish → launch).
7. `powershell -ExecutionPolicy Bypass -File scripts/publish-release.ps1`
   (add `-NoPublish` for a dry run), then confirm the GitHub Release and its
   SHA-256.

---

## 13. Recommended order of work

```
0.2.0  commit W1+W2  →  W2b (settings surface)  →  W3 (i18n/ar/RTL)  →  W4 (queue)  →  verify + release
0.3.0  W5 (tracks/chapters)  ‖  W6 (Windows integration)                            →  verify + release
0.4.0  W7.1 (build.rs)  →  W7.2 (CI)  →  W7.3 (Linux)  →  W7.4 (macOS)              →  verify + release
```

W1 and W2 are done and only need review plus a commit; starting W3 on top of an
uncommitted block would make the eventual diff unreviewable. W2b comes before
W3 because it is the cheaper half of the same user story ("the player
remembers my choices") and because the light-theme audit must happen while the
surface count is small. W3 before W4 because the queue module is new code and
should be written after the i18n call-site rules are settled, not before.
