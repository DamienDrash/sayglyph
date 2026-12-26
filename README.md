<!-- mcp-name: io.github.DamienDrash/sayglyph -->
<p align="center">
  <img src="assets/banner.svg" width="100%" alt="Sayglyph – hold a key, speak, release: clean text in any app. Whisper and a local language model on your own computer. Local only, 99 languages, encrypted history, MDM policy, MCP server.">
</p>

<p align="center"><b>English</b> · <a href="README.zh-CN.md">简体中文</a></p>

<p align="center">
  <b>Free, open-source dictation that never leaves your computer.</b><br>
  Hold <kbd>fn</kbd> (right <kbd>Ctrl</kbd> on Windows and Linux), speak, let go: your words are transcribed, cleaned up in the tone of the app you are in,<br>
  and typed where your cursor is. Whisper and a local language model do the work on your device. No cloud, no account.
</p>

<p align="center">
  <a href="https://github.com/DamienDrash/sayglyph/actions/workflows/ci.yml"><img src="https://github.com/DamienDrash/sayglyph/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/DamienDrash/sayglyph/releases"><img src="https://img.shields.io/github/v/release/DamienDrash/sayglyph?label=release&color=ee7f2d" alt="Latest release"></a>
  <a href="https://github.com/DamienDrash/sayglyph/releases"><img src="https://img.shields.io/github/downloads/DamienDrash/sayglyph/total?label=downloads&color=ee7f2d" alt="Downloads"></a>
  <img src="https://img.shields.io/badge/status-stable%201.0-ee7f2d" alt="Status: stable 1.0">
  <a href="#license"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue" alt="License: MIT OR Apache-2.0"></a>
  <a href="https://github.com/sponsors/DamienDrash"><img src="https://img.shields.io/github/sponsors/DamienDrash?label=Sponsor&logo=GitHub" alt="Sponsor"></a>
  <br>
  <a href="#installation"><img src="https://img.shields.io/badge/macOS-13%2B%20%C2%B7%20Apple%20silicon-0b1020?logo=apple" alt="macOS 13+ on Apple silicon"></a>
  <a href="docs/PLATFORMS.md"><img src="https://img.shields.io/badge/Windows%20%C2%B7%20Linux-x64-0b1020" alt="Windows and Linux on x64"></a>
  <a href="#package-managers"><img src="https://img.shields.io/badge/Homebrew-damiendrash%2Ftap%2Fsayglyph-0b1020?logo=homebrew" alt="Homebrew"></a>
  <a href="#package-managers"><img src="https://img.shields.io/scoop/v/sayglyph?bucket=https%3A%2F%2Fgithub.com%2FDamienDrash%2Fscoop-bucket&label=Scoop&color=0b1020" alt="Scoop"></a>
  <br>
  <img src="https://img.shields.io/badge/runs-100%25%20local-ee7f2d" alt="Runs 100 % local">
  <img src="https://img.shields.io/badge/telemetry-none-ee7f2d" alt="Telemetry: none">
  <img src="https://img.shields.io/badge/account-none-ee7f2d" alt="Account: none">
  <img src="https://img.shields.io/badge/dictation-99%20languages-ee7f2d" alt="Dictation in 99 languages">
  <img src="https://img.shields.io/badge/app-12%20languages-ee7f2d" alt="App in 12 languages">
  <img src="https://img.shields.io/badge/Rust-1.94%2B-b7410e?logo=rust" alt="Rust 1.94+">
  <img src="https://img.shields.io/badge/Tauri-2-24c8db?logo=tauri" alt="Tauri 2">
  <a href="docs/MCP.md"><img src="https://img.shields.io/badge/MCP-server-7c5cff" alt="MCP server"></a>
  <br>
  <a href="https://www.bestpractices.dev/projects/17437"><img src="https://www.bestpractices.dev/projects/17437/badge" alt="OpenSSF Best Practices: silver"></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/DamienDrash/sayglyph"><img src="https://api.scorecard.dev/projects/github.com/DamienDrash/sayglyph/badge" alt="OpenSSF Scorecard"></a>
  <a href="https://github.com/DamienDrash/sayglyph/actions/workflows/reuse.yml"><img src="https://github.com/DamienDrash/sayglyph/actions/workflows/reuse.yml/badge.svg" alt="REUSE compliant"></a>
  <a href="https://github.com/DamienDrash/sayglyph/actions/workflows/codeql.yml"><img src="https://github.com/DamienDrash/sayglyph/actions/workflows/codeql.yml/badge.svg" alt="CodeQL"></a>
  <a href="docs/enterprise/DEPLOYMENT.md"><img src="https://img.shields.io/badge/MDM-managed%20preferences-0b1020" alt="MDM: managed preferences"></a>
  <a href="https://github.com/jaywcjlove/awesome-mac#voice-to-text"><img src="https://awesome.re/mentioned-badge.svg" alt="Mentioned in Awesome Mac"></a>
  <a href="https://registry.modelcontextprotocol.io/v0/servers?search=io.github.DamienDrash/sayglyph"><img src="https://img.shields.io/badge/MCP%20Registry-io.github.DamienDrash%2Fsayglyph-7c5cff" alt="Official MCP Registry"></a>
  <a href="https://tensorblock.co/mcp/servers/github-damiendrash-sayglyph-304dbde4"><img src="https://mcp-index.tensorblock.co/v1/servers/github-damiendrash-sayglyph-304dbde4/badge.svg" alt="Indexed on TensorBlock MCP Index" height="20"></a>
  <a href="https://glama.ai/mcp/servers/DamienDrash/sayglyph"><img src="https://glama.ai/mcp/servers/DamienDrash/sayglyph/badges/score.svg" alt="Sayglyph MCP server on Glama" height="20"></a>
  <!-- Add each badge once the listing is live (docs/PACKAGING.md):
  <a href="https://github.com/microsoft/winget-pkgs/tree/master/manifests/d/DamienDrash/Sayglyph"><img src="https://img.shields.io/winget/v/DamienDrash.Sayglyph?label=winget&color=0b1020" alt="winget"></a>
  <a href="https://aur.archlinux.org/packages/sayglyph-bin"><img src="https://img.shields.io/aur/version/sayglyph-bin?label=AUR&color=0b1020&logo=archlinux" alt="AUR"></a>
  <a href="https://mcpservers.org/servers/damiendrash/sayglyph"><img src="https://mcpservers.org/badge.svg" alt="Listed on mcpservers.org" height="20"></a>
  <a href="https://lobehub.com/mcp/damiendrash-sayglyph"><img src="https://lobehub.com/badge/mcp/damiendrash-sayglyph" alt="MCP Badge" height="20"></a>
  <a href="https://github.com/punkpeye/awesome-mcp-servers"><img src="https://awesome.re/mentioned-badge.svg" alt="Mentioned in Awesome MCP Servers"></a>
  -->
