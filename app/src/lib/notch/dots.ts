// Dot glyphs and the dot field: dots scatter into a swarm and settle into
// the next glyph. Drawn as at most six <path>s per field (one per opacity
// step), so a frame costs at most six attribute writes and unchanged paths
// are not touched. Glyphs are own drawings on 5×5, 7×7 and 3×5 grids.

import { clamp, eBack, eIO, eOut, f2, lerp, mix, motion, rng } from "./motion";

const NS = "http://www.w3.org/2000/svg";
export type Pt = [number, number];
/** A target: fixed points, or a function of dot index and time → [x, y, alpha]. */
export type Target = Pt[] | ((i: number, t: number) => [number, number, number?]);

export function el<K extends keyof SVGElementTagNameMap>(tag: K, attrs: Record<string, string | number>, parent?: Element) {
  const e = document.createElementNS(NS, tag);
  for (const k in attrs) e.setAttribute(k, String(attrs[k]));
  if (parent) parent.appendChild(e);
  return e;
}

export function glyph(rows: string[], pitch: number, pitchY = pitch): Pt[] {
  const h = rows.length;
  const w = rows[0].length;
  const p: Pt[] = [];
  rows.forEach((r, y) => [...r].forEach((c, x) => c === "#" && p.push([(x - (w - 1) / 2) * pitch, (y - (h - 1) / 2) * pitchY])));
  return p;
}

export const GLYPHS = new Map<string, Pt[]>([
  ["mic", glyph(["..###..", ".#####.", ".#####.", ".#####.", "#.###.#", "#.....#", ".#...#.", "..###..", "...#..."], 2.6)],
  ["inf", glyph([".......", ".##.##.", "#..#..#", "#..#..#", ".##.##.", ".......", "......."], 2.9)],
  ["star", glyph(["...#...", "...#...", "..###..", "#######", "..###..", "...#...", "...#..."], 2.9)],
  ["check", glyph(["......#", ".....##", "#...##.", "##.##..", ".###...", "..#....", "......."], 2.9)],
  ["warn", glyph(["...#...", "..#.#..", "..#.#..", ".#.#.#.", ".#...#.", "#..#..#", "#######"], 2.9)],
  ["eq", glyph(["#######", "#######", "#######", "#######", "#######"], 3.6, 3.2)],
]);

const DIGITS: Record<string, string[]> = {
  "0": ["###", "#.#", "#.#", "#.#", "###"],
  "1": [".#.", "##.", ".#.", ".#.", "###"],
  "2": ["###", "..#", "###", "#..", "###"],
  "3": ["###", "..#", ".##", "..#", "###"],
  "4": ["#.#", "#.#", "###", "..#", "..#"],
  "5": ["###", "#..", "###", "..#", "###"],
  "6": ["###", "#..", "###", "#.#", "###"],
  "7": ["###", "..#", ".#.", ".#.", ".#."],
  "8": ["###", "#.#", "###", "#.#", "###"],
  "9": ["###", "#.#", "###", "..#", "###"],
};

/** A number in the 3×5 dot font (at most three digits: 999 for more). */
export function numGlyph(n: number): Pt[] {
  const v = Math.max(0, Math.min(999, Math.floor(n)));
  const ds = String(v)
    .split("")
    .map((c) => DIGITS[c] ?? DIGITS["0"]);
  return glyph(
    ds[0].map((_, r) => ds.map((d) => d[r]).join(".")),
    2.7,
  );
}

const ALPHA_STEPS = 6;

export class Dots {
  private g: SVGGElement;
  private paths: SVGPathElement[] = [];
  private last: string[] = [];
  private s: Pt[] = [];
  private st: number[] = [];
  private z: number[] = [];
  private pos: Pt[] = [];
  private a: number[] = [];
  private col = "#ffffff";
  private from: Pt[] | null = null;
  private fromA: number[] = [];
  private fromC = "#ffffff";
  private toC = "#ffffff";
  private fn: ((i: number, t: number) => [number, number, number?]) | null = null;
  private to: Pt[] = [];
  private toA: number[] = [];

