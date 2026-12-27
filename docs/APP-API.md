# App API: Tauri commands and events

Contract between the desktop app backend (`app/src-tauri`, Rust) and the UI
(`app/src`, Svelte). Every command is invoked with `invoke(name, args)` from
`@tauri-apps/api/core`; argument names are camelCase in JS. Errors reject with
a plain string. Types are in `app/src/lib/types.ts`.

## Commands

| Command | Args | Returns |
|---|---|---|
| `app_info` | – | `AppInfo` |
| `get_settings` | – | `SettingsView` |
| `save_settings` | `settings: Settings` | `SettingsView` (rejects on invalid values; locked keys keep the policy value) |
| `shortcut_presets` | – | `ShortcutView[]` (suggested shortcuts) |
| `shortcuts_overlap` | `first`, `second: Shortcut` | `boolean` – pressing one could also be, or pass through, the other |
| `record_shortcut` | – | `ShortcutView \| null` – waits up to 10 s for a key combination; null after Esc or timeout. Saves nothing; a view with `conflict` cannot be saved |
| `cancel_record_shortcut` | – | `null` – ends a running `record_shortcut`, which then returns null (the Cancel button: a key press would be recorded) |
| `list_models` | – | `ModelView[]` |
| `download_model` | `id` | `null` (progress via events) |
| `cancel_download` | `id` | `null` |
| `remove_model` | `id` | `null` |
| `list_input_devices` | – | `string[]` (first = system default) |
| `list_languages` | – | `{code, name}[]` |
| `list_running_apps` | – | `RunningApp[]` (regular apps with bundle id, name, category) |
| `get_history` | `search?: string, limit: number, offset: number` | `{entries: HistoryEntry[], total: number, matches: number}` (`total`: all entries; `matches`: those the search finds, for paging) |
| `delete_history` | `id` | `null` |
| `clear_history` | – | `number` (deleted) |
| `export_history` | `path` | `number` (entries written as JSON) |
| `get_dictionary` | – | `DictionaryEntry[]` |
| `add_dictionary` | `term, heardAs?` | `number` (id) |
| `delete_dictionary` | `id` | `null` |
| `get_dictionary_suggestions` | – | `DictionarySuggestion[]` (learning dictionary, pending, newest first) |
| `accept_dictionary_suggestion` | `id` | `number` (id of the new dictionary entry) |
| `dismiss_dictionary_suggestion` | `id` | `null` (not proposed again) |
| `import_dictionary` | `path` | `number` |
| `export_dictionary` | `path` | `number` |
| `get_snippets` | – | `SnippetEntry[]` |
| `save_snippet` | `trigger, expansion` | `number` (id; same cue replaces) |
| `delete_snippet` | `id` | `null` |
| `import_snippets` | `path` | `number` |
| `export_snippets` | `path` | `number` |
| `get_stats` | – | `Stats` |
| `toggle_dictation` | `mode: "dictate" \| "command"` | `null` (hands-free start, or stop if running) |
| `cancel_dictation` | – | `null` |
| `paste_last` | – | `null` |
| `insert_raw` | – | `null` (inserts the last dictation's raw transcript, with dictionary spellings but no clean-up, replacing the selection; notice `raw_inserted`) |
| `copy_text` | `text` | `null` (clipboard, marked transient) |
| `clean_text` | `text, style` | `{text, usedModel, llmMs}` (playground) |
| `transcribe_file` | `path` | `{text, raw, language}` |
| `open_permission` | `kind: "microphone" \| "accessibility" \| "input_monitoring"` | `null` (asks macOS or opens the pane) |
| `get_audit` | `limit` | `object[]` (newest last) |
| `open_data_folder` | – | `null` |
| `reset_all` | – | `null` (deletes store, key, settings; app restarts state) |
| `show_main` | – | `null` |

File paths for import/export come from `@tauri-apps/plugin-dialog` (`open` / `save`).

## Events (`listen(name, cb)` from `@tauri-apps/api/event`)

| Event | Payload |
|---|---|
| `phase` | `Phase` |
| `level` | `{level: number /*0–1*/, seconds: number}` (every 50 ms while recording) |
| `partial` | `string`: live text, the last words recognised so far while recording (overlay window only; display only, never announced) |
| `done` | `Done` |
| `notice` | `{level: "info" \| "warning" \| "error", message: string}` |
| `model-progress` | `{id, done, total}` (bytes) |
| `model-done` | `{id, ok: boolean, error?: string}` |
| `settings-changed` | `SettingsView` |
| `overlay-geometry` | `{kind: "notch" \| "top" \| "bottom", notch_w, notch_h}` (points; overlay window only) |
| `navigate` | `string` (screen id from the tray menu: `home`, `history`, `settings`, …) |

## Windows

- `main` – the app (`index.html`), 1180×780, hidden instead of closed.
- `overlay` – the recording indicator (`overlay.html`), a fixed 560×120 pt,
  transparent, click-through window that is never focused. It sits at the
  status-bar level (above the menu bar) on every Space and over full-screen
  apps. Shown while recording or processing and for the result, at the notch
  of the screen under the pointer (top centre below the menu bar without a
  notch), or at the bottom. Rust sends it `overlay-geometry`
  (`{kind: "notch" | "top" | "bottom", notch_w, notch_h}`) and the settings
  view before each show.