</p>

<p align="center">
  <a href="#how-it-works">How it works</a> ·
  <a href="#why-sayglyph">Why Sayglyph</a> ·
  <a href="#installation">Installation</a> ·
  <a href="#command-line">Command line</a> ·
  <a href="#with-your-ai-assistant-mcp">AI assistant</a> ·
  <a href="#for-organisations">Organisations</a> ·
  <a href="docs/USER-GUIDE.md">User guide</a> ·
  <a href="docs/FAQ.md">FAQ</a> ·
  <a href="docs/TROUBLESHOOTING.md">Troubleshooting</a> ·
  <a href="docs/COMPARISON.md">Comparison</a> ·
  <a href="#support-sayglyph"><b>Sponsor</b></a>
</p>

> [!TIP]
> **Sayglyph is free and stays free – no subscription, no account, no tracking.** The leading cloud dictation apps cost $120–144 a year ([comparison](docs/COMPARISON.md)) and send your voice to their servers. If Sayglyph replaces one for you, consider [sponsoring the project](https://github.com/sponsors/DamienDrash).

> Status: **stable** · version 1.1.0. Everything below works end to end on macOS, was tested by hand with a real microphone and by automated hand tests that drive the bundled app; the download is signed and notarized, and updates are signed. Windows and Linux run the same app, and its tests run on both systems in CI, but it has seen less use on real Windows and Linux desktops than on macOS – please [report](https://github.com/DamienDrash/sayglyph/issues) what you find ([platform notes](docs/PLATFORMS.md)). From 1.0 on, the [stability promise](docs/STABILITY.md) applies.

---

<p align="center">
  <img src="assets/readme/demo-dictate.svg" width="100%" alt="Animation: the fn key is held and the speaker says 'um the release moves to Wednesday and I'll send the notes tonight'. A black pill grows out of the MacBook notch with a dot level meter, turns into a swarm of dots while it transcribes, then shows a check and '11 words'. The Mail window now reads: 'The release moves to Wednesday, and I'll send the notes tonight.'">
</p>

## How it works

1. **Hold the key and speak.** Hold <kbd>fn</kbd> in any app. A small pill grows out of the notch and shows your voice level; it never takes the focus from the app you are in.
2. **Let go.** [whisper.cpp](https://github.com/ggml-org/whisper.cpp) transcribes on your device, then a local language model ([llama.cpp](https://github.com/ggml-org/llama.cpp) with Qwen3 4B) cleans up the text.
3. **The text is at your cursor**, typically two to three seconds after you let go on an M-series Mac. Your clipboard is restored afterwards.

Tap <kbd>fn</kbd> twice (or press <kbd>space</kbd> while holding) for hands-free, <kbd>esc</kbd> to cancel. Prefer another key? Pick right <kbd>⌥</kbd>, <kbd>⌘</kbd> or <kbd>⌃</kbd>, or record your own shortcut.

### It writes what you meant

<p align="center">
  <img src="assets/readme/demo-cleanup.svg" width="100%" alt="Animation: the raw transcript 'um so the cooper netties upgrade ships on tuesday no wednesday uh at nine'. 'um' and 'uh' are struck out as fillers, 'tuesday no' is struck out as a self-correction, 'cooper netties' is replaced by the dictionary entry Kubernetes. The words fly down into the typed result: 'So the Kubernetes upgrade ships on Wednesday at nine.'">
</p>

Fillers ("um", "uh", "äh") go, punctuation comes, and when you correct yourself mid-sentence only the correction stays. Your dictionary fixes names and terms Whisper gets wrong. Guards against rewording, translation and prompt injection fall back to rule-based clean-up, so the model edits your words but never answers them.

### In the tone of the app you are in

<p align="center">
  <img src="assets/readme/demo-styles.svg" width="100%" alt="Animation: one spoken sentence, 'um so the deploy is moving to friday uh I'll update the release notes', becomes a chat message in Messages without a full stop, a formal email in Mail ('The deploy is moving to Friday. I will update the release notes.') and a verbatim comment in VS Code.">
</p>

Five categories (personal, work, email, code, other), five styles (formal, casual, very casual, excited, verbatim). Messages gets a chat, Mail gets complete sentences, Xcode and the terminal get your exact words. Move any app to another category.

### Change selected text by voice

<p align="center">
  <img src="assets/readme/demo-command.svg" width="100%" alt="Animation: in a document the line 'the numbers look fine i guess, just send them whenever' is selected. fn and control are held, the pill turns lilac with 'Command mode · say what to change', and the speaker says 'make this more formal'. After release the selection is replaced by 'The figures look correct. Please send them at your convenience.'">
</p>

Select text, hold <kbd>fn</kbd>+<kbd>⌃</kbd> and say "make this more formal", "translate into English" or "turn this into bullet points". The local model rewrites the selection in place.

## Why Sayglyph

<p align="center">
  <img src="assets/readme/demo-local.svg" width="100%" alt="Diagram: inside a box labelled 'Your device', audio from the microphone goes to recognition (whisper.cpp, Whisper and Silero VAD), then to clean-up (llama.cpp, Qwen3 4B) and into your app. The path to the cloud is crossed out: no server, no account, no telemetry, no audio stored. The network is used only for model downloads you start.">
</p>

| | Sayglyph | Wispr Flow | Superwhisper | Aqua Voice | VoiceInk | Apple Dictation |
|---|---|---|---|---|---|---|
| Price | **free** | $15/month or $144/year | $84.99/year or $249.99 once | $12/month or $120/year | $25 once | included |
| Where your audio goes | **your device** | cloud | device or cloud | cloud | device or cloud | device or Apple, by language and Mac |
| Open source | **MIT or Apache-2.0** | no | no | no | GPL-3.0 | no |
| Account | **none** | yes | licence key | yes | licence key | no |
| AI clean-up | local model | cloud | local (English) or cloud | cloud | local or cloud | spelling and punctuation (English, M3 or later) |
| Rewrite selected text | yes | yes | not documented | yes | yes | in Voice Control |
| Central policy for IT | MDM, audit log | MDM, SSO, SOC 2 | MDM, SSO, SOC 2 | SSO, SOC 2 | none found | one restriction key |
| Platforms | macOS, Windows, Linux | macOS, Windows, iOS, Android | macOS, Windows, Linux, iOS, Android | macOS, Windows, iOS, Android | macOS (+ iOS) | Apple devices |

Paid tiers, prices and features as the vendors published them on 2 December 2026. Sayglyph has no mobile apps, no text that streams while you speak, no meeting notes and no screen context. The full table with Willow, MacWhisper, Windows voice typing, Dragon, Talon, Handy, OpenWhispr and nerd-dictation, every claim with its source: **[docs/COMPARISON.md](docs/COMPARISON.md)**.

## What Sayglyph does

- **Push to talk in every app**, hands-free mode, <kbd>esc</kbd> to cancel, accidental short presses ignored. Your own shortcut if you prefer; shortcuts the system uses itself are refused.
- **Recognition on the device**: Whisper large-v3-turbo on the GPU (Metal on macOS) with Silero voice activity detection, 99 languages.
- **Clean-up on the device**: fillers, punctuation, self-corrections, spoken commands ("new paragraph"). Or point it at an OpenAI-compatible server on your own computer (Ollama, LM Studio, llama-server; loopback only).
- **Styles per app category**, a **dictionary** with "heard as" corrections, **snippets** that expand spoken cues ("my address").
- **Command mode** for selected text.
- **Insert without clean-up**: if the clean-up changed too much, the tray menu or Home puts in what you actually said (only your dictionary spellings applied) – select the cleaned text first and it is swapped.
- **Encrypted history** (SQLCipher, key in the system keychain) with search and re-insert, 1–3650 days or off. Words per minute, time saved, streaks, a heatmap.
- **Safe by default**: no insertion into password fields or on the lock screen; the clipboard is restored and clipboard managers are told to ignore the temporary entry.
- **Command line and MCP server** for scripts and AI assistants; transcribes audio files too.
- **For organisations**: managed preferences on macOS, Group Policy on Windows, a root-owned policy file on Linux; apps in which dictation is refused; an audit log without text; offline model roll-out.
- **App in 12 languages**: English, 中文, हिन्दी, Español, العربية (right to left), Français, বাংলা, Português, Русский, Bahasa Indonesia, Deutsch, Български. Full keyboard control, light and dark, reduced motion respected.

## Desktop app

<p align="center">
  <img src="assets/screenshots/home-dark.png" width="100%" alt="Sayglyph home screen: words today with comparison to the average, words per minute, time saved, streak, median time to text, a how-to card with the shortcuts, and a words-per-day chart.">
</p>

| | |
|---|---|
| <img src="assets/screenshots/styles-dark.png" alt="Styles: a style per app category with an example sentence for each, from formal to verbatim."> | <img src="assets/screenshots/history-dark.png" alt="History: searchable table of dictations with app, style, words and time."> |
| **Styles** – a tone per app category, with a playground | **History** – search, copy, re-insert, add misheard words to the dictionary |
| <img src="assets/screenshots/models-light.png" alt="Models: speech, voice activity and clean-up models with size, licence and download progress."> | <img src="assets/screenshots/settings-light.png" alt="Settings: shortcut, hands-free, command mode, minimum press, maximum length, sounds, indicator position; rows fixed by the organisation are marked managed."> |
| **Models** – pinned, hash-checked downloads, or your own local server | **Settings** – with the rows your organisation manages |

A menu bar app with guided set-up for the three macOS permissions (microphone, input monitoring, accessibility); on Windows and Linux it lives in the system tray and asks only for what the system needs. *Screenshots use invented sample data.*

## Installation

| Platform | Status | Download (with the first public release on [Releases](https://github.com/DamienDrash/sayglyph/releases)) | Dictate | Command mode |
|---|---|---|---|---|
| **macOS** 13 or later, Apple silicon | stable | `.dmg`, signed and notarized; or build from source (below) | hold <kbd>fn</kbd> | <kbd>fn</kbd>+<kbd>⌃</kbd> |
| **Windows** 10 and 11, x64 | stable, new | NSIS installer `.exe` (per user, no admin rights) or `.msi` for software distribution | hold right <kbd>Ctrl</kbd> | right <kbd>Ctrl</kbd>+<kbd>Shift</kbd> |
| **Linux** X11 | stable, new | `.deb`, `.rpm` or `.AppImage` | hold right <kbd>Ctrl</kbd> | right <kbd>Ctrl</kbd>+<kbd>Shift</kbd> |
| **Linux** Wayland | stable, new | same packages | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Space</kbd> through the desktop's GlobalShortcuts portal (the desktop asks once; change it in its keyboard settings) | a second portal shortcut |

> [!NOTE]
> **Windows builds are not code-signed.** SmartScreen warns the first time you run the installer: click **More info**, check the file name, then **Run anyway**. Compare the file with `SHA256SUMS` from the release first. Speech and clean-up run on the processor on Windows and Linux; with a graphics card you can [build Sayglyph for Vulkan or CUDA](docs/PLATFORMS.md#gpu-builds) yourself, which is several times faster. Per-app styles and blocked apps need to know the focused app, which Wayland does not tell. Everything that differs per system – permissions, tray, text insertion, policy – is in **[docs/PLATFORMS.md](docs/PLATFORMS.md)**.

### Package managers

```bash
brew install --cask damiendrash/tap/sayglyph      # macOS: app + `sayglyph` command (Homebrew may ask: brew trust damiendrash/tap)
```

```powershell
scoop bucket add sayglyph https://github.com/DamienDrash/scoop-bucket
scoop install sayglyph/sayglyph                   # Windows: app + `sayglyph` command, no installer, no admin rights
winget install DamienDrash.Sayglyph               # Windows, once accepted into winget
```

```bash
yay -S sayglyph-bin                               # Arch Linux (AUR), once published
docker run -i --rm -v sayglyph-data:/data -e SAYGLYPH_DB_KEY=<64 hex> ghcr.io/damiendrash/sayglyph   # MCP server only
```

The manifests are generated from each release's checksums and installed on real machines in CI before they are published ([docs/PACKAGING.md](docs/PACKAGING.md)).

Requirements on macOS: 8 GB memory (16 GB recommended for the default clean-up model) and about 3.5 GB of disk space for the models. After the one-time model download, Sayglyph works offline.

**Desktop app** from source:

```bash
git clone https://github.com/DamienDrash/sayglyph && cd sayglyph
scripts/build-app.sh                  # needs Rust ≥ 1.94, Node.js 22, CMake, Xcode command line tools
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

Every model is downloaded from its publisher on Hugging Face, pinned to a fixed revision and checked against a SHA-256 hash.

From mainland China, Hugging Face is usually not reachable. Switch the download source to ModelScope in Settings → Models, or run `sayglyph models download --source modelscope <id>`. The files there are byte-identical and checked against the same SHA-256; the Parakeet model has no copy there. Details: [FAQ](docs/FAQ.md#models).

## Command line

```bash
sayglyph doctor                                  # models, permissions, policy, database – what to fix
sayglyph listen                                  # dictate in this terminal, without the app
sayglyph transcribe meeting.m4a                  # transcribe a file and clean it up
echo "um so we ship on friday" | sayglyph clean - --style casual
sayglyph dict add Kubernetes --heard-as "cooper netties"
sayglyph snippets add "my address" "Example Street 1, 12345 Berlin"
sayglyph history list --search invoice
sayglyph history raw                             # the last dictation before clean-up
sayglyph shortcut ctrl+shift+space               # choose your own shortcut
sayglyph stats                                   # words, wpm, streaks, top apps
sayglyph policy                                  # what your organisation fixes
```

`sayglyph serve` (experimental) transcribes for other programs on the same computer in the format of OpenAI's API: [docs/LOCAL-SERVER.md](docs/LOCAL-SERVER.md).

Every command takes `--json`. Step by step: [docs/USER-GUIDE.md](docs/USER-GUIDE.md).

## With your AI assistant (MCP)

`sayglyph mcp` lets Claude Desktop, Claude Code, Cursor or any MCP client clean up text the Sayglyph way, transcribe audio files on your computer, read your stats and maintain your dictionary and snippets.

```bash
claude mcp add sayglyph -- /Applications/Sayglyph.app/Contents/MacOS/sayglyph-cli mcp
```

On Windows the program is `sayglyph-cli.exe` in the install folder, on Linux `/usr/bin/sayglyph-cli`; with Homebrew, Scoop or the AUR simply `sayglyph`. A container image (`ghcr.io/damiendrash/sayglyph`) runs the server without the desktop app. Every client and path: [llms-install.md](llms-install.md).

It **cannot** start the microphone, type into other apps, change settings or delete anything – an assistant must never be able to listen in. `--read-only` and `--no-history` narrow it further. What a tool returns goes to your assistant's provider; details in [docs/MCP.md](docs/MCP.md).

## What Sayglyph deliberately does not do

| Not | Why |
|---|---|
| Send audio or text to a server | Recognition and clean-up run on your device. The only network access is a model download you start (pinned and hash-checked) and a daily update check on GitHub that carries no identifier (signed updates, installed only when you confirm; can be switched off) |
| Collect telemetry, crash reports or usage | There is no server to send it to – and none is planned |
| Require an account or a subscription | Nothing to sign in to; no licence check |
| Record when you are not holding the key | The microphone is open only while the shortcut is held (or hands-free is on) |
| Store audio | Samples stay in memory for one dictation and are dropped |
| Log your keystrokes | The key listener looks only for your shortcut, <kbd>esc</kbd> and <kbd>space</kbd>, and keeps nothing |
| Type into password fields | Insertion is refused for secure text fields and the lock screen; the text is only copied |
| Let an AI assistant listen in | The MCP server has no microphone or insertion tools |

## For organisations

Sayglyph fits where voice must not leave the device: legal, health, public sector, finance, engineering under NDA. Because nothing is processed anywhere but on the device, it adds no processor or sub-processor in the GDPR sense.

- **Central policy** – managed preferences on macOS (`dev.sayglyph.app`, [sample profile](packaging/mdm/Sayglyph-policy.mobileconfig)), Group Policy on Windows ([ADMX template](packaging/windows/Sayglyph.admx)), `/etc/sayglyph/policy.json` on Linux: history on or off and retention, allowed models, no downloads, no local endpoint, clean-up level, language, command mode, audit log, updates on or off. Managed settings are marked in the app and cannot be changed there.
- **Apps without dictation** (`BlockedApps`): list the apps in which dictation is refused – checked when the recording starts and again before the text goes in, so nothing reaches them, not even through the clipboard.
- **Audit log** with metadata per dictation (never text), as evidence that dictation stayed local.
- **Offline roll-out**: distribute the models with your software tool, verify them with `sayglyph models verify`.
- **Encrypted at rest**: SQLCipher with a random key in the login keychain; folder 0700, files 0600.

[Deployment guide](docs/enterprise/DEPLOYMENT.md) · [threat model](docs/THREAT-MODEL.md) · [security requirements and assurance case](docs/SECURITY-ASSURANCE.md) · [privacy](docs/PRIVACY.md) · [accessibility](docs/ACCESSIBILITY.md) · [architecture](docs/ARCHITECTURE.md) · [security policy](SECURITY.md) · [verifying downloads](docs/VERIFYING.md)

## Project layout

```text
crates/core   sayglyph-core: engine, audio, recognition, clean-up, insertion, key listener,
              encrypted store, policy, models, audit log
crates/llm    sayglyph-llm: model host process (llama.cpp)
crates/cli    sayglyph: command line and MCP server
app/          desktop app (Tauri 2 + Svelte 5)
docs/         user guide, FAQ, troubleshooting, enterprise deployment, MCP, comparison, threat model,
              privacy, architecture, stability (SemVer from 1.0)
packaging/    MDM sample profile, Group Policy template, Linux policy example
scripts/      app build, notarization, live end-to-end tests
```

Contributions are welcome, translations included: [CONTRIBUTING.md](CONTRIBUTING.md). How the project is run: [GOVERNANCE.md](GOVERNANCE.md); where it is going in the next year: [docs/DIRECTION.md](docs/DIRECTION.md).

## Support Sayglyph

<p align="center">
  <a href="https://github.com/sponsors/DamienDrash"><img src="https://img.shields.io/badge/Sponsor%20Sayglyph-GitHub%20Sponsors-ea4aaa?style=for-the-badge&logo=githubsponsors&logoColor=white" alt="Sponsor Sayglyph on GitHub Sponsors"></a>
</p>

Sayglyph does what subscription dictation apps do, on your own device. It stays free for everyone, and **sponsoring unlocks nothing in the app**: no paid features, no early builds. Sponsoring pays for code signing (Apple Developer Program, a Windows certificate), test machines for three systems and the AI quotas most of the code is written and reviewed with.

Not able to sponsor? [Report a bug](https://github.com/DamienDrash/sayglyph/issues), translate the app, or tell people about it – a star helps others find it.

## License

© 2026 Damien Frigewski and the Sayglyph contributors.

- Code: [MIT](LICENSE-MIT) **or** [Apache-2.0](LICENSE-APACHE), at your option – free to use, modify and redistribute, including in organisations and commercially.
- Models are downloaded from their publishers and keep their own licences (Whisper: MIT, Parakeet: CC-BY-4.0 by NVIDIA, Silero VAD: MIT, Qwen: Apache-2.0) – see [NOTICE](NOTICE).
