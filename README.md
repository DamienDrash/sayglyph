<p align="center">
  <img src="assets/banner.svg" width="100%" alt="Sayglyph – hold fn, speak, release: clean text in any app. Whisper and a local language model on your Mac. Local only, 99 languages, encrypted history, MDM policy, MCP server.">
</p>

<p align="center">
  Dictation for macOS that never leaves your Mac: hold <kbd>fn</kbd>, speak, let go –<br>
  your words are transcribed, cleaned up in the tone of the app you are in, and typed where your cursor is.
</p>

<p align="center">
  <a href="https://github.com/DamienDrash/sayglyph/actions/workflows/ci.yml"><img src="https://github.com/DamienDrash/sayglyph/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/stage-alpha-yellow" alt="Stage: alpha">
  <img src="https://img.shields.io/badge/platform-macOS%2013%2B%20%C2%B7%20Apple%20silicon-0b1020" alt="Platform: macOS 13+ on Apple silicon">
  <img src="https://img.shields.io/badge/runs-100%25%20on%20device-66d9bc" alt="Runs 100 % on device">
  <img src="https://img.shields.io/badge/telemetry-none-66d9bc" alt="Telemetry: none">
  <a href="docs/MCP.md"><img src="https://img.shields.io/badge/MCP-server-7c5cff" alt="MCP server"></a>
  <a href="docs/enterprise/DEPLOYMENT.md"><img src="https://img.shields.io/badge/MDM-managed%20preferences-66d9bc" alt="MDM: managed preferences"></a>
  <img src="https://img.shields.io/badge/languages-99-66d9bc" alt="99 languages">
  <a href="REUSE.toml"><img src="https://img.shields.io/badge/REUSE-compliant-66d9bc" alt="REUSE compliant"></a>
  <img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue" alt="License: MIT OR Apache-2.0">
</p>

<p align="center">
  <a href="#installation">Installation</a> ·
  <a href="#desktop-app">Desktop app</a> ·
  <a href="#command-line">Command line</a> ·
  <a href="#with-your-ai-assistant-mcp">AI assistant</a> ·
  <a href="#for-organisations">Organisations</a> ·
  <a href="docs/USER-GUIDE.md">User guide</a> ·
  <a href="SECURITY.md">Security</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

> Status: **alpha** · version 0.1.0. Everything below works end to end on macOS and is covered by a live test that drives the bundled app into TextEdit. Signed and notarized downloads follow with the first public release.

---

## What Sayglyph does

