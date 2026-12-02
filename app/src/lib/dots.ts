// Dot glyphs: content made of dots that scatter into a swarm and settle into
// the next glyph ("liquid first, dots after").
//
// A dot field is drawn as at most ALPHA_STEPS <path> elements, one per opacity
// step, never one node per dot. A frame writes only the paths whose `d`
// changed (see `setA`). The colour comes from CSS (`fill` on the group), so a
// theme change needs no redraw.

import { clamp, eBack, eIO, eOut, f2, lerp, reducedMotion, rng, setA } from "./anim";

const NS = "http://www.w3.org/2000/svg";
const ALPHA_STEPS = 6;

export type Pt = readonly [number, number];

/** Dot positions of a glyph drawn on a character grid ('#' = dot), centred on 0,0. */
export function glyph(rows: string[], pitch: number, pitchY = pitch): Pt[] {
  const h = rows.length;
  const w = rows[0].length;
  const out: Pt[] = [];
  rows.forEach((r, y) =>
    [...r].forEach((c, x) => {
      if (c === "#") out.push([(x - (w - 1) / 2) * pitch, (y - (h - 1) / 2) * pitchY]);
    }),
  );
  return out;
}

/** Own drawings on 5×5 / 7×7 grids. */
export const GLYPHS = {
  /** Toggle on. */
  I: glyph(["..#..", "..#..", "..#..", "..#..", "..#.."], 3.4),
  /** Toggle off. */
  O: glyph([".###.", "#...#", "#...#", "#...#", ".###."], 3.4),
};

/** Dot versions of the navigation icons, shown only on the selected item. */
export const NAV_DOTS: Record<string, Pt[]> = Object.fromEntries(
  (
    [
      ["home", ["...#...", "..###..", ".#####.", "#######", ".#...#.", ".#.#.#.", ".#####."]],
      ["history", [".#####.", "#.....#", "#..#..#", "#..##.#", "#.....#", "#.....#", ".#####."]],
      ["dictionary", [".##.##.", "#..#..#", "#..#..#", "#..#..#", "#..#..#", ".##.##.", "...#..."]],
      ["snippets", ["#.#####", ".......", "#.####.", ".......", "#.#####", ".......", "#.###.."]],
      ["styles", ["...#...", "..###..", ".#####.", "#######", "#######", ".#####.", "..###.."]],
      ["models", [".#.#.#.", "#######", "##...##", "##.#.##", "##...##", "#######", ".#.#.#."]],
      ["settings", ["...#...", ".#.#.#.", "..###..", "###.###", "..###..", ".#.#.#.", "...#..."]],
      ["help", ["..###..", ".#...#.", ".....#.", "....#..", "...#...", ".......", "...#..."]],
    ] as [string, string[]][]
  ).map(([k, rows]) => [k, glyph(rows, 2.45)]),
);

/**
 * A pool of `n` dots inside an SVG parent. `begin()` sets a new target glyph,
 * `frame(p, …)` draws the move at progress p ∈ [0, 1]:
 * scatter to a swarm (first 36 %), then each dot settles with a small
 * overshoot, a little later than the one before. Reduced motion dips and
 * cross-fades in place instead.
 */
export class Dots {
  readonly g: SVGGElement;
  private readonly n: number;
  private readonly r: number;
  private readonly seedPos: Pt[] = [];
  private readonly stagger: number[] = [];
  private readonly depth: number[] = [];
  private readonly pos: [number, number][] = [];
  private readonly a: number[] = [];
  private from: [number, number][] | null = null;
  private fromA: number[] = [];
  private to: Pt[] = [];
  private toA: number[] = [];
  private readonly paths: SVGPathElement[] = [];

  constructor(parent: SVGElement, n: number, r: number, seed: number, cls = "dots") {
    this.g = document.createElementNS(NS, "g");
    this.g.setAttribute("class", cls);
    parent.appendChild(this.g);
    this.n = n;
    this.r = r;
    const R = rng(seed);
    for (let k = 1; k <= ALPHA_STEPS; k++) {
      const p = document.createElementNS(NS, "path");
      p.setAttribute("opacity", String(f2(k / ALPHA_STEPS)));
      this.g.appendChild(p);
      this.paths.push(p);
    }
    for (let i = 0; i < n; i++) {
      const an = R() * 6.2832;
      const d = Math.sqrt(R());
      this.seedPos.push([Math.cos(an) * d, Math.sin(an) * d]);
      this.stagger.push(R());
      this.depth.push(R());
      this.pos.push([0, 0]);
      this.a.push(0);
    }
  }

