<script lang="ts">
  // Words per day: thin bars for the days and one accent monotone curve for
  // the 7-day average, with a faint area under it and the dashed overall
  // average. Hover or arrow keys pick a day; the same text is
  // announced to screen readers.
  import { fmtDay, fmtWeekday, parseDay } from "../lib/format";
  import { fmtNumber, t } from "../lib/i18n.svelte";
  import { smoothPath } from "../lib/smooth";
  import type { DayCount } from "../lib/types";

  let { days }: { days: DayCount[] } = $props();

  let width = $state(640);
  const H = 190;
  const PAD = { l: 40, r: 12, t: 16, b: 24 };
  let hover = $state<number | null>(null);
  const uid = `wc-${Math.random().toString(36).slice(2, 8)}`;

  const yMax = $derived.by(() => {
    const m = Math.max(100, ...days.map((d) => d.words));
    const step = m <= 500 ? 100 : m <= 2000 ? 500 : 1000;
    return Math.ceil(m / step) * step;
  });
  const avg = $derived(days.length ? days.reduce((a, d) => a + d.words, 0) / days.length : 0);
  const x = (i: number) => PAD.l + (days.length > 1 ? (i * (width - PAD.l - PAD.r)) / (days.length - 1) : 0);
  const y = (v: number) => PAD.t + (H - PAD.t - PAD.b) * (1 - v / yMax);
  /** Rolling 7-day average (fewer days at the start). */
  const rolling = $derived(
    days.map((_, i) => {
      const w = days.slice(Math.max(0, i - 6), i + 1);
      return w.reduce((a, d) => a + d.words, 0) / w.length;
    }),
  );
  const line = $derived(smoothPath(rolling.map((v, i) => [x(i), y(v)])));
  const barW = $derived(Math.max(1.5, Math.min(6, ((width - PAD.l - PAD.r) / Math.max(1, days.length)) * 0.45)));
  const area = $derived(days.length > 1 ? `${line} L${x(days.length - 1)},${y(0)} L${x(0)},${y(0)} Z` : "");
  const ticks = $derived([0, yMax / 2, yMax]);
  const last = $derived(days.length - 1);

  function onMove(e: PointerEvent) {
    const r = (e.currentTarget as SVGSVGElement).getBoundingClientRect();
    if (days.length < 2) return;
    const px = e.clientX - r.left;
    const step = (width - PAD.l - PAD.r) / (days.length - 1);
    hover = Math.max(0, Math.min(last, Math.round((px - PAD.l) / step)));
  }
  function onKey(e: KeyboardEvent) {
    const cur = hover ?? last;
    const next =
      e.key === "ArrowLeft" || e.key === "ArrowDown" ? cur - 1
      : e.key === "ArrowRight" || e.key === "ArrowUp" ? cur + 1
      : e.key === "Home" ? 0
      : e.key === "End" ? last
      : null;
    if (next === null) return;
    e.preventDefault();
    hover = Math.max(0, Math.min(last, next));
  }
  const label = (i: number) => {
    const d = parseDay(days[i].day);
    return `${fmtWeekday(d)}, ${fmtDay(d)}`;
  };
  const valueText = $derived(days.length ? `${label(hover ?? last)}: ${t("home.wordsCount", { count: days[hover ?? last].words })}` : "");
</script>

<div
  class="wc"
  bind:clientWidth={width}
  role="slider"
  tabindex="0"
  aria-label={t("home.lineTitle")}
  aria-valuemin={0}
  aria-valuemax={Math.max(0, last)}
  aria-valuenow={hover ?? last}
  aria-valuetext={valueText}
  onkeydown={onKey}
  onfocus={() => (hover ??= last)}
  onblur={() => (hover = null)}
>
  <svg {width} height={H} aria-hidden="true" onpointermove={onMove} onpointerleave={() => (hover = null)}>
    <defs>
      <linearGradient id="{uid}-fill" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" stop-color="var(--accent)" stop-opacity="0.18" />
        <stop offset="1" stop-color="var(--accent)" stop-opacity="0" />
      </linearGradient>
    </defs>
    {#each ticks as v (v)}
      <line class="grid" x1={PAD.l} x2={width - PAD.r} y1={y(v)} y2={y(v)} />
      <text class="axis" x={PAD.l - 8} y={y(v)} text-anchor="end" dominant-baseline="middle">{fmtNumber(v)}</text>
    {/each}
    {#if days.length > 1}
      {#each days as d, i (d.day)}
        {#if d.words > 0}
          <rect class="day" class:today={i === last} x={x(i) - barW / 2} y={y(d.words)} width={barW} height={y(0) - y(d.words)} rx={barW / 2} />
        {/if}
      {/each}
      <path class="area" d={area} fill="url(#{uid}-fill)" />
      <line class="avg" x1={PAD.l} x2={width - PAD.r} y1={y(avg)} y2={y(avg)} />
      <path class="edge" d={line} pathLength="1" />
      <circle class="now" cx={x(last)} cy={y(rolling[last])} r="4.5" />
      <text class="axis" x={x(0)} y={H - 4}>{fmtDay(parseDay(days[0].day))}</text>
      <text class="axis" x={x(last)} y={H - 4} text-anchor="end">{t("time.today")}</text>
    {/if}
    {#if hover !== null}
      <line class="cross" x1={x(hover)} x2={x(hover)} y1={PAD.t - 6} y2={y(0)} />
      <circle class="dot" cx={x(hover)} cy={y(rolling[hover])} r="4" />
    {/if}
  </svg>
  <span class="avg-label" aria-hidden="true" style:top={`${y(avg) - 16}px`} style:left={`${PAD.l + 4}px`}>⌀ {fmtNumber(Math.round(avg))}</span>
  {#if hover !== null}
    <div class="tip-glass" style:left={`${Math.max(0, Math.min(x(hover) + 14, width - 170))}px`} style:top="8px">
      <strong>{label(hover)}</strong>
      <div>{t("home.wordsCount", { count: days[hover].words })} · {t("home.dictationsCount", { count: days[hover].dictations })}</div>
      <div class="muted-i">{t("home.rolling", { avg: Math.round(rolling[hover]) })}</div>
    </div>
  {/if}
</div>

<style>
  .wc {
    position: relative;
    width: 100%;
    border-radius: var(--r-s);
    outline-offset: 4px;
  }
  svg {
    display: block;
    touch-action: none;
    overflow: visible;
  }
  .grid {
    stroke: var(--line);
  }
  .axis {
    fill: var(--text-3);
    font: 400 10.5px var(--font);
    font-variant-numeric: tabular-nums;
  }
  .edge {
    fill: none;
    stroke: var(--accent);
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-dasharray: 1;
    stroke-dashoffset: 0;
    animation: draw 900ms var(--ease-out) both;
  }
  .area {
    animation: fade 600ms var(--ease-in-out) both;
  }
  @keyframes draw {
    from {
      stroke-dashoffset: 1;
    }
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
  .avg {
    stroke: var(--text-3);
    stroke-dasharray: 2 4;
  }
  .day {
    fill: var(--chart-bar);
  }
  .day.today {
    fill: var(--accent);
  }
  .muted-i {
    color: var(--text-2);
  }
  .avg-label {
    position: absolute;
    font-size: 10.5px;
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
    pointer-events: none;
  }
  .now {
    fill: var(--accent);
  }
  .cross {
    stroke: var(--text-3);
  }
  .dot {
    fill: var(--accent);
    stroke: var(--bg);
    stroke-width: 2;
  }
  @media (prefers-reduced-motion: reduce) {
    .edge,
    .area {
      animation: fade 120ms linear both;
    }
  }
</style>