  constructor(
    parent: Element,
    private n: number,
    private r: number,
    seed: number,
  ) {
    this.g = el("g", {}, parent);
    const R = rng(seed);
    for (let k = 1; k <= ALPHA_STEPS; k++) {
      this.paths.push(el("path", { opacity: f2(k / ALPHA_STEPS) }, this.g));
      this.last.push("");
    }
    for (let i = 0; i < n; i++) {
      const an = R() * 6.2832;
      const d = Math.sqrt(R());
      this.s.push([Math.cos(an) * d, Math.sin(an) * d]);
      this.st.push(R());
      this.z.push(R());
      this.pos.push([0, 0]);
      this.a.push(0);
      this.to.push([0, 0]);
      this.toA.push(0);
    }
  }

  /** Starts a move from where the dots are now to `pts` in colour `col`. */
  begin(pts: Target, col: string) {
    this.from = this.pos.map((p) => [p[0], p[1]] as Pt);
    this.fromA = this.a.slice();
    this.fromC = this.col;
    this.toC = col;
    if (typeof pts === "function") {
      this.fn = pts;
      return;
    }
    this.fn = null;
    const L = pts.length;
    this.to = [];
    this.toA = [];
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

  /**
   * Draws progress `p` (0…1) of the move around (cx, cy); `sx`, `sy` size
   * the swarm, `t` is absolute time for live targets, `mul` dims single dots.
   */
  frame(p: number, cx: number, cy: number, sx: number, sy: number, t: number, mul?: ((i: number) => number) | null) {
    const SC = 0.36;
    const ST = 0.26;
    const col = this.from && p < 1 ? mix(this.fromC, this.toC, eIO(clamp(p * 1.5))) : this.toC;
    if (col !== this.col) this.g.setAttribute("fill", col);
    this.col = col;
    const B: string[][] = this.paths.map(() => []);
    for (let i = 0; i < this.n; i++) {
      let tx: number;
      let ty: number;
      let ta: number;
      if (this.fn) {
        const v = this.fn(i, t);
        tx = cx + v[0];
        ty = cy + v[1];
        ta = v[2] ?? 1;
      } else {
        tx = cx + this.to[i][0];
        ty = cy + this.to[i][1];
        ta = this.toA[i];
      }
      let x: number;
      let y: number;
      let a: number;
      let r = this.r;
      if (!this.from || p >= 1) {
        x = tx;
        y = ty;
        a = ta;
      } else if (motion.reduced) {
        // Calm: fade out in place, fade in at the target.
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
        const scx = cx + this.s[i][0] * sx;
        const scy = cy + this.s[i][1] * sy;
        const sa = Math.max(this.fromA[i], ta) * (0.45 + 0.55 * this.z[i]);
        if (p < SC) {
          const q = eOut(p / SC);
          x = lerp(this.from[i][0], scx, q);
          y = lerp(this.from[i][1], scy, q);
          a = lerp(this.fromA[i], sa, q);
          r = this.r * (1 - 0.42 * this.z[i] * q);
        } else {
          const q = clamp((p - SC - this.st[i] * ST) / (1 - SC - ST));
          const e = eBack(q, 1.15);
          x = lerp(scx, tx, e);
          y = lerp(scy, ty, e);
          a = lerp(sa, ta, eIO(q));
          r = this.r * (1 - 0.42 * this.z[i] * (1 - q));
        }
      }
      this.pos[i][0] = x;
      this.pos[i][1] = y;
      this.a[i] = a;
      const am = a * (mul ? mul(i) : 1);
      if (am < 0.05) continue;
      const k = Math.min(ALPHA_STEPS, Math.max(1, Math.round(am * ALPHA_STEPS))) - 1;
      B[k].push(`M${f2(x - r)},${f2(y)}a${f2(r)},${f2(r)} 0 1,0 ${f2(2 * r)},0a${f2(r)},${f2(r)} 0 1,0 ${f2(-2 * r)},0`);
    }
    for (let k = 0; k < B.length; k++) {
      const d = B[k].join("");
      if (d !== this.last[k]) {
        this.paths[k].setAttribute("d", d);
        this.last[k] = d;
      }
    }
  }
}
