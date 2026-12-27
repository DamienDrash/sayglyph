// Invented sample data for the browser preview (`npm run preview:mock`).
// Every name, address and text here is fictional.

import { IS_PC, PLATFORM } from "../lib/platform";
import { presets, viewOf } from "./shortcuts";
import type {
  AppInfo,
  Category,
  DayCount,
  DictionaryEntry,
  DictionarySuggestion,
  HistoryEntry,
  ModelView,
  RunningApp,
  Settings,
  SettingsView,
  SnippetEntry,
  Stats,
  Style,
} from "../lib/types";

/** Deterministic pseudo-random numbers, so screenshots are stable. */
function rng(seed: number) {
  return () => {
    seed |= 0;
    seed = (seed + 0x6d2b79f5) | 0;
    let x = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
}

const params = new URLSearchParams(location.search);
const firstRun = location.hash.startsWith("#/onboarding") || params.get("first") === "1";
const managed = params.get("managed") !== "0";

const dayKey = (d: Date) =>
  `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;

// ------------------------------------------------------------------ settings

export const settings: Settings = {
  trigger: viewOf(params.get("trigger") === "combo" ? presets[presets.length - 1].shortcut : presets[0].shortcut).shortcut,
  hands_free_double_tap: true,
  command_mode: true,
  min_press_ms: 300,
  max_recording_secs: 600,
  input_device: null,
  sounds: true,
  speech_model: "whisper-large-v3-turbo-q5",
  language: "auto",
  second_language: params.get("second") === "1" ? { trigger: presets[1].shortcut, language: "en" } : null,
  cleanup: "full",
  llm: { kind: "builtin", model: "qwen3-4b" },
  styles: { personal: "casual", work: "formal", email: "formal", code: "verbatim", other: "casual" },
  app_categories: { "com.linear": "work" },
  insert: "paste",
  restore_clipboard: true,
  overlay: "top",
  live_text: true,
  history: params.get("history") !== "0",
  history_retention_days: 30,
  context_from_selection: true,
  learn_from_corrections: true,
  context_from_field: false,
  launch_at_login: true,
  ui_language: params.get("lang") ?? "system",
  onboarding_done: !firstRun,
  update_check: true,
  model_source: params.get("source") === "modelscope" ? "modelscope" : "huggingface",
  model_mirror_url: null,
};

export const view: SettingsView = {
  settings,
  locked: managed ? ["history_retention_days", "context_from_selection"] : [],
  organization: managed ? "Northwind Studio" : null,
  audit_forced: managed,
  get shortcut() {
    return viewOf(settings.trigger);
  },
  get second_shortcut() {
    return settings.second_language && viewOf(settings.second_language.trigger);
  },
};

/** What each platform asks for (`?platform=windows|linux`, `&session=x11`). */
function permissionsFor(p: typeof PLATFORM): AppInfo["permissions"] {
  if (p === "windows") return { microphone: firstRun ? "undetermined" : "granted" };
  if (p === "linux") {
    if (params.get("session") === "x11") return {};
    return firstRun
      ? { global_shortcut: "undetermined", input_emulation: "undetermined" }
      : { global_shortcut: "granted", input_emulation: params.get("needs") === "1" ? "undetermined" : "granted" };
  }
  return firstRun
    ? { microphone: "undetermined", accessibility: "denied", input_monitoring: "denied" }
    : {
        microphone: "granted",
        accessibility: params.get("needs") === "1" ? "denied" : "granted",
        input_monitoring: "granted",
      };
}

export const info: AppInfo = {
  version: "0.1.0",
  organization: view.organization,
  policy_active: managed || params.get("policy") === "invalid" || params.get("policy") === "values",
  // Preview: ?policy=invalid as if /etc/sayglyph/policy.json were refused.
  policy_error:
    params.get("policy") === "invalid"
      ? {
          source: "/etc/sayglyph/policy.json",
          kind: "untrusted",
          reason: "/etc/sayglyph/policy.json must belong to root and must not be writable by group or others (chown root:root, chmod 644 or 755)",
        }
      : null,
  // Preview: ?store=unavailable as if no Secret Service were running.
  store_error:
    params.get("store") === "unavailable"
      ? "no Secret Service is running, so the database key has no safe place. Start GNOME Keyring, KWallet or KeePassXC (with its Secret Service switched on), then restart Sayglyph"
      : null,
  // Preview: ?policy=values as if one value had the wrong type.
  policy_invalid_values:
    params.get("policy") === "values"
      ? [
          {
            key: "HistoryEnabled",
            source: "/etc/sayglyph/policy.json",
            reason: "expected a boolean, found a string",
            fallback: "restrictive",
            applied: "history off (locked)",
          },
        ]
      : [],
  data_folder: "~/Library/Application Support/Sayglyph",
  permissions: permissionsFor(PLATFORM),
  platform: PLATFORM,
  session: PLATFORM === "linux" ? (params.get("session") === "x11" ? "x11" : "wayland") : "native",
  phase: { phase: "idle" },
};

// ------------------------------------------------------------------ models

const WHISPER_REV = "5359861c739e955e79d9a303bcbc70fb988958b1";
const WHISPER_MS = { repo: "viggocx/whisper.cpp", revision: "4793de03c4717891b57b933711203498b13f5110" };
type Defaulted = "allowed" | "downloading" | "active" | "installed" | "engine" | "languages" | "parts" | "available" | "language_ok" | "stand_in" | "modelscope" | "on_source";
const model = (m: Omit<ModelView, Defaulted> & Partial<ModelView>): ModelView => ({
  allowed: true,
  downloading: false,
  active: false,
  installed: false,
  engine: m.kind === "speech" ? "whisper" : m.kind === "language" ? "llama_cpp" : "silero_vad",
  languages: [],
  parts: [],
  available: true,
  language_ok: true,
  stand_in: null,
  modelscope: m.repo === "ggerganov/whisper.cpp" ? WHISPER_MS : null,
  on_source: true,
  ...m,
});

/** Builds without a GPU recommend Parakeet when the download source has it. */
const PARAKEET_FIRST = IS_PC && params.get("source") !== "modelscope";

export const models: ModelView[] = [
  model({
    id: "whisper-large-v3-turbo-q5",
    kind: "speech",
    name: "Whisper Large v3 Turbo (Q5)",
    description: "Best balance of accuracy and speed; 99 languages.",
    file: "ggml-large-v3-turbo-q5_0.bin",
    repo: "ggerganov/whisper.cpp",
    revision: WHISPER_REV,
    size: 574_041_195,
    sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
    license: "MIT",
    recommended: !PARAKEET_FIRST,
    installed: !firstRun,
    active: !firstRun,
  }),
  model({
    id: "whisper-large-v3-turbo",
    kind: "speech",
    name: "Whisper Large v3 Turbo",
    description: "Full precision; slightly more accurate, three times the size.",
    file: "ggml-large-v3-turbo.bin",
    repo: "ggerganov/whisper.cpp",
    revision: WHISPER_REV,
    size: 1_624_555_275,
    sha256: "1fc70f774d38eb169993ac391eea357ef47c88757ef72ee5943879b7e8e2bc69",
    license: "MIT",
    recommended: false,
    allowed: !managed,
  }),
  model({
    id: "whisper-small",
    kind: "speech",
    name: "Whisper Small",
    description: "Faster on older Macs; less accurate with names and accents.",
    file: "ggml-small.bin",
    repo: "ggerganov/whisper.cpp",
    revision: WHISPER_REV,
    size: 487_601_967,
    sha256: "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
    license: "MIT",
    recommended: false,
  }),
  model({
    id: "whisper-base",
    kind: "speech",
    name: "Whisper Base",
    description: "Smallest; for tests and very old hardware.",
    file: "ggml-base.bin",
    repo: "ggerganov/whisper.cpp",
    revision: WHISPER_REV,
    size: 147_951_465,
    sha256: "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe",
    license: "MIT",
    recommended: false,
    installed: !firstRun,
  }),
  model({
    id: "parakeet-tdt-0.6b-v3-int8",
    kind: "speech",
    engine: "parakeet",
    name: "Parakeet TDT 0.6B v3 (int8)",
    description: "Fastest without a graphics card; 25 European languages. Other languages use a Whisper model.",
    file: "parakeet-tdt-0.6b-v3-int8",
    repo: "csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8",
    revision: "ed5d745623472f97cfc2e6c2916ee248798fc5a8",
    on_source: params.get("source") !== "modelscope",
    size: 670_576_784,
    sha256: "bb1d06a895b197cd69f0790ddb458a43c48200639d9ff72d39cde203058df1c8",
    license: "CC-BY-4.0",
    recommended: PARAKEET_FIRST,
    languages: ["bg", "cs", "da", "de", "el", "en", "es", "et", "fi", "fr", "hr", "hu", "it", "lt", "lv", "mt", "nl", "pl", "pt", "ro", "ru", "sk", "sl", "sv", "uk"],
    parts: [
      { file: "encoder.int8.onnx", size: 652_282_294, sha256: "1afbe69c1ffdabee94755f42e4daf1d93549131a3da11356bda84fcef0f2c479" },
      { file: "decoder.int8.onnx", size: 11_845_274, sha256: "0222a86147299d4dee90edf95b6d13827edb42ad8b7c9cf0b2582f030937c0b5" },
      { file: "joiner.int8.onnx", size: 6_355_277, sha256: "cbd02f3696e9944970111fb439d9c3fd365a80374565f13f2b9c7007d253fc98" },
      { file: "tokens.txt", size: 93_939, sha256: "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d" },
    ],
    stand_in: "Whisper Large v3 Turbo (Q5)",
  }),
  model({
    id: "qwen2.5-1.5b",
    kind: "language",
    name: "Qwen2.5 1.5B Instruct (Q4_K_M)",
    description: "Fast clean-up for older Macs; weaker with self-corrections.",
    file: "qwen2.5-1.5b-instruct-q4_k_m.gguf",
    repo: "Qwen/Qwen2.5-1.5B-Instruct-GGUF",
    revision: "91cad51170dc346986eccefdc2dd33a9da36ead9",
    modelscope: { repo: "Qwen/Qwen2.5-1.5B-Instruct-GGUF", revision: "e8b19c78f775ccbcf6df15ceace6bb5276f09765" },
    size: 1_117_320_736,
    sha256: "6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e",
    license: "Apache-2.0",
    recommended: false,
  }),
  model({
    id: "qwen3-4b",
    kind: "language",
    name: "Qwen3 4B (Q4_K_M)",
    description: "Reliable clean-up, self-corrections and command mode (recommended).",
    file: "Qwen3-4B-Q4_K_M.gguf",
    repo: "Qwen/Qwen3-4B-GGUF",
    revision: "bc640142c66e1fdd12af0bd68f40445458f3869b",
    modelscope: { repo: "Qwen/Qwen3-4B-GGUF", revision: "8cca206c792af04f8d452368bd30b43ec18007f1" },
    size: 2_497_280_256,
    sha256: "7485fe6f11af29433bc51cab58009521f205840f5b4ae3a32fa7f92e8534fdf5",
    license: "Apache-2.0",
    recommended: true,
    installed: !firstRun,
    active: !firstRun,
  }),
  model({
    id: "silero-vad-v5",
    kind: "vad",
    name: "Silero VAD v5.1.2",
    description: "Detects speech so silence is not transcribed.",
    file: "ggml-silero-v5.1.2.bin",
    repo: "ggml-org/whisper-vad",
    revision: "9ffd54a1e1ee413ddf265af9913beaf518d1639b",
    modelscope: { repo: "ggml-org/whisper-vad", revision: "5b021bba178e741a98e4cfed06476d13117adcfb" },
    size: 885_098,
    sha256: "29940d98d42b91fbd05ce489f3ecf7c72f0a42f027e4875919a28fb4c04ea2cf",
    license: "MIT",
    recommended: true,
    installed: !firstRun,
    active: !firstRun,
  }),
];

// ------------------------------------------------------------------ apps

export const apps: RunningApp[] = [
  { bundle_id: "com.apple.mail", name: "Mail", category: "email", overridden: false },
  { bundle_id: "com.tinyspeck.slackmacgap", name: "Slack", category: "work", overridden: false },
  { bundle_id: "com.linear", name: "Linear", category: "work", overridden: true },
  { bundle_id: "com.apple.MobileSMS", name: "Messages", category: "personal", overridden: false },
  { bundle_id: "com.microsoft.VSCode", name: "Visual Studio Code", category: "code", overridden: false },
  { bundle_id: "com.apple.Notes", name: "Notes", category: "personal", overridden: false },
  { bundle_id: "notion.id", name: "Notion", category: "work", overridden: false },
  { bundle_id: "com.apple.Terminal", name: "Terminal", category: "code", overridden: false },
  { bundle_id: "com.apple.Safari", name: "Safari", category: "other", overridden: false },
];

export const devices = ["MacBook Pro Microphone", "AirPods Pro", "Shure MV7+"];

export const languages = [
  ["en", "English"],
  ["de", "German"],
  ["fr", "French"],
  ["es", "Spanish"],
  ["it", "Italian"],
  ["nl", "Dutch"],
  ["pl", "Polish"],
  ["pt", "Portuguese"],
  ["sv", "Swedish"],
  ["tr", "Turkish"],
  ["uk", "Ukrainian"],
  ["ja", "Japanese"],
  ["zh", "Chinese"],
].map(([code, name]) => ({ code, name }));

// ------------------------------------------------------------------ history

interface Sample {
  app: string;
  bundle: string;
  category: Category;
  style: Style;
  language: string;
  raw: string;
  final: string;
  mode?: "command";
}

const SAMPLES: Sample[] = [
  {
    app: "Mail",
    bundle: "com.apple.mail",
    category: "email",
    style: "formal",
    language: "de",
    raw: "hallo frau lindqvist ähm vielen dank für die unterlagen ich schaue sie mir bis donnerstag an nein bis freitag und melde mich dann viele grüße",
    final: "Hallo Frau Lindqvist,\n\nvielen Dank für die Unterlagen. Ich schaue sie mir bis Freitag an und melde mich dann.\n\nViele Grüße",
  },
  {
    app: "Slack",
    bundle: "com.tinyspeck.slackmacgap",
    category: "work",
    style: "formal",
    language: "en",
    raw: "so um the build is green again I think the flaky test was the time zone thing can someone double check on the arm runner",
    final: "The build is green again. I think the flaky test was the time zone issue. Can someone double-check on the ARM runner?",
  },
  {
    app: "Messages",
    bundle: "com.apple.MobileSMS",
    category: "personal",
    style: "casual",
    language: "de",
    raw: "bin in zehn minuten da äh bring bitte noch brot mit danke",
    final: "Bin in zehn Minuten da, bring bitte noch Brot mit. Danke!",
  },
  {
    app: "Visual Studio Code",
    bundle: "com.microsoft.VSCode",
    category: "code",
    style: "verbatim",
    language: "en",
    raw: "todo handle the case where the model file exists but the hash does not match",
    final: "TODO: handle the case where the model file exists but the hash does not match",
  },
  {
    app: "Linear",
    bundle: "com.linear",
    category: "work",
    style: "formal",
    language: "en",
    raw: "when the overlay is set to top it covers the menu bar on external displays uh repro steps connect a second screen set overlay to top hold fn",
    final: "When the overlay is set to top, it covers the menu bar on external displays.\n\nSteps to reproduce: connect a second screen, set the overlay to top, hold Fn.",
  },
  {
    app: "Notes",
    bundle: "com.apple.Notes",
    category: "personal",
    style: "casual",
    language: "de",
    raw: "einkaufsliste hafermilch tomaten basilikum und äh parmesan",
    final: "Einkaufsliste: Hafermilch, Tomaten, Basilikum und Parmesan",
  },
  {
    app: "Mail",
    bundle: "com.apple.mail",
    category: "email",
    style: "formal",
    language: "en",
    raw: "hi jonas thanks for the quick turnaround the q3 forecast looks good to me let's go with option b best",
    final: "Hi Jonas,\n\nThanks for the quick turnaround. The Q3 forecast looks good to me – let's go with option B.\n\nBest",
  },
  {
    app: "Slack",
    bundle: "com.tinyspeck.slackmacgap",
    category: "work",
    style: "formal",
    language: "de",
    raw: "kurze info ich bin heute ab drei im kundentermin und danach wieder erreichbar",
    final: "Kurze Info: Ich bin heute ab 15 Uhr im Kundentermin und danach wieder erreichbar.",
  },
  {
    app: "Notion",
    bundle: "notion.id",
    category: "work",
    style: "formal",
    language: "en",
    raw: "make this shorter and more direct",
    final: "We ship the beta on Monday. Feedback goes to the #beta channel.",
    mode: "command",
  },
  {
    app: "Safari",
    bundle: "com.apple.Safari",
    category: "other",
    style: "casual",
    language: "en",
    raw: "best hiking trails near lake constance with kids",
    final: "Best hiking trails near Lake Constance with kids",
  },
  {
    app: "Terminal",
    bundle: "com.apple.Terminal",
    category: "code",
    style: "verbatim",
    language: "en",
    raw: "git log dash dash oneline dash twenty",
    final: "git log --oneline -20",
  },
  {
    app: "Messages",
    bundle: "com.apple.MobileSMS",
    category: "personal",
    style: "casual",
    language: "en",
    raw: "happy birthday mira hope you have an amazing day see you saturday",
    final: "Happy birthday, Mira! Hope you have an amazing day – see you Saturday.",
  },
];

const words = (s: string) => s.split(/\s+/).filter(Boolean).length;
const now = new Date();

export const history: HistoryEntry[] = (() => {
  const r = rng(7);
  const out: HistoryEntry[] = [];
  let t = now.getTime() - 9 * 60_000;
  for (let i = 0; i < 46; i++) {
    const s = SAMPLES[i % SAMPLES.length];
    const audio = 2500 + Math.round(r() * 14000);
    out.push({
      id: 900 - i,
      created_at: new Date(t).toISOString(),
      mode: s.mode ?? "dictate",
      app_bundle: s.bundle,
      app_name: s.app,
      category: s.category,
      style: s.style,
      language: s.language,
      raw_text: s.raw,
      final_text: s.final,
      audio_ms: audio,
      stt_ms: 280 + Math.round(r() * 520),
      llm_ms: s.style === "verbatim" ? 0 : 190 + Math.round(r() * 640),
      words: words(s.final),
      inserted: true,
    });
    t -= (12 + r() * 170) * 60_000;
  }
  return out;
})();

// ------------------------------------------------------------------ dictionary, snippets

const ago = (days: number) => new Date(now.getTime() - days * 86_400_000).toISOString();

export const dictionary: DictionaryEntry[] = [
  { id: 1, term: "Sayglyph", heard_as: "say glyph", created_at: ago(40) },
  { id: 2, term: "Lindqvist", heard_as: "Lindquist", created_at: ago(33) },
  { id: 3, term: "whisper.cpp", heard_as: "whisper cpp", created_at: ago(30) },
  { id: 4, term: "Kubernetes", heard_as: null, created_at: ago(21) },
  { id: 5, term: "Q3-Forecast", heard_as: "Q3 forecast", created_at: ago(14) },
  { id: 6, term: "Tauri", heard_as: "Tori", created_at: ago(9) },
  { id: 7, term: "Northwind", heard_as: null, created_at: ago(5) },
  { id: 8, term: "OAuth", heard_as: "oh auth", created_at: ago(2) },
];

export const suggestions: DictionarySuggestion[] =
  params.get("suggestions") === "0"
    ? []
    : [
        { id: 101, term: "Priya", heard_as: "Pria", created_at: ago(0) },
        { id: 102, term: "GitHub", heard_as: "get hub", created_at: ago(1) },
      ];

export const snippets: SnippetEntry[] = [
  { id: 1, trigger: "my address", expansion: "Alex Example\nMusterstraße 12\n10115 Berlin", created_at: ago(38), uses: 23 },
  { id: 2, trigger: "calendar link", expansion: "You can book a slot here: https://cal.example.org/alex", created_at: ago(31), uses: 41 },
  { id: 3, trigger: "sign off", expansion: "Best regards,\nAlex", created_at: ago(28), uses: 96 },
  { id: 4, trigger: "standup", expansion: "Yesterday:\n- \nToday:\n- \nBlockers:\n- none", created_at: ago(12), uses: 17 },
  { id: 5, trigger: "gruß formell", expansion: "Mit freundlichen Grüßen\nAlex Example", created_at: ago(6), uses: 8 },
];

// ------------------------------------------------------------------ stats

export const stats: Stats = (() => {
  const r = rng(42);
  const days: DayCount[] = [];
  const start = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 89);
  for (let i = 0; i < 90; i++) {
    const d = new Date(start.getFullYear(), start.getMonth(), start.getDate() + i);
    const weekend = d.getDay() === 0 || d.getDay() === 6;
    const ramp = 0.55 + 0.45 * (i / 89);
    let w = weekend ? (r() < 0.55 ? 0 : Math.round(r() * 420)) : Math.round((700 + r() * 1500) * ramp);
    if (!weekend && r() < 0.06) w = 0; // a day off
    if (i === 89) w = 1248;
    days.push({ day: dayKey(d), words: w, dictations: w ? Math.max(1, Math.round(w / (28 + r() * 30))) : 0 });
  }
  const week = days.slice(-7).reduce((a, d) => a + d.words, 0);
  const total = 186_420;
  return {
    total_words: total,
    total_dictations: 6_212,
    words_today: 1248,
    words_week: week,
    wpm: 148,
    minutes_saved: 2_870,
    current_streak: 12,
    longest_streak: 31,
    median_latency_ms: 640,
    days,
    apps: [
      { name: "Slack", words: 52_340 },
      { name: "Mail", words: 41_870 },
      { name: "Linear", words: 22_105 },
      { name: "Notion", words: 19_660 },
      { name: "Visual Studio Code", words: 14_920 },
      { name: "Messages", words: 11_380 },
    ],
    categories: [
      { name: "work", words: 94_105 },
      { name: "email", words: 41_870 },
      { name: "personal", words: 27_300 },
      { name: "code", words: 15_210 },
      { name: "other", words: 7_935 },
    ],
  };
})();

// ------------------------------------------------------------------ audit

export const audit = (() => {
  const e = (minAgo: number, event: string, extra: Record<string, unknown> = {}) => ({
    ts: new Date(now.getTime() - minAgo * 60_000).toISOString(),
    event,
    version: "0.1.0",
    ...extra,
  });
  return [
    e(4320, "app_start"),
    e(4318, "policy_applied", { organization: "Northwind Studio", locked: 2 }),
    e(4300, "model_download", { id: "silero-vad-v5", sha256_ok: true }),
    e(1440, "settings_saved", { keys: ["styles.work"] }),
    e(600, "history_export", { entries: 46 }),
    e(240, "dictation", { mode: "dictate", app: "com.apple.mail", words: 24, stt_ms: 512, llm_ms: 388 }),
    e(120, "dictation", { mode: "command", app: "notion.id", words: 11, stt_ms: 344, llm_ms: 702 }),
    e(9, "dictation", { mode: "dictate", app: "com.apple.mail", words: 22, stt_ms: 455, llm_ms: 310 }),
  ];
})();
