// Types shared with the Rust backend (docs/APP-API.md). Keep in sync with
// crates/core (serde names) and app/src-tauri/src/commands.rs.

export type Modifier =
  | "fn"
  | "left_control"
  | "right_control"
  | "left_option"
  | "right_option"
  | "left_shift"
  | "right_shift"
  | "left_command"
  | "right_command";

/** The dictation shortcut: modifiers alone (hold to talk) or modifiers + one key (macOS key code). */
export interface Shortcut {
  modifiers: Modifier[];
  key: number | null;
}

/** Why a shortcut cannot be used (crates/core/src/shortcut.rs `Conflict`). */
export type Conflict =
  | { kind: "needs_modifier" | "too_many_keys" | "app_shortcut" | "typing_key" }
  | { kind: "reserved_key" | "system"; detail: string };

export interface ShortcutView {
  shortcut: Shortcut;
  spec: string; // "ctrl+shift+space"
  caps: string[]; // key caps, e.g. ["⌃", "⇧", "space"]; "right ⌥" for one side
  command_caps: string[]; // caps plus the command-mode modifier
  space_hands_free: boolean;
  uses_fn: boolean;
  swallows_key: boolean;
  can_swallow: boolean;
  conflict: Conflict | null;
}
export type Style = "formal" | "casual" | "very_casual" | "excited" | "verbatim";
export type Category = "personal" | "work" | "email" | "code" | "other";
export type CleanupLevel = "none" | "light" | "full";
export type InsertMethod = "paste" | "type";
/** "top" is at the notch (top centre below the menu bar without one). */
export type OverlayPosition = "bottom" | "top" | "hidden";
export type LlmProvider =
  | { kind: "builtin"; model: string }
  | { kind: "local_endpoint"; url: string; model: string };

export interface Settings {
  trigger: Shortcut;
  hands_free_double_tap: boolean;
  command_mode: boolean;
  min_press_ms: number;
  max_recording_secs: number;
  input_device: string | null;
  sounds: boolean;
  speech_model: string;
  language: string; // "auto" or ISO code
  /** A second shortcut that dictates in a language of its own. */
  second_language: { trigger: Shortcut; language: string } | null;
  cleanup: CleanupLevel;
  llm: LlmProvider;
  styles: Record<Category, Style>;
  app_categories: Record<string, Category>;
  insert: InsertMethod;
  restore_clipboard: boolean;
  overlay: OverlayPosition;
  live_text: boolean;
  history: boolean;
  history_retention_days: number;
  context_from_selection: boolean;
  /** Learning dictionary: propose entries after a dictated word is corrected. */
  learn_from_corrections: boolean;
  /** Names and terms near the caret as spelling hints (opt-in). */
  context_from_field: boolean;
  launch_at_login: boolean;
  ui_language: string; // "system" or a code from LOCALES (lib/i18n.svelte.ts)
  onboarding_done: boolean;
  /** Look for a signed update at most once a day. */
  update_check: boolean;
  /** Where models are downloaded from. */
  model_source: ModelSource;
  /** The https:// address of a model mirror (for "custom"). */
  model_mirror_url: string | null;
}

/** Hugging Face, ModelScope (reachable from mainland China) or an organisation's mirror. */
export type ModelSource = "huggingface" | "modelscope" | "custom";

export interface SettingsView {
  settings: Settings;
  shortcut: ShortcutView;
  second_shortcut: ShortcutView | null;
  /** Settings keys fixed by the organisation policy (MDM). */
  locked: string[];
  organization: string | null;
  audit_forced: boolean;
}

/** Where the updater stands (app/src-tauri/src/updater.rs). */
export type UpdateStatus =
  | { state: "idle" }
  | { state: "checking" }
  | { state: "up_to_date" }
  | { state: "available"; version: string; notes: string | null; date: string | null }
  | { state: "downloading"; received: number; total: number | null }
  | { state: "installing" }
  | { state: "unsupported" }
  | { state: "failed"; message: string };

export interface UpdateView {
  status: UpdateStatus;
  /** "policy": switched off by the organisation; "not_configured": a build without the release key. */
  blocked: "policy" | "not_configured" | null;
  /** The automatic daily check (after the policy). */
  auto: boolean;
  /** The automatic check is fixed by the policy. */
  locked: boolean;
  last_check: string | null;
  current: string;
}

export type PermissionKind = "microphone" | "input_monitoring" | "accessibility" | "global_shortcut" | "input_emulation";

/** Display order of permissions. */
export const PERMISSION_ORDER: readonly PermissionKind[] = [
  "microphone",
  "input_monitoring",
  "accessibility",
  "global_shortcut",
  "input_emulation",
];

export type PermissionState = "granted" | "denied" | "undetermined";

export interface PolicyError {
  /** The file or registry key. */
  source: string;
  kind: "unreadable" | "untrusted" | "malformed";
  /** Technical cause, in English. */
  reason: string;
}

