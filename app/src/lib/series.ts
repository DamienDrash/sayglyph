// Day series from Stats.days: the backend may leave out days without
// dictations, so every series is filled up to today with zeros.

import { dayKey } from "./format";
import type { DayCount, Stats } from "./types";

/** The last `n` days ending today (oldest first), missing days as zero. */
export function dailySeries(stats: Stats | null, n: number, today = new Date()): DayCount[] {
  const map = new Map((stats?.days ?? []).map((d) => [d.day, d]));
  const out: DayCount[] = [];
  for (let i = n - 1; i >= 0; i--) {
    const d = new Date(today.getFullYear(), today.getMonth(), today.getDate() - i);
    const k = dayKey(d);
    out.push(map.get(k) ?? { day: k, words: 0, dictations: 0 });
  }
  return out;
}

/** Average words per day over the 28 days before today (days off count as zero). */
export function averageBeforeToday(stats: Stats | null): number {
  const s = dailySeries(stats, 29).slice(0, -1);
  return s.reduce((a, d) => a + d.words, 0) / s.length;
}
