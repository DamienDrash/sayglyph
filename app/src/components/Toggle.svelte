<script lang="ts">
  // On/off switch (role="switch"), "Tropfen & Raster": a near-white knob on a
  // solid track. On a change the knob flows like a drop – the leading side
  // shoots ahead, the rest follows through a neck – and settles in 480 ms with
  // no seam; then the dot glyph inside it re-forms (I = on, O = off). The rim
  // lights up only while the knob moves, never at rest. Frame values are plain
  // variables written straight to the SVG; only `checked` is reactive.
  // The visible label is given by the row via aria-labelledby or `label`.
  import { onMount, untrack } from "svelte";
  import { bump, clamp, eIO, f2, lerp, reducedMotion, run, setA, spring, type Run } from "../lib/anim";
  import { Dots, GLYPHS } from "../lib/dots";
  import { dumbbell } from "../lib/liquid";

  let {
    checked,
    onchange,
    disabled = false,
    label,
    labelledby,
  }: { checked: boolean; onchange: (v: boolean) => void; disabled?: boolean; label?: string; labelledby?: string } = $props();

  const DUR = 480;
  const DUR_REDUCED = 240;
  const OFF = 16;
  const ON = 44;
  const R = 12;

  let svg: SVGSVGElement;
  let track: SVGRectElement;
  let fill: SVGRectElement;
  let knob: SVGPathElement;
  let dots: Dots | null = null;

  // Per-frame state: plain variables, never $state.
  let on = untrack(() => checked);
  let lead = on ? ON : OFF;
  let trail = lead;
  let f = on ? 1 : 0;
  let L0 = lead;
  let T0 = trail;
  let f0 = f;
  let target = lead;
  let job: Run | null = null;

  function draw(t: number, reduced: boolean) {
    const d = Math.abs(lead - trail);
    const s = clamp(d / 28);
    // The neck relaxes completely once the leading drop has landed (within 2 px): no seam.
    const landed = clamp(Math.abs(target - lead) / 2);
    const rl = R * (1 - 0.05 * s * landed);
    const rt = R * (1 - 0.32 * s * landed);
    const pinch = Math.min(rl, rt) * 0.62 * s * landed;
    const right = lead >= trail;
    const [x1, r1, x2, r2] = right ? [trail, rt, lead, rl] : [lead, rl, trail, rt];
    setA(knob, "d", dumbbell(x1, r1, x2, r2, 16, pinch));
    // The track stretches a little towards the leading side.
    const ext = f2(2.4 * s);
    const x = f2(right ? 0.5 : 0.5 - ext);
    const w = f2(59 + ext);
    for (const r of [track, fill]) {
      setA(r, "x", x);
      setA(r, "width", w);
    }
    setA(fill, "opacity", f2(f));
    setA(knob, "stroke-opacity", f2(reduced ? 0 : bump(clamp(t / DUR)) * 0.9));
    dots?.frame(clamp(t / (reduced ? DUR_REDUCED : DUR)), (lead + trail) / 2, 16, 3.5 + d * 0.45, 5.5);
  }

  function go(v: boolean) {
    on = v;
    L0 = lead;
    T0 = trail;
    f0 = f;
    target = v ? ON : OFF;
    dots?.begin(v ? GLYPHS.I : GLYPHS.O);
    job?.stop();
    const reduced = reducedMotion();
    const dur = reduced ? DUR_REDUCED : DUR;
    job = run(dur, (t) => {
      if (reduced) {
        lead = trail = lerp(L0, target, eIO(clamp(t / 180)));
      } else {
        // The leading drop (stiff) moves first, the rest of the metal 60 ms later.
        lead = lerp(L0, target, spring(t, 28, 0.76));
        trail = lerp(T0, target, spring(t - 60, 19, 0.7));
      }
      f = lerp(f0, on ? 1 : 0, eIO(clamp(t / (reduced ? DUR_REDUCED : 300))));
      if (t >= dur) {
        lead = trail = target;
        f = on ? 1 : 0;
      }
      draw(t, reduced);
    });
  }

  onMount(() => {
    dots = new Dots(svg, 12, 1.3, 7, "tg-dots");
    dots.snap(on ? GLYPHS.I : GLYPHS.O, lead, 16);
    draw(DUR, true);
    return () => job?.stop();
  });

  $effect(() => {
    const v = checked;
    untrack(() => {
      if (dots && v !== on) go(v);
    });
  });
</script>

<button
  type="button"
  class="tg"
  class:on={checked}
  role="switch"
  aria-checked={checked}
  aria-label={label}
  aria-labelledby={labelledby}
  {disabled}
  onclick={() => onchange(!checked)}
>
  <svg bind:this={svg} viewBox="0 0 60 32" width="60" height="32" aria-hidden="true">
    <rect bind:this={track} class="tg-track" x="0.5" y="0.5" width="59" height="31" rx="15.5" />
    <rect bind:this={fill} class="tg-fill" x="0.5" y="0.5" width="59" height="31" rx="15.5" />
    <path bind:this={knob} class="tg-knob" stroke-opacity="0" />
  </svg>
</button>

<style>
  .tg {
    all: unset;
    box-sizing: border-box;
    flex: none;
    display: block;
    width: 60px;
    height: 32px;
    border-radius: 16px;
    cursor: default;
  }
  .tg:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 3px;
  }
  .tg:disabled {
    opacity: 0.45;
  }
  svg {
    display: block;
    overflow: visible;
  }
  /* Right to left: the knob sits on the right when off. */
  :global([dir="rtl"]) .tg svg {
    transform: scaleX(-1);
  }
  .tg-track {
    fill: var(--tg-off);
  }
  .tg-fill {
    fill: var(--tg-on);
  }
  .tg-knob {
    fill: var(--knob);
    stroke: var(--tg-flash);
    stroke-width: 1.2;
  }
  /* The glyph takes the track's colour family and fades with the state. */
  .tg :global(.tg-dots) {
    fill: var(--tg-glyph-off);
    transition: fill 200ms ease;
  }
  .tg.on :global(.tg-dots) {
    fill: var(--tg-glyph-on);
  }
  @media (forced-colors: active) {
    .tg-track,
    .tg-fill {
      fill: CanvasText;
    }
    .tg-knob {
      fill: Canvas;
      stroke: CanvasText;
      stroke-opacity: 1;
    }
    .tg :global(.tg-dots),
    .tg.on :global(.tg-dots) {
      fill: CanvasText;
    }
  }
</style>
