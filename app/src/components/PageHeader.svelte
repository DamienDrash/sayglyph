<script lang="ts">
  // Page header: a large title, a quiet lead line below it, actions at the
  // end. No breadcrumb, no box: the title carries the screen.
  import type { Snippet } from "svelte";

  interface Props {
    title: string;
    sub?: Snippet;
    actions?: Snippet;
  }
  let { title, sub, actions }: Props = $props();
</script>

<header class="page-head">
  <div class="left">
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
    margin-bottom: 44px;
  }
  .left {
    min-width: 0;
  }
  h1 {
    margin: 0;
  }
  .sub {
    margin-top: 6px;
    color: var(--text-2);
    max-width: 68ch;
  }
  .sub :global(p) {
    margin: 0;
  }
</style>
