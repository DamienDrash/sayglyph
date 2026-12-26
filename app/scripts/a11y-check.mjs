#!/usr/bin/env node
// Accessibility check of the UI (docs/ACCESSIBILITY.md): builds the browser
// preview with invented data (Vite mode "mock"), serves it on 127.0.0.1 and
// runs axe-core (WCAG 2.2 A/AA and best practice) on every screen and state,
// in light and dark, left-to-right (English) and right-to-left (Arabic).
// Fails on serious or critical violations; minor and moderate ones are
// listed. Also checks that every state can be left with the keyboard alone
// (no focus trap outside dialogs) and writes accessibility-tree snapshots,
// which stand in for NVDA and Orca (both read the same tree).
//
//   npm run a11y                     # bundled Chromium (npx playwright install chromium)
//   npm run a11y -- --channel chrome # an installed Chrome instead
//   npm run a11y -- --only home,settings --json /tmp/a11y.json --tree /tmp/a11y-tree
//   npm run a11y -- --tokens-only    # only the colour-token contrast, no browser
//   npm run a11y -- --verbose        # also list moderate and minor findings
//
// Exit code 0: no serious or critical violation; 1: violations; 2: the run broke.

import { readFile, mkdir, rm, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { resolve, join } from "node:path";
import { tmpdir } from "node:os";
import { build, preview } from "vite";
import { chromium } from "playwright";

const require = createRequire(import.meta.url);
const root = resolve(import.meta.dirname, "..");
const args = process.argv.slice(2);
const opt = (name) => {
  const i = args.indexOf(`--${name}`);
  return i >= 0 ? args[i + 1] : undefined;
};
const channel = opt("channel");
const only = opt("only")?.split(",");
const jsonOut = opt("json");
const treeOut = opt("tree");
const FAIL = new Set(["serious", "critical"]);
const TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"];

// ------------------------------------------------------------------ states

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
/** Emit a backend event through the mock (mock/ipc.ts exposes it). */
const emit = (page, name, payload) => page.evaluate(([n, p]) => window.__sayglyphMock.emit(n, p), [name, payload]);
const click = async (page, sel) => {
  await page.locator(sel).first().click();
  await sleep(450);
};

/** Every screen and state. `url` is relative to the preview; `act` runs after load. */
const STATES = [
  ...["home", "history", "dictionary", "snippets", "styles", "models", "settings", "help"].map((s) => ({ id: s, url: `/#/${s}` })),
  { id: "settings-second-language", url: "/?managed=0&second=1#/settings" },
  { id: "home-recording", url: "/#/home", act: (p) => emit(p, "phase", { phase: "recording", mode: "dictate", hands_free: true }) },
  { id: "home-processing", url: "/#/home", act: (p) => emit(p, "phase", { phase: "processing", mode: "dictate" }) },
  { id: "home-unmanaged-first", url: "/?managed=0&history=0#/home" },
  { id: "sidebar-collapsed", url: "/#/home", collapsed: true },
  { id: "history-detail", url: "/#/history", act: (p) => click(p, "main button.rowbtn") },
  { id: "history-clear", url: "/#/history", act: (p) => click(p, "main header button.danger") },
  { id: "history-off", url: "/?history=0#/history" },
  { id: "models-remove", url: "/#/models", act: (p) => click(p, "main .kind button.ghost:not([disabled])") },
  { id: "models-downloading", url: "/#/models", act: (p) => click(p, "main .kind button.primary:not([disabled]), main .kind button:has(svg):not(.ghost):not([disabled])") },
  { id: "settings-recording", url: "/#/settings", act: (p) => click(p, "#set-dictation .shortcut .rctl > button") },
  { id: "settings-audit", url: "/#/settings", act: (p) => click(p, "#set-privacy .rctl > button:not(.danger)") },
  { id: "settings-reset", url: "/#/settings", act: (p) => click(p, "#set-privacy button.danger") },
  { id: "settings-update-available", url: "/?update=1#/settings", act: (p) => click(p, "#set-updates .rctl > button") },
  { id: "settings-update-policy", url: "/?policy=updates#/settings" },
  { id: "dictionary-no-suggestions", url: "/?suggestions=0#/dictionary" },
  { id: "settings-windows", url: "/?platform=windows&first=0#/settings" },
  { id: "settings-linux", url: "/?platform=linux#/settings" },
  {
    id: "toasts",
    url: "/#/home",
    act: async (p) => {
      await emit(p, "notice", { level: "info", message: "Copied." });
      await emit(p, "notice", { level: "error", message: "The microphone could not be opened." });
      await sleep(400);
    },
  },
  { id: "onboarding-welcome", url: "/?first=1#/onboarding" },
  { id: "onboarding-permissions", url: "/?first=1#/onboarding", act: (p) => click(p, ".onboarding .actions button.primary") },
  {
    id: "onboarding-models",
    url: "/?first=1#/onboarding",
    act: async (p) => {
      await click(p, ".onboarding .actions button.primary");
      await click(p, ".onboarding .actions button.ghost");
    },
  },
  {
    id: "onboarding-try",
    url: "/?first=1#/onboarding",
    act: async (p) => {
      await click(p, ".onboarding .actions button.primary");
      await click(p, ".onboarding .actions button.ghost");
      await click(p, ".onboarding .actions button.primary"); // download all
      await p.waitForFunction(() => document.querySelector(".onboarding .actions button.primary:not([disabled])"), null, { timeout: 15000 });
      await sleep(300);
      await click(p, ".onboarding .actions button.primary"); // next
    },
  },
  {
    id: "onboarding-done",
    url: "/?first=1#/onboarding",
    act: async (p) => {
      await click(p, ".onboarding .actions button.primary");
      await click(p, ".onboarding .actions button.ghost");
      await click(p, ".onboarding .actions button.primary");
      await p.waitForFunction(() => document.querySelector(".onboarding .actions button.primary:not([disabled])"), null, { timeout: 15000 });
      await sleep(300);
      await click(p, ".onboarding .actions button.primary");
      await click(p, ".onboarding .actions button.primary"); // skip trying
    },
  },
  { id: "onboarding-windows", url: "/?first=1&platform=windows#/onboarding", act: (p) => click(p, ".onboarding .actions button.primary") },
  // 200 % zoom of the default window (1180 × 780) and of the smallest one (920 × 600).
  ...["home", "history", "settings", "help"].map((s) => ({ id: `zoom200-${s}`, url: `/#/${s}`, viewport: { width: 590, height: 390 } })),
  { id: "zoom200-min-settings", url: "/#/settings", viewport: { width: 460, height: 300 } },
  { id: "zoom200-onboarding", url: "/?first=1#/onboarding", viewport: { width: 460, height: 300 } },
  // Keyboard models: arrow keys in a radio group and the sidebar, Esc in a dialog, cancelling the shortcut recorder.
  {
    id: "keys-radiogroup",
    url: "/#/settings",
    check: async (p) => {
      const g = p.locator('[role="radiogroup"]').first();
      const tabbable = await g.locator('[role="radio"][tabindex="0"]').count();
      const first = g.locator('[role="radio"][aria-checked="true"]');
      await first.focus();
      const before = await first.textContent();
      const rtl = await p.evaluate(() => document.documentElement.dir === "rtl");
      await p.keyboard.press(rtl ? "ArrowLeft" : "ArrowRight");
      await sleep(250);
      const after = await p.evaluate(() => ({ text: document.activeElement?.textContent, checked: document.activeElement?.getAttribute("aria-checked") }));
      const out = [];
      if (tabbable !== 1) out.push({ id: "radiogroup-tabstops", target: `${tabbable} tab stops` });
      if (after.text === before || after.checked !== "true") out.push({ id: "radiogroup-arrows", target: "arrow key did not move the choice" });
      return out;
    },
  },
  {
    id: "keys-sidebar",
    url: "/#/home",
    check: async (p) => {
      await p.locator('nav button.item[data-route="home"]').focus();
      await p.keyboard.press("ArrowDown");
      await p.keyboard.press("End");
      const last = await p.evaluate(() => document.activeElement?.getAttribute("data-route"));
      await p.keyboard.press("Enter");
      await sleep(400);
      const route = await p.evaluate(() => location.hash);
      const heading = await p.evaluate(() => document.activeElement?.tagName);
      const out = [];
      if (last !== "help") out.push({ id: "sidebar-end", target: `End went to ${last}` });
      if (route !== "#/help") out.push({ id: "sidebar-enter", target: `Enter opened ${route}` });
      if (heading !== "H1") out.push({ id: "screen-focus", target: `focus after navigation on ${heading}` });
      return out;
    },
  },
  {
    id: "keys-dialog-escape",
    url: "/#/settings",
    check: async (p) => {
      const opener = p.locator("#set-privacy button.danger");
      await opener.focus();
      await p.keyboard.press("Enter");
      await sleep(300);
      const open = await p.evaluate(() => !!document.querySelector("dialog[open]") && !!document.activeElement?.closest("dialog"));
      await p.keyboard.press("Escape");
      await sleep(300);
      const closed = await p.evaluate(() => !document.querySelector("dialog[open]"));
      const back = await p.evaluate(() => document.activeElement?.classList.contains("danger"));
      const out = [];
      if (!open) out.push({ id: "dialog-focus", target: "focus did not move into the dialog" });
      if (!closed) out.push({ id: "dialog-escape", target: "Esc did not close the dialog" });
      if (!back) out.push({ id: "dialog-return", target: "focus did not return to the opener" });
      return out;
    },
  },
  {
    id: "keys-recorder-cancel",
    url: "/?recordMs=60000#/settings",
    check: async (p) => {
      const btn = p.locator("#set-dictation .shortcut .rctl > button");
      await btn.click();
      await sleep(200);
      const pressed = await btn.getAttribute("aria-pressed");
      const focused = await btn.evaluate((b) => b === document.activeElement);
      const note = await p.locator("#rec-note").textContent();
      await btn.click();
      await sleep(300);
      const after = await btn.getAttribute("aria-pressed");
      const out = [];
      if (pressed !== "true" || !focused) out.push({ id: "recorder-state", target: `pressed ${pressed}, focused ${focused}` });
      if (!note?.trim()) out.push({ id: "recorder-note", target: "no instruction announced" });
      if (after !== "false") out.push({ id: "recorder-cancel", target: "the button did not cancel" });
      return out;
    },
  },
  ...["hold", "handsfree", "command", "processing", "done", "error"].map((s) => ({ id: `overlay-${s}`, url: `/overlay.html?state=${s}&t=2000`, overlay: true })),
];

const VARIANTS = [
  { id: "light-ltr", scheme: "light", lang: "en" },
  { id: "dark-ltr", scheme: "dark", lang: "en" },
  { id: "light-rtl", scheme: "light", lang: "ar" },
  { id: "dark-rtl", scheme: "dark", lang: "ar" },
];

function withLang(url, lang) {
  const [path, hash = ""] = url.split("#");
  const sep = path.includes("?") ? "&" : "?";
  return `${path}${sep}lang=${lang}${hash ? `#${hash}` : ""}`;
}

// ------------------------------------------------------------------ keyboard

/**
 * Tab through the page (at most 120 stops): every stop must show a visible
 * focus indicator, and focus must not stay stuck on one element.
 */
async function keyboardWalk(page) {
  const problems = [];
  await page.evaluate(() => document.activeElement instanceof HTMLElement && document.activeElement.blur());
  const seen = new Set();
  let last = "";
  let repeats = 0;
  for (let i = 0; i < 120; i++) {
    await page.keyboard.press("Tab");
    const info = await page.evaluate(() => {
      const el = document.activeElement;
      if (!el || el === document.body) return null;
      // The ring may sit on the element or on a wrapper with :focus-within
      // (search fields draw it around the whole field).
      const rings = (n) => {
        const cs = getComputedStyle(n);
        return (cs.outlineStyle !== "none" && parseFloat(cs.outlineWidth) >= 1) || (cs.boxShadow && cs.boxShadow !== "none");
      };
      let shown = false;
      for (let n = el, up = 0; n && up < 3 && !shown; n = n.parentElement, up++) shown = up === 0 ? rings(n) : n.matches(":focus-within") && rings(n);
      const path = [];
      for (let n = el; n && n.nodeType === 1 && path.length < 5; n = n.parentElement) {
        path.unshift(n.tagName.toLowerCase() + (n.id ? `#${n.id}` : "") + (n.classList.length ? `.${[...n.classList].slice(0, 2).join(".")}` : ""));
      }
      const r = el.getBoundingClientRect();
      return { key: path.join(">") + `@${Math.round(r.x)},${Math.round(r.y)}`, path: path.join(" > "), visible: shown, w: r.width, h: r.height, focusVisible: el.matches(":focus-visible") };
    });
    if (!info) continue;
    if (info.key === last) {
      if (++repeats > 2) {
        problems.push({ id: "focus-stuck", target: info.path });
        break;
      }
    } else repeats = 0;
    last = info.key;
    if (seen.has(info.key)) break; // wrapped around
    seen.add(info.key);
    if (!info.visible && info.w > 0) problems.push({ id: "focus-not-visible", target: info.path });
  }
  return { stops: seen.size, problems };
}

// ------------------------------------------------------------------ colour tokens

/**
 * Contrast of the colour tokens in src/app.css, light and dark, for every
 * pair the UI uses: text ≥ 4.5:1 (WCAG 1.4.3), focus rings, field edges and
 * switch parts ≥ 3:1 (1.4.11). axe cannot measure text on translucent or
 * blurred surfaces, so this covers them by computation. Accent fills
 * (dots, chart line, progress ring) are not in the list: they always come
 * with text that says the same.
 */
async function checkTokens() {
  const css = await readFile(join(root, "src", "app.css"), "utf8");
  const block = (from) => {
    const i = css.indexOf("{", from);
    for (let j = i, d = 0; j < css.length; j++) {
      if (css[j] === "{") d++;
      else if (css[j] === "}" && --d === 0) return css.slice(i + 1, j);
    }
    return "";
  };
  const vars = (b) => Object.fromEntries([...b.matchAll(/--([\w-]+):\s*([^;]+);/g)].map((m) => [m[1], m[2].trim()]));
  const light = vars(block(css.indexOf(":root")));
  const dark = { ...light, ...vars(block(css.indexOf(":root", css.indexOf("prefers-color-scheme: dark")))) };
  const parse = (c, T) => {
    const v = c.match(/^var\(--([\w-]+)\)$/);
    if (v) return parse(T[v[1]], T);
    if (c.startsWith("#")) {
      const h = c.length === 4 ? [...c.slice(1)].map((x) => x + x).join("") : c.slice(1);
      return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16)).concat(1);
    }
    const m = c.match(/rgba?\(([^)]+)\)/);
    if (!m) throw new Error(`cannot read colour ${c}`);
    const p = m[1].split(",").map(Number);
    return [p[0], p[1], p[2], p[3] ?? 1];
  };
  const over = (f, b) => [0, 1, 2].map((i) => f[i] * f[3] + b[i] * (1 - f[3])).concat(1);
  const lum = (c) => {
    const [r, g, b] = c.slice(0, 3).map((x) => ((x /= 255) <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const ratio = (a, b) => {
    const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p);
    return (x + 0.05) / (y + 0.05);
  };
  const out = [];
  for (const [scheme, T] of [["light", light], ["dark", dark]]) {
    const C = (k) => parse(`var(--${k})`, T);
    const bg = C("bg");
    const S = {
      bg,
      panel: over(C("panel"), bg),
      field: over(C("field"), bg),
      pop: over(C("pop"), bg),
      seg: over(C("seg-bg"), bg),
      sel: over(C("sel"), bg),
      segOn: over(C("seg-on"), over(C("seg-bg"), bg)),
    };
    const pairs = [];
    for (const fg of ["text", "text-2", "text-3"]) for (const s of ["bg", "panel", "field", "pop", "seg", "sel"]) pairs.push([fg, s, 4.5]);
    for (const fg of ["accent-ink", "ok-ink", "danger"]) for (const s of ["bg", "panel", "pop", "seg", "sel"]) pairs.push([fg, s, 4.5]);
    for (const s of ["bg", "panel", "pop"]) pairs.push(["command-ink", s, 4.5]);
    pairs.push(["text", "segOn", 4.5], ["btn-fg", "btn-bg", 4.5]);
    for (const s of ["bg", "panel", "pop", "seg"]) pairs.push(["focus", s, 3]);
    for (const s of ["bg", "panel", "pop"]) pairs.push(["field-line", s, 3]);
    for (const k of ["tg-off", "tg-on"]) pairs.push([k, "bg", 3], [k, "panel", 3], ["knob", k, 3]);
    pairs.push(["tg-glyph-on", "knob", 3], ["tg-glyph-off", "knob", 3]);
    for (const [fg, on, min] of pairs) {
      const r = ratio(C(fg), S[on] ?? C(on));
      out.push({ scheme, pair: `${fg} on ${on}`, ratio: Math.round(r * 100) / 100, min, ok: r >= min });
    }
  }
  return out;
}

// ------------------------------------------------------------------ run

async function main() {
  const tokens = await checkTokens();
  const badTokens = tokens.filter((x) => !x.ok);
  process.stdout.write(`Colour tokens: ${tokens.length} pairs, ${badTokens.length} below the minimum\n`);
  for (const x of badTokens) process.stdout.write(`FAIL ${x.scheme} ${x.pair}: ${x.ratio}:1 < ${x.min}:1\n`);
  if (args.includes("--tokens-only")) process.exit(badTokens.length ? 1 : 0);
  const outDir = join(tmpdir(), `sayglyph-a11y-${process.pid}`);
  process.stdout.write("Building the mock preview …\n");
  await build({ root, mode: "mock", logLevel: "warn", build: { outDir, emptyOutDir: true } });
  const server = await preview({ root, mode: "mock", logLevel: "warn", build: { outDir }, preview: { host: "127.0.0.1", port: 0, strictPort: false } });
  const base = server.resolvedUrls.local[0].replace(/\/$/, "");
  const axeSource = await readFile(require.resolve("axe-core/axe.min.js"), "utf8");
  const browser = await chromium.launch(channel ? { channel } : {});
  const results = [];
  let failed = badTokens.length;
  try {
    for (const v of VARIANTS) {
      const ctx = await browser.newContext({ colorScheme: v.scheme, viewport: { width: 1180, height: 820 }, locale: v.lang });
      for (const s of STATES) {
        if (only && !only.some((o) => s.id.startsWith(o))) continue;
        const page = await ctx.newPage();
        if (s.viewport) await page.setViewportSize(s.viewport);
        const errors = [];
        page.on("pageerror", (e) => errors.push(String(e)));
        await page.addInitScript((c) => localStorage.setItem("sayglyph.sidebarCollapsed", c ? "1" : "0"), !!s.collapsed);
        await page.goto(base + withLang(s.url, v.lang), { waitUntil: "load" });
        await page.waitForFunction(() => window.__sayglyphMock !== undefined, null, { timeout: 10000 });
        await sleep(s.overlay ? 600 : 900);
        let actError = null;
        if (s.act) {
          try {
            await s.act(page);
          } catch (e) {
            actError = String(e).split("\n")[0];
          }
        }
        await sleep(350);
        // Tall for axe: content scrolled out of the window cannot be checked
        // for contrast. The keyboard walk below runs at the normal size.
        if (!s.viewport) {
          await page.setViewportSize({ width: 1180, height: 3200 });
          await sleep(250);
        }
        await page.addScriptTag({ content: axeSource });
        const r = await page.evaluate(
          (tags) =>
            window.axe.run(document, {
              runOnly: { type: "tag", values: tags },
              resultTypes: ["violations", "incomplete"],
            }),
          TAGS,
        );
        if (!s.viewport) {
          await page.setViewportSize({ width: 1180, height: 820 });
          await sleep(150);
        }
        const kb = s.overlay ? { stops: 0, problems: [] } : await keyboardWalk(page);
        if (s.check) {
          try {
            for (const p of (await s.check(page)) ?? []) kb.problems.push(p);
          } catch (e) {
            kb.problems.push({ id: "check-failed", target: String(e).split("\n")[0] });
          }
        }
        if (s.viewport) {
          // 200 % zoom: the page must reflow, not scroll sideways (WCAG 1.4.4, 1.4.10).
          const over = await page.evaluate(() => {
            const out = [];
            for (const el of [document.documentElement, document.getElementById("main"), document.querySelector(".onboarding")]) {
              if (el && el.scrollWidth > el.clientWidth + 1) out.push(`${el.id || el.className || el.tagName} ${el.scrollWidth}>${el.clientWidth}`);
            }
            return out;
          });
          for (const o of over) kb.problems.push({ id: "horizontal-scroll", target: o });
        }
        if (treeOut) {
          await mkdir(treeOut, { recursive: true });
          const snap = await page.locator("body").ariaSnapshot();
          await writeFile(join(treeOut, `${s.id}.${v.id}.yaml`), snap);
        }
        const counts = { critical: 0, serious: 0, moderate: 0, minor: 0 };
        const violations = r.violations.map((x) => {
          counts[x.impact ?? "minor"] += x.nodes.length;
          return { id: x.id, impact: x.impact, help: x.help, nodes: x.nodes.slice(0, 6).map((n) => ({ target: n.target.join(" "), summary: n.failureSummary?.split("\n").slice(0, 3).join(" ") })), count: x.nodes.length };
        });
        const bad = violations.filter((x) => FAIL.has(x.impact));
        const broke = actError || errors.length;
        if (bad.length || kb.problems.length || broke) failed++;
        results.push({ state: s.id, variant: v.id, counts, incomplete: r.incomplete.map((x) => `${x.id}:${x.nodes.length}`), violations, keyboard: kb, actError, errors });
        const tag = bad.length || kb.problems.length || broke ? "FAIL" : "ok  ";
        process.stdout.write(
          `${tag} ${v.id.padEnd(9)} ${s.id.padEnd(24)} crit ${counts.critical} ser ${counts.serious} mod ${counts.moderate} min ${counts.minor} · tab stops ${kb.stops}${kb.problems.length ? ` · keyboard: ${kb.problems.map((p) => `${p.id} ${p.target}`).join("; ")}` : ""}${actError ? ` · step failed: ${actError}` : ""}${errors.length ? ` · page error: ${errors[0]}` : ""}\n`,
        );
        for (const x of violations) {
          if (!FAIL.has(x.impact) && !args.includes("--verbose")) continue;
          process.stdout.write(`       ${x.impact}: ${x.id} (${x.count}) ${x.help}\n`);
          for (const n of x.nodes.slice(0, 3)) process.stdout.write(`         ${n.target}${n.summary ? ` – ${n.summary}` : ""}\n`);
        }
        await page.close();
      }
      await ctx.close();
    }
  } finally {
    await browser.close();
    await new Promise((r) => server.httpServer.close(r));
    await rm(outDir, { recursive: true, force: true });
  }
  if (jsonOut) await writeFile(jsonOut, JSON.stringify({ tokens, results }, null, 2));
  const total = results.reduce((a, r) => {
    for (const k of Object.keys(r.counts)) a[k] = (a[k] ?? 0) + r.counts[k];
    return a;
  }, {});
  process.stdout.write(`\n${results.length} checks, ${failed} failed · nodes: critical ${total.critical ?? 0}, serious ${total.serious ?? 0}, moderate ${total.moderate ?? 0}, minor ${total.minor ?? 0}\n`);
  process.exit(failed ? 1 : 0);
}

main().catch((e) => {
  console.error(e);
  process.exit(2);
});
