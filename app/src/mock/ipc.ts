// Mock backend for the browser preview (`npm run preview:mock`). Answers the
// Tauri commands (docs/APP-API.md) with the invented fixtures and emits the
// events (phase, level, done, model-progress …) so flows can be clicked
// through. Never bundled into the app: main.ts and overlay.ts import it only
// in the "mock" Vite mode.

import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import * as fx from "./fixtures";
import * as shortcuts from "./shortcuts";
import type { Category, Done, Mode, Phase, Settings, Style, UpdateView } from "../lib/types";

// Preview: ?update=1 finds an update, ?policy=updates as if the organisation switched them off.
const params = new URLSearchParams(location.search);
const updateView: UpdateView = {
  status: { state: "idle" },
  blocked: params.get("policy") === "updates" ? "policy" : null,
  auto: true,
  locked: false,
  last_check: null,
  current: "0.2.1",
};

type Args = Record<string, unknown>;

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
let nextId = 1000;

// ------------------------------------------------------------------ dictation simulation

let recording: { mode: Mode; stop: () => void } | null = null;

async function simulate(mode: Mode) {
  const phase = (p: Phase) => {
    fx.info.phase = p;
    return emit("phase", p);
  };
  await phase({ phase: "recording", mode, hands_free: true });
  let stopped = false;
  recording = { mode, stop: () => (stopped = true) };
  const started = performance.now();
  let tick = 0;
  while (!stopped && performance.now() - started < 3400) {
    const s = (performance.now() - started) / 1000;
    const level = Math.max(0.04, Math.min(1, 0.45 + 0.35 * Math.sin(tick / 3) + (Math.random() - 0.5) * 0.4));
    await emit("level", { level, seconds: s });
    tick++;
    await sleep(50);
  }
  recording = null;
  await phase({ phase: "processing", mode });
  await sleep(900);
  const sample =
    mode === "command"
      ? { raw: "make it friendlier", text: "Thanks so much for the update – let's catch up on Friday!" }
      : { raw: "so um this is a quick test of sayglyph it works really well", text: "This is a quick test of Sayglyph. It works really well." };
  const done: Done = {
    history_id: nextId++,
    mode,
    text: sample.text,
    raw: sample.raw,
    inserted: true,
    app: "Notes",
    words: sample.text.split(/\s+/).length,
    audio_ms: 3400,
    stt_ms: 412,
    llm_ms: 296,
    fallback: null,
  };
  if (fx.settings.history) {
    fx.history.unshift({
      id: done.history_id!,
      created_at: new Date().toISOString(),
      mode,
      app_bundle: "com.apple.Notes",
      app_name: "Notes",
      category: "personal",
      style: fx.settings.styles.personal,
      language: "en",
      raw_text: done.raw,
      final_text: done.text,
      audio_ms: done.audio_ms,
      stt_ms: done.stt_ms,
      llm_ms: done.llm_ms,
      words: done.words,
      inserted: true,
    });
  }
  fx.stats.words_today += done.words;
  fx.stats.days[fx.stats.days.length - 1].words += done.words;
  await emit("done", done);
  await phase({ phase: "idle" });
}

// ------------------------------------------------------------------ downloads

const downloads = new Map<string, { cancel: boolean }>();

async function download(id: string) {
  const m = fx.models.find((x) => x.id === id);
  if (!m) throw `unknown model: ${id}`;
  if (!m.allowed) throw "This model is not allowed by your organisation.";
  const job = { cancel: false };
  downloads.set(id, job);
  m.downloading = true;
  const steps = 40;
  for (let i = 1; i <= steps; i++) {
    await sleep(110);
    if (job.cancel) {
      m.downloading = false;
      downloads.delete(id);
      await emit("model-done", { id, ok: false, error: "cancelled" });
      return;
    }
    await emit("model-progress", { id, done: Math.round((m.size * i) / steps), total: m.size });
  }
  m.downloading = false;
  m.installed = true;
  downloads.delete(id);
  await emit("model-done", { id, ok: true });
}

// ------------------------------------------------------------------ clean-up playground

const FILLERS = /\b(um+|uh+|äh+m?|ähm|hm+|also|so|like)\b[,]?\s*/gi;

