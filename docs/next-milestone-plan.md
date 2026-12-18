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
| Appearance switchers (W2b) | View ▸ theme (dark/light) and ▸ language rows with `checked` states; the screenshot folder picker (Video ▸ Screenshot folder) | `src/components/topbar/menus.ts`, `src/stores/settings.ts` |
| Light-theme completion (W2b) | while nothing plays, the stage paints its own theme background (`tinted`) so the home screen is not black under the light palette; the gold BAT logo keys to ink via a `brightness(0)` filter there and back on light stage | `src/App.svelte` (`class:tinted`, logo filter rules) |
| RTL follow-ups (W3) | the seek and volume sliders mirror (`dir` + `class:rtl`) with the seek tooltip reading timeline time, and the directional transport glyphs (previous/play/next) mirror via a `mirror` class | `src/components/ControlBar.svelte` |
| Queue persistence (W4) | new `playlist.rs` following the settings machinery: `server(default)`-per-field document, debounced writer, atomic swap, corrupt docs start empty; `get_playlist`/`save_playlist` commands; `src/api/playlist.ts` + a `bindPlaylist` restore before the boot "Open with" pull; missing files stay queued and are skipped at play time; restore never autoplays. Policy decisions are recorded in the module header | `src-tauri/src/playlist.rs`, `src-tauri/src/commands.rs`, `src/api/playlist.ts`, `src/stores/playlist.ts` |
| Network streaming (W8) | `http(s)://` inputs are recognized as playable everywhere (`isMediaPath`), bypass the local folder scanner in `playDroppedSources`, and queue like any open; Media ▸ "Open URL…" dialog validates the scheme before queuing; URLs arriving as launch/"Open with" arguments pass through `open_file_candidates` untouched (`is_network_url`, 3 new tests) instead of being joined against the launch directory; display names come from the URL path/host; resume points are keyed by the URL. Streaming itself is mpv's job — the bundled `libmpv-2.dll` carries the `ytdl` hook, which needs `yt-dlp` on `PATH` for page links (not installed on the dev machine yet, so YouTube is documented as a prerequisite rather than verified) | `src/utils/media.ts`, `src/components/OpenUrlDialog.svelte`, `src/components/topbar/{menus.ts,TopBar.svelte}`, `src-tauri/src/open_with.rs`, `README.md` |

**Verified at the last revision:** `npm run check` → 0 errors, 3 warnings;
`cargo test` → **33 passed** (was 26). Nothing else was checked; the installer,
`scripts/autotest.ps1` and the window probe were not run.

**Verified after W5 + W8:** `cargo fmt --check` clean, `cargo clippy --all-targets
-- -D warnings` clean, `cargo test` → **48 passed** (45 after W5, +3 for the URL
argument cases), `npm run check` → 0 errors / 3 pre-existing a11y warnings,
`npm run check:i18n` → OK (ar.json = en.json = 153 keys). **W8 verified native (October 27, 2026,** after installing `yt-dlp`:
`winget install yt-dlp.yt-dlp --scope user`**)**: the app's own scene harness
(`BATPLAYER_AUTOTEST_SCENE="url:<link>"`, new `url` scene in
`src/autotest/scenes.ts`) streamed both a direct MP4 and a YouTube link inside
the real debug app — `| url | PASS | loaded=true name=youtube.com
duration=635.0 title="Big Buck Bunny 60fps 4K …" notice=""`. An mpv log captured
on the bundled library earlier showed the same page link failing with
`youtube-dl failed: not found or not enough permissions` before that install,
which is what an absent helper looks like. **Still unverified:** any native run
of W5's track/chapter behaviour (needs a multi-track MKV and manual menu use).

### 1.2 Feature requests not yet scoped (October 27, 2026)

Two requests arrived together; the first landed as W8 above, the second still
needs a decision before it can be sized:

1. **Open a network link / YouTube clip** — landed (W8). The mpv `ytdl` hook was
the "worth trying" part, and it is present in the bundled library; what the
work adds is the plumbing around it (URL recognition, the dialog, the argv
pass-through) plus the yt-dlp prerequisite.
**Quality control (follow-up, October 28, 2026 — landed).** The request
"it plays at full quality and there is no manual control" turned into a
`playback.streamQuality` setting (`auto` / `1080` / `720` / `480` / `lowest`,
the last one also dropping `hls-bitrate` to `min`), a Video ▸ Quality radio
section built from `STREAM_QUALITIES`, and a `set_stream_quality` command that
writes mpv's `ytdl-format` and the document together. mpv reads the format when
a stream *starts* loading, so the menu action reopens the running link — the
reload itself is unavoidable with one player instance.

