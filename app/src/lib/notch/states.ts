// The states of the notch pill and how engine phases and events map to them.
// Each state is told apart at a glance by rim colour, glyph and pill width
// before any text: amber hold, cyan hands-free, lilac command, silver and
// narrower while processing, green done, coral error.

import type { Phase } from "../types";

export type NotchState = "idle" | "hold" | "handsfree" | "command" | "processing" | "done" | "error";

/** Glyph kinds: a name from GLYPHS, "" for none, or the live fields. */
export type GlyphKind = "" | "mic" | "inf" | "star" | "check" | "warn" | "eq" | "swarm" | "count";
export type Ear = "L" | "R";

export interface StateSpec {
  /** Grown out of the notch (false only for idle). */
  live: boolean;
  /** Extra width (negative: narrower). */
  extra: number;
  /** The two dot pools: glyph and the ear it sits in. */
  a: [GlyphKind, Ear];
  b: [GlyphKind, Ear];
  /** Rim and glyph colour. */
  c: string;
  /** Keeps drawing after the transition (level meter, swarm). */
  running: boolean;
}

// A Map, not an object: unknown names (even "__proto__") never resolve.
export const STATES = new Map<NotchState, StateSpec>([
  ["idle", { live: false, extra: 0, a: ["", "L"], b: ["", "R"], c: "#B8BCC6", running: false }],
  ["hold", { live: true, extra: 0, a: ["mic", "L"], b: ["eq", "R"], c: "#FFB070", running: true }],
  ["handsfree", { live: true, extra: 0, a: ["inf", "L"], b: ["eq", "R"], c: "#6FD3FF", running: true }],
  ["command", { live: true, extra: 24, a: ["star", "L"], b: ["eq", "R"], c: "#C9A8FF", running: true }],
  ["processing", { live: true, extra: -40, a: ["", "L"], b: ["swarm", "L"], c: "#B8BCC6", running: true }],
  ["done", { live: true, extra: 0, a: ["count", "R"], b: ["check", "L"], c: "#7FE0A8", running: false }],
  ["error", { live: true, extra: 16, a: ["", "R"], b: ["warn", "L"], c: "#FF7A6B", running: false }],
]);

export function isState(s: unknown): s is NotchState {
  return typeof s === "string" && STATES.has(s as NotchState);
}

export function spec(s: NotchState): StateSpec {
  return STATES.get(s) ?? STATES.get("idle")!;
}

/**
 * Notices the pill shows in coral: the ones about the dictation just tried.
 * Keep in step with INDICATOR_NOTICES in app/src-tauri/src/lib.rs.
 */
export const INDICATOR_NOTICES = new Set(["nothing_heard", "dictation_failed", "microphone", "not_ready", "still_loading", "app_blocked"]);

/** How long the result stays before the pill shrinks back (520 ms). The window lingers longer (lib.rs). */
export const DONE_MS = 1600;
export const ERROR_MS = 2800;

/** The live state for an engine phase; null for phases without a pill. */
export function fromPhase(p: Phase): NotchState | null {
  if (p.phase === "recording") return p.mode === "command" ? "command" : p.hands_free ? "handsfree" : "hold";
  if (p.phase === "processing") return "processing";
  return null;
}
