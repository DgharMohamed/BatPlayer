<script lang="ts">
  import {
    GripVertical,
    Link2,
    Play,
    Plus,
    Repeat,
    Repeat1,
    Search,
    Shuffle,
    Trash2,
    X,
  } from "@lucide/svelte";
  import { onMount } from "svelte";
  import { expoOut } from "svelte/easing";
  import { flip } from "svelte/animate";
  import { fade, fly } from "svelte/transition";
  import { openUrlDialogOpen } from "../stores/chrome";
  import { motionPop } from "../utils/motion";
  import { pickAndOpenMedia } from "../utils/media";

  import { direction, t } from "../i18n";
  import {
    clearPlaylist,
    loopMode,
    moveItem,
    playAt,
    playlistIndex,
    playlistDockWidth,
    playlistItems,
    playlistOpen,
    removeAt,
    shuffleEnabled,
  } from "../stores/playlist";
  import { cycleLoop, toggleShuffle } from "../utils/actions";

  /** Feedback still arrives, just without travel, when motion is reduced. */
  const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
  /** The drawer slides in from the edge it is docked to. */
  const slideFrom = $derived(direction() === "rtl" ? -300 : 300);

  /*
   * Row-surgery budget: FLIP measures every row's rect, so a queue under
   * the cap settles through the animation while anything bigger — or under
   * reduced motion — removes instantly. A 5000-row restore or clear must
   * never pay a per-frame measuring stall for a effect nobody would see.
   */
  const ROW_ANIMATION_CAP = 300;
  const rowFlipMs = $derived(
    reducedMotion.matches || $playlistItems.length > ROW_ANIMATION_CAP ? 0 : 220,
  );
  const rowOutMs = $derived(reducedMotion.matches ? 100 : 120);

  let resizing = $state(false);
  let controlBarHeight = $state(72);
  let dragStartX = 0;
  let dragStartWidth = 320;
  /** Quick search filter for the playlist queue. */
  let filterQuery = $state("");
  /** Drag-and-drop reorder state. */
  let draggingIndex = $state<number | null>(null);
  let dropTargetIndex = $state<number | null>(null);

  const visibleItems = $derived.by(() => {
    const query = filterQuery.trim().toLowerCase();
    return $playlistItems
      .map((item, index) => ({ item, index }))
      .filter(({ item }) => !query || item.name.toLowerCase().includes(query));
  });

  function onRowDragStart(event: DragEvent, index: number): void {
    if (filterQuery.trim() !== "") return;
    draggingIndex = index;
    if (event.dataTransfer) {
      event.dataTransfer.effectAllowed = "move";
      event.dataTransfer.setData("text/plain", String(index));
    }
  }

  function onRowDragOver(event: DragEvent, index: number): void {
    if (draggingIndex === null || draggingIndex === index) return;
    event.preventDefault();
    dropTargetIndex = index;
  }

  function onRowDrop(event: DragEvent, index: number): void {
    event.preventDefault();
    if (draggingIndex !== null && draggingIndex !== index) {
      moveItem(draggingIndex, index);
    }
    draggingIndex = null;
    dropTargetIndex = null;
  }

  function onRowDragEnd(): void {
    draggingIndex = null;
    dropTargetIndex = null;
  }

  function clampDockWidth(width: number): number {
    const maxWidth = Math.min(560, Math.max(240, window.innerWidth - 320));
    return Math.max(240, Math.min(maxWidth, Math.round(width)));
  }

  function onResizeStart(event: PointerEvent): void {
    event.preventDefault();
    resizing = true;
    dragStartX = event.clientX;
    dragStartWidth = $playlistDockWidth;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  }

  function onResizeMove(event: PointerEvent): void {
    if (!resizing) return;
    const delta = direction() === "rtl"
      ? event.clientX - dragStartX
      : dragStartX - event.clientX;
    playlistDockWidth.set(clampDockWidth(dragStartWidth + delta));
  }

  function onResizeEnd(event: PointerEvent): void {
    resizing = false;
    const target = event.currentTarget as HTMLElement;
    if (target.hasPointerCapture(event.pointerId)) {
      target.releasePointerCapture(event.pointerId);
    }
  }

  function onResizeKeydown(event: KeyboardEvent): void {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    event.preventDefault();
    // The grip is the panel's video-facing edge, so the arrow moves that edge
    // and the panel follows: widening it in LTR, shrinking it in RTL.
    const towardsStart = event.key === "ArrowLeft" ? 1 : -1;
    const step = direction() === "rtl" ? -towardsStart : towardsStart;
    playlistDockWidth.update((width) => clampDockWidth(width + step * 16));
  }

  onMount(() => {
    const keepWidthInBounds = (): void => {
      playlistDockWidth.update((width) => clampDockWidth(width));
    };
    const controlBar = document.querySelector<HTMLElement>(".control-bar");
    const measureControlBar = (): void => {
      if (controlBar) controlBarHeight = controlBar.getBoundingClientRect().height;
    };
    const observer = controlBar ? new ResizeObserver(measureControlBar) : null;
    observer?.observe(controlBar!);
    measureControlBar();
    window.addEventListener("resize", keepWidthInBounds);
    return () => {
      window.removeEventListener("resize", keepWidthInBounds);
      observer?.disconnect();
    };
  });
