<script lang="ts">
  import {
    AlertTriangle,
    CheckCircle2,
    ClipboardPaste,
    Copy,
    Globe,
    Play,
    Scissors,
    TextSelect,
    X,
  } from "@lucide/svelte";
  import { onMount } from "svelte";
  import { checkYtdlp, readClipboardText, writeClipboardText } from "../api/player";
  import { direction, t } from "../i18n";
  import { recent } from "../stores/history";
  import {
    isDirectStreamUrl,
    isNetworkUrl,
    parseMediaUrls,
    urlHostBadge,
  } from "../utils/media";
  import { motionEnter, motionPop } from "../utils/motion";

  interface Props {
    onclose: () => void;
    /** Receives one or more validated URLs; the caller queues them all. */
    onplay: (urls: string[]) => void;
  }

  let { onclose, onplay }: Props = $props();

  let urlField: HTMLTextAreaElement | undefined = $state();
  let value = $state("");
  /** Inline validation message; empty while the submit button stays armed. */
  let error = $state("");
  /** True when the initial value was auto-filled from the OS clipboard. */
  let fromClipboard = $state(false);
  /** Result of probing `yt-dlp` on PATH: undefined while checking, null if missing. */
  let ytdlpVersion = $state<string | null | undefined>(undefined);
  /** Custom input context menu (replaces WebView2's native browser menu). */
  let inputMenu = $state<{ x: number; y: number; hasSelection: boolean } | null>(null);

  /** Live parsed valid URLs extracted from the input. */
  const parsedUrls = $derived(parseMediaUrls(value));
  /** Recent network URLs from history (up to 4). */
  const recentUrls = $derived(
    $recent.filter((entry) => isNetworkUrl(entry.path)).slice(0, 4),
  );

  onMount(() => {
    urlField?.focus();
    void readClipboardText()
      .then((clip) => {
        if (clip && value === "") {
          const found = parseMediaUrls(clip);
          if (found.length > 0) {
            value = found.join("\n");
            fromClipboard = true;
            requestAnimationFrame(() => urlField?.select());
          }
        }
      })
      .catch(() => {});
    void checkYtdlp()
      .then((version) => {
        ytdlpVersion = version;
      })
      .catch(() => {
        ytdlpVersion = null;
      });
  });

  function openInputMenu(event: MouseEvent): void {
    event.preventDefault();
    event.stopPropagation();
    const start = urlField?.selectionStart ?? 0;
    const end = urlField?.selectionEnd ?? 0;
    const menuWidth = 176;
    const menuHeight = 148;
    const fromInlineStart =
      direction() === "rtl" ? window.innerWidth - event.clientX : event.clientX;
    inputMenu = {
      x: Math.max(8, Math.min(fromInlineStart, window.innerWidth - menuWidth - 8)),
      y: Math.max(8, Math.min(event.clientY, window.innerHeight - menuHeight - 8)),
      hasSelection: end > start,
    };
  }

  function closeInputMenu(): void {
    inputMenu = null;
  }

  async function pasteFromClipboard(): Promise<void> {
    closeInputMenu();
    if (!urlField) return;
    try {
      const text = await readClipboardText();
      if (text === null) {
        urlField.focus();
        return;
      }
      const start = urlField.selectionStart ?? value.length;
      const end = urlField.selectionEnd ?? value.length;
      value = value.slice(0, start) + text + value.slice(end);
      fromClipboard = false;
      error = "";
      urlField.focus();
      requestAnimationFrame(() => {
        const caret = start + text.length;
        urlField?.setSelectionRange(caret, caret);
      });
    } catch {
      urlField.focus();
    }
  }

  async function pasteAndPlay(): Promise<void> {
    try {
      const text = await readClipboardText();
      if (!text) return;
      const found = parseMediaUrls(text);
      if (found.length === 0) {
        value = text;
        error = t("urlDialog.invalid");
        urlField?.focus();
        return;
      }
      onplay(found);
      onclose();
    } catch {
      urlField?.focus();
    }
  }

  async function copySelection(): Promise<void> {
    closeInputMenu();
    if (!urlField) return;
    const start = urlField.selectionStart ?? 0;
    const end = urlField.selectionEnd ?? 0;
    if (end > start) {
      await writeClipboardText(value.slice(start, end)).catch(() => {});
    }
    urlField.focus();
  }

  async function cutSelection(): Promise<void> {
    closeInputMenu();
    if (!urlField) return;
    const start = urlField.selectionStart ?? 0;
    const end = urlField.selectionEnd ?? 0;
    if (end > start) {
      await writeClipboardText(value.slice(start, end)).catch(() => {});
      value = value.slice(0, start) + value.slice(end);
      error = "";
      fromClipboard = false;
      requestAnimationFrame(() => urlField?.setSelectionRange(start, start));
    }
    urlField.focus();
  }

  function selectAllText(): void {
    closeInputMenu();
    urlField?.focus();
    urlField?.select();
  }

  function submit(event?: Event): void {
    event?.preventDefault();
    if (parsedUrls.length === 0) {
      error = t("urlDialog.invalid");
      urlField?.focus();
      return;
    }
    onplay(parsedUrls);
    onclose();
  }

  function onTextareaKeydown(event: KeyboardEvent): void {
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      submit();
    }
  }

  function onDialogKeydown(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      if (inputMenu !== null) {
        closeInputMenu();
      } else {
        onclose();
      }
    }
  }
