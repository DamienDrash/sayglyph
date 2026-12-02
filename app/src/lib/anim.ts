// One shared frame scheduler for every moving part of the main window
// (docs/research/ui-arena-2026-12-02, "Tropfen & Raster").
//
// - Components register a job; the scheduler runs requestAnimationFrame only
//   while at least one job is alive. When nothing moves, no frame runs.
// - Values that change every frame never go into Svelte's reactive state: a
//   job writes them straight to DOM attributes (see `setA`).
// - Springs are closed-form, so a frame is a pure function of the elapsed time.
// - Reduced motion: `reducedMotion()` is read when a change starts; callers
//   then jump or cross-fade in CSS instead of registering a job.

/** A job gets the frame time and returns false once it is done. */
export type Job = (now: number) => boolean;

class Scheduler {
  readonly jobs = new Set<Job>();
  /** Frames run since start (read by the mock checks, never by the UI). */
  frames = 0;
  private raf = 0;

  add(job: Job) {
    this.jobs.add(job);
    if (!this.raf) this.raf = requestAnimationFrame(this.tick);
  }

  remove(job: Job) {
    this.jobs.delete(job);
    if (!this.jobs.size && this.raf) {
      cancelAnimationFrame(this.raf);
      this.raf = 0;
    }
  }

  private tick = (now: number) => {
    this.raf = 0;
    this.frames++;
    for (const job of [...this.jobs]) if (!job(now)) this.jobs.delete(job);
    if (this.jobs.size) this.raf = requestAnimationFrame(this.tick);
  };
}

export const anim = new Scheduler();

// Development and the mock preview expose the scheduler, so Playwright can
// count frames ("0 frames while idle").
if (import.meta.env.DEV || import.meta.env.MODE === "mock") {
  (globalThis as unknown as { __anim: Scheduler }).__anim = anim;
}

/** A running animation; `stop()` removes its job. */
export interface Run {
  stop(): void;
}

/**
 * Run `render(t)` every frame for `dur` ms (t = ms since start). The first
 * frame is drawn at once, synchronously.
 */
export function run(dur: number, render: (t: number) => void): Run {
  const t0 = performance.now();
  let dead = false;
  render(0);
  const job: Job = (now) => {
    if (dead) return false;
    const t = Math.max(0, now - t0);
    render(Math.min(t, dur));
    return t < dur;
  };
  anim.add(job);
  return {
    stop() {
      dead = true;
      anim.remove(job);
    },
  };
}

// ---------------------------------------------------------------- reduced motion

const rmq = typeof matchMedia === "function" ? matchMedia("(prefers-reduced-motion: reduce)") : null;
let reduced = rmq?.matches ?? false;
rmq?.addEventListener?.("change", (e) => (reduced = e.matches));

/** True while the system asks for reduced motion (live, follows changes). */
export function reducedMotion(): boolean {
  return reduced;
}

// ---------------------------------------------------------------- maths

export const clamp = (x: number, a = 0, b = 1) => (x < a ? a : x > b ? b : x);
export const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
export const eOut = (t: number) => 1 - (1 - t) ** 3;
export const eIO = (t: number) => (t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2);
export const eBack = (t: number, s = 1.2) => 1 + (s + 1) * (t - 1) ** 3 + s * (t - 1) ** 2;
/** 0 → 1 → 0 over x in [0, 1]. */
export const bump = (x: number) => (x <= 0 || x >= 1 ? 0 : Math.sin(Math.PI * x));
/** Two decimals: short attribute strings, fewer changed writes. */
export const f2 = (v: number) => Math.round(v * 100) / 100;

/** Damped spring in closed form: 0 at t ≤ 0, settles at 1. */
export function spring(ms: number, w = 22, z = 0.62): number {
  const t = ms / 1000;
  if (t <= 0) return 0;
  const wd = w * Math.sqrt(1 - z * z);
  return 1 - Math.exp(-z * w * t) * (Math.cos(wd * t) + ((z * w) / wd) * Math.sin(wd * t));
}

/** Small deterministic random generator (mulberry32). */
export function rng(seed: number): () => number {
  let s = seed;
  return () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// ---------------------------------------------------------------- DOM writes

const written = new WeakMap<Element, Map<string, string>>();

/** Set an attribute only when its value changed: a frame stays a few writes. */
export function setA(node: Element, key: string, value: string | number) {
  const v = String(value);
  let m = written.get(node);
  if (!m) written.set(node, (m = new Map()));
  if (m.get(key) !== v) {
    m.set(key, v);
    node.setAttribute(key, v);
  }
}
