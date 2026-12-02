// The notch pill: the black container grows out of the notch like a drop
// ("liquid first"), then the dot glyphs in its ears re-form ("dots after").
// On release the level meter's dots are breathed into the processing swarm;
// when done, the swarm becomes the check and the other pool spells the word
// count. Ported from the arena prototype C (docs/research/ui-arena-2026-12-02).
//
// Everything that changes per frame is a plain field written straight to
// the DOM through setA/setS; Svelte only tells the pill which state to show.

import { run, type Run } from "./anim";
import { Dots, GLYPHS, el, numGlyph, type Target } from "./dots";
import { bump, clamp, eIO, f2, lerp, mix, motion, setA, setS, spring } from "./motion";
import { spec, type GlyphKind, type NotchState } from "./states";

export interface Geometry {
  /** "notch": hangs from the top edge around the notch; "top"/"bottom": a floating pill. */
  kind: "notch" | "top" | "bottom";
  notch_w: number;
  notch_h: number;
}

export const DEFAULT_GEOMETRY: Geometry = { kind: "notch", notch_w: 190, notch_h: 34 };

const WING = 48; // extra width per side for a live state
const LIP = 26; // label row below the notch
const SHOULDER = 7; // the outward curve where the pill meets the top edge
const LABEL_FONT = '500 12px -apple-system, "SF Pro Text", system-ui, sans-serif';

let measureCtx: CanvasRenderingContext2D | null = null;
function textWidth(s: string): number {
  if (!s) return 0;
  measureCtx ??= document.createElement("canvas").getContext("2d");
  if (!measureCtx) return s.length * 7;
  measureCtx.font = LABEL_FONT;
  return measureCtx.measureText(s).width;
}

/**
 * `s` cut at the start so it fits `max` pixels, with "…" in front: live text
 * keeps the newest words. Whole words where there are spaces, characters
 * otherwise (Chinese). "…" is a neutral character, so right-to-left text
 * keeps its direction under `dir="auto"`.
 */
export function fitStart(s: string, max: number, width: (s: string) => number = textWidth): string {
  if (width(s) <= max) return s;
  let rest = s.replace(/^…/, "").trim();
  while (rest) {
    const next = rest.replace(/^\S+\s+/, "");
    // One word left, or no spaces at all: drop single characters.
    rest = next !== rest ? next : [...rest].slice(1).join("");
    if (rest && width(`…${rest}`) <= max) return `…${rest}`;
  }
  return "";
}

/** The notch outline grown into a pill: shoulders on the top edge, a droplet bud below. */
function notchPath(cx: number, W: number, H: number, b: number): string {
  const L = cx - W / 2;
  const Rt = cx + W / 2;
  const s = SHOULDER;
  const R = Math.min(10 + (H - 34) * 0.36, H / 2, W / 2);
  const dw = Math.min(20, W / 2 - R - 1);
  return (
    `M${f2(L - s)},0Q${f2(L)},0 ${f2(L)},${s}L${f2(L)},${f2(H - R)}Q${f2(L)},${f2(H)} ${f2(L + R)},${f2(H)}` +
    `L${f2(cx - dw * 2)},${f2(H)}C${f2(cx - dw)},${f2(H)} ${f2(cx - dw)},${f2(H + b)} ${f2(cx)},${f2(H + b)}C${f2(cx + dw)},${f2(H + b)} ${f2(cx + dw)},${f2(H)} ${f2(cx + dw * 2)},${f2(H)}L${f2(Rt - R)},${f2(H)}` +
    `Q${f2(Rt)},${f2(H)} ${f2(Rt)},${f2(H - R)}L${f2(Rt)},${s}Q${f2(Rt)},0 ${f2(Rt + s)},0Z`
  );
}

/** A floating capsule (screens without a notch, or at the bottom). */
function capsulePath(cx: number, top: number, W: number, H: number): string {
  if (H < 0.5 || W < 1) return "";
  const x0 = cx - W / 2;
  const x1 = cx + W / 2;
  const y1 = top + H;
  const r = Math.min(18, H / 2, W / 2);
  return (
    `M${f2(x0 + r)},${f2(top)}L${f2(x1 - r)},${f2(top)}Q${f2(x1)},${f2(top)} ${f2(x1)},${f2(top + r)}` +
    `L${f2(x1)},${f2(y1 - r)}Q${f2(x1)},${f2(y1)} ${f2(x1 - r)},${f2(y1)}L${f2(x0 + r)},${f2(y1)}` +
    `Q${f2(x0)},${f2(y1)} ${f2(x0)},${f2(y1 - r)}L${f2(x0)},${f2(top + r)}Q${f2(x0)},${f2(top)} ${f2(x0 + r)},${f2(top)}Z`
  );
}

