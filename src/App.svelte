<script lang="ts">
  import { FolderOpen, Link2, Maximize2, Play, Plus } from "@lucide/svelte";
  import { onMount } from "svelte";
  import { motionEnter, motionPop } from "./utils/motion";
  import { expoOut } from "svelte/easing";
  import { fly } from "svelte/transition";
  import { get } from "svelte/store";

  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { onOpenFiles, takePendingOpenFiles } from "./api/open-with";
  import { setPlaylistDock } from "./api/player";
  import ControlBar from "./components/ControlBar.svelte";
  import BatLogo from "./components/BatLogo.svelte";
  import LoadingOverlay from "./components/LoadingOverlay.svelte";
  import OpenUrlDialog from "./components/OpenUrlDialog.svelte";
  import Osd from "./components/Osd.svelte";
  import PlaylistPanel from "./components/PlaylistPanel.svelte";
  import SettingsDialog from "./components/SettingsDialog.svelte";
  import SpeedChip from "./components/SpeedChip.svelte";
  import TopBar from "./components/topbar/TopBar.svelte";
  import { direction, t } from "./i18n";
  import {
    bindWindowState,
    enterMiniPlayer,
    exitFullscreen,
    exitMiniPlayer,
    fullscreen,
    miniPlayer,
    toggleFullscreen,
  } from "./stores/window";
  import { runPlaylistScenes } from "./autotest/scenes";
  import { keepChromeVisible, openUrlDialogOpen, pinChromeFocus, settingsDialogOpen } from "./stores/chrome";
  import { bindSettings } from "./stores/settings";
  import { bindHistory, recent } from "./stores/history";
  import { bindPlaylist, playPaths, playlistDockWidth, playlistOpen } from "./stores/playlist";
  import {
    bindPlayerEvents,
    idle,
    loading,
    mediaLoaded,
    muted,
    notice,
  } from "./stores/player";
  import {
    cycleAudioTrack,
    cycleLoop,
    cycleSubtitleTrack,
    nextTrack,
    prevTrack,
    stepFrame,
    resetSpeed,
    seekRelative,
    stepSpeed,
    stepVolume,
    stopPlayback,
    takeSnapshot,
    toggleMute,
    togglePlaylist,
    togglePlayPause,
    toggleShuffle,
  } from "./utils/actions";
  import {
    displayName,
    isMediaPath,
    openMediaPath,
    pickAndOpenFolder,
    pickAndOpenMedia,
    playDroppedSources,
    startProgressSaver,
  } from "./utils/media";

  /** True while files are dragged over the window (drop preview). */
  let draggingFiles = $state(false);
  let contextMenu = $state<{ x: number; y: number } | null>(null);
  let playlistDockFrame: number | null = null;
  let pendingDockWidth = 0;

  function syncPlaylistDock(width: number): void {
    pendingDockWidth = width;
    if (playlistDockFrame !== null) return;
    playlistDockFrame = requestAnimationFrame(() => {
      playlistDockFrame = null;
      void setPlaylistDock(pendingDockWidth).catch((error: unknown) => {
        console.error("Could not resize the video for the playlist", error);
      });
    });
  }

  /**
   * One pipeline for every external path arrival — drag-and-drop, the OS
   * "Open with" boot pull and second-launch forwards alike: files and
   * folders expand Rust-side into a sorted media queue and play; subtitle
   * (or unknown) paths keep the attach/fail notices.
   */
  function playDroppedOrAttach(paths: string[]): void {
    void (async () => {
      if (await playDroppedSources(paths)) {
        return;
      }
      const [first] = paths;
      if (first !== undefined) {
        await openMediaPath(first);
      }
    })();
  }

  /** Notice plate motion: same reduced-motion arm as the other surfaces. */
  const noticeReducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  onMount(() => {
    const cleanups: Array<() => void> = [];
    let disposed = false;
    const trackCleanup = (fn: () => void): void => {
      if (disposed) {
        fn();
      } else {
        cleanups.push(fn);
      }
    };

    const syncDockFromState = (): void => {
      const active = get(playlistOpen) && !get(miniPlayer);
      syncPlaylistDock(active ? get(playlistDockWidth) : 0);
    };

    void (async () => {
      // First round trip on purpose: the persisted theme and language land on
      // <html> before anything else paints, so a light-theme boot does not
      // flash the dark palette first.
      await bindSettings();
      if (disposed) return;
      trackCleanup(await bindPlayerEvents());
      trackCleanup(await bindWindowState());
      trackCleanup(await bindHistory());
      // Restore the persisted queue before the "Open with" boot pull: a
      // launch that opens files must replace what the restore puts back.
      await bindPlaylist();
      if (disposed) return;
      // OS "Open with". Subscribe BEFORE the boot pull: the pull flips later
      // arrivals from queued to pushed, so the listener must exist first.
      trackCleanup(await onOpenFiles((paths) => playDroppedOrAttach(paths)));
      const pendingFiles = await takePendingOpenFiles();
      if (pendingFiles.length > 0) {
        playDroppedOrAttach(pendingFiles);
      }
      trackCleanup(playlistOpen.subscribe(syncDockFromState));
      trackCleanup(miniPlayer.subscribe(syncDockFromState));
      trackCleanup(
        playlistDockWidth.subscribe(() => {
          if (get(playlistOpen) && !get(miniPlayer)) {
            syncDockFromState();
          }
        }),
      );
      trackCleanup(() => {
        if (playlistDockFrame !== null) cancelAnimationFrame(playlistDockFrame);
      });
      // Resume saves on a timer so a crash mid-file still resumes nearby.
      trackCleanup(startProgressSaver());
      // Playlist-scene harness (scripts/autotest.ps1): dormant without
      // BATPLAYER_AUTOTEST_SCENE; see src/autotest/scenes.ts.
      void runPlaylistScenes();
      trackCleanup(
        await getCurrentWebview().onDragDropEvent((event) => {
          switch (event.payload.type) {
            case "enter":
              draggingFiles = true;
              break;
            case "over":
              draggingFiles = true;
              break;
            case "drop": {
              draggingFiles = false;
              playDroppedOrAttach(event.payload.paths);
              break;
            }
            case "leave":
              draggingFiles = false;
              break;
          }
        }),
      );
    })();

    return () => {
      disposed = true;
      for (const cleanup of cleanups) {
        cleanup();
      }
    };
  });

  function isTypingTarget(target: EventTarget | null): boolean {
    return (
      target instanceof HTMLInputElement ||
      target instanceof HTMLTextAreaElement ||
      target instanceof HTMLSelectElement ||
      (target instanceof HTMLElement &&
        (target.isContentEditable || target.getAttribute("role") === "textbox"))
    );
  }

  /** Buttons, menu items and links activate on Space natively — never hijack it. */
  function ownsSpace(target: EventTarget | null): boolean {
    return (
      target instanceof Element &&
      target.closest("button, [role='menuitem'], a[href]") !== null
    );
  }

  function onKeydown(event: KeyboardEvent): void {
    if (event.key === "Escape" && contextMenu !== null) {
      event.preventDefault();
      contextMenu = null;
      return;
    }

    if (event.defaultPrevented || isTypingTarget(event.target)) {
      return;
    }

    if (event.key === " " && ownsSpace(event.target)) {
      return;
    }

    const playingNow = $mediaLoaded && !$idle;

    // Ctrl/meta bindings (VLC: Ctrl+O open, Ctrl+Up/Down volume,
    // Ctrl+Left/Right large jumps, Ctrl+Alt even larger ones).
    if (event.ctrlKey || event.metaKey) {
      switch (event.code) {
        case "Comma":
          if (!event.shiftKey && !event.altKey) {
            event.preventDefault();
            settingsDialogOpen.update((v) => !v);
          }
          return;
        case "KeyO":
          if (!event.shiftKey && !event.altKey) {
            event.preventDefault();
            void pickAndOpenMedia();
          }
          return;
        case "KeyL":
          if (!event.altKey) {
            event.preventDefault();
            void togglePlaylist();
          }
          return;
        case "ArrowUp":
          if (!event.altKey) {
            event.preventDefault();
            void stepVolume(5);
          }
          return;
        case "ArrowDown":
          if (!event.altKey) {
            event.preventDefault();
            void stepVolume(-5);
          }
          return;
        case "ArrowLeft":
        case "ArrowRight": {
          const delta = event.code === "ArrowLeft" ? -1 : 1;
          const jump = event.altKey ? 300 : 60;
          if (playingNow && !event.shiftKey) {
            event.preventDefault();
            void seekRelative(delta * jump);
          }
          return;
        }
        default:
          return;
      }
    }

    // VLC keys match lowercase letters only; normalizing here also fixes
    // Shift+letter chords never firing (Shift+S snapshot, Shift+K pause).
    const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;

    if (key === "F11") {
      event.preventDefault();
      void toggleFullscreen();
      return;
    }

    // VLC seek distances: Shift ±3s, Alt ±10s, Ctrl ±60s, Ctrl+Alt ±300s.
    // Plain arrows use VLC's short jump (10s).
    if (key === "ArrowLeft" || key === "ArrowRight") {
      if (!playingNow) {
        return;
      }
      event.preventDefault();
      const delta = key === "ArrowLeft" ? -1 : 1;
      const jump = event.shiftKey ? 3 : 10;
      void seekRelative(delta * jump);
      return;
    }

    switch (key) {
      case " ":
      case "k":
        event.preventDefault();
        void togglePlayPause();
        return;
      case "f":
        event.preventDefault();
        void toggleFullscreen();
        return;
      case "Escape":
        event.preventDefault();
        // A load in flight claims Escape first: pressing it again leaves
        // fullscreen, so a hung open never traps the user.
        if ($loading) {
          void stopPlayback();
        } else {
          void exitFullscreen();
        }
        return;
      case "m":
        void toggleMute();
        return;
      case "s":
        if (event.shiftKey && playingNow) {
          void takeSnapshot();
        } else if (!event.shiftKey) {
          void stopPlayback();
        }
        return;
      case "e":
        if (playingNow) {
          void stepFrame(1);
        }
        return;
      case "a":
        if (playingNow) {
          void cycleAudioTrack();
        }
        return;
      case "b":
        // VLC: audio track cycle binds to b rather than a.
        if (playingNow) {
          void cycleAudioTrack();
        }
        return;
      case "v":
        if (playingNow) {
          void cycleSubtitleTrack();
        }
        return;
      case "n":
        void nextTrack();
        return;
      case "p":
        void prevTrack();
        return;
      case "l":
        event.preventDefault();
        void cycleLoop();
        return;
      case "r":
        void toggleShuffle();
        return;
      case "[":
        if (playingNow) {
          void stepSpeed(-0.25);
        }
        return;
      case "]":
        if (playingNow) {
          void stepSpeed(0.25);
        }
        return;
      case "=":
        if (playingNow) {
          void resetSpeed();
        }
        return;
      case "+":
        // VLC: plus/minus change speed; brackets make fine adjustments.
        if (playingNow) {
          void stepSpeed(1);
        }
        return;
      case "-":
        if (playingNow) {
          void stepSpeed(-1);
        }
        return;
      case ",":
        if (playingNow) {
          void stepFrame(-1);
        }
        return;
      case ".":
        if (playingNow) {
          void stepFrame(1);
        }
        return;
      case "Backspace":
        if (playingNow) {
          void resetSpeed();
        }
        return;
      case "ArrowUp":
        event.preventDefault();
        void stepVolume(5);
        return;
      case "ArrowDown":
        event.preventDefault();
        void stepVolume(-5);
        return;
      default:
        break;
    }
  }

  function onContextMenu(event: MouseEvent): void {
    // Always suppress the native WebView2 browser context menu across the app.
    event.preventDefault();
    if (
      isTypingTarget(event.target) ||
      (event.target instanceof Element &&
        (event.target.closest(".player-context-menu") ||
          event.target.closest("dialog, .backdrop")))
    ) {
      contextMenu = null;
      return;
    }
    const menuWidth = 224;
    const menuHeight = 470;
    // The menu opens from the pointer toward the inline end (rightwards in
    // LTR, leftwards in RTL) and `x` is the offset of that edge, so the same
    // clamp keeps it inside the window in both directions.
    const fromInlineStart =
      direction() === "rtl" ? window.innerWidth - event.clientX : event.clientX;
    contextMenu = {
      x: Math.max(8, Math.min(fromInlineStart, window.innerWidth - menuWidth - 8)),
      y: Math.max(8, Math.min(event.clientY, window.innerHeight - menuHeight - 8)),
    };
  }

  function closeContextMenuOnOutside(event: PointerEvent): void {
    if (
      event.target instanceof Element &&
      event.target.closest(".player-context-menu") !== null
    ) {
      return;
    }
    contextMenu = null;
  }

  function runContextAction(action: () => unknown): void {
    contextMenu = null;
    void action();
  }

  /** Double-clicking the video toggles fullscreen, as in every player. */
  function onStageDblclick(): void {
    void toggleFullscreen();
  }

  /**
   * Wheel over the video steps the volume (a BatPlayer extension, noted in
   * the keyboard table): hands never leave the playback area. Only discrete
   * notches react, so touchpads do not sweep the volume away. No
   * preventDefault: the stage cannot scroll, and Svelte's delegated wheel
   * listeners are passive.
   */
  function onStageWheel(event: WheelEvent): void {
    if (Math.abs(event.deltaY) < 10) {
      return;
    }
    void stepVolume(event.deltaY < 0 ? 2 : -2);
  }

  /**
   * Keyboard focus inside a bar holds it open (Pointer focus after a click
   * must not, or the bars would never auto-hide during playback).
   */
  function onFocusIn(event: FocusEvent): void {
    const target = event.target;
    pinChromeFocus(
      target instanceof Element &&
        target.matches(":focus-visible") &&
        target.closest(".top-bar, .control-bar") !== null,
    );
  }

  function onFocusOut(event: FocusEvent): void {
    const target = event.target;
    if (target instanceof Element && target.closest(".top-bar, .control-bar") !== null) {
      pinChromeFocus(false);
    }
  }
