// Liquid selection shapes ("Tropfen & Raster"): a rounded rectangle whose
// leading edge runs ahead of the trailing one, whose long sides pinch into a
// neck while it stretches, and which snaps round on arrival. Used by the
// sidebar and by every segmented control (`use:liquidSelect`).

import { clamp, f2, lerp, reducedMotion, run, setA, spring, type Run } from "./anim";

const NS = "http://www.w3.org/2000/svg";

/** Rounded rect from (x0,y0) to (x1,y1) whose long sides pinch by px (vertical) / py (horizontal). */
export function blobRect(x0: number, y0: number, x1: number, y1: number, r: number, px: number, py: number): string {
  r = Math.min(r, (x1 - x0) / 2, (y1 - y0) / 2);
  const mx = (x0 + x1) / 2;
  const my = (y0 + y1) / 2;
  return (
    `M${f2(x0 + r)},${f2(y0)}Q${f2(mx)},${f2(y0 + py * 2)} ${f2(x1 - r)},${f2(y0)}Q${f2(x1)},${f2(y0)} ${f2(x1)},${f2(y0 + r)}` +
    `Q${f2(x1 - px * 2)},${f2(my)} ${f2(x1)},${f2(y1 - r)}Q${f2(x1)},${f2(y1)} ${f2(x1 - r)},${f2(y1)}` +
    `Q${f2(mx)},${f2(y1 - py * 2)} ${f2(x0 + r)},${f2(y1)}Q${f2(x0)},${f2(y1)} ${f2(x0)},${f2(y1 - r)}` +
    `Q${f2(x0 + px * 2)},${f2(my)} ${f2(x0)},${f2(y0 + r)}Q${f2(x0)},${f2(y0)} ${f2(x0 + r)},${f2(y0)}Z`
  );
}

/** Two circles joined by a pinched neck: the toggle knob while it flows. */
export function dumbbell(x1: number, r1: number, x2: number, r2: number, cy: number, pinch: number): string {
  if (x2 - x1 < 0.3) {
    const r = Math.max(r1, r2);
    const x = (x1 + x2) / 2;
    return `M${f2(x - r)},${cy}a${f2(r)},${f2(r)} 0 1,0 ${f2(2 * r)},0a${f2(r)},${f2(r)} 0 1,0 ${f2(-2 * r)},0Z`;
  }
  const k = (x2 - x1) * 0.42;
  return (
    `M${f2(x1)},${f2(cy - r1)}A${f2(r1)},${f2(r1)} 0 0 0 ${f2(x1)},${f2(cy + r1)}` +
    `C${f2(x1 + k)},${f2(cy + r1 - pinch)} ${f2(x2 - k)},${f2(cy + r2 - pinch)} ${f2(x2)},${f2(cy + r2)}` +
    `A${f2(r2)},${f2(r2)} 0 0 0 ${f2(x2)},${f2(cy - r2)}` +
    `C${f2(x2 - k)},${f2(cy - r2 + pinch)} ${f2(x1 + k)},${f2(cy - r1 + pinch)} ${f2(x1)},${f2(cy - r1)}Z`
  );
}

/** Restart a one-shot CSS fade (reduced motion: no frame job at all). */
export function cssFade(node: Element, cls = "lq-fade") {
  node.classList.remove(cls);
  void (node as HTMLElement).getBoundingClientRect?.();
  node.classList.add(cls);
}

