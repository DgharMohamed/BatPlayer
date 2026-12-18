<script lang="ts">
  import {
    Bookmark,
    Download,
    FolderOpen,
    ListMusic,
    Palette,
    Repeat,
    RotateCcw,
    SlidersHorizontal,
    Subtitles,
    Trash2,
    Upload,
    Volume2,
    X,
  } from "@lucide/svelte";
  import { t } from "../i18n";
  import {
    abLoopA,
    abLoopB,
    addBookmark,
    allBookmarks,
    applyAspectRatio,
    applyAudioNormalize,
    applyEqPreset,
    applyRotation,
    applySubBackOpacity,
    applySubColor,
    applySubPos,
    applySubScale,
    applyVideoColor,
    aspectRatio,
    audioNormalize,
    clearAbLoop,
    eqPreset,
    exportM3uPlaylist,
    importM3uPlaylist,
    removeBookmark,
    resetSubStyle,
    resetVideoControls,
    setLoopA,
    setLoopB,
    subBackOpacity,
    subColor,
    subPos,
    subScale,
    videoBrightness,
    videoContrast,
    videoGamma,
    videoRotate,
    videoSaturation,
    type EqPreset,
  } from "../stores/features";
  import { currentPath, currentTime, idle, mediaLoaded } from "../stores/player";
  import { chooseScreenshotFolder, setLocale, setTheme, settings } from "../stores/settings";
  import { seekAbsolute } from "../utils/actions";
  import { motionEnter, motionPop } from "../utils/motion";
  import { formatTime } from "../utils/time";

  interface Props {
    onclose: () => void;
  }

  type Tab = "general" | "video" | "audio" | "subtitles" | "bookmarks" | "playlist";

  let { onclose }: Props = $props();
  let activeTab = $state<Tab>("general");
  let bookmarkNote = $state("");

  const hasMedia = $derived($mediaLoaded && !$idle && $currentPath !== null);
  const currentBookmarks = $derived(
    $currentPath ? ($allBookmarks[$currentPath] ?? []) : [],
  );

  const ASPECTS = [
    { value: "no", label: () => t("settingsDialog.auto") },
    { value: "16:9", label: () => "16:9" },
    { value: "4:3", label: () => "4:3" },
    { value: "21:9", label: () => "21:9" },
    { value: "1:1", label: () => "1:1" },
  ];

  const ROTATIONS = [0, 90, 180, 270];

  const EQ_PRESETS: Array<{ id: EqPreset; key: string }> = [
    { id: "flat", key: "settingsDialog.eqFlat" },
    { id: "voice", key: "settingsDialog.eqVoice" },
    { id: "bass", key: "settingsDialog.eqBass" },
    { id: "cinema", key: "settingsDialog.eqCinema" },
  ];

  const SUB_COLORS = ["#FFFFFF", "#FFD400", "#00E5FF", "#7CFF6B", "#FF9F43"];

  function onDialogKeydown(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      onclose();
    }
  }

  function handleAddBookmark(): void {
    if (!$currentPath) return;
    addBookmark($currentPath, $currentTime, bookmarkNote);
    bookmarkNote = "";
  }
</script>

<div
  class="backdrop"
  role="presentation"
  onclick={(event) => {
    if (event.target === event.currentTarget) onclose();
  }}
