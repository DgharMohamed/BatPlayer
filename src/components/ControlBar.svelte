<script lang="ts">
  import {
    Camera,
    Captions,
    Check,
    ListMusic,
    Maximize2,
    Minimize2,
    Music,
    Pause,
    PictureInPicture2,
    Play,
    Plus,
    RotateCcw,
    SkipBack,
    SkipForward,
    SlidersHorizontal,
    Square,
    Volume2,
    VolumeX,
  } from "@lucide/svelte";
  import { direction, t } from "../i18n";
  import { motionPop } from "../utils/motion";
  import {
    nextTrack,
    prevTrack,
    report,
    seekAbsolute,
    selectAudioTrack,
    selectSubtitleTrack,
    shiftAudioDelay,
    shiftSubDelay,
    stopPlayback,
    resetSpeed,
    stepSpeed,
    takeSnapshot,
    toggleMute,
    togglePlaylist,
    togglePlayPause,
    trackName,
  } from "../utils/actions";
  import { setVolume } from "../api/player";
  import { pickAndAttachSubtitle } from "../utils/media";
  import { chromeHidden, pinChrome, settingsDialogOpen } from "../stores/chrome";
  import { abLoopA, abLoopB, allBookmarks } from "../stores/features";
  import {
    audioTracks,
    bufferedTime,
    chapters,
    currentPath,
    currentTime,
    duration,
    eofReached,
    idle,
    mediaLoaded,
    muted,
    paused,
    speed,
    subtitleTracks,
    volume,
  } from "../stores/player";
  import { loopMode, playlistIndex, playlistItems, playlistOpen } from "../stores/playlist";
  import { enterMiniPlayer, fullscreen, miniPlayer, toggleFullscreen } from "../stores/window";
  import { formatTime } from "../utils/time";

  /** Live (uncommitted) seek position while the range element is dragged. */
  let dragValue = $state<number | null>(null);
  /** Pointer position over the seek bar (0..1), or null when the pointer is away. */
  let hoverRatio = $state<number | null>(null);

  let workable = $derived($mediaLoaded && !$idle);
  /** True in RTL locales: the seek timeline grows leftward, zero on the right. */
  const rtl = $derived(direction() === "rtl");
  /** Next enabled unless the un-looped queue's end is reached. */
  let canNext = $derived(
    $playlistItems.length > 0 &&
      ($playlistIndex < $playlistItems.length - 1 || $loopMode === "all" || $playlistIndex < 0),
  );
  const timeLabel = $derived(
    `${formatTime(dragValue ?? $currentTime)} / ${formatTime($duration)}`,
  );
  const seekStep = $derived(
    $duration > 0 ? Math.min(1, Math.max(0.05, $duration / 600)) : 0.1,
  );
  /** Played share of the bar, painted as the accent fill. */
  const playedPercent = $derived(
    $duration > 0
      ? Math.min(100, Math.max(0, ((dragValue ?? $currentTime) / $duration) * 100))
      : 0,
  );
  /** Volume share of the bar's 130% mpv ceiling. */
  const volumePercent = $derived(Math.min(100, Math.max(0, ($volume / 130) * 100)));
  /** Hover tooltip position, kept just inside the bar edges. */
  const tipPercent = $derived(
    hoverRatio === null ? 0 : Math.min(99, Math.max(1, hoverRatio * 100)),
  );
  /** Buffered/cached share of the seek bar (network streams). */
  const bufferedPercent = $derived(
    $duration > 0
      ? Math.min(100, Math.max(playedPercent, ($bufferedTime / $duration) * 100))
      : 0,
  );
  /** Hovered timestamp in seconds (RTL-aware). */
  const hoverSeconds = $derived(
    hoverRatio === null ? 0 : (rtl ? 1 - hoverRatio : hoverRatio) * $duration,
  );
  /** Chapter name at the hovered timestamp, if the file has chapters. */
  const hoveredChapter = $derived.by(() => {
    if (hoverRatio === null || $chapters.length === 0) return null;
    let found: { title: string | null; time: number } | null = null;
    for (const ch of $chapters) {
      if (ch.time <= hoverSeconds) found = ch;
      else break;
    }
    return found;
  });

  const currentBookmarks = $derived(
    $currentPath ? ($allBookmarks[$currentPath] ?? []) : [],
  );

  /** Which quick track popover is open ("audio" | "sub" | null). */
  let openPopover = $state<"audio" | "sub" | null>(null);

  function togglePopover(kind: "audio" | "sub"): void {
    openPopover = openPopover === kind ? null : kind;
    pinChrome(openPopover !== null);
  }

  function closePopover(): void {
    if (openPopover !== null) {
      openPopover = null;
      pinChrome(false);
    }
  }

  function onSeekInput(event: Event): void {
    dragValue = Number((event.target as HTMLInputElement).value);
  }

  function onSeekCommit(event: Event): void {
    const value = Number((event.target as HTMLInputElement).value);
    dragValue = null;
    if (Number.isFinite(value)) {
      void seekAbsolute(value);
    }
  }

  /** Tracks the pointer across the seek bar so the time tooltip can follow it. */
  function onSeekHover(event: PointerEvent): void {
    if (!workable) return;
    const rect = (event.currentTarget as HTMLInputElement).getBoundingClientRect();
    if (rect.width <= 0) return;
    hoverRatio = Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width));
  }

  function onSeekLeave(): void {
    hoverRatio = null;
  }

  function onVolumeInput(event: Event): void {
    const value = Math.round(Number((event.target as HTMLInputElement).value));
    void report(() => setVolume(value));
  }
