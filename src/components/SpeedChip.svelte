<script lang="ts">
  import { fly } from "svelte/transition";

  import { t } from "../i18n";
  import { speed } from "../stores/player";
  import { motionEnter } from "../utils/motion";
  import { formatSpeed } from "../utils/time";
</script>

{#if $speed !== 1}
  <div
    class="speed-chip"
    class:reduced={$speed < 1}
    use:motionEnter={{ x: 10, y: 0, scale: 0.92, duration: 0.18 }}
    out:fly={{ duration: 120 }}
  >
    <span class="sr-only">{t("osd.speed")} </span>{formatSpeed($speed)}
  </div>
{/if}

<style>
  /* Inline end: opposite the OSD plate in both directions (top-left in
     Arabic, beside the mirrored OSD). */
  .speed-chip {
    position: fixed;
    top: 56px;
    inset-inline-end: 18px;
    z-index: 25;
    padding: 6px 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    color: var(--accent);
    font-size: 12px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    box-shadow: var(--shadow-sm);
    pointer-events: none;
  }

  /* Slower-than-normal playback reads as a quiet state, not an accent. */
  .speed-chip.reduced {
    color: var(--text-dim);
  }
</style>
