<script lang="ts">
  import { Copy, Minus, Square, X } from "@lucide/svelte";
  import BatLogo from "../BatLogo.svelte";
  import AboutDialog from "../AboutDialog.svelte";
  import OpenUrlDialog from "../OpenUrlDialog.svelte";
  import { direction, t } from "../../i18n";
  import MenuFlyout from "./MenuFlyout.svelte";
  import {
    cycleAudioTrack,
    cycleSubtitleTrack,
    nextTrack,
    prevTrack,
    resetSpeed,
    seekRelative,
    selectAudioTrack,
    selectStreamQuality,
    selectSubtitleTrack,
    setLoopMode,
    shiftAudioDelay,
    shiftSubDelay,
    stepFrame,
    stepSpeed,
    stepVolume,
    stopPlayback,
    takeSnapshot,
    toggleMute,
    togglePlaylist,
    togglePlayPause,
    toggleShuffle,
    walkChapter,
  } from "../../utils/actions";
  import { clearHistory } from "../../api/history";
  import { chromeHidden, menuOpen, pinChrome } from "../../stores/chrome";
  import { recent } from "../../stores/history";
  import { loopMode, playPaths, playlistOpen, shuffleEnabled } from "../../stores/playlist";
  import {
    chooseScreenshotFolder as pickScreenshotFolder,
    setLocale as applyLocale,
    setTheme as applyTheme,
    settings,
  } from "../../stores/settings";
  import {
    audioTracks,
    chapters,
    displayTitle,
    mediaLoaded,
    muted,
    subtitleTracks,
  } from "../../stores/player";
  import { closeWindow, fullscreen, maximized, minimizeWindow, toggleFullscreen, toggleMaximize } from "../../stores/window";
  import {
    isMediaPath,
    openMediaPath,
    pickAndAttachSubtitle,
    pickAndOpenFolder,
    pickAndOpenMedia,
  } from "../../utils/media";
  import { buildMenus, type MenuCallbacks, type MenuDefinition, type MenuEntry } from "./menus";

  /** Widest flyout (min-width 252px plus padding), used to decide the flip
   * before the flyout exists; measuring would require rendering it first. */
  const MENU_FLYOUT_WIDTH = 260;

  /** Id of the open flyout; false when the menubar is closed. */
  let openMenu = $state<string | false>(false);
  /** The open flyout is right-anchored (would otherwise overflow the edge). */
  let slotFlipped = $state(false);
  let barEl = $state<HTMLElement | null>(null);
  let paneEl = $state<HTMLDivElement | null>(null);
  let aboutOpen = $state(false);
  let openUrlOpen = $state(false);

  const menus: MenuDefinition[] = $derived.by(() =>
    buildMenus(
      {
        hasMedia: $mediaLoaded,
        muted: $muted,
        fullscreen: $fullscreen,
        loop: $loopMode,
        shuffle: $shuffleEnabled,
        playlistOpen: $playlistOpen,
        recentFiles: $recent,
        theme: $settings?.ux.theme ?? "dark",
        locale: $settings?.ux.locale ?? "en",
        streamQuality: $settings?.playback.streamQuality ?? "auto",
        audioTracks: $audioTracks,
        subtitleTracks: $subtitleTracks,
        chapters: $chapters,
      },
      menuCallbacks(),
    ),
  );

  function menuCallbacks(): MenuCallbacks {
    return {
      openFile: () => void pickAndOpenMedia(),
      // Queues media files from a whole folder, replaced like any open.
      openFolder: () => void pickAndOpenFolder(),
      // Network streaming: the dialog hands back a validated URL which queues
      // like any open — mpv streams it, YouTube links ride its ytdl hook.
      openUrl: () => void (openUrlOpen = true),
      // Open Recent queues replace like a fresh open; subtitles attach.
      openRecent: (path) => void (isMediaPath(path) ? playPaths([path]) : openMediaPath(path)),
      clearRecent: () => void clearHistory(),
      exit: closeWindow,
      playPause: () => void togglePlayPause(),
      stop: () => void stopPlayback(),
      previous: () => void prevTrack(),
      next: () => void nextTrack(),
      loopPlaylist: () => void setLoopMode($loopMode === "all" ? "off" : "all"),
      repeatCurrent: () => void setLoopMode($loopMode === "one" ? "off" : "one"),
      toggleRandom: () => void toggleShuffle(),
      togglePlaylist: () => void togglePlaylist(),
      seekBy: (seconds) => void seekRelative(seconds),
      frameStep: (direction) => void stepFrame(direction),
      changeSpeed: (delta) => void stepSpeed(delta),
      resetSpeed: () => void resetSpeed(),
      changeVolume: (delta) => void stepVolume(delta),
      toggleMute: () => void toggleMute(),
      cycleAudio: () => void cycleAudioTrack(),
      toggleFullscreen: () => void toggleFullscreen(),
      snapshot: () => void takeSnapshot(),
      cycleSubtitle: () => void cycleSubtitleTrack(),
      attachSubtitle: () => void pickAndAttachSubtitle(),
      selectAudio: (id) => void selectAudioTrack(id),
      selectSubtitle: (id) => void selectSubtitleTrack(id),
      changeSubDelay: (delta) => void shiftSubDelay(delta),
      changeAudioDelay: (delta) => void shiftAudioDelay(delta),
      jumpChapter: (index) => void walkChapter(index),
      setStreamQuality: (quality) => void selectStreamQuality(quality),
      setTheme: (theme) => applyTheme(theme),
      setLocale: (locale) => applyLocale(locale),
      chooseScreenshotFolder: () => void pickScreenshotFolder(),
      about: () => (aboutOpen = true),
    };
  }

  function closeMenu(): void {
    openMenu = false;
    menuOpen.set(false);
    pinChrome(false);
  }

  function openMenuFor(id: string): void {
    if (openMenu === id) {
      return;
    }
    const button = menuButtonFor(id);
    // Small windows: a flyout under the menus near the inline end (Subtitle,
    // Help in LTR) would overflow that edge, so anchor those from the
    // opposite one. Mirrored under RTL, where flyouts grow the other way.
    slotFlipped = button !== null && overflowsInlineEnd(button);
    openMenu = id;
    menuOpen.set(id);
    pinChrome(true);
  }

  function toggleMenu(id: string): void {
    if (openMenu === id) {
      closeMenu();
    } else {
      openMenuFor(id);
    }
  }

  /** Menubar muscle memory: hovering another label while a flyout is open
   * switches the flyout there. */
  function hoverIntoMenu(id: string): void {
    if (openMenu !== false && openMenu !== id) {
      openMenuFor(id);
    }
  }

  function pick(entry: MenuEntry): void {
    if (entry.kind === "item" && !entry.disabled) {
      closeMenu();
      entry.action();
    }
  }

  /** Roving focus between the enabled entries of the open flyout. */
  function onFlyoutKeydown(event: KeyboardEvent): void {
    if (typeof openMenu !== "string" || paneEl === null) {
      return;
    }
    const items = [
      ...paneEl.querySelectorAll<HTMLButtonElement>("button:not([disabled])"),
    ];
    if (items.length === 0) {
      return;
    }
    const index = items.indexOf(document.activeElement as HTMLButtonElement);
    if (event.key === "ArrowDown") {
      event.preventDefault();
      items[(index + 1) % items.length]?.focus();
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      items[(index - 1 + items.length) % items.length]?.focus();
    } else if (event.key === "Home") {
      event.preventDefault();
      items[0].focus();
    } else if (event.key === "End") {
      event.preventDefault();
      items[items.length - 1].focus();
    } else if (event.key === "Escape") {
      event.preventDefault();
      const id: string = openMenu;
      closeMenu();
      menuButtonFor(id)?.focus();
    }
  }

  /** Closes on Escape anywhere and keeps Tab focus from escaping the flyout. */
  function onWindowKeydown(event: KeyboardEvent): void {
    if (typeof openMenu !== "string") {
      return;
    }
    if (event.key === "Escape") {
      event.preventDefault();
      const id = openMenu;
      closeMenu();
      menuButtonFor(id)?.focus();
    } else if (event.key === "Tab") {
      // Close, but hand the focus back to the menubar button instead of
      // dropping it on <body>.
      event.preventDefault();
      const id = openMenu;
      closeMenu();
      menuButtonFor(id)?.focus();
    }
  }

  /** Closes when a pointer press lands anywhere outside the bar. */
  function onWindowPointerdown(event: PointerEvent): void {
    const insideBar =
      event.target instanceof Element && (barEl?.contains(event.target) ?? false);
    if (openMenu !== false && !insideBar) {
      closeMenu();
    }
  }

  /**
   * True when a flyout under `button` would leave the viewport. Both branches
   * measure the edge the flyout starts from — the button's left side in LTR,
   * its right side in RTL — because the panel extends toward the inline end.
   */
  function overflowsInlineEnd(button: HTMLButtonElement): boolean {
    const rect = button.getBoundingClientRect();
    return direction() === "rtl"
      ? rect.left - MENU_FLYOUT_WIDTH < 0
      : rect.right + MENU_FLYOUT_WIDTH > window.innerWidth;
  }

  function menuButtonFor(id: string): HTMLButtonElement | null {
    return (
      barEl?.querySelector<HTMLButtonElement>(
        `button[data-menu-id="${CSS.escape(id)}"]`,
      ) ?? null
    );
  }

  /** Double click on drag surfaces (not on menus) achieves maximize/restore. */
  function onBarDblclick(event: MouseEvent): void {
    const target = event.target;
    if (
      target === barEl ||
      (target instanceof HTMLElement && target.hasAttribute("data-tauri-drag-region"))
    ) {
      toggleMaximize();
    }
  }

  /** Focuses the first enabled entry right after a flyout appears. */
  $effect(() => {
    if (typeof openMenu === "string" && paneEl !== null) {
      const first = paneEl.querySelectorAll<HTMLButtonElement>(
        "button:not([disabled])",
      )[0];
      first?.focus();
    }
  });