</script>

<!--
  Right-hand drawer over the video surface (chrome stays pinned while it is
  open via stores/chrome). Clicking a row plays it; the playing row carries
  the accent mark.
-->
{#if $playlistOpen}
  <aside
    class="playlist-panel"
    class:resizing
    style:width="{$playlistDockWidth}px"
    style:bottom="{controlBarHeight}px"
    transition:fly={{
      x: reducedMotion.matches ? 0 : slideFrom,
      duration: reducedMotion.matches ? 140 : 200,
      easing: expoOut,
    }}
  >
    <div
      class="resize-grip"
      role="separator"
      tabindex="0"
      aria-label={t("playlist.resize")}
      aria-orientation="vertical"
      aria-valuemin="240"
      aria-valuemax={Math.min(560, Math.max(240, window.innerWidth - 320))}
      aria-valuenow={$playlistDockWidth}
      onpointerdown={onResizeStart}
      onpointermove={onResizeMove}
      onpointerup={onResizeEnd}
      onpointercancel={onResizeEnd}
      onkeydown={onResizeKeydown}
    ></div>
    <header class="head">
      <div class="head-title-row">
        <h2>{t("playlist.title")}</h2>
        <div class="head-add">
          <button
            class="chip icon-chip"
            type="button"
            title={t("playlist.addFile")}
            aria-label={t("playlist.addFile")}
            use:motionPop
            onclick={() => void pickAndOpenMedia()}
          >
            <Plus size={13} strokeWidth={2} />
          </button>
          <button
            class="chip icon-chip"
            type="button"
            title={t("playlist.addUrl")}
            aria-label={t("playlist.addUrl")}
            use:motionPop
            onclick={() => openUrlDialogOpen.set(true)}
          >
            <Link2 size={13} strokeWidth={2} />
          </button>
        </div>
      </div>
      <div class="head-actions">
        <button
          class="chip"
          class:armed={$loopMode !== "off"}
          type="button"
          title={`${t($loopMode === "one" ? "menu.repeatCurrent" : "menu.loopPlaylist")} (L)`}
          use:motionPop
          onclick={() => void cycleLoop()}
        >
          {#if $loopMode === "one"}
            <Repeat1 size={13} strokeWidth={2} />
          {:else}
            <Repeat size={13} strokeWidth={2} />
          {/if}
          {t($loopMode === "one" ? "menu.repeatCurrent" : "menu.loopPlaylist")}
        </button>
        <button
          class="chip shuffle-chip"
          class:armed={$shuffleEnabled}
          type="button"
          title={`${t("playlist.shuffle")} (R)`}
          use:motionPop
          onclick={() => void toggleShuffle()}
        >
          <Shuffle size={13} strokeWidth={2} />
          {t("playlist.shuffle")}
        </button>
        {#if $playlistItems.length > 0}
          <button
            class="chip"
            type="button"
            title={t("playlist.clear")}
            use:motionPop
            onclick={clearPlaylist}
          >
            <Trash2 size={13} strokeWidth={2} />
            {t("playlist.clear")}
          </button>
        {/if}
      </div>
    </header>

    {#if $playlistItems.length > 0}
      <div class="search-wrap">
        <Search size={13} strokeWidth={2} />
        <input
          class="search-input"
          type="text"
          spellcheck="false"
          placeholder={t("playlist.search")}
          bind:value={filterQuery}
        />
        {#if filterQuery !== ""}
          <button
            class="search-clear"
            type="button"
            aria-label={t("playlist.clear")}
            onclick={() => (filterQuery = "")}
          >
            <X size={12} strokeWidth={2} />
          </button>
        {/if}
      </div>
    {/if}

    {#if $playlistItems.length === 0}
      <p class="empty">{t("playlist.empty")}</p>
    {:else if visibleItems.length === 0}
      <p class="empty">{t("playlist.noMatches")}</p>
    {:else}
      <ol class="queue" role="listbox" aria-label={t("playlist.title")}>
        {#each visibleItems as { item, index } (item.path)}
          <li
            class:dragging={draggingIndex === index}
            class:drop-target={dropTargetIndex === index}
            draggable={filterQuery.trim() === ""}
            ondragstart={(event) => onRowDragStart(event, index)}
            ondragover={(event) => onRowDragOver(event, index)}
            ondrop={(event) => onRowDrop(event, index)}
            ondragend={onRowDragEnd}
            animate:flip={{ duration: rowFlipMs, easing: expoOut }}
            out:fade={{ duration: rowOutMs }}
          >
            {#if filterQuery.trim() === ""}
              <span class="drag-handle" aria-hidden="true">
                <GripVertical size={12} strokeWidth={1.8} />
              </span>
            {/if}
            <button
              class="row"
              class:current={index === $playlistIndex}
              type="button"
              role="option"
              aria-selected={index === $playlistIndex}
              title={item.path}
              onclick={() => void playAt(index)}
            >
              <span class="order">
                {#if index === $playlistIndex}
                  <Play size={10} fill="currentColor" strokeWidth={2} />
                {:else}
                  {index + 1}
                {/if}
              </span>
              <span class="name">{item.name}</span>
            </button>
            <button
              class="remove"
              type="button"
              title={t("playlist.remove")}
              aria-label={`${t("playlist.remove")}: ${item.name}`}
              use:motionPop
              onclick={() => removeAt(index)}
            >
              <X size={13} strokeWidth={2} />
            </button>
          </li>
        {/each}
      </ol>
    {/if}
  </aside>
{/if}

<style>
  /* Docked to the trailing edge (left in Arabic). The dock width and
     `set_playlist_dock` are width-based and symmetric, so the video area
     clears the same amount either way. */
  .playlist-panel {
    position: fixed;
    top: 40px;
    inset-inline-end: 0;
    bottom: 72px;
    width: 320px;
    display: flex;
    flex-direction: column;
    border-inline-start: 1px solid var(--border);
    background: var(--panel-sunken);
    /* The playback bar sits above the dock and remains fully interactive. */
    z-index: 19;
    overflow: hidden;
  }

  /* Inner edge of the drawer, whichever side it is docked to. */
  .resize-grip {
    position: absolute;
    z-index: 2;
    top: 0;
    bottom: 0;
    inset-inline-start: 0;
    width: 10px;
    cursor: col-resize;
    touch-action: none;
  }

  .resize-grip::after {
    position: absolute;
    top: 0;
    bottom: 0;
    inset-inline-start: 3px;
    width: 2px;
    background: transparent;
    content: "";
    transition: background var(--transition-fast);
  }

  .resize-grip:hover::after,
  .resizing .resize-grip::after,
  .resize-grip:focus-visible::after {
    background: var(--accent);
  }

  .resize-grip:focus-visible { outline: none; }

  .head {
    padding: 14px 14px 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    border-bottom: 1px solid var(--border);
  }

  .head h2 {
    margin: 0;
    font-size: 14px;
    font-weight: 650;
    letter-spacing: 0.02em;
    color: var(--text);
  }

  .head-title-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .head-add {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }

  .icon-chip {
    padding: 5px 7px;
  }

  .head-actions {
    display: flex;
    align-items: center;
    gap: 7px;
    flex-wrap: wrap;
  }

  .chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-height: 30px;
    padding: 5px 9px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--panel);
    color: var(--text-dim);
    font-size: 12px;
    cursor: pointer;
    transition:
      color var(--transition-fast),
      border-color var(--transition-fast);
  }

  .chip :global(svg) {
    width: 13px;
    height: 13px;
    flex: none;
  }

  .chip:hover {
    color: var(--text);
  }

  .chip.armed {
    color: var(--accent);
    border-color: color-mix(in srgb, var(--accent) 50%, transparent);
  }

  .chip:focus-visible {
    outline: 1px solid var(--accent);
    outline-offset: 1px;
  }

  .empty {
    padding: 20px 14px;
    margin: 0;
    font-size: 13px;
    color: var(--text-dim);
  }

  .queue {
    flex: 1;
    margin: 0;
    padding: 9px 8px;
    list-style: none;
    overflow-y: auto;
  }

  .queue li {
    display: flex;
    align-items: stretch;
    gap: 4px;
    margin-bottom: 3px;
  }

  .row {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 38px;
    padding: 8px 10px;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    background: var(--row);
    color: var(--text);
    font-size: 13px;
    text-align: start;
    cursor: pointer;
  }

  .row:hover {
    background: var(--row-hover);
    border-color: var(--border);
  }

  .row:focus-visible {
    outline: 1px solid var(--accent);
    outline-offset: 1px;
  }

  .row .order {
    flex: none;
    min-width: 22px;
    text-align: center;
    color: var(--text-dim);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }

  .row.current {
    color: var(--accent);
    border-color: color-mix(in srgb, var(--accent) 24%, transparent);
    background: color-mix(in srgb, var(--accent) 8%, transparent);
  }

  .row.current .order {
    color: var(--accent);
  }

  .row .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .remove {
    flex: none;
    align-self: center;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 30px;
    padding: 0;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-faint);
    cursor: pointer;
    opacity: 0;
    transition:
      opacity var(--transition-fast),
      color var(--transition-fast),
      background var(--transition-fast);
  }

  .queue li:hover .remove,
  .remove:focus-visible {
    opacity: 1;
  }

  .remove:hover {
    color: var(--danger);
    background: var(--danger-soft);
  }

  .remove :global(svg) {
    width: 13px;
    height: 13px;
    flex: none;
  }

  .search-wrap {
    display: flex;
    align-items: center;
    gap: 7px;
    margin: 8px 10px 4px;
    padding: 5px 8px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--row);
    color: var(--text-dim);
  }

  .search-wrap:focus-within {
    border-color: var(--accent-soft);
  }

  .search-input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: 12px;
    outline: none;
  }

  .search-input::placeholder {
    color: var(--text-faint);
  }

  .search-clear {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 2px;
    border: 0;
    border-radius: 4px;
    background: transparent;
    color: var(--text-dim);
    cursor: pointer;
  }

  .search-clear:hover {
    color: var(--text);
    background: var(--hover);
  }

  .drag-handle {
    display: inline-flex;
    align-items: center;
    padding-inline-start: 4px;
    color: var(--text-faint);
    cursor: grab;
    opacity: 0;
    transition: opacity var(--transition-fast);
  }

  .queue li:hover .drag-handle {
    opacity: 0.7;
  }

  .queue li.dragging {
    opacity: 0.45;
  }

  .queue li.drop-target {
    box-shadow: inset 0 2px 0 var(--accent);
  }

  /* Reduced motion: the drawer still appears and vanishes, just in place. */
  @media (prefers-reduced-motion: reduce) {
    .playlist-panel {
      animation: none;
    }
  }
</style>