let nextId = 0;

export class NotchPill {
  private path: SVGPathElement;
  private rim: SVGPathElement;
  private rimO: SVGPathElement;
  private clip: SVGRectElement;
  private A: Dots;
  private B: Dots;
  private geo: Geometry = DEFAULT_GEOMETRY;
  private state: NotchState = "idle";
  private label = "";
  /** Live text shown instead of the label while recording ("" for none). */
  private live = "";
  private words = 0;
  private W: number;
  private H: number;
  private W0 = 0;
  private H0 = 0;
  private targetW = 0;
  private rimA = 0;
  private rimA0 = 0;
  private rimC = spec("idle").c;
  private rimC0 = spec("idle").c;
  private fromIdle = false;
  private toIdle = false;
  private rtl = false;
  private tok: Run | null = null;
  /** Recent levels, newest first (0…1), and their smoothed display values. */
  private levels = [0, 0, 0, 0];
  private shown = [0, 0, 0, 0];
  /** Simulated voice for previews (mock mode); real levels otherwise. */
  simulate = false;

  constructor(
    private svg: SVGSVGElement,
    private labA: HTMLElement,
    private labB: HTMLElement,
  ) {
    const id = `notch${nextId++}`;
    const g = el("g", {}, svg);
    const cp = el("clipPath", { id: `${id}cp` }, el("defs", {}, g));
    // The rim is not drawn along the top edge (it would outline the notch).
    this.clip = el("rect", { x: -1e4, y: 9, width: 2e4, height: 2e4 }, cp);
    this.rimO = el("path", { class: "rim-glow", fill: "none", "stroke-width": 6, "clip-path": `url(#${id}cp)`, opacity: 0 }, g);
    this.path = el("path", { class: "body", fill: "#000" }, g);
    this.rim = el("path", { class: "rim", fill: "none", "stroke-width": 1.3, "clip-path": `url(#${id}cp)`, opacity: 0 }, g);
    this.A = new Dots(g, 40, 1.1, 11);
    this.B = new Dots(g, 35, 1.05, 23);
    this.W = this.geo.notch_w;
    this.H = this.geo.notch_h;
  }

  /** New geometry (another screen, another position): redraw at rest. */
  setGeometry(g: Geometry) {
    const same = g.kind === this.geo.kind && g.notch_w === this.geo.notch_w && g.notch_h === this.geo.notch_h;
    if (same) return;
    this.geo = g;
    setA(this.clip, "y", g.kind === "notch" ? 9 : -1e4);
    const d = this.dims(this.state);
    this.W = this.W0 = d.W;
    this.H = this.H0 = d.H;
    if (!this.tok || this.tok.dead) this.anim(1e5, performance.now());
  }

  /** A level event from the microphone (0…1). */
  pushLevel(v: number) {
    const l = clamp(v) ** 0.75;
    this.levels.pop();
    this.levels.unshift(l);
  }

  private nw() {
    return this.geo.notch_w;
  }
  private nh() {
    return this.geo.notch_h;
  }
  private maxW() {
    return (this.svg.clientWidth || innerWidth) - 24;
  }

  private dims(st: NotchState): { W: number; H: number } {
    const s = spec(st);
    const float = this.geo.kind !== "notch";
    if (!s.live) return float ? { W: this.nw() * 0.5, H: 0 } : { W: this.nw(), H: this.nh() };
    const byState = this.nw() + 2 * WING + s.extra;
    const byLabel = this.targetW + 2 * 24;
    return { W: Math.min(Math.max(byState, byLabel), this.maxW()), H: this.nh() + LIP };
  }

  private top(H: number): number {
    if (this.geo.kind === "notch") return 0;
    if (this.geo.kind === "top") return 4;
    return (this.svg.clientHeight || innerHeight) - 8 - H;
  }

  private target(kind: GlyphKind): Target {
    if (kind === "count") return numGlyph(this.words);
    if (kind === "swarm")
      return (i, t) => {
        if (i >= 24) return [0, 0, 0];
        const s = t / 1000;
        if (motion.reduced) {
          const an = (i / 24) * 6.283;
          return [Math.cos(an) * 6.5, Math.sin(an) * 6, 0.35 + 0.35 * (1 + Math.sin(s * 2 - i * 0.3))];
        }
        const an = i * 2.39996 + s * (2.2 + (i % 4) * 0.45) * (i % 2 ? 1 : -0.8);
        const rad = 2 + (((i * 7) % 11) / 11) * 6.4 * (0.85 + 0.15 * Math.sin(s * 5 + i));
        return [Math.cos(an) * rad, Math.sin(an) * rad * 0.85, 0.45 + (0.55 * ((i * 5) % 7)) / 6];
      };
    return kind ? (GLYPHS.get(kind) ?? []) : [];
  }

