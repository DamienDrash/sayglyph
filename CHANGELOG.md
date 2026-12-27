# Changelog

All notable changes to Sayglyph. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow [SemVer](https://semver.org).

## Unreleased

### Added
- Windows and Linux: the packages use a graphics card (Vulkan) for speech recognition and clean-up when there is one with 6 GB of memory or more, and the processor otherwise. It is the same package for every computer: Vulkan is not needed to start, software devices such as llvmpipe do not count, and the processor takes over when the card fails. New installations with a card start with Large v3 Turbo (onboarding recommends it there instead of Parakeet), clean-up with the language model and live text; saved settings stay as they are. `sayglyph doctor` shows what the models run on, and `SAYGLYPH_GPU=off` or `on` changes the decision. The speed on a graphics card has not been measured yet. See [Graphics card](docs/PLATFORMS.md#graphics-card).

### Security
- Linux: a malformed message from another program of the same user can no longer cut the single-window check, showing a file in its folder and the Secret Service off from the desktop either (zbus 5.19.1, RUSTSEC-2026-0724).

## Sayglyph v1.2.0 — 2026-12-27

Stage: stable on macOS, Windows and Linux; `sayglyph serve` and the Raycast extension are experimental.

### Added
- A second language with its own shortcut: choose the language in Settings → Language and hold the second shortcut to dictate in it, whatever the recognition language is. Command mode and hands-free work with both shortcuts. If Parakeet does not know the second language, an installed Whisper model recognises it. New setting `second_language`; an organisation that sets `Language` switches it off.
- `sayglyph serve` (experimental): transcribes audio for other programs on the same computer, in the format of OpenAI's transcription API. Off unless you start it, on 127.0.0.1 only, with a key, not usable by web pages; no microphone, no insertion, no history ([Local server](docs/LOCAL-SERVER.md)). Organisations block it with the new policy key `AllowLocalServer`. New audit event `local_server_started`.
- Raycast extension (experimental, macOS and Windows) in [`integrations/raycast`](integrations/raycast/README.md): clean up selected text, transcribe a file, search dictations, add a dictionary term. It runs the command line tool on the same computer; it is not in the Raycast Store yet.

### Changed
- Windows and Linux: onboarding recommends the speech model Parakeet if it knows all your likely languages; otherwise Whisper Small as before. On the processor it is 3 to 10 times faster and about as accurate or better ([measurements](docs/research/2026-12-03-parakeet.md)). The download is larger (670 instead of 190 MB). Existing installations keep their model.

### Security
- Temporary files of an audio conversion are in a folder only the user can read.
- Linux: a malformed message from another program of the same user can no longer cut the global shortcuts off from the desktop (zbus 6.9, RUSTSEC-2026-0724). Other parts still use zbus 5, for which there is no fix yet: the single-window check, showing a file in its folder and the Secret Service.

## Sayglyph v1.1.1 — 2026-12-27

Stage: stable on macOS, Windows and Linux.

### Fixed
- Speech from a quiet microphone is recognised. Recordings below a fixed level were taken for silence and gave no text. Sayglyph now compares the recording with its own background noise and raises quiet speech to a normal level; silence, steady noise and single clicks are still skipped.
- Numbers in settings this version does not know keep their exact value when the settings file is saved.
- Linux: the app no longer aborts at start. The hidden recording indicator was told to let clicks through before its window existed. CI now starts the AppImage without network and keyring and checks that its window appears.
- Linux: when no Secret Service is running, the message says so and names what to start, instead of "No default store has been set". Home shows why history, dictionary and snippets are unavailable for as long as they are.

## Sayglyph v1.1.0 — 2026-12-07

Stage: stable on macOS, Windows and Linux.

### Added
- Download source for models: Hugging Face (default), ModelScope (modelscope.cn, reachable from mainland China) or your organisation's own `https://` mirror laid out like Hugging Face. Choose it in Settings → Models or with `sayglyph models download --source modelscope|huggingface|https://…`; organisations fix it with the new policy keys `ModelSource` and `ModelMirrorUrl` (a value that cannot be used blocks all model downloads). Every file is still checked against the same pinned SHA-256, so a source only changes where the bytes come from. ModelScope has byte-identical copies of every model except Parakeet. A download that cannot reach its source names the host and suggests the other one; there is no automatic fallback. New settings `model_source` and `model_mirror_url`, the `modelscope` entry in `models list --json`, and the source in the audit event `model_downloaded`.
- README in Simplified Chinese ([README.zh-CN.md](README.zh-CN.md)), with a language switcher in both READMEs; English stays authoritative. [Translations](docs/TRANSLATIONS.md) says how a translation records the English version it was made from, and CI warns when the English README has changed since.

### Security
- Model downloads follow redirects only to `https://` addresses.

## Sayglyph v1.0.0 — 2026-12-03

Stage: stable on macOS, Windows and Linux. From this version on, the [stability promise](docs/STABILITY.md) applies: the command line, `--json` output, MCP tools, policy keys, the settings file and database upgrades change only with a new major version.

### Added
- Reproducible builds: `scripts/reproducible-build.sh` builds the command line program and the model host bit for bit; the Linux release builds them this way, a weekly CI job builds them twice and compares, and [Verifying](docs/VERIFYING.md#reproducing-a-binary) explains how to rebuild a release binary and what is not reproducible. The Rust toolchain is pinned in `rust-toolchain.toml`.
- Tests for audio conversion, model downloads and verification (against a local server), the command line's plain-text output, the MCP server over stdio, the engine without models, the model host protocol and local clean-up endpoints; the coverage workflow fails below 80 % of lines.
- [Stability promise](docs/STABILITY.md): what semantic versioning covers from 1.0 (command line, `--json`, MCP tools, policy keys, settings file, database upgrades) and how names are retired. Contract tests fail when one of these changes by accident.
- Every command answers `--json` with JSON, including `audit`, `reset`, the add, remove and import commands of `dict` and `snippets`, `models download`, `verify` and `remove`, and `history delete` and `clear`; `listen --json` prints one JSON line per dictation.
- `clean --style very_casual` works next to `very-casual`; `snippets import` also reads `cue` and `text`.
- [Troubleshooting](docs/TROUBLESHOOTING.md) for macOS, Windows and Linux, and an [FAQ](docs/FAQ.md).
- The threat model covers Windows and Linux: keyboard hook, UI Automation, clipboard, credential stores, registry and file policy, X11, Wayland portals, unsigned builds.
- Learning dictionary (macOS, Windows): when you correct a dictated name or term within a minute, Sayglyph proposes a dictionary entry ("heard as X → write Y") under Dictionary → Suggestions and in a notice. Nothing is added without your consent; password fields and blocked apps are never read. On by default, switch off in Settings → Privacy or with the policy key `LearnFromCorrections`. MCP tools `list_dictionary_suggestions`, `accept_dictionary_suggestion` and `dismiss_dictionary_suggestion`.
- Names from the field (macOS, Windows; opt-in): names and rare terms in the text before the cursor become spelling hints for recognition and clean-up. Only single capped terms are used, never sentences; a clean-up answer that adds such a term you did not say is discarded. Settings → Privacy, policy key `ContextFromField`.
- Signed automatic updates for the macOS app, the Windows installer and the Linux AppImage. Sayglyph looks for a new version at most once a day (and on *Check for updates* in the menu bar menu or Settings → Updates), shows the release notes, and installs only after you confirm. Every update is signed; the signature binds the version, and an older version is never installed. The check sends no identifier and can be switched off ([Privacy](docs/PRIVACY.md#update-check)).
- Policy key `UpdatesEnabled` (managed preferences, Group Policy, `/etc/sayglyph/policy.json`): `false` stops every update request, `true` keeps the daily check on ([Deploying](docs/enterprise/DEPLOYMENT.md#updates)).
- [Releasing](docs/RELEASING.md): release procedure, updater key set-up, rotation and leak handling; `scripts/release-macos.sh` builds, notarizes and adds macOS to the draft release.
- Accessibility ([conformance statement](docs/ACCESSIBILITY.md)): segmented controls and the sidebar work with the arrow keys, Home and End; the shortcut recorder has a *Cancel recording* button, keeps the focus and says what it waits for (Esc still cancels); toasts are announced (errors at once) and stay while hovered or focused; ⌘/Ctrl with + − 0 zoom the window, and at 200 % nothing scrolls sideways; Help lists every keyboard shortcut with the platform's modifier and has a section on screen readers.
- Windows: results of a dictation ("Inserted", "Copied to clipboard", "Nothing heard", errors) are announced to Narrator and NVDA through UI Automation; Linux: through a live region in the indicator (best effort). The tray icon's tooltip names the current state.
- `npm run a11y` checks every screen and state with axe-core, the keyboard, 200 % zoom and the contrast of the colour tokens, light and dark, left to right and right to left; it runs in CI. A scripted [VoiceOver test plan](docs/research/2026-12-02-voiceover-test-plan.md) for the release.
- [Verifying downloads](docs/VERIFYING.md) (signature, notarization, provenance, checksums, updater signatures), [security requirements and assurance case](docs/SECURITY-ASSURANCE.md), [governance](GOVERNANCE.md) and the [direction for the next year](docs/DIRECTION.md). Response times for vulnerability reports in [SECURITY.md](SECURITY.md#response-times). Contributions are signed off under the Developer Certificate of Origin ([CONTRIBUTING.md](CONTRIBUTING.md#developer-certificate-of-origin)).
- Live text: while you speak, the recording indicator shows the last words recognised so far (display only: the inserted text still comes from the full recognition after you let go, and screen readers do not read it). On by default where the computer is fast enough (Metal, Vulkan, CUDA, or a measured recognition speed of under 0.3 × real time); Settings → Dictation → *Live text*. Measured: no added wait after release ([latency notes](docs/research/2026-12-02-latency.md)).
- Parakeet TDT 0.6B v3 (NVIDIA, CC-BY-4.0) as a second speech engine, through sherpa-onnx on the processor: 2–5 × faster than Whisper Small there, for 25 European languages. For other languages an installed Whisper model recognises instead, also when *Automatic* finds speech in another language; the Models screen says which one. It takes no dictionary hints while listening (spellings are applied afterwards). Not the default ([measurements](docs/research/2026-12-03-parakeet.md), [Platforms](docs/PLATFORMS.md#parakeet)). Models of several files: each file is pinned and checked, `models list --json` lists them as `parts`, with `engine` and `languages`.
- `latency` example (`cargo run --release -p sayglyph-core --example latency`) measures recognition and clean-up times from WAV files, with or without live text and on the processor only.
- Soak test (`scripts/soak.sh`, `crates/core/examples/soak.rs`): thousands of dictations through the engine (replayed speech, live text, recognition, clean-up, insertion into a file instead of an app) while memory, threads, file descriptors, child processes, database and model loads are recorded; it fails when they grow. A ten-minute run on Linux weekly in CI; [results of a two-hour run](docs/research/2026-12-03-soak.md).
- Debug builds and builds with test hooks warn in the log when the app's main thread is blocked for more than 100 ms.

### Fixed
- The model host answers with an error instead of crashing when asked to load a model file that does not exist.
- Linux release builds compile whisper.cpp for a fixed x86-64 baseline (AVX2) instead of the build machine's processor, so they no longer depend on the CPU of the CI runner.
- A microphone that is unplugged or switched off while you dictate ends the recording within three seconds with a notice; what you said so far is still recognised and inserted. Before, the recording ran on silently until its time limit. The next dictation opens the device that is the default then.
- The shortcut keeps working after sleep, secure input and a busy system: macOS turns Sayglyph's key listener back on also when it was switched off without notice, and builds a new one if it is gone; Windows installs its keyboard hook again after sleep and every few minutes; a listener that stops (Linux portal restarted, X connection lost) is started again within two seconds. A shortcut released while the listener was off no longer leaves a dictation running or swallows the next press.
- The app's window no longer freezes while the store, files, the keychain, audio devices or System Settings are used: those commands run off the main thread, and transcribing a file no longer blocks dictation and the history while it runs.
- A large dictionary no longer switches off the clean-up model: with several hundred terms the prompt overflowed the model's context and every dictation was cleaned up by the rules only. The prompt now takes the terms you said first and the rest as far as they fit.
- `sayglyph reset --yes` and *Delete all data* no longer delete the keychain's database key when the key comes from `SAYGLYPH_DB_KEY`; a headless run or a test with its own key could make the history of the normal installation unreadable.
- History: with a search, *Show more* counts and pages through the entries the search finds, not the whole history.

### Changed
- Windows and Linux (the CPU-only release builds): new installations start with the new speech model *Whisper Small (Q5)* (190 MB, about ten times faster than Large v3 Turbo on the processor) and clean-up by rules, because the clean-up model takes 7–15 s per dictation on the processor; both can be changed under Models and Settings. Recognition there uses half the logical cores (4–8), which stays fast when other programs are busy. Saved settings keep their values; GPU builds and macOS are unchanged ([Platforms](docs/PLATFORMS.md#speed-on-the-processor)). New catalogue entries `whisper-small-q5` and `whisper-base-q5`.
- Better contrast: darker accent text in light mode, text fields and selects with a visible edge (3:1), key caps in search fields.
- The engine status in the sidebar is no longer read out while it changes, so a screen reader never speaks while the microphone is open.
- The release workflow no longer builds macOS (it is built and notarized on the maintainer's Mac) and writes the update manifest `latest.json`.
- Tauri 2.13 (from 2.11) with its plugins, among them the dialog plugin 2.9 and the updater plugin 2.14 (signatures with a non-canonical Ed25519 value are rejected; on macOS a failed update no longer removes the installed app). Building from source needs Rust 1.94 or newer (was 1.89).

### Changed
- Upgrades keep your data: a settings value this version cannot read takes its default instead of resetting the whole file, settings of a newer version are kept, and copies of the settings file and the encrypted database are made (owner-only) before they are upgraded. An older Sayglyph leaves a database upgraded by a newer one untouched.
- Unknown keys in an organisation policy (such as a misspelt `HistoryEnable`) are logged as a warning.
- MCP tools describe when to use them, what they return and their limits; every argument has a description, limits and examples, and each tool a title. `add_snippet` is marked as replacing data, `add_dictionary_term` and `dismiss_dictionary_suggestion` as idempotent. Names, arguments and results are unchanged.
- `sayglyph doctor` shows the Accessibility and Input Monitoring checks only on macOS.

### Security
- The native libraries of the Parakeet engine (sherpa-onnx with ONNX Runtime) come from the pinned sherpa-onnx release and are checked against a pinned SHA-256 before a build uses them (`scripts/sherpa-onnx.sh`); the unchecked download in the `sherpa-onnx-sys` build script is switched off, so a build without the checked libraries fails instead.
- An organisation policy that is installed but cannot be used – unreadable, not valid JSON or plist, or on Linux a `policy.json` not owned by root – now blocks Sayglyph instead of being ignored: no dictation, no model downloads, no update check and no MCP tool that changes data or processes text until it is fixed. The menu-bar or tray menu and Home name the file and the reason; `sayglyph policy` and `sayglyph doctor` exit with status 1; the audit log records `policy_invalid` (without the policy's contents). Unknown keys stay a warning; without a policy nothing changes.
- A single policy value that cannot be used (wrong type, out of range, unknown choice; in the profile, the registry or `policy.json`) no longer blocks Sayglyph: it gets its key's fallback and the rest of the policy stays in force. Keys that protect data, privacy or the network fall back to their most restrictive setting (for example local endpoint not allowed, audit log on, update checks off; an unreadable `BlockedApps` refuses dictation in every app), but never destroy data: an invalid `HistoryEnabled` or `MaxHistoryRetentionDays` suspends the history (nothing new stored, nothing shown) and keeps the stored entries. On Windows an invalid HKLM value still wins over HKCU, `CleanupLevel`, `Language` and `Organization` are ignored. `sayglyph policy` lists each value with its fallback (`invalid_values` in `--json`, exit status 0), `sayglyph doctor` warns, the app shows a notice and the details in Settings → About, and the audit log records `policy_value_invalid` without the value ([fallbacks](docs/enterprise/DEPLOYMENT.md#policy-keys)). A `MaxHistoryRetentionDays` of 0 no longer lifts the limit.
- Models are checked against their SHA-256 before they are loaded, not only after the download. The result is remembered (authenticated with a key from the system credential store) while the file is unchanged, so normal starts stay fast.
- Linux (Wayland): with the insertion method *Type*, the dictated text goes to `wtype` on its standard input instead of the command line, where other local users could see it in the process list.
- Linux (X11): when another app already holds the shortcut's key, Sayglyph now says that the key also reaches the focused app instead of claiming to hold it back.
- Release builds ignore `SAYGLYPH_LLM_BIN` and `SAYGLYPH_TEST_AUDIO`; they find the model host next to the program only. The container image no longer sets `SAYGLYPH_LLM_BIN`.
- The language-model host and the app read each other's lines with a size limit (4 MiB); over-long, partial or malformed lines get an error instead of growing memory or stopping the host. Answers are matched to their request. Fuzz tests cover the policy parsers, this protocol, the settings file and shortcuts.

## Sayglyph v0.2.1 — 2026-12-02

Stage: beta on macOS, alpha on Windows and Linux.

### Fixed
- Linux: the AppImage starts again for every user. Its launcher was only executable for root, so the AppImage of 0.2.0 failed with "Permission denied". The release build now repacks it with readable files and checks the permissions before publishing.

### Security
- `pin-project-lite` 0.2.18 was yanked; updated to 0.2.19.

### Added
- Package managers: Homebrew cask `damiendrash/tap/sayglyph` (app and `sayglyph` command), Scoop bucket and winget manifests for Windows, an AUR package `sayglyph-bin` for Arch Linux. The manifests are generated from each release's checksums and installed on real machines in CI ([Packaging](docs/PACKAGING.md)).
- Container image `ghcr.io/damiendrash/sayglyph` with the MCP server, published per release with build provenance, and an entry in the official MCP Registry (`io.github.DamienDrash/sayglyph`). Set-up for AI agents in [llms-install.md](llms-install.md).
- OpenSSF Scorecard workflow.

## Sayglyph v0.2.0 — 2026-12-02

Stage: beta on macOS, alpha on Windows and Linux. First public release.

### Added
- **Insert without clean-up**: the tray menu and Home insert your last dictation as it was recognised – no clean-up, no snippets, only your dictionary spellings – when the clean-up changed too much. It replaces the selection, so select the cleaned text first to swap it. `sayglyph history raw` prints the same text, and the MCP tool `get_last_raw_text` returns it (it never pastes).
- Policy key **`BlockedApps`**: organisations list apps in which dictation is refused (macOS bundle ids, Windows executables, Linux window classes). Sayglyph checks the focused app when a recording starts and again before it inserts; text meant for a blocked app is dropped, not copied, and the user sees why. Each refusal goes to the audit log as `dictation_blocked` (app and stage, never text). Read from the configuration profile, the Group Policy template (ADMX updated) and `/etc/sayglyph/policy.json`; `sayglyph policy` lists the apps.
- Sayglyph runs on Windows 10 and 11 and on Linux (X11 and Wayland), with the same dictation, clean-up, command mode, history and organisation policy as on macOS. Hold right Ctrl to dictate (Ctrl+Shift+Space through the desktop's shortcut portal on Wayland); right Ctrl+Shift is command mode. Downloads: NSIS installer and MSI for Windows (not signed: [Platforms](docs/PLATFORMS.md) explains the SmartScreen warning), deb, rpm and AppImage for Linux. Speech and language models run on the processor there; Vulkan and CUDA builds can be made from source.
- Windows: the shortcut needs no permission; text is pasted with Ctrl+V, every clipboard format is put back afterwards, and the dictated text stays out of clipboard history and the cloud clipboard. Password fields (UI Automation) and the lock screen get nothing. Group Policy template in `packaging/windows/`.
- Linux: XInput2 on X11, the GlobalShortcuts and RemoteDesktop portals on Wayland (the desktop asks once), `wtype` or `ydotool` where available, and an opt-in evdev listener for members of the `input` group. Policy in `/etc/sayglyph/policy.json`, refused unless it belongs to root.
- The app texts, permissions and key caps follow the platform in all 12 languages: "this computer" and the tray instead of the Mac and the menu bar, Ctrl+V instead of ⌘V, and only the permissions the platform asks for.
- Release workflow for all three platforms: draft release with SHA256SUMS and build provenance attestations; CI runs lint and tests on macOS, Linux and Windows.
- Choose your own dictation shortcut in Settings → Dictation: suggestions (fn, right ⌥, right ⌘, right ⌃, ⌃⌥, ⌃⇧space) or record any combination of up to three keys. Shortcuts that macOS uses itself (Spotlight, input sources, screenshots, lock screen and others), ⌘ with a letter, and typing keys such as Esc, Return or Caps Lock are refused with the reason. fn stays the default; `sayglyph shortcut` does the same in the terminal.
- The app is available in 12 languages: English, Chinese (Simplified), Hindi, Spanish, Arabic with right-to-left layout, French, Bengali, Portuguese, Russian, Indonesian, German and Bulgarian. The menu bar menu follows the app language. Arabic, Hindi and Bengali use the macOS fonts for their scripts, so letters join and stack correctly.

### Changed
- The app icon, menu bar icon and README banner use the new amber dot-matrix design.
- New look for the main window ("Tropfen & Raster"): a quiet sidebar with line icons, sections with hairlines instead of cards, one warm accent and the system font. The selection in the sidebar and in segmented controls flows like a drop, and the selected icon forms from dots. Switches show a white knob that stretches as it moves and a dot glyph (I or O); the activity map on Home is drawn as dots. Animations run only while something moves and follow "reduce motion". A screen's own actions sit as small buttons at the top end of the window.
- The Manrope and JetBrains Mono fonts are no longer bundled, so the app is smaller.
- The recording indicator moved to the notch: a black pill grows out of the MacBook notch, with a rim colour per state (amber listening, cyan hands-free, lilac command mode, narrower silver while writing, green inserted with the number of words, coral for an error) and dot glyphs that re-form between states. On screens without a notch it sits at the top centre below the menu bar; it shows over full-screen apps and on every Space, never takes the focus and lets clicks through. "Reduce motion" turns the motion into cross-fades. VoiceOver reads the result (inserted, copied, the error). Settings → Dictation → Recording indicator still offers the bottom of the screen and hidden.
- Settings files from earlier versions that store the indicator at the bottom (the old default) switch to the notch once; settings.json now has a `version` field, and a later choice of "bottom" stays.
- Every text, key cap and hint names the shortcut you chose instead of fn. Command mode adds the first of ⌃, ⌥, ⇧ that your shortcut does not use.
- Pressing another key while holding the shortcut (for example fn+F5) cancels the recording, so key combinations with fn no longer insert text.
- The app language is chosen from a list; unknown values in settings.json are refused.
- Notices and error messages appear in the app language and stay longer (errors 10 s, warnings 8 s) so they can be read.

### Fixed
- Dictated text no longer sticks to the sentence before it ("jetzt.Wir"): when the character before the cursor is not a space, a line break or an opening bracket or quote, and the text starts with a letter or digit, a space is put in front. Text that starts with punctuation, Chinese, Japanese and Thai, and fields whose text the app does not expose are left as they are.
- The app no longer quits when it inserts text on macOS 27. The keyboard layout is now looked up on the main thread when a recording starts, so ⌘V still hits the right key on Dvorak, AZERTY and other layouts.
- No "clean-up model unavailable" warning appears while the clean-up model is still being downloaded.
- The recording indicator is drawn above the notch overlays of other apps instead of underneath them.
- The recording indicator stays black at the notch after it was shown on a screen without a notch (it turned see-through when you moved between displays).
- Allowing Accessibility while Sayglyph is running now takes effect at once: the shortcut's own key (for example the space of ⌃⇧Space) no longer reaches the app you type in, without a restart.

### Security
- Release builds on macOS no longer honour `SAYGLYPH_POLICY_FILE`, so a user can no longer replace the organisation's policy from the managed preferences with a file of their own. The override works only in debug builds, as on Windows and Linux.

## Sayglyph v0.1.0 — 2026-12-02

Stage: alpha. First complete version, not yet published.

### Added
- Push-to-talk dictation in every app: hold fn (or right ⌥, ⌘, ⌃), speak, release; double tap or fn+space for hands-free, esc to cancel, accidental short presses ignored.
- On-device recognition with Whisper large-v3-turbo (Metal) and Silero voice activity detection, 99 languages.
- On-device clean-up with Qwen3 4B in a separate model host: fillers, punctuation, self-corrections; guards against rewording, translation and prompt injection with a rule-based fallback.
- Styles per app category (personal, work, email, code, other): formal, casual, very casual, excited, verbatim.
- Personal dictionary with "heard as" corrections, snippets, spoken layout commands ("new line", "neuer Absatz").
- Command mode: rewrite selected text by voice (fn+⌃).
- Encrypted history, dictionary, snippets and stats (SQLCipher, key in the login keychain), retention from 1 to 3650 days or off.
- Home screen with words per minute, time saved, streaks, heatmap and top apps.
- Desktop app in the 404ME design language: eight screens, onboarding for the three macOS permissions, recording overlay that never takes the focus, light and dark, English and German.
- Organisation policy through managed preferences (11 keys), sample configuration profile, audit log without text.
- Command line `sayglyph` with 14 commands and `--json`; MCP server without microphone or insertion tools.
- Pinned, hash-checked model downloads; optional loopback-only OpenAI-compatible server.

### Security
- Nothing is inserted into password fields or while the screen is locked; the text is only copied.
- Pasteboard entries carry transient and concealed markers; the previous clipboard is restored.
- All files owner-only; strict CSP and one permission per app command.
