<script lang="ts">
  // Key caps of a shortcut: <kbd> per key, joined with "+". Always laid out
  // left to right, also in right-to-left languages, like macOS menus.
  import { capLabel } from "../lib/keys";

  let { caps, twice = false }: { caps: string[]; twice?: boolean } = $props();
</script>

<span class="keys" dir="ltr">
  {#if twice && caps.length === 1 && capLabel(caps[0]).length <= 2}
    <kbd class="key">{capLabel(caps[0])}</kbd><kbd class="key">{capLabel(caps[0])}</kbd>
  {:else}
    {#each caps as c, i (i)}{#if i > 0}+{/if}<kbd class="key">{capLabel(c)}</kbd>{/each}{#if twice}<span class="times">×2</span>{/if}
  {/if}
</span>

<style>
  .times {
    margin-inline-start: 4px;
    font-weight: 600;
  }
  .keys {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    white-space: nowrap;
  }
</style>