1. **Push to talk, everywhere.** Hold <kbd>fn</kbd> in any app and speak; release and the text appears at your cursor. Double-tap or <kbd>fn</kbd>+<kbd>space</kbd> for hands-free, <kbd>esc</kbd> to cancel. Prefer another key? Pick right <kbd>⌥</kbd>, <kbd>⌘</kbd> or <kbd>⌃</kbd>, or record your own shortcut such as <kbd>⌃</kbd>+<kbd>⇧</kbd>+<kbd>space</kbd>; shortcuts macOS uses itself are refused.
2. **Recognition on your Mac.** [whisper.cpp](https://github.com/ggml-org/whisper.cpp) with Whisper large-v3-turbo on the GPU (Metal) and Silero voice activity detection – 99 languages, no network.
3. **Clean-up like you wrote it.** A local language model (Qwen3 4B through [llama.cpp](https://github.com/ggml-org/llama.cpp)) removes "um" and "äh", fixes punctuation and keeps only your correction when you change your mind mid-sentence. Guards against rewording, translation and prompt injection fall back to rule-based clean-up.
4. **The right tone per app.** Formal in Mail and Slack, casual in Messages, verbatim in Xcode and the terminal – five categories, five styles, your own app mapping.
5. **Your words.** A dictionary for names and terms (with "heard as" corrections), snippets that expand spoken cues ("my address"), spoken layout commands ("new paragraph").
6. **Command mode.** Select text, hold <kbd>fn</kbd>+<kbd>⌃</kbd> and say "make this more formal" or "translate into English" – the selection is rewritten in place.
7. **History and stats.** Searchable history in an encrypted database, words per minute, time saved, streaks, a calendar heatmap and your top apps.
8. **Built for organisations.** Every compliance-relevant setting can be fixed with a configuration profile; an audit log proves that dictation stayed local – without ever storing text.

## Desktop app

<p align="center">
  <img src="assets/screenshots/home-dark.png" width="100%" alt="Sayglyph home screen: words today with comparison to the average, words per minute, time saved, streak, median time to text, a how-to card with the shortcuts, and a words-per-day chart.">
</p>

| | |
|---|---|
| <img src="assets/screenshots/styles-dark.png" alt="Styles: a style per app category with an example sentence for each, from formal to verbatim."> | <img src="assets/screenshots/history-dark.png" alt="History: searchable table of dictations with app, style, words and time."> |
| **Styles** – a tone per app category, with a live playground | **History** – search, copy, re-insert, add misheard words to the dictionary |
| <img src="assets/screenshots/models-light.png" alt="Models: speech, voice activity and clean-up models with size, licence and download progress."> | <img src="assets/screenshots/settings-light.png" alt="Settings: shortcut, hands-free, command mode, minimum press, maximum length, sounds, indicator position; rows fixed by the organisation are marked managed."> |
| **Models** – pinned, hash-checked downloads, or your own local server | **Settings** – with rows your organisation manages |

While you speak, a small pill shows your voice level and never takes the focus from the app you are in:

<p align="center">
  <img src="assets/screenshots/overlay-recording-dark.png" width="24%" alt="Recording pill with level bars and timer.">
  <img src="assets/screenshots/overlay-processing-dark.png" width="24%" alt="Pill while transcribing.">
  <img src="assets/screenshots/overlay-command-dark.png" width="24%" alt="Pill in command mode.">
  <img src="assets/screenshots/overlay-done-dark.png" width="24%" alt="Pill after inserting, with the word count.">
</p>

Menu bar app, light and dark, in 12 languages (English, 中文, हिन्दी, Español, العربية with right-to-left layout, Français, বাংলা, Português, Русский, Bahasa Indonesia, Deutsch, Български), full keyboard control (<kbd>⌘1</kbd>–<kbd>⌘8</kbd> screens, <kbd>⌘K</kbd> search), reduced motion and contrast settings respected, guided set-up for the three macOS permissions. *Screenshots use invented sample data.*

## Command line

```bash
sayglyph doctor                                  # models, permissions, policy, database – what to fix
sayglyph models download qwen3-4b                # pinned revision, SHA-256 checked
sayglyph listen                                  # dictate with fn in this terminal, without the app
sayglyph transcribe meeting.m4a                  # transcribe a file and clean it up
echo "um so we ship on friday" | sayglyph clean - --style casual
sayglyph dict add Kubernetes --heard-as "cooper netties"
sayglyph snippets add "my address" "Example Street 1, 12345 Berlin"
sayglyph history list --search invoice
sayglyph stats                                   # words, wpm, streaks, top apps
sayglyph policy                                  # what your organisation fixes
sayglyph mcp --read-only                         # MCP server for your AI assistant
```

Every command takes `--json`. Step by step: [docs/USER-GUIDE.md](docs/USER-GUIDE.md).

## With your AI assistant (MCP)

`sayglyph mcp` lets Claude Desktop, Claude Code, Cursor or any MCP client clean up text the Sayglyph way, transcribe audio files on your Mac, read your stats and maintain your dictionary and snippets.

```bash
claude mcp add sayglyph -- /Applications/Sayglyph.app/Contents/MacOS/sayglyph-cli mcp
```

It **cannot** start the microphone, type into other apps, change settings or delete anything – an assistant must never be able to listen in. `--read-only` and `--no-history` narrow it further. Details and privacy notes: [docs/MCP.md](docs/MCP.md).

## What Sayglyph deliberately does not do

| Not | Why |
|---|---|
| Send audio or text to a server | Recognition and clean-up run on your Mac. The only network access is a model download you start, pinned and hash-checked |
| Collect telemetry, crash reports or usage | There is no server to send it to – and none is planned |
| Require an account or a subscription | Nothing to sign in to; no licence check |
| Record when you are not holding the key | The microphone is opened only while the shortcut is held (or hands-free is on) |
| Store audio | Samples stay in memory for one dictation and are dropped |
| Log your keystrokes | The key listener looks only for your shortcut, <kbd>esc</kbd> and <kbd>space</kbd>, and keeps nothing; it holds back only the shortcut's own key so it does not also type into your app |
| Type into password fields | Insertion is refused for secure text fields and the lock screen; the text is only copied |
| Let an AI assistant listen in | The MCP server has no microphone or insertion tools |

## For organisations

Sayglyph fits where voice must not leave the device: legal, health, public sector, finance, engineering under NDA.

- **Managed preferences** (`dev.sayglyph.app`): history on/off and retention, allowed models, no downloads, no local endpoint, clean-up level, language, command mode, audit log – [sample profile](packaging/mdm/Sayglyph-policy.mobileconfig).
- **Audit log** with metadata per dictation (never text) for evidence that dictation stayed local.
- **Offline roll-out**: distribute the models with your software tool, verify them with `sayglyph models verify`.
- **Encrypted at rest**: SQLCipher with a random key in the login keychain; folder 0700, files 0600.

Deployment guide: [docs/enterprise/DEPLOYMENT.md](docs/enterprise/DEPLOYMENT.md) · [threat model](docs/THREAT-MODEL.md) · [privacy](docs/PRIVACY.md) · [architecture](docs/ARCHITECTURE.md).

## Installation

Requirements: a Mac with Apple silicon, macOS 13 or later, 8 GB memory (16 GB recommended for the default clean-up model), about 3.5 GB of disk space for the models.

**Desktop app:** signed and notarized downloads will be published on the releases page with the first public release. Until then, build it yourself:

```bash
git clone https://github.com/DamienDrash/sayglyph && cd sayglyph
scripts/build-app.sh                  # needs Rust ≥ 1.89, Node.js 22, CMake, Xcode command line tools
open target/release/bundle/dmg/Sayglyph_*.dmg
```

**Command line** from source:

```bash
cargo install --git https://github.com/DamienDrash/sayglyph sayglyph
sayglyph models download whisper-large-v3-turbo-q5
sayglyph models download silero-vad-v5
sayglyph models download qwen3-4b
sayglyph doctor
```

## How it compares

| | Sayglyph | Cloud dictation apps | macOS Dictation |
|---|---|---|---|
| Audio leaves the Mac | never | yes | depends on language and settings |
| Clean-up of fillers and self-corrections | local model | cloud model | no |
| Tone per app | yes | yes | no |
| Dictionary, snippets, command mode | yes | yes | no |
| Central policy for IT | managed preferences, audit log | admin console, cloud | limited |
| Works offline | yes | no | partly |
| Price | free, open source | subscription | included |

## Project layout

```text
crates/core   sayglyph-core: engine, audio, recognition, clean-up, insertion, key listener,
              encrypted store, policy, models, audit log
crates/llm    sayglyph-llm: model host process (llama.cpp)
crates/cli    sayglyph: command line and MCP server
app/          desktop app (Tauri 2 + Svelte 5)
docs/         user guide, enterprise deployment, MCP, threat model, privacy, architecture
packaging/    MDM sample profile
scripts/      app build, notarization, live end-to-end tests
```

## License

© 2026 Damien Frigewski and the Sayglyph contributors.

- Code: [MIT](LICENSE-MIT) **or** [Apache-2.0](LICENSE-APACHE), at your option.
- Models are downloaded from their publishers and keep their own licences (Whisper: MIT, Silero VAD: MIT, Qwen: Apache-2.0) – see [NOTICE](NOTICE).