</script>

<!--
  Both bars pin their visibility while the pointer is over them, so a
  stationary cursor never lets the controls slide away mid-interaction.
-->
<svelte:window
  onpointerdown={(event) => {
    if (
      openPopover !== null &&
      !(event.target instanceof Element && event.target.closest(".popover-anchor"))
    ) {
      closePopover();
    }
  }}
  onkeydown={(event) => {
    if (event.key === "Escape" && openPopover !== null) {
      event.preventDefault();
      closePopover();
    }
  }}
/>

<footer
  class="control-bar"
  class:hidden={$chromeHidden}
  class:fullscreen={$fullscreen}
  class:mini={$miniPlayer}
  onpointerenter={() => pinChrome(true)}
  onpointerleave={() => {
    if (openPopover === null) pinChrome(false);
  }}
>
  <div class="seek">
    {#if bufferedPercent > playedPercent && workable}
      <div
        class="buffer-fill"
        class:rtl
        style:width="{bufferedPercent}%"
        aria-hidden="true"
      ></div>
    {/if}
    {#if $duration > 0 && $abLoopA !== null && $abLoopB !== null && workable}
      <div
        class="ab-range"
        style:inset-inline-start="{(Math.min($abLoopA, $abLoopB) / $duration) * 100}%"
        style:width="{(Math.abs($abLoopB - $abLoopA) / $duration) * 100}%"
        aria-hidden="true"
      ></div>
    {/if}
    {#if $duration > 0 && currentBookmarks.length > 0 && workable}
      <div class="bookmark-marks" aria-hidden="true">
        {#each currentBookmarks as bm (bm.id)}
          {#if bm.time > 0 && bm.time < $duration}
            <span
              class="bookmark-dot"
              style:inset-inline-start="{(bm.time / $duration) * 100}%"
            ></span>
          {/if}
        {/each}
      </div>
    {/if}
    {#if $duration > 0 && $chapters.length > 0 && workable}
      <div class="chapter-marks" aria-hidden="true">
        {#each $chapters as chapter (chapter.time)}
          {#if chapter.time > 0 && chapter.time < $duration}
            <span
              class="chapter-tick"
              style:inset-inline-start="{(chapter.time / $duration) * 100}%"
            ></span>
          {/if}
        {/each}
      </div>
    {/if}
    <input
      class="seek-bar"
      class:rtl
      dir={rtl ? "rtl" : "ltr"}
      type="range"
      min="0"
      max={$duration}
      step={seekStep}
      value={dragValue ?? $currentTime}
      style="--progress: {playedPercent}%"
      aria-label={t("controls.seekBar")}
      aria-valuetext={timeLabel}
      disabled={!workable}
      onpointermove={onSeekHover}
      onpointerleave={onSeekLeave}
      oninput={onSeekInput}
      onchange={onSeekCommit}
    />
    {#if hoverRatio !== null && $duration > 0 && workable}
      <div class="seek-tip" style="left: {tipPercent}%">
        {#if hoveredChapter}
          <span class="tip-chapter">{hoveredChapter.title?.trim() || t("controls.chapter")}</span>
          <span class="tip-sep">·</span>
        {/if}
        {formatTime(hoverSeconds)}
      </div>
    {/if}
  </div>

  <div class="button-row">
    <div class="group">
      <button
        class="speed-control"
        type="button"
        disabled={!workable || $speed <= 0.25}
        title={`${t("controls.slower")} ([ / -)`}
        aria-label={t("controls.slower")}
        onclick={() => void stepSpeed(-0.25)}
      >−</button>
      <button
        class="speed-value"
        type="button"
        disabled={!workable}
        title={`${t("controls.normalSpeed")} (=)`}
        aria-label={t("controls.normalSpeed")}
        onclick={() => void resetSpeed()}
      >{$speed.toFixed(2)}×</button>
      <button
        class="speed-control"
        type="button"
        disabled={!workable || $speed >= 4}
        title={`${t("controls.faster")} (] / +)`}
        aria-label={t("controls.faster")}
        onclick={() => void stepSpeed(0.25)}
      >+</button>
      <button
        class="icon-btn"
        class:mirror={rtl}
        type="button"
        disabled={$playlistItems.length === 0}
        title={`${t("controls.previous")} (P)`}
        aria-label={t("controls.previous")}
        use:motionPop
        onclick={() => void prevTrack()}
      >
        <SkipBack size={18} strokeWidth={1.9} />
      </button>

      <button
        class="icon-btn play-btn"
        class:mirror={rtl}
        type="button"
        disabled={!workable}
        title={`${t(
          $eofReached ? "controls.replay" : $paused ? "controls.play" : "controls.pause",
        )} (Space)`}
        aria-label={t(
          $eofReached ? "controls.replay" : $paused ? "controls.play" : "controls.pause",
        )}
        use:motionPop={{ scale: 0.88 }}
        onclick={() => void togglePlayPause()}
      >
        {#if $eofReached}
          <RotateCcw size={20} strokeWidth={2} />
        {:else if $paused}
          <Play size={20} strokeWidth={2} fill="currentColor" />
        {:else}
          <Pause size={20} strokeWidth={2} fill="currentColor" />
        {/if}
      </button>

      <button
        class="icon-btn"
        class:mirror={rtl}
        type="button"
        disabled={!canNext}
        title={`${t("controls.next")} (N)`}
        aria-label={t("controls.next")}
        use:motionPop
        onclick={() => void nextTrack()}
      >
        <SkipForward size={18} strokeWidth={1.9} />
      </button>

      <button
        class="icon-btn"
        type="button"
        disabled={!workable}
        title={`${t("controls.stop")} (S)`}
        aria-label={t("controls.stop")}
        use:motionPop
        onclick={() => void stopPlayback()}
      >
        <Square size={15} strokeWidth={1.9} fill="currentColor" />
      </button>

      <span class="time-label">{timeLabel}</span>
    </div>

    <div class="group">
      <button
        class="icon-btn"
        type="button"
        disabled={!workable}
        title={`${t($muted ? "controls.unmute" : "controls.mute")} (M)`}
        aria-label={t($muted ? "controls.unmute" : "controls.mute")}
        use:motionPop
        onclick={() => void toggleMute()}
      >
        {#if $muted}
          <VolumeX size={18} strokeWidth={1.9} />
        {:else}
          <Volume2 size={18} strokeWidth={1.9} />
        {/if}
      </button>

      <input
        class="volume-bar"
        class:rtl
        dir={rtl ? "rtl" : "ltr"}
        type="range"
        min="0"
        max="130"
        step="1"
        value={$volume}
        style="--progress: {volumePercent}%"
        title={`${t("controls.volume")} (Ctrl+Up / Ctrl+Down)`}
        aria-label={t("controls.volume")}
        aria-valuetext={`${$volume}%`}
        disabled={!workable}
        oninput={onVolumeInput}
      />

      <div class="popover-anchor">
        <button
          class="icon-btn"
          class:armed={openPopover === "audio"}
          type="button"
          disabled={!workable}
          title={`${t("controls.audioTrack")} (B)`}
          aria-label={t("controls.audioTrack")}
          aria-haspopup="menu"
          aria-expanded={openPopover === "audio"}
          use:motionPop
          onclick={() => togglePopover("audio")}
        >
          <Music size={17} strokeWidth={1.9} />
        </button>
        {#if openPopover === "audio"}
          <div class="track-popover" role="menu">
            <div class="popover-list">
              <button
                type="button"
                role="menuitemradio"
                aria-checked={$audioTracks.every((tr) => !tr.selected)}
                onclick={() => {
                  closePopover();
                  void selectAudioTrack(null);
                }}
              >
                <span class="pop-check">
                  {#if $audioTracks.every((tr) => !tr.selected)}
                    <Check size={13} strokeWidth={2.5} />
                  {/if}
                </span>
                <span>{t("controls.trackOff")}</span>
              </button>
              {#each $audioTracks as entry (entry.id)}
                <button
                  type="button"
                  role="menuitemradio"
                  aria-checked={entry.selected}
                  onclick={() => {
                    closePopover();
                    void selectAudioTrack(entry.id);
                  }}
                >
                  <span class="pop-check">
                    {#if entry.selected}
                      <Check size={13} strokeWidth={2.5} />
                    {/if}
                  </span>
                  <span class="pop-label">{trackName(entry)}</span>
                </button>
              {/each}
            </div>
            <div class="popover-sep"></div>
            <div class="popover-delay">
              <span>{t("controls.delay")}</span>
              <div class="delay-btns">
                <button type="button" onclick={() => void shiftAudioDelay(-0.1)}>−0.1s</button>
                <button type="button" onclick={() => void shiftAudioDelay(0.1)}>+0.1s</button>
              </div>
            </div>
          </div>
        {/if}
      </div>

      <div class="popover-anchor">
        <button
          class="icon-btn"
          class:armed={openPopover === "sub"}
          type="button"
          disabled={!workable}
          title={`${t("controls.subtitleTrack")} (V)`}
          aria-label={t("controls.subtitleTrack")}
          aria-haspopup="menu"
          aria-expanded={openPopover === "sub"}
          use:motionPop
          onclick={() => togglePopover("sub")}
        >
          <Captions size={18} strokeWidth={1.9} />
        </button>
        {#if openPopover === "sub"}
          <div class="track-popover" role="menu">
            <div class="popover-list">
              <button
                type="button"
                role="menuitemradio"
                aria-checked={$subtitleTracks.every((tr) => !tr.selected)}
                onclick={() => {
                  closePopover();
                  void selectSubtitleTrack(null);
                }}
              >
                <span class="pop-check">
                  {#if $subtitleTracks.every((tr) => !tr.selected)}
                    <Check size={13} strokeWidth={2.5} />
                  {/if}
                </span>
                <span>{t("controls.trackOff")}</span>
              </button>
              {#each $subtitleTracks as entry (entry.id)}
                <button
                  type="button"
                  role="menuitemradio"
                  aria-checked={entry.selected}
                  onclick={() => {
                    closePopover();
                    void selectSubtitleTrack(entry.id);
                  }}
                >
                  <span class="pop-check">
                    {#if entry.selected}
                      <Check size={13} strokeWidth={2.5} />
                    {/if}
                  </span>
                  <span class="pop-label">{trackName(entry)}</span>
                </button>
              {/each}
            </div>
            <div class="popover-sep"></div>
            <button
              type="button"
              class="popover-action"
              role="menuitem"
              onclick={() => {
                closePopover();
                void pickAndAttachSubtitle();
              }}
            >
              <Plus size={13} strokeWidth={2.2} />
              <span>{t("controls.addSubtitle")}</span>
            </button>
            <div class="popover-delay">
              <span>{t("controls.delay")}</span>
              <div class="delay-btns">
                <button type="button" onclick={() => void shiftSubDelay(-0.1)}>−0.1s</button>
                <button type="button" onclick={() => void shiftSubDelay(0.1)}>+0.1s</button>
              </div>
            </div>
          </div>
        {/if}
      </div>

      <span class="toolbar-divider" aria-hidden="true"></span>

      <button
        class="icon-btn mini-player-button"
        type="button"
        disabled={!workable}
        title={t("controls.miniPlayer")}
        aria-label={t("controls.miniPlayer")}
        aria-pressed={$miniPlayer}
        use:motionPop
        onclick={() => void enterMiniPlayer()}
      >
        <PictureInPicture2 size={18} strokeWidth={1.9} />
      </button>

      <button
        class="icon-btn"
        type="button"
        disabled={!workable}
        title={`${t("controls.snapshot")} (Shift+S)`}
        aria-label={t("controls.snapshot")}
        use:motionPop
        onclick={() => void takeSnapshot()}
      >
        <Camera size={18} strokeWidth={1.9} />
      </button>

      <button
        class="icon-btn"
        type="button"
        title={`${t($fullscreen ? "controls.leaveFullscreen" : "controls.fullscreen")} (F)`}
        aria-label={t($fullscreen ? "controls.leaveFullscreen" : "controls.fullscreen")}
        use:motionPop
        onclick={() => void toggleFullscreen()}
      >
        {#if $fullscreen}
          <Minimize2 size={18} strokeWidth={1.9} />
        {:else}
          <Maximize2 size={18} strokeWidth={1.9} />
        {/if}
      </button>

      <button
        class="icon-btn"
        class:armed={$playlistOpen}
        type="button"
        title={`${t("controls.playlist")} (Ctrl+L)`}
        aria-label={t("controls.playlist")}
        aria-pressed={$playlistOpen}
        use:motionPop
        onclick={() => void togglePlaylist()}
      >
        <ListMusic size={18} strokeWidth={1.9} />
      </button>

      <button
        class="icon-btn"
        class:armed={$settingsDialogOpen}
        type="button"
        title={`${t("settingsDialog.title")} (Ctrl+,)`}
        aria-label={t("settingsDialog.title")}
        use:motionPop
        onclick={() => settingsDialogOpen.update((v) => !v)}
      >
        <SlidersHorizontal size={16} strokeWidth={1.9} />
      </button>
    </div>
  </div>
</footer>

<style>
  .control-bar {
    position: fixed;
    bottom: 0;
    left: 0;
    right: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 6px 14px 6px;
    z-index: 20;
    background: var(--bar-fade);
    border-top: 1px solid var(--border);
    backdrop-filter: blur(16px);
    transition:
      transform var(--transition-medium),
      opacity var(--transition-medium);
  }

  .control-bar.hidden {
    transform: translateY(100%);
    opacity: 0;
    pointer-events: none;
  }

  /*
   * In fullscreen the bar floats over live video: a near-opaque slab here
   * reads as a dead black band across the bottom of the picture, so let
   * the frame show through and lean on the blur for legibility.
   */
  .control-bar.fullscreen {
    background: var(--bar-fade-soft);
    backdrop-filter: blur(8px);
  }

  .control-bar.mini { gap: 0; padding: 1px 6px 3px; }
  .control-bar.mini .button-row { gap: 2px; }
  .control-bar.mini .group:first-child > :not(.play-btn, .time-label) { display: none; }
  .control-bar.mini .group:last-child > .icon-btn:not(:first-child) { display: none; }
  .control-bar.mini .seek-bar { height: 12px; }
  .control-bar.mini .button-row,
  .control-bar.mini .group { gap: 1px; }
  .control-bar.mini .icon-btn { width: 23px; height: 23px; }
  .control-bar.mini .icon-btn :global(svg) { width: 15px; height: 15px; }
  .control-bar.mini .play-btn { width: 25px; height: 25px; }
  .control-bar.mini .play-btn :global(svg) { width: 16px; height: 16px; }
  .control-bar.mini .volume-bar { width: 48px; height: 12px; margin: 0 2px; }
  .control-bar.mini .time-label { margin-inline-start: 3px; font-size: 9px; }
  .control-bar.mini input[type="range"]::-webkit-slider-thumb { width: 10px; height: 10px; }

  .button-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .group {
    display: flex;
    align-items: center;
    gap: 2px;
  }

  .toolbar-divider {
    width: 1px;
    height: 14px;
    margin: 0 5px;
    background: var(--border);
  }

  .control-bar.mini .toolbar-divider { display: none; }

  .icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 30px;
    padding: 0;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-dim);
    cursor: pointer;
    transition:
      background var(--transition-fast),
      color var(--transition-fast);
  }

  .icon-btn :global(svg) {
    width: 18px;
    height: 18px;
    flex: none;
  }

  /* Directional transport glyphs (previous / play / next) mirror in RTL so
     they point along the flow of an Arabic interface, matching the mirrored
     bars. Symmetric glyphs (pause, stop) need no class, and non-directional
     ones (mute, camera, playlist) are left un-mirrored on purpose: a flip
     would only distort their artwork. */
  .icon-btn.mirror :global(svg) {
    transform: scaleX(-1);
  }

  .icon-btn:hover:enabled {
    background: var(--hover);
    color: var(--text);
  }

  /* Toggle state: the queue drawer is open. */
  .icon-btn.armed {
    color: var(--accent);
  }

  .icon-btn:focus-visible {
    outline: 1px solid var(--accent);
    outline-offset: 1px;
  }

  .icon-btn:disabled {
    opacity: 0.35;
    cursor: default;
  }

  .play-btn {
    width: 36px;
    height: 36px;
    color: var(--accent);
  }

  .play-btn :global(svg) {
    width: 21px;
    height: 21px;
  }

  .time-label {
    margin-inline-start: 8px;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    color: var(--text-dim);
    white-space: nowrap;
  }

  .speed-control,
  .speed-value {
    min-width: 28px;
    height: 28px;
    padding: 0 4px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-dim);
    font: inherit;
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }

  .speed-value { min-width: 48px; color: var(--accent); }
  .speed-control:hover:enabled,
  .speed-value:hover:enabled { background: var(--hover); color: var(--text); }
  .speed-control:disabled,
  .speed-value:disabled { opacity: 0.35; cursor: default; }

  /*
   * Sliders keep a thin 4px ink but a 24px hit area, paint the played share
   * in the accent, and expand slightly while hovered. `--progress` is set
   * inline per render.
   *
   * Both bars mirror in RTL locales (dir + --fill-dir below): the timeline
   * zero sits on the right, so the fill starts there and the native thumb
   * (which follows the dir attribute) agrees with it. The volume bar follows
   * the seek bar so the two mirrored inks read as one consistent control
   * language instead of contradicting each other on the same row.
   */
  input[type="range"] {
    -webkit-appearance: none;
    appearance: none;
    height: 20px;
    background-color: transparent;
    background-image: linear-gradient(
      var(--fill-dir, to right),
      var(--accent) var(--progress, 0%),
      var(--track) var(--progress, 0%)
    );
    background-size: 100% 4px;
    background-position: center;
    background-repeat: no-repeat;
    outline: none;
    cursor: pointer;
    transition: background-size var(--transition-fast);
  }

  .seek-bar.rtl,
  .volume-bar.rtl {
    --fill-dir: to left;
  }

  /* Neutralize the engine's default track paint; the stripe above is the ink. */
  input[type="range"]::-webkit-slider-runnable-track {
    background: transparent;
  }

  input[type="range"]:hover:enabled {
    background-size: 100% 6px;
  }

  input[type="range"]:disabled {
    background-image: linear-gradient(var(--track-idle), var(--track-idle));
    cursor: default;
  }

  input[type="range"]::-webkit-slider-thumb {
    -webkit-appearance: none;
    appearance: none;
    width: 13px;
    height: 13px;
    border-radius: 50%;
    background: var(--accent);
    box-shadow:
      var(--thumb-shadow),
      0 0 0 4px color-mix(in srgb, var(--accent) 14%, transparent);
    transition: box-shadow var(--transition-fast);
  }

  input[type="range"]:hover:enabled::-webkit-slider-thumb {
    box-shadow:
      var(--thumb-shadow),
      0 0 0 6px color-mix(in srgb, var(--accent) 22%, transparent);
  }

  input[type="range"]:focus-visible::-webkit-slider-thumb {
    box-shadow:
      var(--thumb-shadow),
      0 0 0 6px color-mix(in srgb, var(--accent) 40%, transparent);
  }

  input[type="range"]:disabled::-webkit-slider-thumb {
    background: var(--text-faint);
    box-shadow: none;
  }

  .seek {
    position: relative;
  }

  .buffer-fill {
    position: absolute;
    top: 50%;
    inset-inline-start: 0;
    height: 4px;
    transform: translateY(-50%);
    border-radius: 2px;
    background: color-mix(in srgb, var(--text) 22%, transparent);
    pointer-events: none;
  }

  .chapter-marks {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }

  .ab-range {
    position: absolute;
    top: 50%;
    height: 6px;
    transform: translateY(-50%);
    border-radius: 3px;
    background: color-mix(in srgb, var(--accent) 45%, transparent);
    pointer-events: none;
  }

  .bookmark-marks {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }

  .bookmark-dot {
    position: absolute;
    top: 50%;
    width: 6px;
    height: 6px;
    transform: translate(-50%, -50%);
    border-radius: 50%;
    background: var(--accent);
    box-shadow: 0 0 0 1.5px var(--bg);
    z-index: 2;
  }

  .chapter-tick {
    position: absolute;
    top: 50%;
    width: 2px;
    height: 8px;
    transform: translate(-50%, -50%);
    border-radius: 1px;
    background: color-mix(in srgb, var(--bg) 80%, transparent);
  }

  .seek-bar {
    position: relative;
    z-index: 1;
    display: block;
    width: 100%;
  }

  /* Floating time preview that follows the pointer over the seek bar. */
  .seek-tip {
    position: absolute;
    bottom: calc(100% + 6px);
    transform: translateX(-50%);
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 8px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    color: var(--text);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    pointer-events: none;
    white-space: nowrap;
    box-shadow: var(--shadow-sm);
  }

  .tip-chapter {
    color: var(--accent);
    max-width: 180px;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .tip-sep {
    color: var(--text-faint);
  }

  .popover-anchor {
    position: relative;
    display: inline-flex;
  }

  .track-popover {
    position: absolute;
    bottom: calc(100% + 10px);
    inset-inline-end: 0;
    min-width: 210px;
    max-width: 280px;
    padding: 5px;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    color: var(--text);
    box-shadow: var(--shadow-lg);
    z-index: 50;
  }

  .popover-list {
    display: flex;
    flex-direction: column;
    max-height: 220px;
    overflow-y: auto;
  }

  .track-popover button[role="menuitemradio"],
  .popover-action {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    min-height: 28px;
    padding: 4px 8px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: 12.5px;
    text-align: start;
    cursor: pointer;
    transition: background var(--transition-fast), color var(--transition-fast);
  }

  .track-popover button[role="menuitemradio"]:hover,
  .popover-action:hover {
    background: var(--hover);
    color: var(--accent);
  }

  .pop-check {
    width: 14px;
    height: 14px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
    color: var(--accent);
  }

  .pop-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .popover-sep {
    height: 1px;
    margin: 4px 4px;
    background: var(--border);
  }

  .popover-delay {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 4px 8px;
    font-size: 11.5px;
    color: var(--text-dim);
  }

  .delay-btns {
    display: inline-flex;
    gap: 4px;
  }

  .delay-btns button {
    padding: 2px 6px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: 11px;
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }

  .delay-btns button:hover {
    border-color: var(--accent-soft);
    color: var(--accent);
  }

  .volume-bar {
    width: 76px;
    margin: 0 4px;
  }

  /* Reduced motion: the bar still appears and vanishes, just without travel. */
  @media (prefers-reduced-motion: reduce) {
    .control-bar {
      transition: opacity var(--transition-fast);
    }

    .control-bar.hidden {
      transform: none;
    }
  }
</style>