</script>

<svelte:window
  onpointerdown={(event) => {
    if (
      inputMenu !== null &&
      !(event.target instanceof Element && event.target.closest(".input-context-menu"))
    ) {
      closeInputMenu();
    }
  }}
/>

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
    aria-labelledby="open-url-title"
    tabindex="-1"
    use:motionEnter={{ y: 12, scale: 0.96, duration: 0.22 }}
    onkeydown={onDialogKeydown}
    onsubmit={submit}
  >
    <button
      class="close"
      type="button"
      title={t("urlDialog.cancel")}
      aria-label={t("urlDialog.cancel")}
      use:motionPop
      onclick={onclose}
    >
      <X size={16} strokeWidth={1.8} />
    </button>

    <form class="body" novalidate>
      <h1 id="open-url-title">{t("urlDialog.title")}</h1>
      <div class="field">
        <div class="label-row">
          <label for="open-url-input">{t("urlDialog.label")}</label>
          {#if fromClipboard && parsedUrls.length > 0}
            <span class="badge accent">{t("urlDialog.clipboardDetected")}</span>
          {/if}
        </div>
        <div class="input-wrap">
          <textarea
            id="open-url-input"
            rows="2"
            spellcheck="false"
            autocomplete="off"
            placeholder={t("urlDialog.placeholder")}
            bind:value={value}
            bind:this={urlField}
            aria-invalid={error !== "" ? "true" : undefined}
            aria-describedby={error !== "" ? "open-url-error" : "open-url-hint"}
            oninput={() => {
              error = "";
              fromClipboard = false;
            }}
            onkeydown={onTextareaKeydown}
            oncontextmenu={openInputMenu}
          ></textarea>
          {#if value !== ""}
            <button
              type="button"
              class="clear-btn"
              title={t("urlDialog.clear")}
              aria-label={t("urlDialog.clear")}
              onclick={() => {
                value = "";
                error = "";
                fromClipboard = false;
                urlField?.focus();
              }}
            >
              <X size={13} strokeWidth={2} />
            </button>
          {/if}
        </div>
      </div>

      {#if parsedUrls.length > 0}
        <div class="preview-row">
          {#if parsedUrls.length === 1}
            {@const single = parsedUrls[0]!}
            <span class="badge">
              <Globe size={11} strokeWidth={2} />
              {urlHostBadge(single)}
            </span>
            <span class="badge subtle">
              {isDirectStreamUrl(single)
                ? t("urlDialog.directStream")
                : t("urlDialog.pageLink")}
            </span>
          {:else}
            <span class="badge accent">
              {parsedUrls.length} {t("urlDialog.urlsDetected")}
            </span>
          {/if}
        </div>
      {/if}

      {#if error !== ""}
        <p class="error" id="open-url-error">{error}</p>
      {:else}
        <p class="hint" id="open-url-hint">{t("urlDialog.hint")}</p>
      {/if}

      {#if ytdlpVersion !== undefined}
        <p class="ytdlp-status" class:missing={ytdlpVersion === null}>
          {#if ytdlpVersion !== null}
            <CheckCircle2 size={13} strokeWidth={2} />
            <span>{t("urlDialog.ytdlpReady")} ({ytdlpVersion})</span>
          {:else}
            <AlertTriangle size={13} strokeWidth={2} />
            <span>{t("urlDialog.ytdlpMissing")}</span>
          {/if}
        </p>
      {/if}

      {#if recentUrls.length > 0}
        <div class="recent-section">
          <span class="recent-title">{t("urlDialog.recentUrls")}</span>
          <div class="recent-list">
            {#each recentUrls as item (item.path)}
              <button
                type="button"
                class="recent-row"
                title={item.path}
                onclick={() => {
                  onplay([item.path]);
                  onclose();
                }}
              >
                <Play size={11} fill="currentColor" strokeWidth={2} />
                <span class="recent-host">{urlHostBadge(item.path)}</span>
                <span class="recent-path">{item.path}</span>
              </button>
            {/each}
          </div>
        </div>
      {/if}

      <div class="actions">
        <button type="button" class="ghost" onclick={() => void pasteAndPlay()}>
          <ClipboardPaste size={13} strokeWidth={2} />
          <span>{t("urlDialog.pasteAndPlay")}</span>
        </button>
        <div class="actions-end">
          <button type="button" class="ghost" onclick={onclose}>{t("urlDialog.cancel")}</button>
          <button type="submit" class="primary">{t("urlDialog.play")}</button>
        </div>
      </div>
    </form>
  </dialog>

  {#if inputMenu !== null}
    <div
      class="input-context-menu"
      role="menu"
      tabindex="-1"
      style:inset-inline-start="{inputMenu.x}px"
      style:top="{inputMenu.y}px"
      oncontextmenu={(event) => event.preventDefault()}
    >
      <button type="button" role="menuitem" onclick={() => void pasteFromClipboard()}>
        <ClipboardPaste size={14} strokeWidth={1.9} />
        <span>{t("urlDialog.paste")}</span>
        <kbd>Ctrl+V</kbd>
      </button>
      <button
        type="button"
        role="menuitem"
        disabled={!inputMenu.hasSelection}
        onclick={() => void copySelection()}
      >
        <Copy size={14} strokeWidth={1.9} />
        <span>{t("urlDialog.copy")}</span>
        <kbd>Ctrl+C</kbd>
      </button>
      <button
        type="button"
        role="menuitem"
        disabled={!inputMenu.hasSelection}
        onclick={() => void cutSelection()}
      >
        <Scissors size={14} strokeWidth={1.9} />
        <span>{t("urlDialog.cut")}</span>
        <kbd>Ctrl+X</kbd>
      </button>
      <div class="menu-sep" role="separator"></div>
      <button
        type="button"
        role="menuitem"
        disabled={value.length === 0}
        onclick={selectAllText}
      >
        <TextSelect size={14} strokeWidth={1.9} />
        <span>{t("urlDialog.selectAll")}</span>
        <kbd>Ctrl+A</kbd>
      </button>
    </div>
  {/if}
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 100;
    display: grid;
    place-items: center;
    padding: 24px;
    background: var(--scrim);
    backdrop-filter: blur(8px);
    animation: fade-in 140ms ease both;
  }

  .dialog {
    position: relative;
    margin: 0;
    width: min(490px, 100%);
    max-height: calc(100vh - 48px);
    overflow: auto;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: 16px;
    background: linear-gradient(155deg, var(--dialog-top), var(--bg-elevated) 58%);
    color: var(--text);
    box-shadow: var(--shadow-xl);
    outline: none;
  }

  .close {
    position: absolute;
    top: 12px;
    inset-inline-end: 12px;
    z-index: 1;
    display: grid;
    width: 32px;
    height: 32px;
    place-items: center;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--hover-soft);
    color: var(--text-dim);
    cursor: pointer;
  }

  .close :global(svg) {
    width: 16px;
    height: 16px;
  }

  .close:hover,
  .close:focus-visible {
    border-color: var(--accent-soft);
    color: var(--accent);
    outline: none;
  }

  .body {
    padding: 24px 24px 20px;
  }

  h1 {
    margin: 0 0 14px;
    font-size: 18px;
    letter-spacing: -0.02em;
  }

  .field {
    display: grid;
    gap: 7px;
  }

  .label-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .field label {
    color: var(--text-dim);
    font-size: 12px;
    font-weight: 600;
  }

  .input-wrap {
    position: relative;
  }

  .field textarea {
    display: block;
    width: 100%;
    min-height: 62px;
    max-height: 140px;
    resize: vertical;
    padding: 10px 34px 10px 12px;
    border: 1px solid var(--border);
    border-radius: 9px;
    background: var(--sunken);
    color: var(--text);
    font: inherit;
    font-size: 12.5px;
    line-height: 1.45;
  }

  .field textarea::placeholder {
    color: var(--text-faint);
  }

  .field textarea:focus-visible {
    border-color: var(--accent-soft);
    outline: none;
  }

  .field textarea[aria-invalid="true"] {
    border-color: var(--danger, var(--accent));
  }

  .clear-btn {
    position: absolute;
    top: 8px;
    inset-inline-end: 8px;
    display: grid;
    width: 22px;
    height: 22px;
    place-items: center;
    border: 0;
    border-radius: 5px;
    background: transparent;
    color: var(--text-dim);
    cursor: pointer;
  }

  .clear-btn:hover {
    background: var(--hover);
    color: var(--text);
  }

  .preview-row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 8px;
  }

  .badge {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2px 8px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--hover-soft);
    color: var(--text-dim);
    font-size: 11px;
  }

  .badge.accent {
    border-color: var(--accent-soft);
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 10%, transparent);
  }

  .badge.subtle {
    color: var(--text-faint);
  }

  .hint,
  .error {
    margin: 9px 0 0;
    font-size: 11px;
    line-height: 1.5;
  }

  .hint {
    color: var(--text-faint);
  }

  .error {
    color: var(--danger, var(--accent));
  }

  .ytdlp-status {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 8px 0 0;
    font-size: 11px;
    color: var(--text-dim);
  }

  .ytdlp-status :global(svg) {
    flex: none;
    color: var(--accent);
  }

  .ytdlp-status.missing :global(svg) {
    color: var(--danger);
  }

  .recent-section {
    display: grid;
    gap: 5px;
    margin-top: 14px;
    padding-top: 12px;
    border-top: 1px solid var(--border);
  }

  .recent-title {
    font-size: 10.5px;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-faint);
  }

  .recent-list {
    display: grid;
    gap: 3px;
  }

  .recent-row {
    display: flex;
    align-items: center;
    gap: 7px;
    width: 100%;
    padding: 5px 8px;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-dim);
    font: inherit;
    font-size: 11.5px;
    text-align: start;
    cursor: pointer;
    overflow: hidden;
  }

  .recent-row :global(svg) {
    flex: none;
    color: var(--accent);
  }

  .recent-host {
    flex: none;
    color: var(--text);
    font-weight: 500;
  }

  .recent-path {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-faint);
  }

  .recent-row:hover {
    border-color: var(--border);
    background: var(--hover-soft);
  }

  .actions {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    margin-top: 18px;
  }

  .actions-end {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .ghost {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 13px;
    border: 1px solid var(--border);
    border-radius: 9px;
    background: transparent;
    color: var(--text-dim);
    font: inherit;
    font-size: 12.5px;
    cursor: pointer;
  }

  .ghost:hover,
  .ghost:focus-visible {
    border-color: var(--accent-soft);
    color: var(--accent);
    outline: none;
  }

  .primary {
    padding: 8px 18px;
    border: 1px solid transparent;
    border-radius: 9px;
    background: var(--accent);
    color: var(--accent-text, #0a0a0c);
    font: inherit;
    font-size: 13px;
    font-weight: 650;
    cursor: pointer;
  }

  .primary:hover,
  .primary:focus-visible {
    filter: brightness(1.08);
    outline: none;
  }

  .input-context-menu {
    position: fixed;
    z-index: 120;
    display: flex;
    flex-direction: column;
    width: 176px;
    padding: 5px;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    color: var(--text);
    box-shadow: var(--shadow-lg);
  }

  .input-context-menu button {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 30px;
    padding: 5px 8px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: inherit;
    font: inherit;
    font-size: 12.5px;
    text-align: start;
    cursor: pointer;
    transition: background var(--transition-fast), color var(--transition-fast);
  }

  .input-context-menu button :global(svg) {
    flex: none;
    color: var(--text-dim);
  }

  .input-context-menu button kbd {
    margin-inline-start: auto;
    font-family: inherit;
    font-size: 10.5px;
    color: var(--text-faint);
  }

  .input-context-menu button:hover:enabled,
  .input-context-menu button:focus-visible {
    outline: none;
    background: var(--hover);
    color: var(--accent);
  }

  .input-context-menu button:hover:enabled :global(svg) {
    color: var(--accent);
  }

  .input-context-menu button:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .menu-sep {
    height: 1px;
    margin: 4px 5px;
    background: var(--border);
  }

  @keyframes fade-in {
    from { opacity: 0; }
    to { opacity: 1; }
  }

  @media (max-width: 480px) {
    .backdrop {
      padding: 12px;
    }
    .actions {
      flex-direction: column-reverse;
      align-items: stretch;
    }
    .actions-end {
      justify-content: flex-end;
    }
  }
</style>
