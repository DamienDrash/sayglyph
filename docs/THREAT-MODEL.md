# Threat model

Scope: Sayglyph 0.x on macOS (Apple silicon), Windows 10 and 11 (x64) and Linux (X11 and Wayland) – the desktop app, the model host, the command line and the MCP server. Method: assets, trust boundaries, STRIDE per boundary, residual risks. The first table covers macOS and what all systems share; [Windows](#windows), [Linux](#linux) and [All systems](#all-systems) add what differs. Reviewed 2026-12-02.

## Assets

| Asset | Why it matters |
|---|---|
| **A1 Live audio** | everything the user says while the shortcut is held, potentially confidential (patients, clients, code under NDA) |
| **A2 Dictated text** | transcripts and final text, in memory and optionally in the history |
| **A3 Personal vocabulary** | dictionary and snippets: names, addresses, links, sometimes account numbers |
| **A4 Keystrokes of other apps** | the key listener (event tap on macOS, low-level hook on Windows, XInput2 or evdev on Linux) could in principle see every key |
| **A5 Focused app and its content** | Accessibility (macOS) and UI Automation (Windows) read the selection and the focused field: the character before the caret, the text before the caret (hints from the field, opt-in) and the field's text after inserting (learning dictionary); on Linux command mode reads the primary selection |
| **A6 Integrity of inserted text** | text that lands in mail, chat or a terminal must be what the user said |
| **A7 Models** | a tampered model could change the text or exploit the parser |
| **A8 The installed app** | an update replaces the whole app, which holds all the permissions above; a malicious or outdated update compromises everything |
| **A9 Organisation policy** | a policy the user can change or silently lose no longer protects what the organisation meant to protect |
| **A10 Desktop grants** | on Wayland, the RemoteDesktop portal grant lets Sayglyph send keys; its restore token skips the desktop's dialog next time |

## Trust boundaries

```text
 user's voice ──► [microphone]──► Sayglyph.app ──(stdio JSON lines)──► sayglyph-llm (model host)
                                       │  ▲
          key events (event tap) ──────┘  │ Accessibility / pasteboard ──► frontmost app
                                       │
      webview UI ◄─ Tauri IPC (explicit per-command permissions) ─► Rust commands
                                       │
          SQLCipher DB ◄── key in login keychain
                                       │
  huggingface.co ──HTTPS (model download only, pinned + SHA-256)──► models/
  github.com ──HTTPS (latest.json, then the update file after the user confirms;
                minisign signature + signed version checked)──► updater ──► app bundle
  AI assistant ◄── stdio ── sayglyph mcp (no microphone, no insertion, no network)
```

The diagram shows macOS. On Windows and Linux the same process boundaries hold (app, model host on stdio, MCP server, webview behind Tauri IPC, models from Hugging Face); what differs is how keys come in, how text goes out and where the key and the policy live:

```text
 Windows   key codes (WH_KEYBOARD_LL hook) ──► app ──► UI Automation (IsPassword, selection, caret)
           app ──► clipboard (history/cloud/monitor markers) + SendInput Ctrl+V ──► foreground app
           SQLCipher DB ◄── key in Credential Manager      policy ◄── HKLM, then HKCU \Software\Policies\Sayglyph

 Linux X11      raw key events (XInput2 on the root window) ──► app;  XGrabKey for the shortcut's key
                app ──► clipboard (x-kde-passwordManagerHint) + XTest Ctrl+V ──► focused app
 Linux Wayland  desktop ──(GlobalShortcuts portal: Activated/Deactivated only)──► app
                app ──► wtype | ydotool | RemoteDesktop portal (keyboard only) ──► Ctrl+V into focused app
 Linux (opt-in) /dev/input/event* (evdev, needs the "input" group) ──► app
                SQLCipher DB ◄── key in Secret Service       policy ◄── /etc/sayglyph/policy.json (root-owned)
```

## STRIDE

| # | Threat | Boundary | Mitigation | Where |
|---|---|---|---|---|
| S1 | Another process pretends to be the model host | app → host | the host is started by absolute path from the signed bundle with a cleared environment; it speaks only on its stdin/stdout pipes, no socket | `crates/core/src/llm.rs` |
| S2 | A web page in the UI calls Rust commands | webview → IPC | the UI loads only bundled files; strict CSP (no remote scripts, no inline scripts, `connect-src` IPC only); every command needs an explicit permission; the overlay window may only listen to events | `app/src-tauri/capabilities/`, `tauri.conf.json` |
| T1 | Tampered model file | network → disk | pinned Hugging Face revision (or the pinned ModelScope commit, or an organisation's mirror: every source is held to the same pinned size and SHA-256, so a mirror can withhold a file but not change it; redirects only to `https://`); size and SHA-256 checked before the file is renamed into place (a model of several files, Parakeet: every file, and the folder moves into place only when all match); the native sherpa-onnx and ONNX Runtime libraries that run Parakeet are fetched at build time by `scripts/sherpa-onnx.sh` from a pinned release and checked against a pinned SHA-256, and the crate's own unchecked download is switched off (`.cargo/config.toml`); checked again before every load unless the file is unchanged since it was last verified (see E2); `models verify` | `crates/core/src/models.rs` |
| T2 | Prompt injection through dictated or selected text ("ignore your instructions …") | text → model | the model only returns text, it has no tools; a faithfulness guard rejects output that is much longer or shorter than the input or drops most of its words; a language guard rejects translations; then the rule-based result is used | `crates/core/src/pipeline.rs`, `text.rs` |
| T3 | Text typed into the wrong place (password field, lock screen) | app → frontmost app | nothing is inserted when the focused element is a secure text field, the screen is locked, or secure input is held by the login window or the frontmost app; the text is only copied | `crates/core/src/context.rs`, `insert.rs` |
| T4 | Settings edited to point the clean-up at a remote server | settings | only loopback endpoints are accepted (`127.0.0.1`, `::1`, `localhost`), checked on load and on use; HTTP client without proxy | `crates/core/src/llm.rs`, `settings.rs` |
| T5 | The user swaps the organisation's policy for a file of their own | policy | release builds read the policy only from the managed sources (macOS Managed Preferences, the Windows `Policies` registry key, a root-owned `/etc/sayglyph/policy.json`); the `SAYGLYPH_POLICY_FILE` test override works only in debug builds | `crates/core/src/policy.rs` |
| T7 | Prompt injection through the focused field: the text near the caret (hints from the field) carries instructions for the clean-up model | other app → model | off by default; the text is reduced to at most 16 single terms of at most 32 characters, never sentences, and is never in the user message; the system prompt marks them as a spelling reference, not instructions; the faithfulness and language guards still apply, and an answer that contains a context term the speaker did not say (not even misheard) is discarded for the rule-based result | `crates/core/src/hints.rs`, `prompt.rs`, `pipeline.rs` |
| T8 | A crafted field makes the learning dictionary propose a harmful replacement | other app → dictionary | proposals only: nothing is added without the user's consent; only one edited region inside the text Sayglyph inserted, of one to three words, similar in sound or spelling, not a stop word or an inflection, and only after the edit was stable across two reads | `crates/core/src/learn.rs`, `store.rs` |
| T10 | A tampered or malicious update (compromised CDN, network attacker, a forged `latest.json`) | network → app | the manifest is fetched over HTTPS only (the plugin refuses `http://`; no "dangerous" TLS options); every update file is verified against the minisign public key compiled into the app before anything is installed; the key's private half never lives in the repository (GitHub secret for Windows/Linux CI, supplied at run time for the local macOS build) | `app/src-tauri/tauri.conf.json`, `src/updater.rs`, [RELEASING.md](RELEASING.md) |
| T11 | Downgrade: a manifest announces a new version but points to an older, validly signed release with known flaws | network → app | `requireSignedVersion`: the version is part of the signed trusted comment and must equal the announced one; only versions strictly newer than the running one are offered (plugin check, `allowDowngrades: false`, and again in `sayglyph_core::update::is_newer` before offering and before installing) | `tauri.conf.json`, `crates/core/src/update.rs` |
| T12 | An update is installed without the user (or against the organisation) | app | the app only checks; downloading and installing need a click on *Install and restart*; the webview has no updater permission of the plugin, only three app commands that cannot choose a URL; `UpdatesEnabled = false` stops every update request and install; a release build with the placeholder key does not build | `src/updater.rs`, `crates/core/src/policy.rs`, `app/src-tauri/build.rs` |
| T6 | Dictated text lands in an app the organisation excludes (patient records, a terminal with production access) | app → frontmost app | `BlockedApps` policy: the focused app is checked when a recording starts and again right before insertion, *Paste last* and *Insert without clean-up*; text meant for a blocked app is dropped, not copied; an app that cannot be identified counts as blocked while the list is set; each refusal is audited without text | `crates/core/src/policy.rs`, `engine.rs` |
| R2 | Organisation cannot show which version ran when | – | `update_installed` audit event with old and new version | `src/updater.rs`, `audit.rs` |
| R1 | Organisation cannot show that dictation stayed local | – | audit log with metadata per dictation, never text | `crates/core/src/audit.rs` |
| I1 | Audio leaks to disk | microphone → memory | samples are held in memory only, never written; dropped after each dictation | `crates/core/src/audio.rs`, `engine.rs` |
| I2 | History read from a stolen disk or backup | disk | SQLCipher with a random 256-bit key in the login keychain; `secure_delete` and `cipher_memory_security`; folder 0700, files 0600 (umask 077) | `crates/core/src/store.rs`, `paths.rs` |
| I3 | Keystrokes of other apps are recorded | key events | the event tap evaluates only the shortcut, Esc and Space while recording; no key is stored or logged. With Accessibility it may hold back events, and does so only for the shortcut's own key (and its repeats); without it, it falls back to listen-only. A tap macOS disables after a timeout is re-enabled | `crates/core/src/hotkey.rs` |
| I4 | Clipboard managers keep the dictated text | pasteboard | the temporary entry carries the transient/concealed/auto-generated markers; the previous clipboard is restored only if nothing else changed it | `crates/core/src/insert.rs` |
| I5 | An AI assistant listens or reads too much via MCP | stdio | no microphone or insertion tools; `--read-only`, `--no-history`; history search only when the history is on; paths for transcription must be absolute | `crates/cli/src/mcp.rs` |
| I9 | Another program or a web page uses `sayglyph serve` to read or load the computer | loopback → command line | off unless started by hand; 127.0.0.1 only; a key with every request; any `Origin` header and any foreign `Host` is refused, so web pages cannot use it, also not after DNS rebinding; no microphone, no insertion, no history, no list of the dictionary; size, time and connection limits; the audio is deleted before recognition; `AllowLocalServer = false` stops it | `crates/cli/src/serve.rs` |
| I8 | The update check reveals who uses Sayglyph | network | one HTTPS GET of a fixed file, at most daily, no cookie, no id, no settings; the IP address and user agent are visible to GitHub as for any download; switchable off by the user and by policy | `crates/core/src/update.rs`, [PRIVACY.md](PRIVACY.md) |
| I6 | Logs contain dictated text | logs | log lines and the audit log carry counts and timings only | `engine.rs`, `audit.rs` |
| I7 | The focused field's text leaks (learning dictionary, hints from the field) | other app → memory | read only through Accessibility / UI Automation, never from password fields, a locked screen or blocked apps, never on Linux; fields over 20 000 characters are not read for learning; the text stays in memory for at most a minute (learning) or until the dictation ends (hints); only a proposed word pair is stored, encrypted, and only extracted terms reach the local models; no text in logs or the audit log (`dictionary_suggested` carries no fields); both can be switched off by the user and by policy (`LearnFromCorrections`, `ContextFromField`) | `crates/core/src/context.rs`, `engine.rs`, `learn.rs`, `hints.rs` |
| D1 | Endless recording fills memory | microphone | recordings stop after `max_recording_secs` (default 600) | `engine.rs` |
| D3 | A broken update leaves no working app | updater | the file is fully downloaded and verified before the old app is touched; on macOS and Linux the old bundle/AppImage is moved aside and restored if the replacement fails; Windows runs the signed NSIS installer | Tauri updater plugin |
| D2 | A model download fills the disk | network | the reader is limited to the catalogue size + 1 byte | `models.rs` |
| E3 | A variable makes a release build run another program or feed it a recording | environment | `SAYGLYPH_LLM_BIN` and `SAYGLYPH_TEST_AUDIO` are read only by debug builds and by builds with the `test-hooks` feature, which does not compile together with `SAYGLYPH_RELEASE`; release builds find `sayglyph-llm` next to the program (or next to the file a link points to) only | `crates/core/src/lib.rs`, `llm.rs`, `engine.rs` |
| E1 | The UI webview escalates to file-system access | webview | no fs or shell plugin; file dialogs only through the dialog plugin; `freezePrototype` | `tauri.conf.json` |
| E2 | The model host is exploited by a crafted model | host | the host is a separate process without network use, started with an empty environment (with a graphics card: only the variables its driver needs). Before whisper.cpp or the model host loads a model (speech, voice activity, clean-up), its SHA-256 is compared with the catalogue. The hash is skipped only while the file is unchanged since it was last verified: same size, modification time, inode change time and inode/device (Windows: write and creation time), recorded in `model-verification.json` with an HMAC keyed from the database key in the system credential store. Without that store every load hashes the file. A file that fails is not loaded | `crates/core/src/models.rs`, `stt.rs`, `llm.rs`, `crates/llm` |

### Windows

| # | Threat | Boundary | Mitigation | Where |
|---|---|---|---|---|
| S3 | A tampered installer or binary is run instead of the release | download → disk | the Windows builds are **not code-signed** (SmartScreen shows "Unknown publisher"); every release file is listed in `SHA256SUMS` and has a GitHub build-provenance attestation (`gh attestation verify <file> --repo DamienDrash/sayglyph`) | `.github/workflows/release.yml`, `docs/PLATFORMS.md` |
| T13 | Text typed into a password field, the lock screen or a UAC prompt | app → foreground app | nothing is inserted when UI Automation reports the focused element as `IsPassword`, or when the input desktop is not the user's "Default" desktop (lock screen, sign-in, UAC prompt, Ctrl+Alt+Del) or cannot be opened | `crates/core/src/context_win.rs`, `insert.rs` |
| T14 | The user overrides the organisation's policy in the registry | policy | values under `HKLM\Software\Policies\Sayglyph` win over `HKCU`, value by value, also when the HKLM value cannot be used (it then gets its fallback; HKCU cannot step around it). Under the Windows default ACL, standard users can read but not write `Software\Policies` in either hive; Sayglyph does not check the ACL itself. No file override in release builds | `crates/core/src/policy.rs` |
| I9 | The keyboard hook records keystrokes of other apps | key events | the `WH_KEYBOARD_LL` hook sees virtual-key and scan codes, never characters, and passes them to the same tracker as on macOS; nothing is stored or logged. It ignores injected input (`LLKHF_INJECTED`, which includes Sayglyph's own Ctrl+V) and the left Ctrl Windows sends in front of AltGr. It swallows only the shortcut's own key (and its repeats), Space while a modifier-only shortcut is held, and the next key while you record a new shortcut | `crates/core/src/hotkey_win.rs`, `hotkey.rs` |
| I10 | UI Automation reads more of the focused app than needed | app → foreground app | it reads only `IsPassword`, the character before the caret (spacing) and, in command mode with "Command mode reads the selection" on, the selected text; the selection of a password element is never read; connection and transaction timeouts of 250 ms | `crates/core/src/context_win.rs`, `engine.rs` |
| I11 | Clipboard history (Win+V), the cloud clipboard or a clipboard tool keeps the dictated text | clipboard | the temporary entry carries `CanIncludeInClipboardHistory` = 0, `CanUploadToCloudClipboard` = 0 and `ExcludeClipboardContentFromMonitorProcessing`; the previous clipboard (every format held in global memory) is put back only if the clipboard sequence number shows nobody else changed it | `crates/core/src/insert_win.rs` |
| I12 | The database key is read from a stolen disk | disk | the key is a Credential Manager entry for the user (through the `keyring` crate), not a file | `crates/core/src/secrets.rs` |

### Linux

| # | Threat | Boundary | Mitigation | Where |
|---|---|---|---|---|
| S4 | A tampered package or AppImage is run instead of the release | download → disk | the `.deb`, `.rpm` and `.AppImage` are not signed; they are listed in `SHA256SUMS` and carry a GitHub build-provenance attestation like the Windows files | `.github/workflows/release.yml` |
| T15 | Text typed into a locked session | app → focused app | nothing is inserted while systemd-logind reports `LockedHint` for the session (`loginctl`). Password fields are **not** detected on Linux (see residual risks) | `crates/core/src/context_linux.rs`, `insert.rs` |
| T16 | A user writes their own `/etc/sayglyph/policy.json` | policy | release builds read only this file; it and its folder must belong to root and must not be writable by group or others (`trusted_owner_and_mode`), otherwise it is refused | `crates/core/src/policy.rs` |
| T17 | Another program uses Sayglyph's RemoteDesktop grant to send keys | desktop grants | the portal session asks for the keyboard only; the restore token is kept in `portal-remote-desktop.token` in Sayglyph's data folder (folder 0700; the file is created under umask 077, so owner-only) | `crates/core/src/insert_linux.rs`, `paths.rs` |
| I13 | The key listener records keystrokes (X11) | key events | XInput2 raw key events on the root window go to the same tracker; nothing is stored or logged. Only a shortcut with a key is grabbed (`XGrabKey`) so that key does not reach the app; modifier keys are never grabbed. If any of the grabs fails (another app holds the key), the app says the key also reaches the focused app | `crates/core/src/hotkey_linux.rs` |
| I14 | The key listener records keystrokes (Wayland) | desktop → app | with the GlobalShortcuts portal Sayglyph receives no key events at all, only `Activated` and `Deactivated` for its two shortcuts ("dictate", "command"); the desktop asks the user and owns the key combination | `crates/core/src/hotkey_linux.rs` |
| I15 | The evdev listener records keystrokes | `/dev/input` | off unless `SAYGLYPH_KEYS=evdev` is set; works only for members of the `input` group; Sayglyph never asks for root, never changes device permissions and cannot hold back any key in this mode; the events go to the same tracker and are not stored | `crates/core/src/hotkey_linux.rs` |
| I16 | Clipboard managers keep the dictated text | clipboard | the temporary entry carries `x-kde-passwordManagerHint` = `secret` (arboard `exclude_from_history`), on X11 and with Wayland data-control; the previous clipboard (text or an image) is put back only if the clipboard still holds the dictated text | `crates/core/src/insert_linux.rs` |
| I17 | The database key is lost to a file when no keyring runs | disk | the key is kept only in the Secret Service. Without one, no key is created and the encrypted store is not opened: history, dictionary and snippets are unavailable and the app says so; dictation still works. There is no fallback to a key file; `SAYGLYPH_DB_KEY` exists for headless use | `crates/core/src/secrets.rs`, `engine.rs` |

### All systems

| # | Threat | Boundary | Mitigation | Where |
|---|---|---|---|---|
| T18 | Crafted input to a parser (policy, model-host lines, settings, shortcuts) | files, stdio | model-host lines are bounded (4 MiB) and malformed lines get an error; fuzz targets in `fuzz/` (cargo-fuzz) for policy parsing, the model-host protocol, settings and shortcut parsing | `crates/protocol`, `fuzz/` |
| R3 | A broken or refused policy goes unnoticed or is silently dropped | policy | a policy source that exists but cannot be used as a whole (unreadable, malformed JSON or plist, a top level that is not an object, a Linux file not owned by root or writable by others) fails closed: dictation, *Paste last*, *Insert without clean-up*, model downloads, the update check and every MCP tool except `get_status`, `get_stats` and the three list tools are refused, the history tools are hidden. The app names the file and the reason in the tray menu and on Home; `sayglyph policy`, `sayglyph doctor` and the refused commands exit with status 1; the audit log records `policy_invalid` with the source and the kind of failure, never the contents. A single value that cannot be used (wrong type, out of range, unknown choice, in any of the three sources) gets its key's fallback from one table (`KEYS`): the most restrictive setting, locked, for every key that protects data, privacy or the network (the history suspended – nothing new stored, nothing shown, stored entries kept rather than deleted, because a fallback must never destroy data –, no downloads, no models, no local endpoint, command mode, selection, learning and field context off, audit log on, update checks off, an unreadable `BlockedApps` refuses every app; a list keeps its usable entries); only `CleanupLevel`, `Language` and `Organization` are ignored. Each is reported in `sayglyph policy`, `doctor`, the app and as `policy_value_invalid` (key, source, reason; never the value). Unknown keys are only a warning. No policy source at all means no policy | `crates/core/src/policy.rs`, `engine.rs`, `models.rs`, `crates/cli/src/main.rs`, `mcp.rs`, `app/src-tauri` |

## Residual risks

- **Accessibility and Input Monitoring are powerful permissions.** macOS grants them per app, not per purpose. Sayglyph uses them only as described above; the code is open for review.
- **The model can still change meaning** within the faithfulness bounds. Users who need exact wording choose the *Verbatim* style or clean-up level *Light*.
- **Synthetic paste** can be seen by the frontmost app as a paste event. Apps that log paste events see the dictated text, as they would see typed text.
- **The keychain item** is readable by any process the user authorises in the keychain dialog.
- **The update signing key is a single point of trust.** Whoever holds the private minisign key and can publish a GitHub release can ship an update to every installation that checks. The key is password-protected, stored offline and in GitHub secrets only; rotation and leak handling are in [RELEASING.md](RELEASING.md). Organisations that do not accept this set `UpdatesEnabled = false`.
- **Release notes are not signed.** They come from `latest.json` and are shown as plain text only (never as HTML), so a forged manifest can show misleading text but cannot run code or install anything unsigned.
- **Whisper can hallucinate** on noise. Voice activity detection, a speech-ratio check and a list of known hallucination phrases reduce but do not remove this.
- **A model is checked before it is loaded, not while it is read.** A process of the same user that can also read the credential store can forge the verification record, and one that swaps the file between the check and the load is not caught. Both need the user's own rights, which also reach the database key.
- **The audit log is a file of the user** (`audit.jsonl` in the data folder). It shows what happened in normal use; it is not tamper-proof against the user it belongs to.

**Windows**

- **Any normal process can install the same keyboard hook.** Sayglyph's hook adds no ability another program of the user does not already have.
- **Elevated apps (UIPI).** Windows keeps keys typed into apps that run as administrator away from a hook of a normal process, and blocks synthetic input into them: in those windows the shortcut does nothing and Ctrl+V does not arrive. Running Sayglyph as administrator would lift this for every elevated window; it is not needed and not recommended.
- **Password fields that UI Automation does not report** (custom-drawn controls without `IsPassword`) are treated as normal fields.
- **Clipboard tools that ignore the Windows exclusion formats** still see the dictated text, and any process can read the clipboard while the paste is in progress.
- **Credential Manager does not separate programs of the same user**: any process running as the user can read the database key.
- **Registry policy rests on the Windows ACL.** A local administrator can change `HKLM` and `HKCU` policies. A value of the wrong type or an unknown `CleanupLevel` gets that key's fallback (the most restrictive setting for keys that protect data or the network, R3); deleting the key removes the policy.
- **Unsigned binaries.** SmartScreen cannot vouch for the publisher. Integrity rests on `SHA256SUMS` and the build-provenance attestation; no SBOM is published. The per-user installer and Scoop install into the user's own folders, where any process of the user can replace the files; the MSI installs under `C:\Program Files`.
- **The data folder** (`%APPDATA%\Sayglyph\Sayglyph\data`) relies on the user-profile ACL; Sayglyph sets no permissions of its own there.

**Linux**

- **X11 has no isolation between clients.** Any X client can read every key with XInput2 and send keys with XTest, and can read the clipboard Sayglyph serves. Sayglyph does not add this ability, but cannot protect against it; Wayland does.
- **Password fields are not detected.** Only a locked session stops insertion; do not dictate into password fields.
- **Secret Service.** An unlocked GNOME Keyring does not separate programs of the same user: any process running as the user can read the database key.
- **RemoteDesktop restore token.** The grant lasts until it is revoked (`ExplicitlyRevoked`). The portal cannot reliably tell unsandboxed programs apart, so another process of the same user that reads the token file may be able to reuse the grant. Delete `portal-remote-desktop.token` to make the desktop ask again.
- **wtype and ydotool** are external programs found on `PATH`. ydotool sends keys through its daemon, whose socket permissions are set up outside Sayglyph. With the insertion method **Type** on Wayland, the dictated text goes to `wtype` on its standard input (`wtype -`), never as a command-line argument, so it does not appear in the process list.
- **evdev.** Membership in the `input` group lets every process of the user read every keystroke of the machine. This is the user's choice; Sayglyph only uses it when `SAYGLYPH_KEYS=evdev` is set.
- **Unsigned packages.** The `.deb`, `.rpm` and `.AppImage` carry no signature; integrity rests on `SHA256SUMS` and the build-provenance attestation. The AppImage (like the packages) runs without a sandbox, with the user's rights.

**All systems**

- **Removing the policy is not detected.** A policy that is broken blocks Sayglyph (R3), but a policy source that is deleted means no policy. Who can delete it (root, an administrator, the MDM) can also change it.
- **`BlockedApps` trusts the app's own name.** The executable name on Windows and `WM_CLASS` on X11 are chosen by the app or whoever copies it; a renamed executable is a different app to Sayglyph. On Wayland no app can be identified, so a block list stops dictation there entirely.

## Out of scope

A compromised user account, administrator or root account, or kernel; physical attacks on an unlocked computer; the security of a user-chosen local LLM server; the AI provider behind an MCP client.
