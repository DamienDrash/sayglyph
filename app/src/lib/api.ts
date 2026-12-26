// Typed wrappers around the Tauri commands (docs/APP-API.md). Argument names
// are camelCase in JS; Tauri maps them to the snake_case Rust parameters.

import { invoke } from "@tauri-apps/api/core";
import type {
  AppInfo,
  DictionaryEntry,
  DictionarySuggestion,
  HistoryEntry,
  Mode,
  ModelView,
  PermissionKind,
  RunningApp,
  Settings,
  Shortcut,
  SettingsView,
  ShortcutView,
  SnippetEntry,
  Stats,
  Style,
  UpdateView,
} from "./types";

export type { PermissionKind } from "./types";

export interface Language {
  code: string;
  name: string;
}

export interface CleanResult {
  text: string;
  usedModel: string;
  llmMs: number;
}

/** One line of the local audit log (never any dictated text). */
export type AuditLine = Record<string, unknown> & { ts?: string; event?: string };

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  getSettings: () => invoke<SettingsView>("get_settings"),
  saveSettings: (settings: Settings) => invoke<SettingsView>("save_settings", { settings }),
  shortcutPresets: () => invoke<ShortcutView[]>("shortcut_presets"),
  /** Whether pressing one shortcut could also be, or pass through, the other. */
  shortcutsOverlap: (first: Shortcut, second: Shortcut) => invoke<boolean>("shortcuts_overlap", { first, second }),
  /** Waits up to 10 s for a key combination; null after Esc or timeout. Saves nothing. */
  recordShortcut: () => invoke<ShortcutView | null>("record_shortcut"),
  /** Ends a running `recordShortcut`, which then returns null. */
  cancelRecordShortcut: () => invoke<null>("cancel_record_shortcut"),

  listModels: () => invoke<ModelView[]>("list_models"),
  downloadModel: (id: string) => invoke<null>("download_model", { id }),
  cancelDownload: (id: string) => invoke<null>("cancel_download", { id }),
  removeModel: (id: string) => invoke<null>("remove_model", { id }),

  listInputDevices: () => invoke<string[]>("list_input_devices"),
  listLanguages: () => invoke<Language[]>("list_languages"),
  listRunningApps: () => invoke<RunningApp[]>("list_running_apps"),

  getHistory: (search: string | null, limit: number, offset: number) =>
    invoke<{ entries: HistoryEntry[]; total: number; matches: number }>("get_history", { search: search || null, limit, offset }),
  deleteHistory: (id: number) => invoke<null>("delete_history", { id }),
  clearHistory: () => invoke<number>("clear_history"),
  exportHistory: (path: string) => invoke<number>("export_history", { path }),

  getDictionary: () => invoke<DictionaryEntry[]>("get_dictionary"),
  addDictionary: (term: string, heardAs: string | null) => invoke<number>("add_dictionary", { term, heardAs: heardAs || null }),
  deleteDictionary: (id: number) => invoke<null>("delete_dictionary", { id }),
  getDictionarySuggestions: () => invoke<DictionarySuggestion[]>("get_dictionary_suggestions"),
  acceptDictionarySuggestion: (id: number) => invoke<number>("accept_dictionary_suggestion", { id }),
  dismissDictionarySuggestion: (id: number) => invoke<null>("dismiss_dictionary_suggestion", { id }),
  importDictionary: (path: string) => invoke<number>("import_dictionary", { path }),
  exportDictionary: (path: string) => invoke<number>("export_dictionary", { path }),

  getSnippets: () => invoke<SnippetEntry[]>("get_snippets"),
  saveSnippet: (trigger: string, expansion: string) => invoke<number>("save_snippet", { trigger, expansion }),
  deleteSnippet: (id: number) => invoke<null>("delete_snippet", { id }),
  importSnippets: (path: string) => invoke<number>("import_snippets", { path }),
  exportSnippets: (path: string) => invoke<number>("export_snippets", { path }),

  getStats: () => invoke<Stats>("get_stats"),
  toggleDictation: (mode: Mode) => invoke<null>("toggle_dictation", { mode }),
  cancelDictation: () => invoke<null>("cancel_dictation"),
  pasteLast: () => invoke<null>("paste_last"),
  insertRaw: () => invoke<null>("insert_raw"),
  copyText: (text: string) => invoke<null>("copy_text", { text }),
  cleanText: (text: string, style: Style) => invoke<CleanResult>("clean_text", { text, style }),
  openPermission: (kind: PermissionKind) => invoke<null>("open_permission", { kind }),
  getAudit: (limit: number) => invoke<AuditLine[]>("get_audit", { limit }),
  openDataFolder: () => invoke<null>("open_data_folder"),
  resetAll: () => invoke<null>("reset_all"),
  showMain: () => invoke<null>("show_main"),

  updateStatus: () => invoke<UpdateView>("update_status"),
  /** Looks for a newer signed release now; resolves with the new state. */
  checkUpdate: () => invoke<UpdateView>("check_update"),
  /** Downloads, verifies and installs the update found by the last check, then restarts. */
  installUpdate: () => invoke<null>("install_update"),
};