  /** Simulated voice, deterministic in t (previews only). */
  private simLevel(t: number): number {
    const s = t / 1000;
    const phrase = clamp(0.5 + 0.62 * Math.sin(s * 1.3 + 0.4));
    const syl = 0.5 + 0.5 * Math.sin(s * 11 + 2 * Math.sin(s * 2.3));
    return clamp(0.08 + 0.92 * phrase * (0.35 + 0.65 * syl));
  }

  /** Level of meter column c (0…6): the centre column is the newest level. */
  private column(c: number, t: number): number {
    const s = t / 1000;
    const shape = 1 - Math.abs(c - 3) / 4.6;
    const v = this.simulate ? this.simLevel(t - Math.abs(c - 3) * 30) : this.shown[Math.abs(c - 3)];
    return v * (0.42 + 0.58 * shape) * (0.74 + 0.26 * Math.sin(s * 9 + c * 1.9));
  }

  /** The meter: the bottom row never drops below 40 %, so silence still reads as "listening". */
  private meter(i: number, t: number): number {
    const r = Math.floor(i / 7);
    const c = i % 7;
    const k = 4 - r;
    const v = clamp(this.column(c, t) * 5 - k);
    return k === 0 ? 0.4 + 0.6 * v : 0.14 + 0.86 * v;
  }

  private isRunning() {
    return spec(this.state).running;
  }

  /** Stops drawing (the window goes away). */
  stop() {
    if (this.tok) this.tok.dead = true;
    this.tok = null;
  }

  /**
   * Shows state `st` with `label`. `frozenT` renders one still frame at that
   * time after the change (previews); otherwise the change animates.
   */
  go(st: NotchState, label: string, words = 0, frozenT?: number) {
    if (st === this.state && words === this.words) {
      if (label !== this.label) {
        // Same state, new words (language changed): no motion. Live text
        // stays until the next pass replaces it.
        if (!this.live) this.labB.textContent = label;
        this.label = label;
      }
      return;
    }
    const prev = this.state;
    this.state = st;
    this.words = words;
    const S = spec(st);
    this.rtl = document.documentElement.dir === "rtl";
    this.targetW = textWidth(label);
    this.W0 = this.W;
    this.H0 = this.H;
    this.fromIdle = prev === "idle" && st !== "idle";
    this.toIdle = st === "idle";
    this.rimA0 = this.rimA;
    this.rimC0 = this.rimC;
    this.A.begin(this.target(S.a[0]), S.c);
    this.B.begin(this.target(S.b[0]), S.c);
    // The old label fades out while the new one fades in.
    this.labB.dir = "";
    this.live = "";
    this.labA.textContent = this.label;
    setS(this.labA, "max-width", this.labB.style.getPropertyValue("max-width") || "none");
    this.labB.textContent = label;
    this.label = label;
    const to = this.dims(st);
    setS(this.labB, "max-width", `${Math.max(0, to.W - 40)}px`);
    if (frozenT != null) {
      this.anim(frozenT, frozenT);
      return;
    }
    this.stop();
    // Once a live state has settled, the meter or swarm redraws at about
    // 30 fps: calm and cheap during long dictation.
    const dur = this.toIdle ? 520 : 900;
    let last = -1e9;
    this.tok = run(
      dur,
      (t, now) => {
        if (t > dur && now - last < 32) return;
        last = now;
        this.anim(t, now);
      },
      () => this.isRunning(),
    );
  }

  /** Renders the state at rest (previews of a state's predecessor). */
  /**
   * Live text while recording: replaces the label without motion, cut at
   * the start to fit the pill. "" brings the state's label back.
   */
  liveText(text: string) {
    let max = parseFloat(this.labB.style.maxWidth) || this.maxW() - 40;
    this.live = text;
    this.labB.dir = text ? "auto" : "";
    if (!text) {
      this.labB.textContent = this.label;
      return;
    }
    this.labB.textContent = fitStart(text, max);
    // The canvas measures with the label font; a fallback font (Chinese,
    // Bengali) can run wider. Trim until the label really fits.
    const n = this.labB;
    for (let i = 0; i < 30 && n.clientWidth > 0 && n.scrollWidth > n.clientWidth + 0.5; i++) {
      max -= 8;
      n.textContent = fitStart(text, max);
    }
  }

  snap(st: NotchState, label: string, words = 0, t = 1200) {
    this.go(st, label, words, 1e5);
    this.anim(1e5, t);
  }