export interface PolicyInvalidValue {
  /** The policy key, e.g. "HistoryEnabled". */
  key: string;
  /** The file or registry key. */
  source: string;
  /** Why, in English (never the value). */
  reason: string;
  fallback: "restrictive" | "ignored" | "entries_dropped";
  /** What applies instead, in English. */
  applied: string;
}

export interface AppInfo {
  version: string;
  organization: string | null;
  policy_active: boolean;
  /** An organisation policy is installed but cannot be used: dictation,
   * model downloads and update checks are refused until it is fixed. */
  policy_error?: PolicyError | null;
  /** Policy values that cannot be used; each got a fallback (the most
   * restrictive setting, or the user's own for cosmetic keys). */
  policy_invalid_values?: PolicyInvalidValue[];
  /** Why history, dictionary and snippets are off (no keyring for the
   * database key, for example), in English; null when they work. */
  store_error?: string | null;
  data_folder: string;
  /** Only what this platform asks for: all three on macOS, the microphone
   * on Windows, the portal consents on Wayland, none on X11. */
  permissions: Partial<Record<PermissionKind, PermissionState>>;
  /** "macos" | "windows" | "linux" (older backends: missing). */
  platform?: "macos" | "windows" | "linux";
  /** Linux display server: "x11" | "wayland" | "none"; "native" elsewhere. */
  session?: "native" | "x11" | "wayland" | "none";
  phase: Phase;
}

export type ModelKind = "speech" | "language" | "vad";

export interface ModelPart {
  file: string;
  size: number;
  sha256: string;
}

export interface ModelView {
  id: string;
  kind: ModelKind;
  engine: "whisper" | "parakeet" | "llama_cpp" | "silero_vad";
  name: string;
  description: string;
  file: string;
  repo: string;
  revision: string;
  size: number;
  sha256: string;
  license: string;
  recommended: boolean;
  /** Recognition languages (ISO 639-1) of a speech model that does not know all of them; empty: all. */
  languages: string[];
  /** The files of a model of several files (in the folder `file`); empty for one file. */
  parts: ModelPart[];
  /** A byte-identical copy on ModelScope (same SHA-256), or null. */
  modelscope: { repo: string; revision: string } | null;
  installed: boolean;
  /** false if the organisation policy does not allow it. */
  allowed: boolean;
  /** true while a download is running. */
  downloading: boolean;
  active: boolean;
  /** false if this build cannot run it (Parakeet without its engine). */
  available: boolean;
  /** false if a speech model does not recognise the dictation language. */
  language_ok: boolean;
  /** For a model with a language list: the Whisper model that recognises the other languages. */
  stand_in: string | null;
  /** The chosen download source has a copy of it. */
  on_source: boolean;
}

export interface RunningApp {
  bundle_id: string;
  name: string;
  category: Category;
  /** true if the user set the category. */
  overridden: boolean;
}

export type Mode = "dictate" | "command";

export type Phase =
  | { phase: "loading"; what: string }
  | { phase: "idle" }
  | { phase: "recording"; mode: Mode; hands_free: boolean }
  | { phase: "processing"; mode: Mode }
  | { phase: "unavailable"; message: string };

export interface Done {
  history_id: number | null;
  mode: Mode;
  text: string;
  raw: string;
  inserted: boolean;
  app: string | null;
  words: number;
  audio_ms: number;
  stt_ms: number;
  llm_ms: number;
  fallback: string | null;
}

export interface Notice {
  level: "info" | "warning" | "error";
  /** Names the case; the UI shows `notice.<code>` in the app language. */
  code?: string;
  message: string; // English fallback
  detail?: string | null; // technical cause, if any
}

export interface HistoryEntry {
  id: number;
  created_at: string; // RFC 3339
  mode: Mode;
  app_bundle: string | null;
  app_name: string | null;
  category: Category;
  style: Style;
  language: string | null;
  raw_text: string;
  final_text: string;
  audio_ms: number;
  stt_ms: number;
  llm_ms: number;
  words: number;
  inserted: boolean;
}

export interface DictionaryEntry {
  id: number;
  term: string;
  heard_as: string | null;
  created_at: string;
}

/** A dictionary entry proposed after a correction; added only when accepted. */
export interface DictionarySuggestion {
  id: number;
  term: string;
  heard_as: string;
  created_at: string;
}

export interface SnippetEntry {
  id: number;
  trigger: string;
  expansion: string;
  created_at: string;
  uses: number;
}

export interface DayCount {
  day: string; // YYYY-MM-DD
  words: number;
  dictations: number;
}

export interface Stats {
  total_words: number;
  total_dictations: number;
  words_today: number;
  words_week: number;
  wpm: number;
  minutes_saved: number;
  current_streak: number;
  longest_streak: number;
  median_latency_ms: number;
  days: DayCount[];
  apps: { name: string; words: number }[];
  categories: { name: string; words: number }[];
}
