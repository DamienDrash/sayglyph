<script lang="ts">
  // Progress ring (today against the daily average). Decorative – the
  // surrounding element carries the text.
  let { value = 0, size = 40, stroke = 4 }: { value?: number; size?: number; stroke?: number } = $props();
  const r = $derived((size - stroke) / 2);
  const c = $derived(2 * Math.PI * r);
  const v = $derived(Math.max(0, Math.min(1, value)));
</script>

<svg width={size} height={size} viewBox="0 0 {size} {size}" aria-hidden="true">
  <circle class="track" cx={size / 2} cy={size / 2} {r} fill="none" stroke-width={stroke} />
  <circle
    class="arc"
    cx={size / 2}
    cy={size / 2}
    {r}
    fill="none"
    stroke-width={stroke}
    stroke-linecap="round"
    stroke-dasharray={c}
    stroke-dashoffset={c * (1 - v)}
    transform="rotate(-90 {size / 2} {size / 2})"
  />
</svg>

<style>
  svg {
    display: block;
    flex: none;
  }
  .track {
    stroke: var(--line-strong);
  }
  .arc {
    stroke: var(--accent);
    transition: stroke-dashoffset 600ms var(--ease-out);
  }
</style>
