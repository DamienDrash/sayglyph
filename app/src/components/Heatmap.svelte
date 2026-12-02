<script lang="ts">
  // Calendar heatmap as a dot matrix: one column per week (Monday first), one
  // row per weekday, one dot per day. Size and strength of the accent both
  // carry the amount; today has a ring; future days are not drawn. All dots of
  // one level are a single path (five paths in all, not one node per day).
  // The full data is in the table under it.
  import { dayKey, fmtDay, fmtWeekday, parseDay } from "../lib/format";
  import { fmtNumber, t } from "../lib/i18n.svelte";
  import type { DayCount } from "../lib/types";
  import { circlesPath, type Pt } from "../lib/dots";

  let { days, weeks = 12 }: { days: DayCount[]; weeks?: number } = $props();

  /** Opacity and radius (share of the half cell) per level, from less to more. */
  const ALPHA = [0.35, 0.55, 0.78, 1];
  const SIZE = [0.2, 0.27, 0.34, 0.42];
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
  const cell = $derived(Math.max(10, Math.min(26, (width - LABEL) / weeks)));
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
  /** One path per level, plus one for the empty days. */
  const layers = $derived.by(() => {
    const pts: Pt[][] = [[], [], [], []];
    const empty: Pt[] = [];
    let todayCell: Cell | null = null;
    for (const k of cells) {
      if (k.future) continue;
      if (k.key === todayKey) todayCell = k;
      if (k.words > 0) pts[level(k.words)].push([x(k.c), y(k.r)]);
      else empty.push([x(k.c), y(k.r)]);
    }
    return {
      levels: pts.map((p, lv) => circlesPath(p, Math.max(1.6, (cell / 2) * SIZE[lv]))),
      empty: circlesPath(empty, 1.4),
      today: todayCell,
    };
  });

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
    {#each [0, 2, 4] as r (r)}
      <text class="axis" x="0" y={y(r)} dominant-baseline="middle">{rowLabel(r)}</text>
    {/each}
    <path class="empty" d={layers.empty} />
    {#each layers.levels as d, lv (lv)}
      <path class="lv" d={d} opacity={ALPHA[lv]} />
    {/each}
    {#if layers.today}
      <circle class="today" cx={x(layers.today.c)} cy={y(layers.today.r)} r={cell / 2 - 1.5} />
    {/if}
    <text class="axis" x={LABEL} y={H - 4}>{fmtDay(start)}</text>
    <text class="axis" x={width} y={H - 4} text-anchor="end">{t("time.today")}</text>
  </svg>
  {#if hovered && !hovered.future}
    <div class="tip-glass" style:left={`${Math.max(0, Math.min(x(hovered.c) + 12, width - 170))}px`} style:top={`${y(hovered.r) + 12}px`}>
      <strong>{fmtWeekday(hovered.date)}, {fmtDay(hovered.date)}</strong>
      <div>{t("home.wordsCount", { count: hovered.words })}</div>
    </div>
  {/if}
</div>
<ul class="legend" aria-hidden="true">
  <li>{t("home.less")}</li>
  {#each ALPHA as a, i (i)}
    <li><span class="sw" style:opacity={a} style:transform={`scale(${SIZE[i] / SIZE[3]})`}></span></li>
  {/each}
  <li>{t("home.more")}</li>
</ul>
<details>
  <summary>{t("common.showTable")}</summary>
  <table class="small">
    <thead><tr><th scope="col">{t("home.colDay")}</th><th scope="col">{t("home.colWords")}</th></tr></thead>
    <tbody>
      {#each days.filter((d) => d.words > 0).slice(-21).reverse() as d (d.day)}
        <tr><th scope="row">{fmtDay(parseDay(d.day))}</th><td class="num">{fmtNumber(d.words)}</td></tr>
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
    fill: var(--text-3);
    font: 400 10.5px var(--font);
  }
  .lv {
    fill: var(--accent);
  }
  .empty {
    fill: var(--line-strong);
  }
  .today {
    fill: none;
    stroke: var(--accent);
    stroke-width: 1.2;
  }
  .legend {
    display: flex;
    align-items: center;
    gap: 6px;
    list-style: none;
    margin: 10px 0 0;
    padding: 0;
    font-size: 11.5px;
    color: var(--text-3);
    justify-content: flex-end;
  }
  .sw {
    display: block;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--accent);
  }
</style>