function cleanText(text: string, style: Style): string {
  if (style === "verbatim") return text.trim();
  let s = text.replace(FILLERS, "").replace(/\s+/g, " ").trim();
  s = s.charAt(0).toUpperCase() + s.slice(1);
  if (style === "very_casual") return s.toLowerCase().replace(/[.]$/, "");
  if (!/[.!?]$/.test(s)) s += style === "excited" ? "!" : ".";
  if (style === "excited") s = s.replace(/\.$/, "!");
  return s;
}

// ------------------------------------------------------------------ handlers

let stopRecording: (() => void) | null = null;

const handlers: Record<string, (a: Args) => unknown> = {
  app_info: () => structuredClone(fx.info),
  get_settings: () => structuredClone(fx.view),
  save_settings: (a) => {
    const s = a.settings as Settings;
    if (s.llm.kind === "local_endpoint") {
      let host = "";
      try {
        host = new URL(s.llm.url).hostname;
      } catch {
        throw "The server address is not a valid URL.";
      }
      if (!["localhost", "127.0.0.1", "[::1]", "::1"].includes(host)) throw "Only a server on this Mac (localhost, 127.0.0.1 or ::1) is allowed.";
    }
    if (s.min_press_ms < 50 || s.min_press_ms > 2000) throw "Minimum press must be between 50 and 2000 ms.";
    if (s.model_mirror_url !== null && !/^https:\/\/[^/@?#\s]+/.test(s.model_mirror_url)) throw "the mirror address must start with https://";
    if (s.model_source === "custom" && !s.model_mirror_url) throw "the custom download source needs a mirror address (https://…)";
    const locked = fx.view.locked as (keyof Settings)[];
    const next = { ...s } as Record<string, unknown>;
    for (const k of locked) next[k] = fx.settings[k];
    Object.assign(fx.settings, next);
    for (const m of fx.models) {
      if (m.kind === "speech") m.active = m.id === fx.settings.speech_model;
      if (m.kind === "language") m.active = fx.settings.llm.kind === "builtin" && m.id === fx.settings.llm.model;
      m.on_source = fx.settings.model_source !== "modelscope" || m.modelscope !== null;
    }
    for (const app of fx.apps) {
      const c = fx.settings.app_categories[app.bundle_id];
      app.overridden = !!c;
    }
    return structuredClone(fx.view);
  },
  shortcuts_overlap: (a) => JSON.stringify(a.first) === JSON.stringify(a.second),
  shortcut_presets: () => structuredClone(shortcuts.presets),
  record_shortcut: () =>
    new Promise((ok) => {
      const timer = setTimeout(() => ok(shortcuts.recorded(new URLSearchParams(location.search).get("record"))), Number(new URLSearchParams(location.search).get("recordMs") ?? 1200));
      stopRecording = () => {
        clearTimeout(timer);
        ok(null);
      };
    }),
  cancel_record_shortcut: () => {
    stopRecording?.();
    stopRecording = null;
    return null;
  },
  list_models: () => structuredClone(fx.models),
  download_model: (a) => {
    void download(a.id as string);
    return null;
  },
  cancel_download: (a) => {
    const j = downloads.get(a.id as string);
    if (j) j.cancel = true;
    return null;
  },
  remove_model: (a) => {
    const m = fx.models.find((x) => x.id === a.id);
    if (m) {
      m.installed = false;
      m.active = false;
    }
    return null;
  },
  list_input_devices: () => fx.devices,
  list_languages: () => fx.languages,
  list_running_apps: () =>
    fx.apps.map((app) => ({
      ...app,
      category: (fx.settings.app_categories[app.bundle_id] as Category | undefined) ?? app.category,
    })),
  get_history: (a) => {
    const q = ((a.search as string | null) ?? "").toLowerCase();
    const all = fx.settings.history
      ? fx.history.filter((e) => !q || e.final_text.toLowerCase().includes(q) || (e.app_name ?? "").toLowerCase().includes(q))
      : [];
    const offset = (a.offset as number) ?? 0;
    const total = fx.settings.history ? fx.history.length : 0;
    return { entries: all.slice(offset, offset + ((a.limit as number) ?? 50)), total, matches: all.length };
  },
  delete_history: (a) => {
    const i = fx.history.findIndex((e) => e.id === a.id);
    if (i >= 0) fx.history.splice(i, 1);
    return null;
  },
  clear_history: () => fx.history.splice(0).length,
  export_history: () => fx.history.length,
  get_dictionary: () => structuredClone(fx.dictionary),
  add_dictionary: (a) => {
    const term = String(a.term ?? "").trim();
    if (!term) throw "The term is empty.";
    const id = nextId++;
    fx.dictionary.push({ id, term, heard_as: (a.heardAs as string | null) || null, created_at: new Date().toISOString() });
    return id;
  },
  delete_dictionary: (a) => {
    const i = fx.dictionary.findIndex((e) => e.id === a.id);
    if (i >= 0) fx.dictionary.splice(i, 1);
    return null;
  },
  get_dictionary_suggestions: () => structuredClone(fx.suggestions),
  accept_dictionary_suggestion: (a) => {
    const i = fx.suggestions.findIndex((e) => e.id === a.id);
    if (i < 0) throw "This suggestion is no longer pending.";
    const [sg] = fx.suggestions.splice(i, 1);
    const id = nextId++;
    fx.dictionary.push({ id, term: sg.term, heard_as: sg.heard_as, created_at: new Date().toISOString() });
    return id;
  },
  dismiss_dictionary_suggestion: (a) => {
    const i = fx.suggestions.findIndex((e) => e.id === a.id);
    if (i >= 0) fx.suggestions.splice(i, 1);
    return null;
  },
  import_dictionary: () => 3,
  export_dictionary: () => fx.dictionary.length,
  get_snippets: () => structuredClone(fx.snippets),
  save_snippet: (a) => {
    const trigger = String(a.trigger ?? "").trim();
    if (!trigger) throw "The cue is empty.";
    const existing = fx.snippets.find((s) => s.trigger.toLowerCase() === trigger.toLowerCase());
    if (existing) {
      existing.expansion = String(a.expansion);
      return existing.id;
    }
    const id = nextId++;
    fx.snippets.push({ id, trigger, expansion: String(a.expansion), created_at: new Date().toISOString(), uses: 0 });
    return id;
  },
  delete_snippet: (a) => {
    const i = fx.snippets.findIndex((e) => e.id === a.id);
    if (i >= 0) fx.snippets.splice(i, 1);
    return null;
  },
  import_snippets: () => 2,
  export_snippets: () => fx.snippets.length,
  get_stats: () => structuredClone(fx.stats),
  toggle_dictation: (a) => {
    if (recording) recording.stop();
    else void simulate((a.mode as Mode) ?? "dictate");
    return null;
  },
  cancel_dictation: () => {
    recording?.stop();
    return null;
  },
  paste_last: () => null,
  insert_raw: () => null,
  copy_text: () => null,
  clean_text: async (a) => {
    await sleep(450);
    const style = a.style as Style;
    return { text: cleanText(String(a.text ?? ""), style), usedModel: style === "verbatim" ? "rules" : "qwen3-4b", llmMs: style === "verbatim" ? 0 : 312 };
  },
  transcribe_file: () => ({ text: "This is a sample file.", raw: "this is a sample file", language: "en" }),
  open_permission: (a) => {
    const k = a.kind as keyof typeof fx.info.permissions;
    setTimeout(() => (fx.info.permissions[k] = "granted"), 1200);
    return null;
  },
  get_audit: () => fx.audit,
  open_data_folder: () => null,
  reset_all: () => {
    fx.history.splice(0);
    fx.dictionary.splice(0);
    fx.suggestions.splice(0);
    fx.snippets.splice(0);
    fx.settings.onboarding_done = false;
    return null;
  },
  show_main: () => null,
  update_status: () => structuredClone(updateView),
  check_update: () => {
    updateView.last_check = new Date().toISOString();
    updateView.status = params.get("update") === "1"
      ? { state: "available", version: "1.0.0", notes: "Signed automatic updates.\nFaster start.", date: null }
      : { state: "up_to_date" };
    return structuredClone(updateView);
  },
  install_update: () => null,
  // @tauri-apps/plugin-dialog
  "plugin:dialog|save": () => "/Users/alex/Desktop/sayglyph-export.json",
  "plugin:dialog|open": () => "/Users/alex/Desktop/sayglyph-import.json",
};

export function installMock(window: "main" | "overlay" = "main") {
  mockWindows(window);
  // For scripts/a11y-check.mjs: emit backend events (phase, notice …) from the page.
  (globalThis as unknown as { __sayglyphMock: unknown }).__sayglyphMock = { emit };
  mockIPC(
    (cmd, args) => {
      const h = handlers[cmd];
      if (!h) throw `mock: command ${cmd} is not available in the preview`;
      return h((args ?? {}) as Args);
    },
    { shouldMockEvents: true },
  );
}
