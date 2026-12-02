// Locale-aware formatting helpers. Numbers, times and sizes are shown in mono.

import { i18n, t } from "./i18n.svelte";

const cache = new Map<string, Intl.DateTimeFormat>();
function dtf(opts: Intl.DateTimeFormatOptions): Intl.DateTimeFormat {
  const key = i18n.locale + JSON.stringify(opts);
  let f = cache.get(key);
  if (!f) cache.set(key, (f = new Intl.DateTimeFormat(i18n.locale, opts)));
  return f;
}

/** "14:07" */
export function fmtTime(iso: string): string {
  return dtf({ hour: "2-digit", minute: "2-digit" }).format(new Date(iso));
}

/** "2 Dec" / "2. Dez." */
export function fmtDay(iso: string | Date): string {
  return dtf({ day: "numeric", month: "short" }).format(typeof iso === "string" ? new Date(iso) : iso);
}

/** "Mon, 2 Dec 2026, 14:07" */
export function fmtDateTime(iso: string): string {
  return dtf({ weekday: "short", day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" }).format(new Date(iso));
}

/** "Wednesday, 2 December" / "Mittwoch, 2. Dezember" */
export function fmtLongDate(d: Date): string {
  return dtf({ weekday: "long", day: "numeric", month: "long" }).format(d);
}

/** "Mon" */
export function fmtWeekday(d: Date): string {
  return dtf({ weekday: "short" }).format(d);
}

/** Local YYYY-MM-DD of a date. */
export function dayKey(d: Date): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

/** Parse YYYY-MM-DD as a local date (not UTC). */
export function parseDay(s: string): Date {
  const [y, m, d] = s.split("-").map(Number);
  return new Date(y, m - 1, d);
}

/** Time of an entry: "14:07" today, "Yesterday 14:07", else "2 Dec 14:07". */
export function fmtWhen(iso: string): string {
  const d = new Date(iso);
  const now = new Date();
  const today = dayKey(now);
  const yest = dayKey(new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1));
  const k = dayKey(d);
  if (k === today) return fmtTime(iso);
  if (k === yest) return `${t("time.yesterday")} ${fmtTime(iso)}`;
  return `${fmtDay(d)} ${fmtTime(iso)}`;
}

/** Bytes as "574 MB" / "2.5 GB" / "885 KB". */
export function fmtBytes(n: number): string {
  const nf = (v: number, digits: number) => new Intl.NumberFormat(i18n.locale, { maximumFractionDigits: digits }).format(v);
  if (n >= 1e9) return `${nf(n / 1e9, 1)} GB`;
  if (n >= 1e6) return `${nf(n / 1e6, 0)} MB`;
  if (n >= 1e3) return `${nf(n / 1e3, 0)} KB`;
  return `${n} B`;
}

/** Milliseconds as "820 ms" or "1.4 s". */
export function fmtMs(ms: number): string {
  if (ms < 1000) return `${Math.round(ms)} ms`;
  return `${new Intl.NumberFormat(i18n.locale, { maximumFractionDigits: 1 }).format(ms / 1000)} s`;
}

/** Seconds as a timer "0:07" / "12:40". */
export function fmtTimer(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

/** Minutes as "45 min" or "3 h 12 min". */
export function fmtMinutes(min: number): string {
  const m = Math.round(min);
  if (m < 60) return t("time.minutes", { m });
  const h = Math.floor(m / 60);
  const r = m % 60;
  return r ? t("time.hoursMinutes", { h, m: r }) : t("time.hours", { h });
}

/** A rejected command gives a plain string (docs/APP-API.md). */
export function errorText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  if (e && typeof e === "object" && "message" in e) return String((e as { message: unknown }).message);
  return String(e);
}

/** Short revision for display: "5359861". */
export const shortRev = (rev: string) => rev.slice(0, 7);
