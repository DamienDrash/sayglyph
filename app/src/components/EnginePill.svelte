<script lang="ts">
  // Engine status pill (DESIGN-LANGUAGE §6.4): dot or spinner + word. Lime when
  // something needs the user (a permission or a model); click leads to the fix.
  import { app, phaseLabel } from "../lib/app.svelte";
  import { t } from "../lib/i18n.svelte";

  let { compact = false }: { compact?: boolean } = $props();

  const p = $derived(app.phase);
  const need = $derived(app.needs[0] ?? null);
  const busy = $derived(p.phase === "processing" || p.phase === "loading");
  const live = $derived(p.phase === "recording");
  const failed = $derived(p.phase === "unavailable");
  const label = $derived.by(() => {
    if (p.phase === "loading") return `${phaseLabel(p)} · ${p.what}`;
    if (p.phase === "unavailable") return `${phaseLabel(p)} · ${p.message}`;
    return phaseLabel(p);
  });
</script>

{#if need && !live && !busy}
  <button type="button" class="badge attention needs" onclick={() => app.go(need.screen, need.anchor ?? null)}>
    {t(`needs.${need.id}.short`)}
  </button>
{:else}
  <span class="badge" class:danger={failed} class:live class:plain={busy} class:compact title={label} role="status">
    {#if busy}<span class="spin" aria-hidden="true"></span>{/if}
    <span class="txt">{label}</span>
  </span>
{/if}

<style>
  .needs {
    min-height: 0;
    padding: 0;
    box-shadow: none;
    background: none;
    font-size: 12px;
  }
  .needs:hover:not(:disabled) {
    background: none;
    text-decoration: underline;
  }
  .badge .spin {
    width: 10px;
    height: 10px;
  }
  .txt {
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 320px;
  }
  .compact .txt {
    max-width: 180px;
  }
  /* Idle and ready: a green dot. Recording: an accent dot that breathes. */
  .badge:not(.danger, .live, .plain)::before {
    background: var(--ok);
    box-shadow: none;
  }
  .live::before {
    background: var(--accent);
    box-shadow: none;
    animation: breathe 1.2s var(--ease-in-out) infinite alternate;
  }
  @keyframes breathe {
    to {
      opacity: 0.35;
    }
  }
</style>
