<script lang="ts">
  // Page header (docs/DESIGN-LANGUAGE.md §6.2): mono breadcrumb, large h1,
  // a secondary line with " · " separators, actions on the right.
  import type { Snippet } from "svelte";

  interface Props {
    crumb: string;
    title: string;
    sub?: Snippet;
    actions?: Snippet;
  }
  let { crumb, title, sub, actions }: Props = $props();
</script>

<header class="page-head">
  <div class="left">
    <p class="crumb">Sayglyph / {crumb}</p>
    <h1 tabindex="-1">{title}</h1>
    {#if sub}<div class="sub">{@render sub()}</div>{/if}
  </div>
  {#if actions}<div class="right actions">{@render actions()}</div>{/if}
</header>

<style>
  .page-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-end;
    gap: 16px 24px;
    flex-wrap: wrap;
    margin-bottom: 24px;
  }
  .left {
    min-width: 0;
  }
  h1 {
    margin: 0;
  }
  .sub {
    margin-top: 8px;
    font-size: 14px;
    color: var(--muted);
    max-width: 68ch;
  }
  .sub :global(p) {
    margin: 0;
  }
</style>