>
  <dialog
    open
    class="dialog"
    aria-modal="true"
    aria-labelledby="settings-title"
    tabindex="-1"
    use:motionEnter={{ y: 12, scale: 0.96, duration: 0.22 }}
    onkeydown={onDialogKeydown}
  >
    <header class="head">
      <div class="title-wrap">
        <SlidersHorizontal size={17} strokeWidth={2} />
        <h1 id="settings-title">{t("settingsDialog.title")}</h1>
      </div>
      <button
        class="close"
        type="button"
        aria-label={t("settingsDialog.close")}
        use:motionPop
        onclick={onclose}
      >
        <X size={16} strokeWidth={1.8} />
      </button>
    </header>

    <div class="layout">
      <nav class="tabs" aria-label={t("settingsDialog.title")}>
        <button class:active={activeTab === "general"} onclick={() => (activeTab = "general")}>
          <Palette size={14} /><span>{t("settingsDialog.tabGeneral")}</span>
        </button>
        <button class:active={activeTab === "video"} onclick={() => (activeTab = "video")}>
          <SlidersHorizontal size={14} /><span>{t("settingsDialog.tabVideo")}</span>
        </button>
        <button class:active={activeTab === "audio"} onclick={() => (activeTab = "audio")}>
          <Volume2 size={14} /><span>{t("settingsDialog.tabAudio")}</span>
        </button>
        <button class:active={activeTab === "subtitles"} onclick={() => (activeTab = "subtitles")}>
          <Subtitles size={14} /><span>{t("settingsDialog.tabSubtitles")}</span>
        </button>
        <button class:active={activeTab === "bookmarks"} onclick={() => (activeTab = "bookmarks")}>
          <Bookmark size={14} /><span>{t("settingsDialog.tabBookmarks")}</span>
        </button>
        <button class:active={activeTab === "playlist"} onclick={() => (activeTab = "playlist")}>
          <ListMusic size={14} /><span>{t("settingsDialog.tabPlaylist")}</span>
        </button>
      </nav>

      <section class="pane">
        {#if activeTab === "general"}
          <div class="group">
            <span class="label">{t("settingsDialog.theme")}</span>
            <div class="seg">
              <button
                class:active={($settings?.ux.theme ?? "dark") === "dark"}
                onclick={() => setTheme("dark")}
              >{t("settingsDialog.dark")}</button>
              <button
                class:active={$settings?.ux.theme === "light"}
                onclick={() => setTheme("light")}
              >{t("settingsDialog.light")}</button>
            </div>
          </div>

          <div class="group">
            <span class="label">{t("settingsDialog.language")}</span>
            <div class="seg">
              <button
                class:active={($settings?.ux.locale ?? "en") === "en"}
                onclick={() => setLocale("en")}
              >English</button>
              <button
                class:active={$settings?.ux.locale === "ar"}
                onclick={() => setLocale("ar")}
              >العربية</button>
            </div>
          </div>

          <div class="group">
            <span class="label">{t("settingsDialog.screenshotFolder")}</span>
            <div class="row">
              <span class="path">{$settings?.paths.screenshots || "Pictures"}</span>
              <button class="btn" type="button" onclick={() => void chooseScreenshotFolder()}>
                <FolderOpen size={13} /><span>{t("settingsDialog.chooseFolder")}</span>
              </button>
            </div>
          </div>
        {:else if activeTab === "video"}
          <div class="group">
            <span class="label">{t("settingsDialog.aspectRatio")}</span>
            <div class="seg">
              {#each ASPECTS as item (item.value)}
                <button
                  class:active={$aspectRatio === item.value}
                  onclick={() => applyAspectRatio(item.value)}
                >{item.label()}</button>
              {/each}
            </div>
          </div>

          <div class="group">
            <span class="label">{t("settingsDialog.rotation")}</span>
            <div class="seg">
              {#each ROTATIONS as deg (deg)}
                <button
                  class:active={$videoRotate === deg}
                  onclick={() => applyRotation(deg)}
                >{deg}°</button>
              {/each}
            </div>
          </div>

          <div class="sliders">
            <label>
              <span>{t("settingsDialog.brightness")} <b>{$videoBrightness}</b></span>
              <input type="range" min="-50" max="50" value={$videoBrightness} oninput={(e) => applyVideoColor("brightness", Number((e.target as HTMLInputElement).value))} />
            </label>
            <label>
              <span>{t("settingsDialog.contrast")} <b>{$videoContrast}</b></span>
              <input type="range" min="-50" max="50" value={$videoContrast} oninput={(e) => applyVideoColor("contrast", Number((e.target as HTMLInputElement).value))} />
            </label>
            <label>
              <span>{t("settingsDialog.saturation")} <b>{$videoSaturation}</b></span>
              <input type="range" min="-50" max="50" value={$videoSaturation} oninput={(e) => applyVideoColor("saturation", Number((e.target as HTMLInputElement).value))} />
            </label>
            <label>
              <span>{t("settingsDialog.gamma")} <b>{$videoGamma}</b></span>
              <input type="range" min="-50" max="50" value={$videoGamma} oninput={(e) => applyVideoColor("gamma", Number((e.target as HTMLInputElement).value))} />
            </label>
          </div>

          <div class="pane-foot">
            <button class="btn" type="button" onclick={resetVideoControls}>
              <RotateCcw size={13} /><span>{t("settingsDialog.reset")}</span>
            </button>
          </div>
        {:else if activeTab === "audio"}
          <div class="group">
            <span class="label">{t("settingsDialog.equalizer")}</span>
            <div class="seg wrap">
              {#each EQ_PRESETS as preset (preset.id)}
                <button
                  class:active={$eqPreset === preset.id}
                  onclick={() => applyEqPreset(preset.id)}
                >{t(preset.key)}</button>
              {/each}
            </div>
          </div>

          <div class="group">
            <label class="toggle">
              <input
                type="checkbox"
                checked={$audioNormalize}
                onchange={(e) => applyAudioNormalize((e.target as HTMLInputElement).checked)}
              />
              <span>{t("settingsDialog.normalize")}</span>
            </label>
          </div>

          <div class="group">
            <span class="label"><Repeat size={13} /> {t("settingsDialog.abLoop")}</span>
            <div class="seg wrap">
              <button class="btn" disabled={!hasMedia} onclick={() => void setLoopA()}>
                {t("settingsDialog.setA")}: {$abLoopA !== null ? formatTime($abLoopA) : "—"}
              </button>
              <button class="btn" disabled={!hasMedia} onclick={() => void setLoopB()}>
                {t("settingsDialog.setB")}: {$abLoopB !== null ? formatTime($abLoopB) : "—"}
              </button>
              <button class="btn" disabled={$abLoopA === null && $abLoopB === null} onclick={() => void clearAbLoop()}>
                {t("settingsDialog.clearLoop")}
              </button>
            </div>
          </div>
        {:else if activeTab === "subtitles"}
          <div class="sliders">
            <label>
              <span>{t("settingsDialog.subScale")} <b>{$subScale.toFixed(1)}×</b></span>
              <input type="range" min="0.5" max="2.5" step="0.1" value={$subScale} oninput={(e) => applySubScale(Number((e.target as HTMLInputElement).value))} />
            </label>
            <label>
              <span>{t("settingsDialog.subPos")} <b>{$subPos}%</b></span>
              <input type="range" min="20" max="100" step="1" value={$subPos} oninput={(e) => applySubPos(Number((e.target as HTMLInputElement).value))} />
            </label>
            <label>
              <span>{t("settingsDialog.subBg")} <b>{$subBackOpacity}%</b></span>
              <input type="range" min="0" max="100" step="5" value={$subBackOpacity} oninput={(e) => applySubBackOpacity(Number((e.target as HTMLInputElement).value))} />
            </label>
          </div>

          <div class="group">
            <span class="label">{t("settingsDialog.subColor")}</span>
            <div class="swatches">
              {#each SUB_COLORS as color (color)}
                <button
                  type="button"
                  class="swatch"
                  class:active={$subColor.toUpperCase() === color}
                  style:background={color}
                  aria-label={color}
                  onclick={() => applySubColor(color)}
                ></button>
              {/each}
            </div>
          </div>

          <div class="pane-foot">
            <button class="btn" type="button" onclick={resetSubStyle}>
              <RotateCcw size={13} /><span>{t("settingsDialog.reset")}</span>
            </button>
          </div>
        {:else if activeTab === "bookmarks"}
          {#if !hasMedia}
            <p class="empty">{t("settingsDialog.bookmarkNeedsMedia")}</p>
          {:else}
            <form
              class="bm-form"
              onsubmit={(e) => {
                e.preventDefault();
                handleAddBookmark();
              }}
            >
              <input
                type="text"
                placeholder={t("settingsDialog.bookmarkPlaceholder")}
                bind:value={bookmarkNote}
              />
              <button class="btn primary" type="submit">
                <Bookmark size={13} /><span>{t("settingsDialog.bookmarkAdd")} ({formatTime($currentTime)})</span>
              </button>
            </form>

            {#if currentBookmarks.length === 0}
              <p class="empty">{t("settingsDialog.bookmarkEmpty")}</p>
            {:else}
              <div class="bm-list">
                {#each currentBookmarks as bm (bm.id)}
                  <div class="bm-row">
                    <button
                      type="button"
                      class="bm-jump"
                      onclick={() => void seekAbsolute(bm.time)}
                    >
                      <span class="bm-time">{formatTime(bm.time)}</span>
                      <span class="bm-label">{bm.label}</span>
                    </button>
                    <button
                      type="button"
                      class="bm-del"
                      aria-label="Delete"
                      onclick={() => $currentPath && removeBookmark($currentPath, bm.id)}
                    >
                      <Trash2 size={13} />
                    </button>
                  </div>
                {/each}
              </div>
            {/if}
          {/if}
        {:else if activeTab === "playlist"}
          <div class="group">
            <span class="label">{t("settingsDialog.m3uTitle")}</span>
            <div class="seg wrap">
              <button class="btn" type="button" onclick={() => void importM3uPlaylist()}>
                <Upload size={13} /><span>{t("settingsDialog.m3uImport")}</span>
              </button>
              <button class="btn" type="button" onclick={() => void exportM3uPlaylist()}>
                <Download size={13} /><span>{t("settingsDialog.m3uExport")}</span>
              </button>
            </div>
          </div>
        {/if}
      </section>
    </div>
  </dialog>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 100;
    display: grid;
    place-items: center;
    padding: 20px;
    background: var(--scrim);
    backdrop-filter: blur(8px);
  }

  .dialog {
    position: relative;
    margin: 0;
    width: min(620px, 100%);
    max-height: min(560px, calc(100vh - 40px));
    display: flex;
    flex-direction: column;
    overflow: hidden;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: 16px;
    background: linear-gradient(155deg, var(--dialog-top), var(--bg-elevated) 58%);
    color: var(--text);
    box-shadow: var(--shadow-xl);
    outline: none;
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 18px;
    border-bottom: 1px solid var(--border);
  }

  .title-wrap {
    display: flex;
    align-items: center;
    gap: 9px;
    color: var(--accent);
  }

  .title-wrap h1 {
    margin: 0;
    font-size: 15px;
    font-weight: 650;
    color: var(--text);
  }

  .close {
    display: grid;
    width: 30px;
    height: 30px;
    place-items: center;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--hover-soft);
    color: var(--text-dim);
    cursor: pointer;
  }

  .close:hover {
    border-color: var(--accent-soft);
    color: var(--accent);
  }

  .layout {
    display: grid;
    grid-template-columns: 165px 1fr;
    min-height: 330px;
    overflow: hidden;
  }

  .tabs {
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 10px;
    border-inline-end: 1px solid var(--border);
    background: var(--sunken);
  }

  .tabs button {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 10px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-dim);
    font: inherit;
    font-size: 12.5px;
    text-align: start;
    cursor: pointer;
  }

  .tabs button:hover {
    background: var(--hover);
    color: var(--text);
  }

  .tabs button.active {
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    color: var(--accent);
    font-weight: 600;
  }

  .pane {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 18px 20px;
    overflow-y: auto;
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .label {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--text-dim);
  }

  .seg {
    display: flex;
    gap: 6px;
  }

  .seg.wrap {
    flex-wrap: wrap;
  }

  .seg button,
  .btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 11px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--row);
    color: var(--text);
    font: inherit;
    font-size: 12px;
    cursor: pointer;
  }

  .seg button:hover,
  .btn:hover:enabled {
    border-color: var(--accent-soft);
    color: var(--accent);
  }

  .seg button.active {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    color: var(--accent);
    font-weight: 600;
  }

  .btn.primary {
    border-color: transparent;
    background: var(--accent);
    color: var(--accent-text);
    font-weight: 600;
  }

  .btn:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .path {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
    color: var(--text-faint);
  }

  .sliders {
    display: flex;
    flex-direction: column;
    gap: 11px;
  }

  .sliders label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 12px;
    color: var(--text-dim);
  }

  .sliders label span {
    display: flex;
    justify-content: space-between;
  }

  .sliders b {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    color: var(--text);
  }

  .sliders input[type="range"] {
    width: 100%;
    accent-color: var(--accent);
  }

  .toggle {
    display: flex;
    align-items: center;
    gap: 9px;
    font-size: 12.5px;
    color: var(--text);
    cursor: pointer;
  }

  .toggle input {
    accent-color: var(--accent);
  }

  .swatches {
    display: flex;
    gap: 8px;
  }

  .swatch {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    border: 2px solid var(--border);
    cursor: pointer;
  }

  .swatch.active {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px var(--accent-soft);
  }

  .bm-form {
    display: flex;
    gap: 8px;
  }

  .bm-form input {
    flex: 1;
    min-width: 0;
    padding: 6px 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--sunken);
    color: var(--text);
    font: inherit;
    font-size: 12px;
  }

  .bm-list {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .bm-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .bm-jump {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--row);
    color: var(--text);
    font: inherit;
    font-size: 12px;
    text-align: start;
    cursor: pointer;
  }

  .bm-jump:hover {
    border-color: var(--accent-soft);
  }

  .bm-time {
    color: var(--accent);
    font-variant-numeric: tabular-nums;
    font-weight: 600;
  }

  .bm-del {
    display: grid;
    width: 28px;
    height: 28px;
    place-items: center;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-dim);
    cursor: pointer;
  }

  .bm-del:hover {
    color: var(--danger);
    background: var(--danger-soft);
  }

  .empty {
    margin: 0;
    font-size: 12.5px;
    color: var(--text-faint);
  }

  .pane-foot {
    margin-top: auto;
    display: flex;
    justify-content: flex-end;
  }
</style>
