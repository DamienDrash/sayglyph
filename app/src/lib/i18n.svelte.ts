// Lightweight i18n (copied from 404ME): reactive locale (Svelte 5 runes),
// `t(key, params)` with `{name}` interpolation and plural forms, fallback
// locale → en → key.
//
// Locale files live in src/locales/<code>.json (nested objects). A leaf is
// either a string or a plural object such as {"one": "…", "other": "…"} whose
// keys are Intl.PluralRules categories; pass `count` in params to select one.
// The UI language comes from settings.ui_language ("system" or a code below);
// `npm run check:i18n` keeps the files in step with en.json.
//
// Top-level sections `pc`, `windows` and `linux` hold texts that differ on
// Windows and Linux (see lib/platform.ts); a missing override falls back to
// the plain key.

import { IS_PC, PLATFORM } from "./platform";

// The ten most spoken languages (Ethnologue, total speakers), plus German and
// Bulgarian. `dir` is the writing direction; Arabic is right-to-left.
export const LOCALES = [
  { code: "en", name: "English", dir: "ltr" },
  { code: "zh", name: "中文（简体）", dir: "ltr" },
  { code: "hi", name: "हिन्दी", dir: "ltr" },
  { code: "es", name: "Español", dir: "ltr" },
  { code: "ar", name: "العربية", dir: "rtl" },
  { code: "fr", name: "Français", dir: "ltr" },
  { code: "bn", name: "বাংলা", dir: "ltr" },
  { code: "pt", name: "Português", dir: "ltr" },
  { code: "ru", name: "Русский", dir: "ltr" },
  { code: "id", name: "Bahasa Indonesia", dir: "ltr" },
  { code: "de", name: "Deutsch", dir: "ltr" },
  { code: "bg", name: "Български", dir: "ltr" },
] as const;

export type Locale = (typeof LOCALES)[number]["code"];

const CODES = LOCALES.map((l) => l.code) as readonly string[];

export function isLocale(v: unknown): v is Locale {
  return typeof v === "string" && CODES.includes(v);
}

type Plural = Partial<Record<Intl.LDMLPluralRule, string>> & { other: string };
type Leaf = string | Plural;
type Tree = { [k: string]: Tree | Leaf };

const PLURAL_KEYS = new Set(["zero", "one", "two", "few", "many", "other"]);

function isPlural(v: unknown): v is Plural {
  if (!v || typeof v !== "object") return false;
  const keys = Object.keys(v);
  return keys.includes("other") && keys.every((k) => PLURAL_KEYS.has(k) && typeof (v as Tree)[k] === "string");
}

function flatten(tree: Tree, prefix = "", out: Map<string, Leaf> = new Map()): Map<string, Leaf> {
  for (const [k, v] of Object.entries(tree)) {
    const key = prefix ? `${prefix}.${k}` : k;
    if (typeof v === "string" || isPlural(v)) out.set(key, v);
    else flatten(v as Tree, key, out);
  }
  return out;
}

const files = import.meta.glob<Tree>("../locales/*.json", { eager: true, import: "default" });
const dictionaries = new Map<string, Map<string, Leaf>>();
for (const [path, tree] of Object.entries(files)) {
  const code = path.split("/").pop()!.replace(/\.json$/, "");
  dictionaries.set(code, flatten(tree));
}

/** The system language (navigator.languages) mapped to one of our locales, else English. */
export function systemLocale(): Locale {
  const langs = typeof navigator !== "undefined" ? (navigator.languages ?? [navigator.language]) : [];
  for (const l of langs) {
    const base = (l ?? "").toLowerCase().split(/[-_]/)[0];
    if (isLocale(base)) return base;
  }
  return "en";
}

/** settings.ui_language → locale ("system" follows the Mac). */
export function resolveLocale(pref: string | null | undefined): Locale {
  return isLocale(pref) ? pref : systemLocale();
}

class I18n {
  locale = $state<Locale>(systemLocale());
  /** Parameters every text may use, such as {key} (the dictation shortcut). */
  defaults = $state<Params>({});

  constructor() {
    this.applyHtmlLang();
  }

  /** Apply settings.ui_language. */
  use(pref: string | null | undefined) {
    const next = resolveLocale(pref);
    if (next !== this.locale) this.locale = next;
    this.applyHtmlLang();
  }

  private applyHtmlLang() {
    if (typeof document === "undefined") return;
    document.documentElement.lang = this.locale;
    document.documentElement.dir = LOCALES.find((l) => l.code === this.locale)?.dir ?? "ltr";
  }
}

export const i18n = new I18n();

const pluralRules = new Map<string, Intl.PluralRules>();
const numberFmt = new Map<string, Intl.NumberFormat>();

function plural(locale: string, n: number): Intl.LDMLPluralRule {
  let r = pluralRules.get(locale);
  if (!r) pluralRules.set(locale, (r = new Intl.PluralRules(locale)));
  return r.select(n);
}

/** Format a number for the current locale. */
export function fmtNumber(n: number): string {
  const loc = i18n.locale;
  let f = numberFmt.get(loc);
  if (!f) numberFmt.set(loc, (f = new Intl.NumberFormat(loc)));
  return f.format(n);
}

export type Params = Record<string, string | number | null | undefined>;

/** Platform overrides first (`windows.k`, `pc.k`), see lib/platform.ts. */
const VARIANTS: readonly string[] = IS_PC ? [`${PLATFORM}.`, "pc.", ""] : [""];

function lookup(key: string): { leaf: Leaf; locale: string } | null {
  for (const loc of [i18n.locale, "en"]) {
    const dict = dictionaries.get(loc);
    for (const prefix of VARIANTS) {
      const leaf = dict?.get(prefix + key);
      if (leaf !== undefined && leaf !== "") return { leaf, locale: loc };
    }
  }
  return null;
}

/** Whether `key` has a text (in the current locale or English). */
export function has(key: string): boolean {
  return lookup(key) !== null;
}

/** Translate `key` for the current locale. Reactive inside templates and $derived. */
export function t(key: string, params?: Params): string {
  const found = lookup(key);
  if (!found) return key;
  let text: string;
  if (typeof found.leaf === "string") {
    text = found.leaf;
  } else {
    const n = Number(params?.count ?? 0);
    const cat = plural(found.locale, n);
    text = found.leaf[cat] ?? found.leaf.other;
  }
  const all = { ...i18n.defaults, ...params };
  return text.replace(/\{(\w+)\}/g, (m, name: string) => {
    const v = all[name];
    if (v === undefined || v === null) return m;
    return typeof v === "number" ? fmtNumber(v) : v;
  });
}