</script>
<svelte:window
  onkeydown={onKeydown}
  oncontextmenu={onContextMenu}
  onpointerdown={closeContextMenuOnOutside}
  onpointermove={keepChromeVisible}
  onfocusin={onFocusIn}
  onfocusout={onFocusOut}
/>

<!--
  The video fills the whole client area (native child window behind this
  transparent webview), so the bars are overlays and the stage itself must
  stay see-through.
-->
<div class="app" class:mini-player={$miniPlayer}>
  <TopBar />

  <!--
    While no media is loaded (`tinted`) the stage paints the theme background
    itself: the native surface behind it stays near-black by design, which is
    the right look in the dark theme but wrong under the light palette.
    The tint must vanish as soon as a file loads — this webview sits *above*
    the video, and an opaque stage would cover the picture.
  -->
  <main
    class="stage"
    class:tinted={!$mediaLoaded}
    style:width={$playlistOpen && !$miniPlayer
      ? `calc(100% - ${$playlistDockWidth}px)`
      : "100%"}
    aria-label={t("video.areaLabel")}
    ondblclick={onStageDblclick}
    onwheel={onStageWheel}
  >
    <div class="idle-mark" class:visible={$idle}>
      <span class="idle-logo"><BatLogo size={104} /></span>
      <p class="idle-hint">{t("idle.hint")}</p>
      {#if $idle}
        <div class="idle-actions">
          <button
            type="button"
            class="idle-btn primary"
            use:motionPop
            onclick={() => void pickAndOpenMedia()}
          >
            <Plus size={14} strokeWidth={2.2} />
            <span>{t("idle.openFile")}</span>
          </button>
          <button
            type="button"
            class="idle-btn"
            use:motionPop
            onclick={() => openUrlDialogOpen.set(true)}
          >
            <Link2 size={14} strokeWidth={2} />
            <span>{t("idle.openUrl")}</span>
          </button>
          <button
            type="button"
            class="idle-btn"
            use:motionPop
            onclick={() => void pickAndOpenFolder()}
          >
            <FolderOpen size={14} strokeWidth={2} />
            <span>{t("idle.openFolder")}</span>
          </button>
        </div>
        {#if $recent.length > 0}
          <div class="idle-recent">
            <span class="recent-label">{t("idle.recent")}</span>
            <div class="recent-list">
              {#each $recent.slice(0, 3) as entry (entry.path)}
                <button
                  type="button"
                  class="recent-item"
                  title={entry.path}
                  onclick={() =>
                    void (isMediaPath(entry.path)
                      ? playPaths([entry.path])
                      : openMediaPath(entry.path))}
                >
                  <Play size={11} fill="currentColor" strokeWidth={2} />
                  <span>{displayName(entry.path)}</span>
                </button>
              {/each}
            </div>
          </div>
        {/if}
      {/if}
    </div>

    {#if $notice !== null}
      <div class="notice-slot">
        <div
          class="notice"
          class:error={$notice.kind === "error"}
          role={$notice.kind === "error" ? "alert" : "status"}
          in:fly={{
            y: noticeReducedMotion ? 0 : 6,
            duration: noticeReducedMotion ? 110 : 180,
            easing: expoOut,
          }}
          out:fly={{ y: noticeReducedMotion ? 0 : 4, duration: 110 }}
        >
          {$notice.text}
        </div>
      </div>
    {/if}
  </main>

  <LoadingOverlay />
  <ControlBar />
  <PlaylistPanel />
  <Osd />
  <SpeedChip />

  {#if $miniPlayer}
    <div class="mini-drag-region" data-tauri-drag-region aria-hidden="true">
      <span data-tauri-drag-region></span>
    </div>
    <button
      class="mini-exit"
      type="button"
      title={t("controls.exitMiniPlayer")}
      aria-label={t("controls.exitMiniPlayer")}
      use:motionPop
      onclick={() => void exitMiniPlayer()}
    >
      <Maximize2 size={14} strokeWidth={1.9} />
    </button>
  {/if}

  {#if contextMenu !== null}
    <div
      class="player-context-menu"
      role="menu"
      aria-label={t("video.areaLabel")}
      style:inset-inline-start="{contextMenu.x}px"
      style:top="{contextMenu.y}px"
      use:motionEnter={{ y: 6, scale: 0.96, duration: 0.16 }}
      oncontextmenu={(event) => event.preventDefault()}
    >
      <button role="menuitem" title={`${t("menu.playPause")} (Space)`} disabled={!$mediaLoaded} onclick={() => runContextAction(togglePlayPause)}>
        {t("menu.playPause")}
      </button>
      <button role="menuitem" title={`${t("menu.stop")} (S)`} disabled={!$mediaLoaded} onclick={() => runContextAction(stopPlayback)}>
        {t("menu.stop")}
      </button>
      <button role="menuitem" title={`${t("menu.previous")} (P)`} disabled={!$mediaLoaded} onclick={() => runContextAction(prevTrack)}>
        {t("menu.previous")}
      </button>
      <button role="menuitem" title={`${t("menu.next")} (N)`} disabled={!$mediaLoaded} onclick={() => runContextAction(nextTrack)}>
        {t("menu.next")}
      </button>
      <div class="context-divider" role="separator"></div>
      <button role="menuitem" title={`${t("controls.slower")} ([ / -)`} disabled={!$mediaLoaded} onclick={() => runContextAction(() => stepSpeed(-0.25))}>
        {t("controls.slower")}
      </button>
      <button role="menuitem" title={`${t("menu.resetSpeed")} (=)`} disabled={!$mediaLoaded} onclick={() => runContextAction(resetSpeed)}>
        {t("menu.resetSpeed")}
      </button>
      <button role="menuitem" title={`${t("controls.faster")} (] / +)`} disabled={!$mediaLoaded} onclick={() => runContextAction(() => stepSpeed(0.25))}>
        {t("controls.faster")}
      </button>
      <div class="context-divider" role="separator"></div>
      <button role="menuitem" title={`${t($muted ? "menu.unmute" : "menu.mute")} (M)`} disabled={!$mediaLoaded} onclick={() => runContextAction(toggleMute)}>
        {t($muted ? "menu.unmute" : "menu.mute")}
      </button>
      <button role="menuitem" title={`${t("menu.audioTrack")} (B)`} disabled={!$mediaLoaded} onclick={() => runContextAction(cycleAudioTrack)}>
        {t("menu.audioTrack")}
      </button>
      <button role="menuitem" title={`${t("menu.subtitleTrack")} (V)`} disabled={!$mediaLoaded} onclick={() => runContextAction(cycleSubtitleTrack)}>
        {t("menu.subtitleTrack")}
      </button>
      <div class="context-divider" role="separator"></div>
      <button role="menuitem" title={`${t("menu.snapshot")} (Shift+S)`} disabled={!$mediaLoaded} onclick={() => runContextAction(takeSnapshot)}>
        {t("menu.snapshot")}
      </button>
      <button role="menuitem" title={`${t("menu.playlist")} (Ctrl+L)`} onclick={() => runContextAction(togglePlaylist)}>
        {t("menu.playlist")}
      </button>
      <button role="menuitem" title={t("controls.miniPlayer")} disabled={!$mediaLoaded} onclick={() => runContextAction(() => void enterMiniPlayer())}>
        {t("controls.miniPlayer")}
      </button>
      <button role="menuitem" title={`${t($fullscreen ? "menu.leaveFullscreen" : "menu.fullscreen")} (F)`} onclick={() => runContextAction(() => toggleFullscreen())}>
        {t($fullscreen ? "menu.leaveFullscreen" : "menu.fullscreen")}
      </button>
    </div>
  {/if}

  {#if draggingFiles}
    <div class="drop-overlay" aria-hidden="true">
      <p>{t("drop.overlay")}</p>
    </div>
  {/if}

  {#if $openUrlDialogOpen}
    <OpenUrlDialog
      onclose={() => openUrlDialogOpen.set(false)}
      onplay={(urls) => {
        openUrlDialogOpen.set(false);
        playPaths(urls);
      }}
    />
  {/if}

  {#if $settingsDialogOpen}
    <SettingsDialog onclose={() => settingsDialogOpen.set(false)} />
  {/if}
</div>

<style>
  .app {
    height: 100%;
    background: transparent;
  }

  :global(.mini-player .top-bar),
  :global(.mini-player .playlist-panel) {
    display: none !important;
  }

  .mini-exit {
    position: fixed;
    top: 5px;
    inset-inline-end: 5px;
    z-index: 45;
    display: grid;
    width: 22px;
    height: 22px;
    padding: 3px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--floating);
    color: var(--text);
    cursor: pointer;
  }

  .mini-exit :global(svg) {
    width: 14px;
    height: 14px;
  }

  .mini-exit:hover { color: var(--accent); }

  .mini-drag-region {
    position: fixed;
    top: 5px;
    left: 50%;
    z-index: 44;
    display: grid;
    width: 72px;
    height: 18px;
    place-items: center;
    transform: translateX(-50%);
    border: 1px solid var(--border-strong);
    border-radius: 999px;
    background: var(--floating);
    cursor: move;
  }

  .mini-drag-region span {
    width: 26px;
    height: 3px;
    border-radius: 999px;
    background: var(--handle);
  }

  .player-context-menu {
    position: fixed;
    z-index: 80;
    display: flex;
    flex-direction: column;
    width: 224px;
    max-height: calc(100vh - 16px);
    overflow-y: auto;
    padding: 5px;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--menu-surface);
    color: var(--text);
    box-shadow: var(--shadow-lg);
    backdrop-filter: blur(16px);
  }

  .player-context-menu button {
    min-height: 30px;
    padding: 5px 9px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: start;
    cursor: pointer;
  }

  .player-context-menu button:hover:enabled,
  .player-context-menu button:focus-visible {
    outline: none;
    background: var(--hover);
    color: var(--accent);
  }

  .player-context-menu button:disabled {
    opacity: 0.42;
    cursor: default;
  }

  .context-divider {
    height: 1px;
    margin: 4px 5px;
    background: var(--border);
  }

  .stage {
    height: 100%;
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  /* Over the native surface (rgb(10,10,12) — exactly the tuned dark --bg),
     the tint is a no-op in the dark theme and the whole light-theme change
     in the light one. */
  .stage.tinted {
    background: var(--bg);
  }

  /* Idle watermark: bat mark + hint, fading back in whenever there is no file */
  .idle-mark {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 20px;
    opacity: 0;
    transform: translateY(8px);
    transition:
      opacity var(--transition-medium),
      transform var(--transition-medium);
  }

  .idle-mark.visible {
    opacity: 1;
    transform: none;
  }

  /* The artwork itself stays a faint watermark; the hint next to it carries
     the actual contrast (dimming the whole mark buried it below 3:1). */
  .idle-logo {
    opacity: 0.5;
  }

  /* The gold artwork disappears against a light stage; key it to the ink
     instead. brightness(0) flattens every hue to pure black while keeping
     the PNG's keyed-out transparency. */
  :global([data-theme="light"]) .idle-logo :global(.bat-logo) {
    filter: brightness(0);
  }

  .idle-hint {
    margin: 0;
    font-size: 14px;
    letter-spacing: 0.02em;
    /* Follows the tinted idle stage: --on-video-dim flips with the theme. */
    color: var(--on-video-dim);
  }

  .idle-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 8px;
  }

  .idle-btn {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 7px 14px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--bg-elevated);
    color: var(--text);
    font: inherit;
    font-size: 12.5px;
    cursor: pointer;
    transition: border-color var(--transition-fast), background var(--transition-fast), color var(--transition-fast);
  }

  .idle-btn:hover,
  .idle-btn:focus-visible {
    border-color: var(--accent-soft);
    background: var(--hover);
    color: var(--accent);
    outline: none;
  }

  .idle-btn.primary {
    border-color: transparent;
    background: var(--accent);
    color: var(--accent-text);
    font-weight: 600;
  }

  .idle-btn.primary:hover,
  .idle-btn.primary:focus-visible {
    filter: brightness(1.06);
    background: var(--accent);
    color: var(--accent-text);
  }

  .idle-recent {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    margin-top: 6px;
    max-width: min(440px, 80vw);
  }

  .recent-label {
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--text-faint);
  }

  .recent-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    width: 100%;
  }

  .recent-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 5px 12px;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-dim);
    font: inherit;
    font-size: 12px;
    text-align: start;
    cursor: pointer;
    transition: background var(--transition-fast), color var(--transition-fast), border-color var(--transition-fast);
  }

  .recent-item :global(svg) {
    flex: none;
    color: var(--accent);
    opacity: 0.7;
  }

  .recent-item span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .recent-item:hover,
  .recent-item:focus-visible {
    border-color: var(--border);
    background: var(--hover-soft);
    color: var(--text);
    outline: none;
  }

  /* The slot centers and anchors the plate; the plate itself is what the
     svelte transition flies in and out, so the centering transform never
     fights the animation's own transform (the old keyframe needed -50%
     baked into every frame). */
  .notice-slot {
    position: fixed;
    bottom: 82px;
    left: 50%;
    transform: translateX(-50%);
    max-width: min(560px, 80vw);
    z-index: 40;
  }

  .notice {
    padding: 10px 16px;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    color: var(--text);
    font-size: 13px;
    white-space: normal;
    overflow-wrap: anywhere;
    box-shadow: var(--shadow-md);
  }

  .notice.error {
    border-color: var(--danger-line);
    color: var(--danger);
  }

  .drop-overlay {
    position: fixed;
    inset: 10px;
    display: flex;
    align-items: center;
    justify-content: center;
    border: 2px dashed var(--accent);
    border-radius: var(--radius-md);
    background: var(--overlay);
    color: var(--accent);
    font-size: 20px;
    letter-spacing: 0.04em;
    z-index: 60;
    pointer-events: none;
  }

  /* Reduced motion: state changes stay, travel goes. */
  @media (prefers-reduced-motion: reduce) {
    .idle-mark {
      transform: none;
      transition: opacity var(--transition-fast);
    }
  }
</style>
