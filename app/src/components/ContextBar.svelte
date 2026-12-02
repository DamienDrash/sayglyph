<script lang="ts">
  // Actions for the shown screen (each screen registers them with useRail):
  // a few quiet icon buttons at the top end of the window, like a toolbar.
  // The screen's main action, if any, is the one filled button.
  import { app } from "../lib/app.svelte";
  import { t } from "../lib/i18n.svelte";
</script>

{#if app.rail.length}
  <!-- A landmark of its own (not a toolbar: the buttons are plain tab stops). -->
  <aside class="bar" aria-label={t("nav.railLabel")}>
    {#each app.rail as a (a.id)}
      {@const Icon = a.icon}
      <button class="ibtn" class:primary={a.primary} type="button" aria-label={a.label} disabled={a.disabled} onclick={a.run}>
        <Icon size={16} aria-hidden="true" />
        <span class="tip" aria-hidden="true">{a.label}</span>
      </button>
    {/each}
  </aside>
{/if}

<style>
  .bar {
    position: absolute;
    top: 12px;
    inset-inline-end: 16px;
    z-index: 5;
    display: flex;
    gap: 4px;
    padding: 2px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--bg) 88%, transparent);
  }
  .ibtn {
    position: relative;
    width: 30px;
    padding: 0;
    box-shadow: none;
    color: var(--text-2);
  }
  .ibtn:hover:not(:disabled) {
    color: var(--text);
  }
  .ibtn.primary {
    color: var(--btn-fg);
  }
  .tip {
    position: absolute;
    top: calc(100% + 8px);
    inset-inline-end: 0;
    padding: 5px 9px;
    border-radius: var(--r-s);
    background: var(--pop);
    box-shadow: var(--pop-shadow);
    color: var(--text);
    font-size: 12px;
    font-weight: 500;
    white-space: nowrap;
    opacity: 0;
    pointer-events: none;
    transition: opacity var(--t-fast) ease;
  }
  .ibtn:is(:hover, :focus-visible) > .tip {
    opacity: 1;
  }
</style>
