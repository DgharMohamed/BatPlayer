<script lang="ts">
  import { Pause, Play, Volume2, VolumeX } from "@lucide/svelte";
  import { expoOut } from "svelte/easing";
  import { fly } from "svelte/transition";

  import { direction, t } from "../i18n";
  import { osd } from "../stores/osd";
  import { motionEnter } from "../utils/motion";
  import { formatSpeed, formatTime } from "../utils/time";

  /** Feedback still arrives, just without travel, when motion is reduced. */
  const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");

  function formatDelta(seconds: number): string {
    return seconds > 0 ? `+${seconds}s` : `${seconds}s`;
  }

  function trackLabel(prefix: string, current: number, total: number): string {
    return current > 0 && total > 0
      ? `${prefix} ${current}/${total}`
      : `${prefix} ${t("osd.off")}`;
  }
</script>

<!--
  Persistent polite live region: the message swaps in place inside a node
  that is always present, so screen readers announce every shortcut-driven
  state change. The plate is the visual echo; its icons stay silent.
-->
<div class="osd-slot" role="status" aria-atomic="true">
  {#if $osd !== null}
    <div
      class="osd"
      use:motionEnter={{ x: direction() === "rtl" ? 12 : -12, y: 0, scale: 0.96, duration: 0.2 }}
      out:fly={{
        x: reducedMotion.matches ? 0 : -8,
        duration: reducedMotion.matches ? 100 : 140,
        easing: expoOut,
      }}
    >
      {#if $osd.kind === "volume"}
        <Volume2 size={16} strokeWidth={2} />
        <span>{t("osd.volume")} {$osd.value}%</span>
      {:else if $osd.kind === "muted"}
        <VolumeX size={16} strokeWidth={2} />
        <span>{t("osd.muted")}</span>
      {:else if $osd.kind === "speed"}
        <span class="value"
          ><span class="sr-only">{t("osd.speed")} </span>{formatSpeed($osd.speed)}</span
        >
      {:else if $osd.kind === "seek"}
        <!-- The arrow points at the target, which sits on the left in RTL. -->
        <span
          >{formatDelta($osd.delta)}
          <span aria-hidden="true">{direction() === "rtl" ? "←" : "→"}</span> {formatTime(
            $osd.target,
          )}</span
        >
      {:else if $osd.kind === "loop"}
        <span>{t("osd.loop")}: {t(`osd.loop_${$osd.mode}`)}</span>
      {:else if $osd.kind === "random"}
        <span>{t("osd.random")}: {t($osd.enabled ? "osd.on" : "osd.off")}</span>
      {:else if $osd.kind === "text"}
        <span>{$osd.text}</span>
      {:else if $osd.kind === "audio"}
        <span>{trackLabel(t("osd.audio"), $osd.current, $osd.total)}</span>
      {:else if $osd.kind === "paused" || $osd.kind === "playing"}
        {#if $osd.kind === "playing"}
          <Play size={15} fill="currentColor" strokeWidth={2} />
        {:else}
          <Pause size={15} fill="currentColor" strokeWidth={2} />
        {/if}
        <span>{t($osd.kind)}</span>
      {:else}
        <span>{trackLabel(t("osd.subtitle"), $osd.current, $osd.total)}</span>
      {/if}
    </div>
  {/if}
</div>

<style>
  /*
   * The slot stays in the DOM as the live region; only the plate animates.
   * It pins to the inline start, so it moves to the top-right in Arabic and
   * the speed chip (inline end) takes the empty corner.
   */
  .osd-slot {
    position: fixed;
    top: 56px;
    inset-inline-start: 18px;
    z-index: 25;
    pointer-events: none;
  }

  .osd {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 9px 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    color: var(--text);
    font-size: 13px;
    font-variant-numeric: tabular-nums;
    box-shadow: var(--shadow-md);
  }

  .osd :global(svg) {
    width: 16px;
    height: 16px;
    flex: none;
    color: var(--accent);
  }

  .osd .value {
    color: var(--accent);
    font-weight: 600;
  }
</style>