</script>

<svelte:window onpointerdown={onWindowPointerdown} onkeydown={onWindowKeydown} />

<!--
  The title bar also acts as Tauri's custom drag region (`data-tauri-drag-region`),
  so pointerdown/dblclick here are mouse-only interactions by design.
-->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<header
  bind:this={barEl}
  class="top-bar"
  class:hidden={$chromeHidden}
  class:fullscreen={$fullscreen}
  data-tauri-drag-region
  ondblclick={onBarDblclick}
>
  <span class="logo" data-tauri-drag-region>
    <BatLogo size={22} />
  </span>

  <nav class="menubar" aria-label={t("controls.menuBar")}>
    {#each menus as menu (menu.id)}
      <div class="menu-anchor">
        <button
          class="menu-btn"
          class:armed={openMenu === menu.id}
          type="button"
          title={menu.label}
          data-menu-id={menu.id}
          aria-haspopup="menu"
          aria-expanded={openMenu === menu.id}
          onclick={() => toggleMenu(menu.id)}
          onpointerenter={() => hoverIntoMenu(menu.id)}
        >
          {menu.label}
        </button>
        {#if openMenu === menu.id}
          <div class="flyout-slot" bind:this={paneEl}>
            <MenuFlyout
              entries={menu.items}
              align={slotFlipped ? "end" : "start"}
              onpick={pick}
              onkeydown={onFlyoutKeydown}
            />
          </div>
        {/if}
      </div>
    {/each}
  </nav>

  <span class="window-title">
    {$displayTitle || t("app.name")}
  </span>

  <div class="window-controls">
    <button
      class="control"
      type="button"
      title={t("topBar.minimize")}
      aria-label={t("topBar.minimize")}
      onclick={minimizeWindow}
    >
      <Minus size={14} strokeWidth={1.6} />
    </button>
    <button
      class="control"
      type="button"
      title={$maximized ? t("topBar.restore") : t("topBar.maximize")}
      aria-label={$maximized ? t("topBar.restore") : t("topBar.maximize")}
      onclick={toggleMaximize}
    >
      {#if $maximized}
        <Copy size={12} strokeWidth={1.6} />
      {:else}
        <Square size={12} strokeWidth={1.6} />
      {/if}
    </button>
    <button
      class="control close"
      type="button"
      title={`${t("topBar.close")} (Alt+F4)`}
      aria-label={t("topBar.close")}
      onclick={closeWindow}
    >
      <X size={14} strokeWidth={1.7} />
    </button>
  </div>
</header>

{#if aboutOpen}
    <AboutDialog onclose={() => (aboutOpen = false)} />
  {/if}
  {#if openUrlOpen}
    <OpenUrlDialog
      onclose={() => (openUrlOpen = false)}
      onplay={(urls) => {
        openUrlOpen = false;
        playPaths(urls);
      }}
    />
  {/if}

<style>
  .top-bar {
    position: fixed;
    top: 0;
    left: 0;
    right: 0;
    height: 40px;
    display: flex;
    align-items: center;
    gap: 2px;
    padding-inline-start: 10px;
    z-index: 30;
    background: var(--bar-fade);
    border-bottom: 1px solid var(--border);
    backdrop-filter: blur(16px);
    color: var(--text-dim);
    user-select: none;
    -webkit-user-select: none;
    transition:
      transform var(--transition-medium),
      opacity var(--transition-medium);
  }

  .top-bar.hidden {
    transform: translateY(-100%);
    opacity: 0;
    pointer-events: none;
  }

  /* Same as the control bar: over live video in fullscreen, stay glassy. */
  .top-bar.fullscreen {
    background: var(--bar-fade-soft);
    backdrop-filter: blur(8px);
  }

  .logo {
    display: inline-flex;
    align-items: center;
    padding-inline-end: 8px;
    cursor: default;
  }

  .menubar {
    display: flex;
    align-items: center;
    height: 100%;
  }

  .menu-anchor {
    position: relative;
    display: flex;
    align-items: center;
    height: 100%;
  }

  /*
   * Spans the button exactly, so the flyout inside can hang from either of
   * the button's edges (`align` on MenuFlyout) — that is what keeps a menu
   * near the viewport edge on screen in a narrow window. Zero content height,
   * so it never intercepts a click.
   */
  .flyout-slot {
    position: absolute;
    top: 100%;
    inset-inline-start: 0;
    inset-inline-end: 0;
  }

  .menu-btn {
    height: 100%;
    padding: 0 10px;
    border: none;
    background: transparent;
    color: var(--text-dim);
    font-size: 13px;
    cursor: pointer;
  }

  .menu-btn:hover,
  .menu-btn.armed {
    background: var(--hover);
    color: var(--text);
  }

  .menu-btn:focus-visible {
    outline: 1px solid var(--accent);
    outline-offset: -3px;
  }

  .window-title {
    flex: 1;
    min-width: 0;
    padding: 0 14px;
    font-size: 12.5px;
    letter-spacing: 0.01em;
    color: var(--text-dim);
    text-align: center;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    pointer-events: none;
  }

  /* Small windows have no free middle ground between the menus and the
     window controls: the title plate would overlap both, so it steps out. */
  @media (max-width: 859px) {
    .window-title {
      display: none;
    }
  }

  /*
   * Window controls stay on the trailing edge, so they mirror with the UI:
   * Windows itself puts them on the left in Arabic, and these are the same
   * three buttons in the same order (close ends up outermost). Decision
   * recorded here because it is a choice, not a CSS accident.
   */
  .window-controls {
    display: flex;
    align-items: stretch;
    height: 100%;
    margin-inline-start: auto;
    flex: none;
  }

  .control {
    width: 46px;
    border: none;
    background: transparent;
    color: var(--text-dim);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .control:hover {
    background: var(--hover);
    color: var(--text);
  }

  .control:focus-visible {
    outline: 1px solid var(--accent);
    outline-offset: -3px;
  }

  .control.close:hover {
    background: #e81123;
    color: #ffffff;
  }

  /* Reduced motion: the bar still appears and vanishes, just without travel. */
  @media (prefers-reduced-motion: reduce) {
    .top-bar {
      transition: opacity var(--transition-fast);
    }

    .top-bar.hidden {
      transform: none;
    }
  }
</style>
