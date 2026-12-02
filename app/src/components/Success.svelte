<script lang="ts">
  // Success choreography (R4, docs/DESIGN-LANGUAGE.md §6.7): fragments
  // converge, merge into one tilted tile that settles on a spring, a tick
  // pops in, a ripple expands and fades, then the result text fades up.
  // Purely decorative; the title is the announced text.
  let { title, text = "" }: { title: string; text?: string } = $props();
</script>

<div class="success">
  <div class="stage" aria-hidden="true">
    <span class="frag f1"></span><span class="frag f2"></span><span class="frag f3"></span><span class="frag f4"></span>
    <span class="tile">
      <svg viewBox="0 0 24 24" width="30" height="30"><path class="tick" d="M5 12.5l4.5 4.5L19 7.5" /></svg>
    </span>
    <span class="ripple"></span>
  </div>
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
  .stage {
    position: relative;
    width: 96px;
    height: 96px;
    margin-bottom: 14px;
  }
  .frag,
  .tile,
  .ripple {
    position: absolute;
    left: 50%;
    top: 50%;
  }
  .frag {
    width: 22px;
    height: 22px;
    margin: -11px 0 0 -11px;
    border-radius: 7px;
    background: var(--success);
    opacity: 0;
    animation: converge 300ms var(--ease-out) both;
  }
  .f1 { --x: -34px; --y: -30px; }
  .f2 { --x: 34px; --y: -30px; animation-delay: 30ms; }
  .f3 { --x: -34px; --y: 30px; animation-delay: 60ms; }
  .f4 { --x: 34px; --y: 30px; animation-delay: 90ms; }
  @keyframes converge {
    0% { opacity: 1; transform: translate(var(--x), var(--y)); }
    90% { opacity: 1; }
    100% { opacity: 0; transform: translate(0, 0) scale(0.6); }
  }
  .tile {
    width: 64px;
    height: 64px;
    margin: -32px 0 0 -32px;
    border-radius: 20px;
    background: var(--success);
    display: grid;
    place-items: center;
    animation: settle 420ms var(--ease-spring) 300ms both;
  }
  @keyframes settle {
    from { opacity: 0; transform: rotate(-14deg) scale(0.4); }
    to { opacity: 1; transform: rotate(0) scale(1); }
  }
  .tick {
    fill: none;
    stroke: #101414;
    stroke-width: 2.6;
    stroke-linecap: round;
    stroke-linejoin: round;
    stroke-dasharray: 24;
    stroke-dashoffset: 24;
    animation: draw 260ms var(--ease-out) 620ms forwards;
  }
  @keyframes draw {
    to { stroke-dashoffset: 0; }
  }
  .ripple {
    width: 64px;
    height: 64px;
    margin: -32px 0 0 -32px;
    border-radius: 50%;
    border: 2px solid var(--success);
    opacity: 0;
    animation: ripple 450ms var(--ease-out) 700ms both;
  }
  @keyframes ripple {
    0% { opacity: 0.8; transform: scale(1); }
    100% { opacity: 0; transform: scale(1.9); }
  }
  .title {
    font-size: 22px;
    font-weight: 600;
    letter-spacing: -0.02em;
    margin: 0 0 4px;
    animation: up 300ms var(--ease-in-out) 900ms both;
  }
  .text {
    margin: 0;
    color: inherit;
    opacity: 0.8;
    animation: up 300ms var(--ease-in-out) 960ms both;
  }
  @keyframes up {
    from { opacity: 0; transform: translateY(6px); filter: blur(4px); }
  }
  @media (prefers-reduced-motion: reduce) {
    .frag,
    .ripple {
      display: none;
    }
    .tick {
      stroke-dashoffset: 0;
    }
  }
</style>
