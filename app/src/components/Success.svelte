<script lang="ts">
  // Success: a liquid drop settles, then its dots re-form into a check
  // ("liquid first, dots after"); the result text fades up. One short run of
  // the shared scheduler, then no frames. Purely decorative; the title is the
  // announced text.
  import { onMount } from "svelte";
  import { clamp, f2, reducedMotion, run, setA, spring, type Run } from "../lib/anim";
  import { Dots, glyph } from "../lib/dots";

  const CHECK = glyph(["......#", ".....##", "#...##.", "##.##..", ".###...", "..#....", "......."], 5.2);

  let { title, text = "" }: { title: string; text?: string } = $props();

  let svg: SVGSVGElement;
  let drop: SVGCircleElement;

  onMount(() => {
    const dots = new Dots(svg, CHECK.length, 2.3, 5, "sx-dots");
    let job: Run | null = null;
    if (reducedMotion()) {
      setA(drop, "r", 30);
      dots.snap(CHECK, 0, 0);
    } else {
      dots.reset();
      dots.begin(CHECK);
      job = run(900, (t) => {
        setA(drop, "r", f2(30 * spring(t, 18, 0.55)));
        dots.frame(clamp((t - 140) / 700), 0, 0, 12, 12);
      });
    }
    return () => job?.stop();
  });
</script>

<div class="success">
  <svg bind:this={svg} viewBox="-40 -40 80 80" width="80" height="80" aria-hidden="true">
    <circle bind:this={drop} class="drop" cx="0" cy="0" r="0" />
  </svg>
  <p class="title">{title}</p>
  {#if text}<p class="text">{text}</p>{/if}
</div>

<style>
  .success {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    padding: 8px 0 4px;
  }
  svg {
    display: block;
    margin-bottom: 14px;
    overflow: visible;
  }
  .drop {
    fill: color-mix(in srgb, var(--ok) 16%, transparent);
  }
  svg :global(.sx-dots) {
    fill: var(--ok-ink);
  }
  .title {
    font-size: 20px;
    font-weight: 600;
    letter-spacing: -0.015em;
    margin: 0 0 4px;
    animation: up 300ms ease 600ms both;
  }
  .text {
    margin: 0;
    color: var(--text-2);
    animation: up 300ms ease 660ms both;
  }
  @keyframes up {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
</style>
