<script lang="ts">
  import { Check } from "@lucide/svelte";
  import { fade } from "svelte/transition";
  import { motionEnter } from "../../utils/motion";

  import type { MenuEntry } from "./menus";

  interface Props {
    entries: MenuEntry[];
    /**
     * Which edge of the button the panel hangs from. `end` mirrors the
     * flyout so a menu near the viewport edge opens inwards instead of off
     * the screen (`TopBar` measures and picks it).
     */
    align?: "start" | "end";
    onpick: (entry: MenuEntry) => void;
    onkeydown?: (event: KeyboardEvent) => void;
  }

  let { entries, align = "start", onpick, onkeydown }: Props = $props();
</script>

<div
  class="flyout"
  class:align-end={align === "end"}
  role="menu"
  tabindex="-1"
  use:motionEnter={{ y: -6, scale: 0.97, duration: 0.16 }}
  out:fade={{ duration: 80 }}
  onkeydown={(event) => onkeydown?.(event)}
>
  {#each entries as entry, index (index)}
    {#if entry.kind === "separator"}
      <div class="separator"></div>
    {:else}
      <button
        class="menu-item"
        type="button"
        title={entry.hint ? `${entry.label} (${entry.hint})` : entry.label}
        role={entry.checked !== undefined ? "menuitemcheckbox" : "menuitem"}
        aria-checked={entry.checked === true}
        disabled={entry.disabled}
        onclick={() => onpick(entry)}
      >
        <span class="check" class:set={entry.checked} aria-hidden="true">
          {#if entry.checked === true}
            <Check size={14} strokeWidth={2.5} />
          {/if}
        </span>
        <span class="label">{entry.label}</span>
        {#if entry.hint}
          <span class="hint">{entry.hint}</span>
        {/if}
      </button>
    {/if}
  {/each}
</div>

<style>
  .flyout {
    position: absolute;
    top: 100%;
    inset-inline-start: 0;
    min-width: 252px;
    /* Track and chapter lists run long; the pane scrolls and keeps the
       roving focus (keyboard arrows scroll the focused row into view).
       Bounded by the window so tall menus never fall off the bottom edge. */
    max-height: min(70vh, 520px);
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 6px;
    display: flex;
    flex-direction: column;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    box-shadow: var(--shadow-lg);
    z-index: 40;
  }

  /*
   * Anchoring the trailing edge is what actually keeps a flyout inside the
   * window: the panel grows toward the inline start from the button's own
   * trailing edge (leftwards in LTR, rightwards in RTL).
   */
  .flyout.align-end {
    inset-inline-start: auto;
    inset-inline-end: 0;
  }

  .menu-item {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 7px 9px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text);
    font-size: 13px;
    text-align: start;
    cursor: pointer;
    white-space: nowrap;
  }

  /* Check column keeps the labels aligned whether an entry is checked or not. */
  .check {
    width: 16px;
    flex: none;
    color: transparent;
    font-size: 12px;
    text-align: center;
  }

  .check.set {
    color: var(--accent);
  }

  .menu-item:hover:enabled {
    background: var(--hover);
  }

  .menu-item:focus-visible {
    outline: 1px solid var(--accent);
    outline-offset: 1px;
  }

  .menu-item:disabled {
    opacity: 0.6;
    cursor: default;
  }

  .hint {
    flex: none;
    margin-inline-start: auto;
    font-size: 12px;
    color: var(--text-dim);
    letter-spacing: 0.02em;
    text-align: end;
  }

  .label {
    flex: 1;
    min-width: 0;
    text-align: start;
  }

  .separator {
    height: 1px;
    margin: 6px 5px;
    background: var(--border);
  }
</style>

