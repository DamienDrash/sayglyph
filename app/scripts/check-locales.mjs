#!/usr/bin/env node
// Checks the locale files in src/locales against en.json (the source language):
// - every key of en.json exists in every locale, and no locale has extra keys
// - no empty values
// - plural entries ({"one": …, "other": …}) cover every plural category the
//   locale needs (Intl.PluralRules) and use only valid categories
// - placeholders like {name} match those of en.json
// No dependencies. Exit code 1 on any problem.

import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..", "src", "locales");
const SOURCE = "en";
const PLURAL_KEYS = new Set(["zero", "one", "two", "few", "many", "other"]);

const isPlural = (v) =>
  v !== null &&
  typeof v === "object" &&
  !Array.isArray(v) &&
  Object.keys(v).includes("other") &&
  Object.entries(v).every(([k, x]) => PLURAL_KEYS.has(k) && typeof x === "string");

function flatten(tree, prefix = "", out = new Map(), problems = []) {
  for (const [k, v] of Object.entries(tree)) {
    const key = prefix ? `${prefix}.${k}` : k;
    if (typeof v === "string" || isPlural(v)) out.set(key, v);
    else if (v && typeof v === "object" && !Array.isArray(v)) flatten(v, key, out, problems);
    else problems.push(`${key}: unsupported value type`);
  }
  return out;
}

const placeholders = (leaf) => {
  const texts = typeof leaf === "string" ? [leaf] : Object.values(leaf);
  const set = new Set();
  for (const t of texts) for (const m of t.matchAll(/\{(\w+)\}/g)) set.add(m[1]);
  return set;
};

function load(code) {
  const problems = [];
  let tree;
  try {
    tree = JSON.parse(readFileSync(join(dir, `${code}.json`), "utf8"));
  } catch (e) {
    return { map: new Map(), problems: [`cannot read/parse: ${e.message}`] };
  }
  return { map: flatten(tree, "", new Map(), problems), problems };
}

const codes = readdirSync(dir)
  .filter((f) => f.endsWith(".json"))
  .map((f) => f.slice(0, -5))
  .sort();

const source = load(SOURCE);
let failed = false;
const report = (code, msgs) => {
  if (!msgs.length) return;
  failed = true;
  console.error(`\n${code}.json – ${msgs.length} problem(s):`);
  for (const m of msgs) console.error(`  - ${m}`);
};

for (const code of codes) {
  const { map, problems } = code === SOURCE ? source : load(code);
  const msgs = [...problems];
  const needed = new Intl.PluralRules(code).resolvedOptions().pluralCategories;

  for (const [key, leaf] of map) {
    const isEmpty = typeof leaf === "string" ? !leaf.trim() : Object.values(leaf).some((x) => !x.trim());
    if (isEmpty) msgs.push(`${key}: empty value`);
    if (typeof leaf !== "string") {
      for (const cat of needed) if (!(cat in leaf)) msgs.push(`${key}: plural form "${cat}" missing`);
    }
  }

  if (code !== SOURCE) {
    for (const [key, src] of source.map) {
      const leaf = map.get(key);
      if (leaf === undefined) {
        msgs.push(`${key}: missing`);
        continue;
      }
      if ((typeof src === "string") !== (typeof leaf === "string")) {
        msgs.push(`${key}: must be ${typeof src === "string" ? "a string" : "a plural object"} like in ${SOURCE}.json`);
        continue;
      }
      const a = [...placeholders(src)].sort().join(",");
      const b = [...placeholders(leaf)].sort().join(",");
      // Plural forms may omit {count} in a form (e.g. "one" → "a single …"), so only
      // require that a locale introduces no unknown placeholders there.
      const ok =
        typeof src === "string" ? a === b : [...placeholders(leaf)].every((p) => placeholders(src).has(p));
      if (!ok) msgs.push(`${key}: placeholders {${b}} differ from ${SOURCE}.json {${a}}`);
    }
    for (const key of map.keys()) if (!source.map.has(key)) msgs.push(`${key}: not in ${SOURCE}.json (extra key)`);
  }
  report(code, msgs);
}

if (failed) {
  console.error("\ncheck:i18n failed.");
  process.exit(1);
}
console.log(`check:i18n ok – ${codes.length} locales, ${source.map.size} keys each.`);