  /** Collapse every dot to the centre, invisible (the next glyph swarms out of it). */
  reset() {
    for (let i = 0; i < this.n; i++) {
      this.pos[i][0] = this.pos[i][1] = 0;
      this.a[i] = 0;
    }
  }

  /** Start a move from the current dots to `pts`. */
  begin(pts: Pt[]) {
    this.from = this.pos.map((p) => [p[0], p[1]]);
    this.fromA = this.a.slice();
    this.to = [];
    this.toA = [];
    const L = pts.length;
    for (let i = 0; i < this.n; i++) {
      if (!L) {
        this.to.push([0, 0]);
        this.toA.push(0);
      } else {
        this.to.push(pts[i % L]);
        this.toA.push(i < L ? 1 : 0);
      }
    }
  }

  /** Show `pts` at once, without a move. */
  snap(pts: Pt[], cx: number, cy: number) {
    this.begin(pts);
    this.from = null;
    this.frame(1, cx, cy, 0, 0);
  }

  /** Draw progress p around (cx, cy); sx/sy is the size of the swarm. */
  frame(p: number, cx: number, cy: number, sx: number, sy: number) {
    const SC = 0.36;
    const ST = 0.26;
    const reduced = reducedMotion();
    const B: string[][] = this.paths.map(() => []);
    for (let i = 0; i < this.n; i++) {
      const tx = cx + this.to[i][0];
      const ty = cy + this.to[i][1];
      const ta = this.toA[i];
      let x: number, y: number, a: number;
      let r = this.r;
      if (!this.from || p >= 1) {
        x = tx;
        y = ty;
        a = ta;
      } else if (reduced) {
        if (p < 0.5) {
          x = this.from[i][0];
          y = this.from[i][1];
          a = this.fromA[i] * (1 - p * 2);
        } else {
          x = tx;
          y = ty;
          a = ta * (p * 2 - 1);
        }
      } else {
        const scx = cx + this.seedPos[i][0] * sx;
        const scy = cy + this.seedPos[i][1] * sy;
        const sa = Math.max(this.fromA[i], ta) * (0.45 + 0.55 * this.depth[i]);
        if (p < SC) {
          const q = eOut(p / SC);
          x = lerp(this.from[i][0], scx, q);
          y = lerp(this.from[i][1], scy, q);
          a = lerp(this.fromA[i], sa, q);
          r = this.r * (1 - 0.42 * this.depth[i] * q);
        } else {
          const q = clamp((p - SC - this.stagger[i] * ST) / (1 - SC - ST));
          const e = eBack(q, 1.15);
          x = lerp(scx, tx, e);
          y = lerp(scy, ty, e);
          a = lerp(sa, ta, eIO(q));
          r = this.r * (1 - 0.42 * this.depth[i] * (1 - q));
        }
      }
      this.pos[i][0] = x;
      this.pos[i][1] = y;
      this.a[i] = a;
      if (a < 0.05) continue;
      const k = Math.min(ALPHA_STEPS, Math.max(1, Math.round(a * ALPHA_STEPS))) - 1;
      B[k].push(`M${f2(x - r)},${f2(y)}a${f2(r)},${f2(r)} 0 1,0 ${f2(2 * r)},0a${f2(r)},${f2(r)} 0 1,0 ${f2(-2 * r)},0`);
    }
    for (let k = 0; k < B.length; k++) setA(this.paths[k], "d", B[k].join(""));
  }
}

/** Path of many circles of radius r (one `d` for a whole dot layer). */
export function circlesPath(pts: Iterable<Pt>, r: number): string {
  let d = "";
  for (const [x, y] of pts) d += `M${f2(x - r)},${f2(y)}a${f2(r)},${f2(r)} 0 1,0 ${f2(2 * r)},0a${f2(r)},${f2(r)} 0 1,0 ${f2(-2 * r)},0`;
  return d;
}
