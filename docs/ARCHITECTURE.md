# Architecture

```text
crates/core    sayglyph-core: engine, audio, recognition, clean-up pipeline, insertion,
               key listener, encrypted store, policy, models, audit log
crates/llm     sayglyph-llm: model host process (llama.cpp), JSON lines on stdio
crates/cli     sayglyph: command line and MCP server
app/           Sayglyph.app: Tauri 2 shell (app/src-tauri) and Svelte 5 UI (app/src)
```

## Processes

| Process | Contains | Why separate |
|---|---|---|
| `Sayglyph` (app) | Tauri shell, webview UI, engine thread, whisper.cpp | one process for everything the user interacts with |
| `sayglyph-llm` | llama.cpp with the clean-up model | whisper.cpp and llama.cpp each bundle their own copy of ggml; linking both into one binary clashes. A separate process also isolates the model parser and can be unloaded after 15 minutes idle to free about 3 GB |
| `sayglyph-cli` / `sayglyph` | the same core library | command line, scripting, `listen` without the app, MCP server |

## One dictation

```text
shortcut down ──► hotkey.rs (CGEventTap; holds back only the shortcut's own key) ──► engine: Recording
              audio.rs: cpal stream → mono → 16 kHz, level events → overlay
              live.rs: about once a second a quick Whisper pass over the last 10 s
                       on its own thread → last words in the overlay (display only)
Fn up   ──► engine: Processing
              stt.rs: Silero VAD + Whisper (Metal), vocabulary from the dictionary as prompt,
                      or Parakeet on the processor (speech.rs: language rule, Whisper standby)
              pipeline.rs: hallucination filter → fillers → dictionary → snippets
                           → local model (style per app category, few-shot prompt)
                           → faithfulness and language guards (fallback: rules only)
                           → spoken commands ("new line")
              context.rs: secure field / locked screen? → copy only
              insert.rs:  save pasteboard → write text (transient) → ⌘V → restore
              store.rs:   history, stats, latency (encrypted)
              audit.rs:   metadata line
          ──► Done event → overlay and UI
```

Typical timings on an M-series Mac with the default models: recognition 0.8–1.9 s for 5–10 s of speech, clean-up 0.9–1.4 s.

The flow shows macOS. Windows and Linux have their own key listener, context and insertion modules (`hotkey_win.rs`, `context_win.rs`, `insert_win.rs`, and the `_linux` counterparts) behind the same engine; what differs per system is in [PLATFORMS.md](PLATFORMS.md). Security boundaries and how they are defended: [THREAT-MODEL.md](THREAT-MODEL.md), [SECURITY-ASSURANCE.md](SECURITY-ASSURANCE.md).

## Engine

`engine::spawn` starts one worker thread that owns the recorder, the transcriber and the model host client; all input arrives as `Command`s on a channel (key events, toggle, stop, cancel, paste last, reload, shutdown), all output leaves as `Event`s through a callback (phase, level, done, notice). The app forwards events to the webview; the CLI prints them. `Handle::shutdown` stops the worker and frees Metal resources before the process exits.

## Settings and policy

`Settings` (JSON, owner-only, atomic writes) is overlaid with `Policy` (managed preferences of `dev.sayglyph.app`). The result, `Effective`, carries the list of locked keys; the UI disables those controls and `update_settings` keeps their values.

## Desktop app

- **Windows:** the main window (hidden on close; activation policy switches between menu bar only and regular app) and the recording indicator (`overlay`: fixed size, transparent, borderless, above the menu bar at the status-bar level, on all Spaces and over full-screen apps, not focusable, ignores the mouse). `app/src-tauri/src/notch.rs` places it at the notch of the screen under the pointer (`NSScreen.safeAreaInsets`, `auxiliaryTopLeftArea`/`auxiliaryTopRightArea`) and announces results to VoiceOver.
- **IPC:** commands and events are listed in [APP-API.md](APP-API.md). Commands that touch the disk, the store, the keychain, audio devices or other processes run off the main thread (`#[tauri::command(async)]`); debug builds log when the main thread is blocked for more than 100 ms (`app/src-tauri/src/watchdog.rs`). `app/src-tauri/build.rs` generates one permission per command; the `main` capability allows exactly the listed commands, the `overlay` capability only event listening.
- **UI:** Svelte 5 with runes, no UI framework; design tokens shared with 404ME (see [DESIGN.md](DESIGN.md)); every string in `app/src/locales/{en,de}.json`; a mock backend (`npm run preview:mock`) for screenshots and UI tests.

## Tests

| Level | What | Command |
|---|---|---|
| Unit | text rules, prompt, policy, settings, store, models, MCP protocol | `cargo test --workspace` |
| Live end-to-end | synthetic Fn press → speech (macOS `say`) → recognition → clean-up → insertion into TextEdit → clipboard restored → hands-free → stats and history | `scripts/e2e-live.sh` |
| UI | type check, locale completeness, build | `cd app && npm run check && npm run build` |
| Contract | command line, `--json`, MCP tools, policy keys, settings, schema, upgrades from 0.2 ([STABILITY.md](STABILITY.md)) | `cargo test --workspace` (snapshots in `crates/*/tests/snapshots/`) |
| Soak | thousands of dictations through the engine (replayed speech, live text, recognition, clean-up, insertion into a file); fails when memory, threads, descriptors or child processes grow | `scripts/soak.sh --minutes 120`; 10 min weekly in CI ([`soak.yml`](../.github/workflows/soak.yml)) |
| Fuzz | policy parsers, settings, shortcuts, model-host protocol, text pipeline | `cargo +nightly fuzz run <target>` in `fuzz/`; weekly in CI |
| Coverage | line coverage of the Rust tests on Linux | [`coverage.yml`](../.github/workflows/coverage.yml), shown in the run summary |