**Session continuity across that reload (follow-up, October 28, 2026 —
landed).** "It works between qualities but the video restarts from the
beginning" was a real defect, not the cost of the reload. The resume slot was
with the opener, but `endFile` cleared it — and replacing a running file makes
mpv emit `end-file` for the stream being *replaced* well after the opener
queued the new position, so `fileLoaded` found an empty slot and the clip
started over. The pre-existing fallback (the stored resume point) could not
cover it either: it floors at 5 s and trails the periodic saver by seconds.
The fix: the opener owns the slot (`clearResume` on every open, consumed by the
next `fileLoaded`, never wiped by a neighbouring file's end), the target is the
position measured at the click, `pause` survives the reload (new `set_paused`
command — written, not toggled — plus an immediate re-pause of the outgoing
stream so a paused swap is silent), and the progress bar holds its value: mpv
reports its own 0 for the replaced stream and emits no new `time-pos` while
paused. The `url` scene now swaps twice — parked at 2.5 s and paused, then
while playing — and fails unless both continue.

Verified on the real app (`url` scene, `quality:480`): the paused swap seeks to
3.35 s and lands `3.4 → 3.4` (`pausedKept=true`, `lowestClock=3.4`, never 0),
the playing swap continues `4.7 → 6.8`, the mpv log shows `pause=false` (the
load) immediately followed by `pause=true` (the session staying paused) and
`--format, bestvideo*[height<=480]+bestaudio/best[height<=480]/bestvideo+bestaudio/best`
reaching `yt-dlp`, and the dumped frames are 3840x2160 before and **854x480**
after. `cargo test` → **50 passed** (+2: the preset→format map and the settings
normalization); fmt/clippy clean.

2. **A window-size / preset size switcher in a persistent info bar** — the
request is ambiguous: it can mean preset window sizes (50 % / 100 % / fit-to-
video) in the View menu, or a permanent status strip carrying file, time and
size together with quick size buttons. VLC's own equivalent is View ▸ "Set
window size" presets plus `Ctrl+1/2/…`, and this build has neither a status bar
nor size presets. Sized as S either way once the reading is chosen; it needs
`window` APIs on the Rust side (`LogicalSize` + the stored geometry) and a
menu section, or a new always-visible surface which is the larger of the two.

**Immediate consequence (still true):** the checkout sits on
`feat/settings-foundation` and carries an uncommitted block that no commit
records. It has grown well past "review-and-commit": W2b, W3, W4 and a
couple of RTL follow-ups all landed since the audit. The window for a clean
review narrows with every new workstream stacked on top — commit it before
W5 accumulates a diff of its own.

**What W2 still owed** — nothing anymore; all three gaps are closed:
1. theme/language/screenshot-folder are behind menu switches (W2b, landed);
2. the light palette reached every surface, including the home screen and
   the BAT logo (landed);
3. `playback.autoLoadSubtitles` reaches mpv's `sub-auto` — landed with W5
   in this session (see §8).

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
| W2 | Settings foundation | 0.2.0 | M | — | landed |
| W2b | Settings surface: switchers + light-theme audit | 0.2.0 | S | W2 | landed |
| W3 | i18n foundation + Arabic + RTL | 0.2.0 | L | W2 | landed; native-app run pending |
| W4 | Playlist persistence | 0.2.0 | M | W2 | landed, uncommitted |
| W5 | Track selection & subtitle control | 0.3.0 | L | — | landed, uncommitted; native track test pending |
| W8 | Network streaming (Open URL, ytdl hook) + quality menu | 0.3.0 | M | W5 (shares the media-path layer) | landed, uncommitted; runtime-verified in-app, quality swaps continue the session |
| W6 | Windows integration polish | 0.3.0 | M | — | not started |
| W7 | Cross-platform build fix, surfaces, CI | 0.4.0 | XL | — | not started |

Sizes are rough, single-developer: S ≈ half a day, M ≈ 1–2 days, L ≈ 3–4 days,
XL ≈ a week or more with access to the target OS.

**Sequencing rule:** W2 landed first inside 0.2.0 because W3 (locale) and W4
(queue) both persist into the settings document it defines. That is all done:
W2b and W3 landed after the audit, W4 landed with them, so 0.2.0's feature set
is complete in the working tree — what remains for 0.2.0 is the review, the
commit and the release checklist. W5 (0.3.0's first workstream) is now the
focus. W7.1 must precede any CI work, otherwise every Ubuntu job dies in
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

**Status: landed.** Both switchers sit in the View menu as `checked` rows built
from the shipped dictionaries, the screenshot folder is reachable from the
Video menu, and the remaining hard-coded dark panels were tokenized. Two
light-theme specifics landed with it and are worth keeping on record: the
stage paints its own theme background while no media plays (opaque, so the
native surface's near-black does not black out a light home screen), and the
gold BAT logo keys to the theme's ink color with a `brightness(0)` CSS filter
there — the artwork disappears otherwise. The tint drops the moment a file
loads because the webview must stay transparent over the video.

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
2. Add `src/i18n/ar.json` with all 134 keys of `en.json`, translated as UI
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

**Status: landed.** `src/i18n/locale.svelte.ts` holds the active dictionary id
as a `$state` rune and `src/i18n/index.ts` re-exports it, so no `t()` call site
or import path changed. Two toolchain notes worth keeping: the runes module is
imported with an explicit `.svelte.ts` extension (Vite compiles the file under
exactly that name and never guesses it from `resolve.extensions`), which in
turn needs `allowImportingTsExtensions` in `tsconfig.json`. `ar.json` carries
all 134 keys (the file-picker titles and filter names moved out of
`utils/media.ts` into a `dialogs` section, so no user-visible string is left in
English), `scripts/check-i18n.mjs` (`npm run check:i18n`) gates both
dictionary drift and `t()` calls with no English key, and
`stores/settings.ts` applies locale, `<html lang>`, `<html dir>` and the
palette in one place — `applyAppearance`, which runs on the boot pull and on
every switch, so the UI re-renders with no reload.

The RTL pass converted the physical rules in nine components to logical
properties and pinned the floating plates to logical edges (OSD inline-start,
speed chip inline-end, playlist dock trailing edge with its grip on the
video-facing edge, window controls on the trailing edge — a decision recorded
in `TopBar.svelte`). The media sliders stay `direction: ltr` on purpose: time
and volume grow to the right in players even in Arabic, and it keeps the
pointer math behind the seek tooltip physical. Digits stay Latin everywhere
(decision recorded in `utils/time.ts`).

A follow-up landed after the main RTL pass: the seek and volume sliders
mirror under Arabic (`class:rtl`, `dir` per slider — they keep `direction:
ltr` in styling terms but flip the whole control while the numeric pointer
math reads the mirrored fraction), the seek tooltip converts its physical
position back to timeline time, and the three directional transport glyphs
(previous / play / next) gain a `mirror` class that scales them horizontally
in RTL. Symmetric glyphs (pause, stop) and non-directional ones (mute,
snapshot, playlist) deliberately stay un-mirrored: a reflection would only
distort them.

Two defects surfaced while reviewing, both fixed:
- The menu flyout flip never actually anchored the flyout from the trailing
  edge (only the wrapper moved), so below ~900 px a menu near the edge opened
  *off-screen* — in both directions, pre-existing. `MenuFlyout` now takes an
  `align` of `start`/`end` and anchors the panel itself.
- The theme/language switchers were dead controls when the settings pull
  failed (`saveSection` returned early on a null document). It now applies the
  choice over `DEFAULT_SETTINGS` and loses only the persistence.

**Verified:** `npm run check:i18n` clean (134/134 keys, 102 `t()` call sites;
3 English keys are flagged as referenced nowhere); `npm run check` 0 errors, 3
pre-existing a11y warnings; `npm run build` clean.
Live switch was checked in the browser harness: menus, OSD labels, notices,
About dialog and empty states all re-labelled with no reload, `dir` flipped to
`rtl`, and a geometry sweep of every fixed surface (top bar, control bar,
playlist dock and its grip, OSD slot, notice, context menu, both flyout
alignments, About dialog) came out mirrored and inside the viewport at 1280×720
and 640×360.

**Not verified here:** `scripts/autotest.ps1` and `scripts/window-probe.ps1`
need the packaged Windows app, and the round trip of `ux.locale`/`ux.theme`
through a real `settings.json` was not exercised; the browser harness has no
Tauri IPC. The loading plate, drop overlay, OSD plate contents, speed chip and
mini player were reviewed as CSS only — they need a real media load.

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

**Status: landed.** Exactly the shape above: `src-tauri/src/playlist.rs`
specifies the four-field document (`items`, `index`, `loopMode`,
`shuffleEnabled`, all `serde(default)`), validates loop modes and caps the
queue at 5 000 (matching the scanner), and shares the settings module's
debounced-writer shape. The webview writes whole snapshots through
`save_playlist` after each mutating store fire (identical documents schedule
no write, so the four store fires per user action cost one save, not four),
and restores through `bindPlaylist` **before** the boot "Open with" pull so
a launch that opens files replaces what the restore put back — no autoplay.
Missing files stay queued and skip at play time; the module header records
the three policy decisions in full.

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

**Status: implemented this session** (part of the uncommitted block on
`feat/settings-foundation`). The design decisions taken:
- No nested submenu level. VLC puts track lists directly into its Audio and
  Subtitle menus as radio rows, so the flat `item` shape already renders it —
  a caption row + one row per track (`checked` per selection) + an explicit
  "Off" row (checked when the type has no selected track). Chapters go at the
  bottom of the Playback menu the same way. The flyout gains a scrollable
  max-height so long track/chapter lists never leave the viewport.
- Rust exposes typed `TrackEntry`/`ChapterEntry` payloads and six commands:
  `track_list`, `chapter_list`, `set_audio_track`, `set_subtitle_track`,
  `change_sub_delay`/`change_audio_delay` (returning the engine's new offset
  for the OSD) and `jump_chapter` (`chapter-list` is read-only, `chapter` is
  the jump). `sub-auto` is read once at startup from
  `playback.autoLoadSubtitles` (on → `fuzzy`, off → `no`); changing it at
  runtime is not attempted — mpv would need a re-init, and the setting's
  honest UI row belongs to a later milestone.
- Refresh model: an explicit pull (`api/player.ts → trackList/chapterList`)
  run on `fileLoaded`, after a track cycle, after a selection/attach, and on
  the engine's `TrackListChanged` event (mpv fires it when external subs
  appear/disappear under the UI). The pull lands in writable stores
  (`audioTracks`, `subtitleTracks`, `chapters` in `stores/player.ts`) the
  menus consume, so nothing polls.
- Delay steps: subtitles ±0.5 s, audio ±0.1 s (mirrors VLC's desync hotkeys).
- Unit-testable surface: serialization of the new payloads and the
  `sub-auto` option mapping. The property-walking itself needs a live mpv;
  its verification stays manual on real media (multi-track MKV), as noted
  below in the acceptance list.

**Verified this session:** `cargo fmt --check` and
`cargo clippy --all-targets -- -D warnings` clean; `cargo test` → **45
passed** (14 playlists tests already landed with W4, the 4 new ones cover the
`TrackEntry`/`ChapterEntry` payloads and the `sub-auto` mapping);
`npm run check` → 0 errors (the same 3 pre-existing a11y warnings);
`npm run check:i18n` → OK with the new keys paired in both dictionaries;
`npm run build` clean.

**Not verified here** (needs the packaged Windows app with real media —
record for the release checklist):
- a multi-track MKV exercising selection/off/cycle with named tracks on the
  menus and OSD;
- attaching a subtitle file mid-play and seeing the row appear immediately;
- chapter jumps with timed OSD names and the flyout scrolling at 640 px;
- `scripts/autotest.ps1` / `scripts/window-probe.ps1`.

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
   `cargo test` (45 unit tests today: player, history, settings, playlist,
   media scan).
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
0.2.0  commit (W1+W2+W2b+W3+W4, uncommitted)  →  run the release checklist  →  release
0.3.0  W5 (tracks/chapters)  ‖  W8 (network streaming)  ‖  W6 (Windows integration)  →  verify + release
0.4.0  W7.1 (build.rs)  →  W7.2 (CI)  →  W7.3 (Linux)  →  W7.4 (macOS)       →  verify + release
```

W5 started on top of the uncommitted 0.2.0 block only after this revision put
the state on record; its live status is kept in §8.

W1 and W2 are done and only need review plus a commit; starting W3 on top of an
uncommitted block would make the eventual diff unreviewable. W2b comes before
W3 because it is the cheaper half of the same user story ("the player
remembers my choices") and because the light-theme audit must happen while the
surface count is small. W3 before W4 because the queue module is new code and
should be written after the i18n call-site rules are settled, not before.
