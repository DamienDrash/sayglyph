// Pure motion helpers for the notch pill (ported from the arena prototype C,
// docs/research/ui-arena-2026-12-02/C). Every curve is a closed-form function
// of time, so a frame can be computed for any t (snapshots, `?t=` previews).

export const clamp = (x: number, a = 0, b = 1) => (x < a ? a : x > b ? b : x);
export const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
export const eOut = (t: number) => 1 - (1 - t) ** 3;
export const eIO = (t: number) => (t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2);
export const eBack = (t: number, s = 1.2) => 1 + (s + 1) * (t - 1) ** 3 + s * (t - 1) ** 2;
export const bump = (x: number) => (x <= 0 || x >= 1 ? 0 : Math.sin(Math.PI * x));
/** Rounds to two decimals: shorter path strings, fewer changed attributes. */
export const f2 = (v: number) => Math.round(v * 100) / 100;

/** Damped spring from 0 to 1, closed form (ω rad/s, ζ damping ratio). */
export function spring(ms: number, w = 22, z = 0.62): number {
  const t = ms / 1000;
  if (t <= 0) return 0;
  const wd = w * Math.sqrt(1 - z * z);
  return 1 - Math.exp(-z * w * t) * (Math.cos(wd * t) + ((z * w) / wd) * Math.sin(wd * t));
}

/** Small seeded random generator (mulberry32): the same swarm every time. */
export function rng(seed: number): () => number {
  let s = seed;
  return () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const hex = (h: string) => [0, 2, 4].map((i) => parseInt(h.slice(1 + i, 3 + i), 16));
/** Mixes two #rrggbb colours. */
export function mix(a: string, b: string, t: number): string {
  const A = hex(a);
  const B = hex(b);
  return "#" + A.map((v, i) => Math.round(v + (B[i] - v) * t).toString(16).padStart(2, "0")).join("");
}

/**
 * Reduced motion, read by the frame code (CSS uses the media query itself).
 * A plain object, not reactive state: it is read every frame.
 */
export const motion = { reduced: false };
if (typeof matchMedia !== "undefined") {
  const mq = matchMedia("(prefers-reduced-motion: reduce)");
  motion.reduced = mq.matches;
  mq.addEventListener("change", (e) => (motion.reduced = e.matches));
}

/** Writes an attribute only when its value changed (a frame stays a handful of writes). */
export function setA(n: Element, k: string, v: string | number) {
  const el = n as Element & { __a?: Record<string, string> };
  const c = el.__a ?? (el.__a = {});
  const s = String(v);
  if (c[k] !== s) {
    c[k] = s;
    n.setAttribute(k, s);
  }
}

/** Writes a style property only when its value changed. */
export function setS(n: HTMLElement, k: string, v: string) {
  const el = n as HTMLElement & { __s?: Record<string, string> };
  const c = el.__s ?? (el.__s = {});
  if (c[k] !== v) {
    c[k] = v;
    n.style.setProperty(k, v);
  }
}