  private anim(t: number, tAbs: number) {
    const S = spec(this.state);
    const to = this.dims(this.state);
    const reduced = motion.reduced;
    const dl = this.toIdle ? 150 : 0;
    const notch = this.geo.kind === "notch";
    let W: number;
    let H: number;
    let b = 0;
    let jig = 0;
    if (reduced) {
      const q = eIO(clamp((t - dl) / 220));
      W = lerp(this.W0, to.W, q);
      H = lerp(this.H0, to.H, q);
    } else if (this.fromIdle || this.toIdle) {
      // Bud first (a droplet), then spread sideways with a little overshoot.
      W = lerp(this.W0, to.W, spring(t - dl - (this.fromIdle ? 90 : 0), 17, 0.56));
      H = lerp(this.H0, to.H, spring(t - dl, 22, 0.6));
      if (notch) b = (this.fromIdle ? 14 : 6) * bump((t - dl) / (this.fromIdle ? 380 : 300));
    } else {
      // Between live states: firm and without overshoot; the lower edge stays flat.
      const q = spring(t, 34, 0.9);
      W = lerp(this.W0, to.W, q);
      H = lerp(this.H0, to.H, q);
    }
    if (!reduced && this.state === "error" && t > 260) jig = 3.2 * Math.sin(((t - 260) / 1000) * 2 * Math.PI * 8) * Math.exp(-(t - 260) / 200);
    this.W = W;
    this.H = H;
    // Processing breathes: 2 % width at 0.5 Hz, readable from the corner of the eye.
    const Wd = !reduced && this.state === "processing" ? W * (1 + 0.02 * Math.sin((tAbs / 1000) * Math.PI) * clamp((t - 300) / 400)) : W;
    const cx = (this.svg.clientWidth || innerWidth) / 2 + jig;
    const top = this.top(H);
    const d = notch ? notchPath(cx, Math.max(Wd, 1), H, b) : capsulePath(cx, top, Wd, H);
    setA(this.path, "d", d);
    // Always set: a floating pill fades its body out while it hides, and the
    // next show may be on a screen with a notch (moving between displays).
    setA(this.path, "fill-opacity", notch ? "1" : f2(clamp(H / (this.nh() * 0.6))));
    const gq = eIO(clamp((t - (this.fromIdle ? 120 : 0)) / 360));
    this.rimA = lerp(this.rimA0, S.live ? 1 : 0, this.toIdle ? eIO(clamp(t / 200)) : gq);
    this.rimC = mix(this.rimC0, S.c, gq);
    if (this.rimA > 0.005 || this.rimA0 > 0.005) {
      setA(this.rim, "d", d);
      setA(this.rimO, "d", d);
      setA(this.rim, "stroke", this.rimC);
      setA(this.rimO, "stroke", this.rimC);
      setA(this.rim, "opacity", f2(this.rimA * 0.95));
      setA(this.rimO, "opacity", f2(this.rimA * 0.22));
    }
    // Ears: the room beside the notch. In right-to-left languages they swap.
    const ww = Math.max(0, (Wd - this.nw()) / 2);
    const left = cx - Wd / 2 + ww / 2 + 1;
    const right = cx + Wd / 2 - ww / 2 - 1;
    const ear = (e: "L" | "R") => ((e === "L") !== this.rtl ? left : right);
    const cy = top + this.nh() / 2;
    // Liquid first, dots after.
    const D = this.toIdle ? 300 : reduced ? 260 : 700;
    const p = clamp((t - (this.fromIdle && !reduced ? 120 : 0)) / D);
    if (!this.simulate) for (let k = 0; k < 4; k++) this.shown[k] += (this.levels[k] - this.shown[k]) * 0.35;
    this.A.frame(p, ear(S.a[1]), cy, 9, 7, tAbs);
    this.B.frame(p, ear(S.b[1]), cy, 9, 7, tAbs, S.b[0] === "eq" ? (i) => this.meter(i, tAbs) : null);
    // Labels cross-dissolve: out over 0–170 ms, in over 50–220 ms, never an empty frame.
    const ly = top + this.nh() + LIP / 2;
    const lo = f2(1 - clamp(t / 170));
    const li = f2(this.fromIdle ? eIO(clamp((t - (reduced ? 40 : 300)) / 200)) : clamp((t - (reduced ? 20 : 50)) / 170));
    const pos = `translate(${f2(cx)}px, ${f2(ly)}px) translate(-50%, -50%)`;
    for (const n of [this.labA, this.labB]) setS(n, "transform", pos);
    setS(this.labA, "opacity", String(lo));
    setS(this.labB, "opacity", String(this.toIdle ? f2(1 - clamp(t / 170)) : li));
  }
}