/** A box in the container's coordinates. */
export interface Box {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

export const boxOf = (el: HTMLElement): Box => ({
  x0: el.offsetLeft,
  y0: el.offsetTop,
  x1: el.offsetLeft + el.offsetWidth,
  y1: el.offsetTop + el.offsetHeight,
});

/**
 * Flow a selection shape from one box to another along one axis: the edge in
 * the direction of travel uses the fast spring, the other edge a slower one
 * that starts 70 ms later, and the long sides pinch while the shape is
 * stretched. Returns the running animation; `draw` gets the current box and
 * the pinch.
 */
export function flow(from: Box, to: Box, axis: "x" | "y", dur: number, draw: (b: Box, pinch: number) => void, extra?: (t: number) => void): Run {
  const a0 = axis === "x" ? from.x0 : from.y0;
  const b0 = axis === "x" ? from.x1 : from.y1;
  const ta = axis === "x" ? to.x0 : to.y0;
  const tb = axis === "x" ? to.x1 : to.y1;
  const forward = ta >= a0;
  return run(dur, (t) => {
    const fast = spring(t, 24, 0.78);
    const slow = spring(t - 70, 15, 0.6);
    let a: number, b: number;
    if (forward) {
      b = lerp(b0, tb, fast);
      a = lerp(a0, ta, slow);
    } else {
      a = lerp(a0, ta, fast);
      b = lerp(b0, tb, slow);
    }
    const stretch = Math.max(0, b - a - (tb - ta));
    // The cross axis follows the fast spring (sizes can differ between items).
    const c0 = axis === "x" ? lerp(from.y0, to.y0, fast) : lerp(from.x0, to.x0, fast);
    const c1 = axis === "x" ? lerp(from.y1, to.y1, fast) : lerp(from.x1, to.x1, fast);
    const box = axis === "x" ? { x0: a, x1: b, y0: c0, y1: c1 } : { x0: c0, x1: c1, y0: a, y1: b };
    draw(box, clamp(stretch * 0.05, 0, axis === "x" ? 3.5 : 5));
    extra?.(t);
  });
}

const SELECTED = '[aria-checked="true"],[aria-pressed="true"],[aria-selected="true"]';

/**
 * Svelte action for a segmented control: draws the selected segment as one
 * liquid SVG shape behind the buttons and lets it flow to the next choice.
 * Works with role=radio (aria-checked), toggle buttons (aria-pressed) and tabs
 * (aria-selected); the markup and its semantics stay untouched.
 */
export function liquidSelect(node: HTMLElement) {
  const svg = document.createElementNS(NS, "svg");
  svg.setAttribute("class", "lq");
  svg.setAttribute("aria-hidden", "true");
  const path = document.createElementNS(NS, "path");
  path.setAttribute("class", "lq-shape");
  svg.appendChild(path);
  node.classList.add("liquid");
  node.prepend(svg);

  let cur: Box | null = null;
  let anim: Run | null = null;
  const radius = 7;

  const selected = () => node.querySelector<HTMLElement>(`:scope > button:is(${SELECTED})`);
  const draw = (b: Box | null, pinch = 0) => setA(path, "d", b ? blobRect(b.x0, b.y0, b.x1, b.y1, radius, 0, pinch) : "");
  const size = () => {
    setA(svg, "width", node.clientWidth);
    setA(svg, "height", node.clientHeight);
  };

  function snap() {
    anim?.stop();
    anim = null;
    size();
    const s = selected();
    cur = s ? boxOf(s) : null;
    draw(cur);
  }

  function move() {
    const s = selected();
    if (!s) return snap();
    const to = boxOf(s);
    if (!cur || (cur.x0 === to.x0 && cur.x1 === to.x1)) return snap();
    anim?.stop();
    if (reducedMotion()) {
      cur = to;
      draw(to);
      cssFade(path);
      return;
    }
    const from = cur;
    cur = to;
    anim = flow(from, to, "x", 650, (b, p) => draw(b, p));
  }

  const mo = new MutationObserver((list) => {
    if (!svg.isConnected || svg.parentNode !== node) node.prepend(svg);
    if (list.some((m) => m.type === "attributes")) move();
  });
  mo.observe(node, { attributes: true, subtree: true, childList: true, attributeFilter: ["aria-checked", "aria-pressed", "aria-selected"] });
  const ro = new ResizeObserver(snap);
  ro.observe(node);
  snap();

  return {
    destroy() {
      mo.disconnect();
      ro.disconnect();
      anim?.stop();
      svg.remove();
      node.classList.remove("liquid");
    },
  };
}
