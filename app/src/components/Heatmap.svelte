<script lang="ts">
  // Calendar heatmap (R5 instrument): one column per week (Monday first), one
  // row per weekday, a rounded tile per day. Colour (ordinal mint ramp) and
  // tile size both carry the amount; today glows; future days are not drawn.
  // The full data is in the table under the card.
  import { dayKey, fmtDay, fmtWeekday, parseDay } from "../lib/format";
  import { fmtNumber, t } from "../lib/i18n.svelte";
  import type { DayCount } from "../lib/types";

  let { days, weeks = 12 }: { days: DayCount[]; weeks?: number } = $props();

  const RAMP = ["var(--ph-found)", "var(--ph-requested)", "var(--ph-answered)", "var(--ph-done)"];
  const SIZE = [0.62, 0.74, 0.87, 1];
  let width = $state(520);
  let hover = $state<{ c: number; r: number } | null>(null);
  const LABEL = 34;
  const today = new Date();
  const todayKey = dayKey(today);

  /** Monday of the first week shown. */
  const start = $derived.by(() => {
    const dow = (today.getDay() + 6) % 7; // 0 = Monday
    return new Date(today.getFullYear(), today.getMonth(), today.getDate() - dow - (weeks - 1) * 7);
  });
  const byDay = $derived(new Map(days.map((d) => [d.day, d])));
  const cell = $derived(Math.max(10, Math.min(30, (width - LABEL) / weeks)));
  const H = $derived(cell * 7 + 20);

  /** Thresholds: quartiles of the active days. */
  const limits = $derived.by(() => {
    const w = days.map((d) => d.words).filter((x) => x > 0).sort((a, b) => a - b);
    if (!w.length) return [1, 1, 1];
    const q = (p: number) => w[Math.min(w.length - 1, Math.floor(p * w.length))];
    return [q(0.25), q(0.5), q(0.75)];
  });
  const level = (words: number) => (words >= limits[2] ? 3 : words >= limits[1] ? 2 : words >= limits[0] ? 1 : 0);

  interface Cell {
    c: number;
    r: number;
    key: string;
    date: Date;
    words: number;
    future: boolean;
  }
  const cells = $derived.by(() => {
    const out: Cell[] = [];
    for (let c = 0; c < weeks; c++) {
      for (let r = 0; r < 7; r++) {
        const date = new Date(start.getFullYear(), start.getMonth(), start.getDate() + c * 7 + r);
        const key = dayKey(date);
        out.push({ c, r, key, date, words: byDay.get(key)?.words ?? 0, future: key > todayKey });
      }
    }
    return out;
  });
  const x = (c: number) => LABEL + c * cell + cell / 2;
  const y = (r: number) => r * cell + cell / 2;
  const hovered = $derived(hover ? cells.find((k) => k.c === hover!.c && k.r === hover!.r) : null);

  function onMove(e: PointerEvent) {
    const b = (e.currentTarget as SVGSVGElement).getBoundingClientRect();
    const c = Math.floor((e.clientX - b.left - LABEL) / cell);
    const r = Math.floor((e.clientY - b.top) / cell);
    hover = c >= 0 && c < weeks && r >= 0 && r < 7 ? { c, r } : null;
  }
  const rowLabel = (r: number) => fmtWeekday(new Date(2024, 0, 1 + r)); // 1 Jan 2024 was a Monday
</script>

<div class="heat" bind:clientWidth={width}>
  <svg width={width} height={H} aria-hidden="true" onpointermove={onMove} onpointerleave={() => (hover = null)}>
    <defs>
      <filter id="hm-glow" x="-100%" y="-100%" width="300%" height="300%">
        <feGaussianBlur stdDeviation="2.6" result="b" />
        <feMerge><feMergeNode in="b" /><feMergeNode in="SourceGraphic" /></feMerge>
      </filter>
    </defs>
    {#each [0, 2, 4] as r (r)}
      <text class="axis" x="0" y={y(r)} dominant-baseline="middle">{rowLabel(r)}</text>
    {/each}
    {#each cells as k (k.key)}
      {#if !k.future}
        {#if k.words > 0}
          {@const lv = level(k.words)}
          {@const s = (cell - 4) * SIZE[lv]}
          <rect
            class="tile"
            style:--d={`${(k.c * 7 + k.r) * 4}ms`}
            x={x(k.c) - s / 2}
            y={y(k.r) - s / 2}
            width={s}
            height={s}
            rx={Math.min(5, s / 3)}
            fill={RAMP[lv]}
            filter={k.key === todayKey ? "url(#hm-glow)" : undefined}
          />
        {:else}
          <circle class="empty" cx={x(k.c)} cy={y(k.r)} r="1.6" />
        {/if}
        {#if k.key === todayKey}
          <rect class="today" x={x(k.c) - cell / 2 + 1} y={y(k.r) - cell / 2 + 1} width={cell - 2} height={cell - 2} rx="7" />
        {/if}
      {/if}
    {/each}
    <text class="axis" x={LABEL} y={H - 4}>{fmtDay(start)}</text>
    <text class="axis" x={width} y={H - 4} text-anchor="end">{t("time.today")}</text>
  </svg>
  {#if hovered && !hovered.future}
    <div class="tip-glass" style:left={`${Math.max(0, Math.min(x(hovered.c) + 12, width - 170))}px`} style:top={`${y(hovered.r) + 12}px`}>
      <strong>{fmtWeekday(hovered.date)}, {fmtDay(hovered.date)}</strong>
      <div class="mono">{t("home.wordsCount", { count: hovered.words })}</div>
    </div>
  {/if}
</div>
<ul class="legend" aria-hidden="true">
  <li class="mono">{t("home.less")}</li>
  {#each RAMP as c, i (c)}
    <li><span class="sw" style:background={c} style:transform={`scale(${SIZE[i]})`}></span></li>
  {/each}
  <li class="mono">{t("home.more")}</li>
</ul>
<details>
  <summary>{t("common.showTable")}</summary>
  <table class="small">
    <thead><tr><th scope="col">{t("home.colDay")}</th><th scope="col">{t("home.colWords")}</th></tr></thead>
    <tbody>
      {#each days.filter((d) => d.words > 0).slice(-21).reverse() as d (d.day)}
        <tr><th scope="row" class="mono">{fmtDay(parseDay(d.day))}</th><td class="mono">{fmtNumber(d.words)}</td></tr>
      {/each}
    </tbody>
  </table>
</details>

<style>
  .heat {
    position: relative;
    width: 100%;
  }
  svg {
    display: block;
    overflow: visible;
  }
  .axis {
    fill: var(--inst-muted);
    font: 500 10px var(--mono);
  }
  .tile {
    transform-box: fill-box;
    transform-origin: center;
    animation: pop 420ms var(--ease-spring) both;
    animation-delay: var(--d);
  }
  @keyframes pop {
    from {
      transform: scale(0);
      opacity: 0;
    }
  }
  .empty {
    fill: rgba(255, 255, 255, 0.16);
  }
  .today {
    fill: none;
    stroke: var(--glow);
    stroke-width: 1.5;
    stroke-opacity: 0.8;
  }
  .legend {
    display: flex;
    align-items: center;
    gap: 6px;
    list-style: none;
    margin: 10px 0 0;
    padding: 0;
    font-size: 11px;
    color: var(--inst-muted);
    justify-content: flex-end;
  }
  .sw {
    display: block;
    width: 12px;
    height: 12px;
    border-radius: 3px;
  }
  @media (prefers-reduced-motion: reduce) {
    .tile {
      animation: none;
    }
  }
</style>
