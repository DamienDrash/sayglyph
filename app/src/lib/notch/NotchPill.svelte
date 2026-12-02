<script lang="ts">
  // The recording indicator at the notch. Svelte passes the state in; the
  // pill (pill.ts) animates it with the shared scheduler, writing straight
  // to the SVG and the two label nodes. Nothing here changes per frame.
  // Hidden from assistive apps: Rust announces results to VoiceOver. Live
  // text is never announced: it would be read aloud into the microphone.
  import { onMount } from "svelte";
  import { NotchPill, type Geometry } from "./pill";
  import type { NotchState } from "./states";

  interface Props {
    current: NotchState;
    label: string;
    /** Live text while recording (display only, never announced). */
    live?: string;
    words?: number;
    geometry: Geometry;
    /** Preview only: draw one still frame this many ms after the change. */
    frozenAt?: number | null;
    /** Preview only: the state shown before `current`. */
    previous?: NotchState | null;
    /** Preview only: a simulated voice instead of real levels. */
    simulate?: boolean;
  }

  let { current, label, live = "", words = 0, geometry, frozenAt = null, previous = null, simulate = false }: Props = $props();

  let svg: SVGSVGElement;
  let labA: HTMLSpanElement;
  let labB: HTMLSpanElement;
  // A plain holder, not state: the pill is created once and never replaced.
  const ref: { pill: NotchPill | null } = { pill: null };

  /** A level event from the microphone; read by the next frame, not reactive. */
  export function pushLevel(level: number) {
    ref.pill?.pushLevel(level);
  }

  onMount(() => {
    const p = new NotchPill(svg, labA, labB);
    ref.pill = p;
    return () => p.stop();
  });

  $effect(() => {
    if (ref.pill) ref.pill.simulate = simulate;
  });

  $effect(() => {
    ref.pill?.setGeometry(geometry);
  });

  $effect(() => {
    const p = ref.pill;
    if (!p) return;
    if (frozenAt != null) {
      if (previous) p.snap(previous, "", 0);
      p.go(current, label, words, frozenAt);
    } else {
      p.go(current, label, words);
    }
  });

  // After the label effect: a still frame (previews) redraws the label, so
  // the live text follows every label change too.
  $effect(() => {
    const recording = current === "hold" || current === "handsfree" || current === "command";
    void label;
    ref.pill?.liveText(recording ? live : "");
  });
</script>

<div class="notch" aria-hidden="true">
  <svg bind:this={svg} class="field"></svg>
  <span bind:this={labA} class="nlab"></span>
  <span bind:this={labB} class="nlab"></span>
</div>

<style>
  .notch {
    position: fixed;
    inset: 0;
    pointer-events: none;
    user-select: none;
    cursor: default;
  }
  .field {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  .nlab {
    position: absolute;
    left: 0;
    top: 0;
    opacity: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    /* Normal letter spacing at caption size (the arena's hero ran too tight). */
    font: 500 12px/16px -apple-system, "SF Pro Text", system-ui, sans-serif;
    letter-spacing: normal;
    color: #e8e8ec;
    -webkit-font-smoothing: antialiased;
    will-change: opacity, transform;
  }
  @media (prefers-reduced-motion: reduce) {
    .nlab {
      will-change: auto;
    }
  }
  @media (prefers-contrast: more) {
    .field :global(.rim) {
      stroke-width: 2px;
    }
    .nlab {
      color: #fff;
    }
  }
  @media (forced-colors: active) {
    .field :global(.body) {
      fill: Canvas;
    }
    .field :global(.rim) {
      stroke: CanvasText;
    }
    .nlab {
      color: CanvasText;
    }
  }
</style>
