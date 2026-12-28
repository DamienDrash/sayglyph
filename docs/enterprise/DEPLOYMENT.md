# Deploying Sayglyph in an organisation

Sayglyph is built for organisations that cannot send voice or text to a cloud service: legal, health, public sector, finance, engineering under NDA. Recognition and clean-up run on each Mac, there is no account and no server, and every setting that matters for compliance can be fixed centrally with a configuration profile.

## Contents

1. [What leaves the Mac](#what-leaves-the-mac)
2. [Updates](#updates)
3. [Rolling out the app](#rolling-out-the-app)
4. [Pre-approving permissions (PPPC)](#pre-approving-permissions-pppc)
5. [Providing models without internet access](#providing-models-without-internet-access)
6. [Download source and model mirror](#download-source-and-model-mirror)
7. [Policy keys](#policy-keys)
8. [Audit log](#audit-log)
9. [Data on the Mac](#data-on-the-mac)
10. [Checklist for your security review](#checklist-for-your-security-review)

## What leaves the Mac

| Connection | When | Can be blocked |
|---|---|---|
| the model download source (HTTPS): `huggingface.co` and its CDN by default; `modelscope.cn` and its CDN (`cdn-lfs-cn-1.modelscope.cn`) with source ModelScope; your mirror's host with your own mirror | only when a user downloads a model | `AllowModelDownload = false`; the source with `ModelSource` and `ModelMirrorUrl` |
| a loopback address (`127.0.0.1`, `::1`) | only if a user selects a local OpenAI-compatible server | `AllowLocalEndpoint = false` |
| `github.com` and its release CDN (`objects.githubusercontent.com`, `release-assets.githubusercontent.com`) (HTTPS) | the desktop app's update check, at most once a day and on demand; the download only after the user confirms | `UpdatesEnabled = false` |

Nothing else. No telemetry, no crash reporting, no licence check. The update check sends no identifier (see [Updates](#updates)).

## Updates

The desktop app looks for a new release at most once a day (and when the user chooses *Check for updates* in the tray menu or Settings). It fetches `latest.json` of the newest GitHub release over HTTPS; the request carries no installation id, no settings and no usage. A newer version is shown with its release notes, and is downloaded only when the user clicks *Install and restart*. Every update file is signed with the project's minisign key, whose public half is compiled into the app; the signature also covers the version number, and an update that is not newer than the running version is refused, so neither a tampered manifest nor a replayed old release can downgrade the app. The audit log records `update_installed` with the old and new version.

- **You distribute updates yourself** (Jamf, Intune, SCCM, Munki, a package repository): set `UpdatesEnabled = false`. The app then makes no update request at all, the *Check for updates* button and menu item do nothing, and Settings shows that your organisation distributes updates.
- **Users should stay current on their own**: set `UpdatesEnabled = true`. The daily check is on and users cannot switch it off; installing stays the user's decision, because it restarts the app.
- **Not set**: users decide in Settings → Updates; the daily check is on by default.

Which installations update themselves: the macOS app (from the `.dmg`), the Windows NSIS installer (`…-setup.exe`, per user) and the Linux AppImage. The Windows MSI and the Linux `.deb` and `.rpm` packages are updated by whoever installed them (your tool, the package manager); the app says so instead of offering an update. With Homebrew, Scoop or winget, prefer `UpdatesEnabled = false` or the package manager's own upgrade so both do not compete. Audio is held in memory only for the length of one dictation and never written to disk.

## Rolling out the app

Distribute `Sayglyph.app` (from the signed and notarized `.dmg`) with your software distribution tool (Jamf Pro, Kandji, Intune, Mosyle, Munki, …) into `/Applications`. The bundle identifier is `dev.sayglyph.app`. The app is a menu bar app (no Dock icon) and needs macOS 13 or later on Apple silicon.

The command line `sayglyph` is inside the bundle at `Sayglyph.app/Contents/MacOS/sayglyph-cli`. Link it onto the `PATH` if your users want it.

## Pre-approving permissions (PPPC)

With a Privacy Preferences Policy Control payload, your MDM can pre-approve **Accessibility** for Sayglyph. Apple does not allow an MDM to grant **Microphone** or **Input Monitoring** (ListenEvent); users confirm those once during set-up.

| Service | Identifier | Code requirement |
|---|---|---|
| Accessibility | `dev.sayglyph.app` | `identifier "dev.sayglyph.app" and anchor apple generic and certificate leaf[subject.OU] = "<TEAMID>"` |

Get the exact code requirement of your copy with `codesign -dr - /Applications/Sayglyph.app`.

## Providing models without internet access

Models live in `~/Library/Application Support/dev.Sayglyph.Sayglyph/models/`. On a Mac with internet access, download them once (`sayglyph models download <id>`), then distribute the files with your tool into that folder for each user. Sayglyph checks the size of every file at start and `sayglyph models verify` checks the SHA-256 against the pinned catalogue. Combine with `AllowModelDownload = false` and `AllowedModels`.

| Model id | File | SHA-256 and revision |
|---|---|---|
| `whisper-large-v3-turbo-q5` | `ggml-large-v3-turbo-q5_0.bin` | `sayglyph models list --json` |
| `whisper-small-q5` | `ggml-small-q5_1.bin` (default on Windows and Linux without a graphics card; with one of 6 GB or more it is `whisper-large-v3-turbo-q5`) | |
| `parakeet-tdt-0.6b-v3-int8` | the folder `parakeet-tdt-0.6b-v3-int8` with four files (`encoder.int8.onnx`, `decoder.int8.onnx`, `joiner.int8.onnx`, `tokens.txt`); each is checked, `sha256` is that of their manifest, `parts` lists them | |
| `silero-vad-v5` | `ggml-silero-v5.1.2.bin` | |
| `qwen3-4b` | `Qwen3-4B-Q4_K_M.gguf` | |
| `qwen2.5-1.5b` | `qwen2.5-1.5b-instruct-q4_k_m.gguf` | |

## Download source and model mirror

Models come from Hugging Face by default. Two other sources can be chosen by users (Settings → Models, `sayglyph models download --source …`) or fixed by the policy:

- **ModelScope** (`ModelSource = "modelscope"`): modelscope.cn, reachable from mainland China, where Hugging Face usually is not. It has byte-identical copies of every model except Parakeet; the catalogue pins a commit of each ModelScope repository (`modelscope` in `sayglyph models list --json`).
- **Your own mirror** (`ModelSource = "custom"` with `ModelMirrorUrl`, or `ModelMirrorUrl` alone): an `https://` address laid out like Hugging Face, so that `<address>/<repo>/resolve/<revision>/<file>` returns the file, for example `https://models.example.com/hf/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-turbo-q5_0.bin`. Repository, revision and file name are those of Hugging Face (`repo`, `revision`, `file` and `parts` in `sayglyph models list --json`). An Artifactory or Nexus remote repository for Hugging Face, or a plain web server with that folder layout, works. Only `https://` is accepted (no plain http, no user name or password in the address, no query); redirects must stay on `https://`.

Whatever the source, every file must have the size and SHA-256 pinned in the app's catalogue, or it is discarded. A source decides only where the bytes come from and which host learns the user's IP address; it cannot change which bytes are installed. There is no automatic fallback to another source: a download that cannot reach its source fails with a message that names the host and, unless the policy fixes the source, suggests the other one. With the policy setting a source, every other source is refused before any request. A `ModelSource` or `ModelMirrorUrl` that cannot be used (an unknown name, `custom` without an address, an `http://` address) blocks all model downloads.

## Policy keys

Sayglyph reads the managed preferences of the domain **`dev.sayglyph.app`**. A sample profile is in [`packaging/mdm/Sayglyph-policy.mobileconfig`](../../packaging/mdm/Sayglyph-policy.mobileconfig). Every key is optional; a key that is set is enforced and shown as *Managed by <Organization>* in the app, and users cannot change it there or in `settings.json`.

The same keys work on Windows (registry `HKLM\Software\Policies\Sayglyph`, Group Policy template in [`packaging/windows/`](../../packaging/windows/)) and Linux (`/etc/sayglyph/policy.json`, owned by root); see [Platforms](../PLATFORMS.md#organisation-policy).

| Key | Type | Effect | If the value cannot be used |
|---|---|---|---|
| `Organization` | string | name shown next to managed settings | ignored (no name shown) |
| `HistoryEnabled` | bool | `false`: no dictation is stored at all | history suspended: nothing new is stored, stored entries are kept (not deleted, not pruned) but hidden until a valid policy decides |
| `MaxHistoryRetentionDays` | integer | upper limit; older entries are deleted hourly | history suspended: nothing new is stored, stored entries are kept (not deleted, not pruned) but hidden until a valid policy decides; valid: 1 to 3650 |
| `AllowModelDownload` | bool | `false`: no network access at all; models must be pre-installed | `false` |
| `AllowedModels` | array of strings | only these model ids can be selected or downloaded | empty list: no model can be chosen or downloaded; entries that are not strings are dropped |
| `ModelSource` | string | where models are downloaded from: `huggingface`, `modelscope` or `custom` (the mirror in `ModelMirrorUrl`); users cannot choose another source ([details](#download-source-and-model-mirror)) | no model downloads from any source |
| `ModelMirrorUrl` | string | the `https://` address of your model mirror, laid out like Hugging Face; without `ModelSource` it also makes the mirror the source | no model downloads from any source |
| `AllowLocalEndpoint` | bool | `false`: only the built-in clean-up model can be used | `false` |
| `AllowLocalServer` | bool | `false`: `sayglyph serve` (transcription for other programs on the same computer) refuses to start | `false` |
| `CleanupLevel` | string | `none`, `light` or `full` | ignored (the user's level stays) |
| `Language` | string | `auto` or a language code such as `de`, `en`; also switches the second language and its shortcut off | ignored (the user's language stays) |
| `CommandModeEnabled` | bool | `false`: no rewriting of selected text | `false` |
| `ContextFromSelection` | bool | `false`: command mode never reads the selected text of other apps | `false` |
| `LearnFromCorrections` | bool | `false`: no learning dictionary – the focused field is never read after inserting and no dictionary entries are proposed; `true`: on and locked | `false` |
| `ContextFromField` | bool | `false`: the text near the cursor is never read for spelling hints; `true`: on and locked (off by default for users) | `false` |
| `AuditLog` | bool | `false`: no audit log; `true`: marked as required | `true` (on and required) |
| `UpdatesEnabled` | bool | `false`: the app never looks for or installs updates (you distribute them); `true`: the daily check is on and cannot be switched off | `false` (no update requests) |
| `BlockedApps` | array of strings | dictation is refused in these apps: macOS bundle ids (`com.apple.Terminal`), Windows executables (`notepad.exe`), Linux window classes (`WM_CLASS`, e.g. `KeePassXC`). Exact match, case-insensitive; `.exe` may be left out | dictation refused in every app; entries that are not strings are dropped (no usable entry: every app) |

**`BlockedApps` in detail.** Sayglyph checks the focused app when a recording starts and again right before it inserts text, so switching to a blocked app while speaking does not get text into it: the text is dropped, not even copied to the clipboard, and not stored in the history. *Paste last dictation* and *Insert without clean-up* are refused there as well. The user sees "Your organisation does not allow dictation in <app>"; the audit log records `dictation_blocked` with the app id and the stage, never text. While the list is set, an app Sayglyph cannot identify is refused too – on Linux under Wayland no app can be identified, so a block list stops dictation there entirely. Find an app's id with `osascript -e 'id of app "Terminal"'` on macOS, the process name in Task Manager on Windows, or `xprop WM_CLASS` (second value) on Linux X11.

**A broken policy source blocks Sayglyph (fail closed).** If a policy source exists but cannot be used as a whole – a profile payload or `policy.json` that does not parse, a top level that is not a dictionary or object, a file that cannot be read, or on Linux a file not owned by root or writable by others – Sayglyph cannot know what you meant and does not fall back to no policy. Dictation, *Paste last dictation*, *Insert without clean-up*, model downloads, the update check and the MCP tools that change data or process text are refused until it is fixed. The app names the file and the reason in the menu-bar or tray menu and on Home; `sayglyph policy` and `sayglyph doctor` print them and exit with status 1, so a deployment check can catch it; the audit log records `policy_invalid`. Without any policy source there is no policy.

**A single value that cannot be used affects only its key.** A value of the wrong type (`"HistoryEnabled": "no"`, a registry value of another type), out of range (`MaxHistoryRetentionDays` 0) or an unknown choice (`CleanupLevel` `"maximal"`) gets the fallback in the last column of the table, as browsers handle their enterprise policies; the rest of the policy stays in force. Keys that protect data, privacy or the network fall back to their most restrictive setting, locked: you set the key to control it, and Sayglyph cannot tell in which direction. A fallback never destroys data: an invalid `HistoryEnabled` or `MaxHistoryRetentionDays` suspends the history (nothing new is stored; the app, `sayglyph history` and the MCP history tools show nothing) but keeps the stored entries, which only a valid policy (`HistoryEnabled` `false`, a valid limit) deletes or prunes. On Windows a value under HKLM wins key by key even when it cannot be used – it then gets its fallback, and HKCU is read only for keys HKLM does not set. `UpdatesEnabled` falls back to off, because the key exists for organisations that distribute updates themselves and a broken value must not make Sayglyph contact the network against their will. `CleanupLevel`, `Language` and `Organization` only change comfort or display and are ignored, so the user's own setting stays. Every such value is reported: `sayglyph policy` lists it with key, source, reason and fallback (`invalid_values` in `--json`) and still exits with status 0, because the policy is in force; `sayglyph doctor` shows a warning; the app shows a notice once and keeps the details in Settings → About; the audit log records `policy_value_invalid`. Keys Sayglyph does not know are only a warning, so a profile written for a newer version still works on an older one.

Check what is in effect on a Mac with `sayglyph policy` and `sayglyph doctor`. For tests, `SAYGLYPH_POLICY_FILE=/path/policy.plist` (or `.json`) points to a file instead of the managed preferences, in debug builds only: release builds ignore it on every platform, so a user cannot replace the organisation's policy with their own file.

## Audit log

`~/Library/Application Support/dev.Sayglyph.Sayglyph/audit.jsonl` – one JSON object per line, owner-only, rotated at 5 MB (one previous file is kept). It contains **metadata only, never dictated text**:

| Event | Fields |
|---|---|
| `app_started` | version, whether a policy is active |
| `policy_invalid` | source (file or registry key), kind (`unreadable`, `untrusted`, `malformed`) – never the policy's contents; Sayglyph refuses dictation until it is fixed |
| `policy_value_invalid` | key, source, reason (the type or rule that failed) – never the value; the key's fallback applies, the rest of the policy is in force |
| `local_server_started` | port – someone started `sayglyph serve` |
| `dictation` | mode, app category, words, audio/recognition/clean-up/total milliseconds, inserted, stored in history, fallback used |
| `dictation_failed` | mode |
| `dictation_blocked` | app id, stage (`start`, `insert`, `paste_last`, `insert_raw`) – a `BlockedApps` entry refused it |
| `raw_inserted` | words, inserted – the last dictation was inserted without clean-up |
| `update_installed` | from, to – versions; the user confirmed a signed update |
| `settings_changed` | – |
| `model_downloaded` / `model_removed` | model id, SHA-256; `model_downloaded` also the source (`huggingface`, `modelscope`, `custom`) |
| `history_exported` / `history_cleared` | number of entries |
| `reset` | – |

Collect it with your log shipper if you need evidence that dictation stayed local; `sayglyph audit --tail 50 --json` prints the latest entries.

## Data on the Mac

| What | Where | Protection |
|---|---|---|
| History, dictionary, snippets, stats | `sayglyph.db` | SQLCipher (AES-256), `cipher_memory_security`, `secure_delete`; random 256-bit key in the login keychain (service `Sayglyph`, account `database-key`) |
| Settings | `settings.json` | owner-only (0600), written atomically |
| Audit log | `audit.jsonl` | owner-only, no text |
| Models | `models/` | pinned revision; SHA-256 checked after the download and before loading (skipped while the file is unchanged since it was last checked, `model-verification.json`) |
| Audio | memory only | discarded after each dictation |

The folder itself is created with permissions 0700. `sayglyph reset --yes` (or Settings → Data → Delete all data) removes the database and its key.

## Checklist for your security review

- [Threat model](../THREAT-MODEL.md) – assets, trust boundaries, STRIDE table, residual risks.
- [Privacy](../PRIVACY.md) – what is processed, where, and for how long.
- [Architecture](../ARCHITECTURE.md) – processes, permissions and data flow.
- [MCP server](../MCP.md) – what an AI assistant can and cannot do.
- Source code under MIT OR Apache-2.0; `Cargo.lock` committed; `cargo audit` in CI; dependencies pinned.
