# Troubleshooting

Each entry: what you see, why it happens, what to do. Start with `sayglyph doctor` (below); then look under your system.

## Contents

1. [First checks](#first-checks)
2. [macOS](#macos)
3. [Windows](#windows)
4. [Linux](#linux)
5. [Models and speed](#models-and-speed)
6. [The text is not what I said](#the-text-is-not-what-i-said)
7. [Logs](#logs)

## First checks

**`sayglyph doctor`** checks the speech, clean-up and voice activity models, the model host, the encrypted store and the organisation policy, and on macOS the Accessibility and Input Monitoring permissions. Each line is ✓ or ✗ with what to fix. `sayglyph doctor --verify` also re-hashes every installed model (slow).

The command is `sayglyph` when installed with Homebrew, Scoop, the AUR or from source. Inside the app it is `sayglyph-cli`: `/Applications/Sayglyph.app/Contents/MacOS/sayglyph-cli` on macOS, `sayglyph-cli.exe` in the install folder on Windows, `/usr/bin/sayglyph-cli` on Linux ([every path](../llms-install.md)).

| Symptom | Cause | Fix |
|---|---|---|
| The indicator says "Nothing heard" | wrong input device, microphone access off, or a press shorter than the minimum (300 ms by default) | Settings → Microphone: pick the input device and watch the input level while you hold the shortcut; check microphone access for your system below |
| History, dictionary and snippets are unavailable | the database key could not be read from the system's credential store | see *Keychain* (macOS) or *Secret Service* (Linux) below; `sayglyph doctor` shows the reason next to "Encrypted store" |
| "The encrypted database cannot be opened with the key in the keychain" | the database exists, but the stored key is gone or is a different one | the data cannot be recovered without the old key. `sayglyph reset --yes` (or Settings → Data → Delete all data) deletes the database and its key and starts afresh; models stay installed |
| "The history database was written by a newer Sayglyph" | you went back to an older version after a newer one changed the database | install the newer version again; the older one does not touch the file |
| A setting went back to its default after an update or a hand edit | the settings file had a value this version cannot read; only that value takes its default | the file as it was is kept as `settings.json.bak-unreadable` next to it (an older layout as `settings.json.bak-v<n>`, an older database as `sayglyph.db.bak-v<n>`); [Files](PLATFORMS.md#files) says where the folder is |
| A setting is marked **Managed** | your organisation fixes it | ask your IT; `sayglyph policy` shows what is fixed |
| "The organisation policy cannot be used" | the policy file or registry key exists but cannot be read, parsed or trusted; Sayglyph blocks dictation, downloads and update checks until it is fixed | ask your IT; `sayglyph policy` names the file and the reason |
| "Some values of the organisation policy cannot be used" | a value in the policy has the wrong type or is out of range; Sayglyph applies a safe fallback for that key (often a setting switched off and locked) and keeps working | ask your IT; `sayglyph policy` lists each value, the reason and the fallback |

## macOS

| Symptom | Cause | Fix |
|---|---|---|
| Nothing happens when I hold fn | Input Monitoring is missing | System Settings → Privacy & Security → Input Monitoring: switch Sayglyph on, then quit and reopen Sayglyph |
| fn opens the emoji picker or starts Apple's dictation | macOS uses the 🌐/fn key itself | System Settings → Keyboard → "Press 🌐 key to" → **Do Nothing**, or choose another shortcut in Settings → Dictation |
| The text is copied but not inserted | Accessibility is missing, the field is a password field, or the screen was locked | System Settings → Privacy & Security → Accessibility: switch Sayglyph on. Password fields and the lock screen are refused on purpose |
| With a shortcut such as ⌃⇧Space, the key also types into the app | holding back the shortcut's key needs Accessibility | allow Accessibility as above |
| The microphone does not work | microphone access was denied | System Settings → Privacy & Security → Microphone: switch Sayglyph on |
| A permission is switched on, but Sayglyph still asks for it | macOS ties these permissions to the app's code signature; a build signed differently (for example one built from source) counts as another app | select Sayglyph in the list, remove it with **–**, add it again with **+** (or let Sayglyph ask again), then quit and reopen Sayglyph |
| macOS asks whether Sayglyph may use the keychain item "Sayglyph" | the database key is in your login keychain | choose **Always Allow**. If you deny, history, dictionary and snippets are unavailable until you allow it; dictation still works |

## Windows

| Symptom | Cause | Fix |
|---|---|---|
| "Windows protected your PC" when installing | the Windows builds are not code-signed, so SmartScreen does not know the publisher | compare the file with `SHA256SUMS` from the release (`Get-FileHash <file>` in PowerShell), then **More info** → **Run anyway**. Step by step in [PLATFORMS.md](PLATFORMS.md#windows) |
| Nothing is heard | Windows blocks the microphone for desktop apps | Settings → Privacy & security → Microphone: turn on "Microphone access" and "Let desktop apps access your microphone". The onboarding opens this page when it is off |
| The shortcut does nothing in one app, works in others | that app runs as administrator; Windows keeps its keys away from normal apps (UIPI), and Sayglyph's Ctrl+V does not reach it either | start that app normally. Running Sayglyph as administrator too would work, but gives it the same reach into every elevated window |
| Nothing is inserted on the lock screen, in a UAC prompt or in a password field | on purpose: the secure desktop and fields that report `IsPassword` are refused | type there yourself |
| My keyboard has no right Ctrl | right Ctrl is the default on Windows | Settings → Dictation → Shortcut: choose Ctrl+Alt or Ctrl+Shift+Space, or record your own |
| Right Alt (AltGr) alone, or Ctrl+Alt with a letter, is refused as a shortcut | Alt alone opens the app menu, and Ctrl+Alt with a character types AltGr characters on many layouts | use right Ctrl, Ctrl+Alt (without a further key) or Ctrl+Shift+Space. Typing AltGr characters does not trigger a Ctrl+Alt shortcut: Sayglyph ignores the Ctrl press Windows sends in front of AltGr |
| An app does not accept the pasted text | it ignores Ctrl+V | Settings → **How text is inserted** → **Type**; the tray menu also has **Paste last dictation** |

## Linux

What works depends on the session (`echo $XDG_SESSION_TYPE`):

| | X11 | Wayland |
|---|---|---|
| Shortcut | read directly (XInput2); any allowed shortcut, also right Ctrl alone | owned by the desktop through the GlobalShortcuts portal (default Ctrl+Shift+Space) |
| Esc to cancel, Space for hands-free | yes | no: cancel from the tray menu, double-tap for hands-free |
| Paste key | XTest | `wtype`, then `ydotool`, then the RemoteDesktop portal |
| Per-app styles and `BlockedApps` | by window class | no app can be identified: styles fall back to "Other"; a block list refuses dictation everywhere |

| Symptom | Cause | Fix |
|---|---|---|
| Nothing happens on Wayland | the desktop's GlobalShortcuts dialog was dismissed, or the desktop has no GlobalShortcuts portal (it needs GNOME 48 or later, KDE Plasma 5.27 or later, or Hyprland) | allow the shortcut when the desktop asks; change it in the desktop's keyboard settings, not in Sayglyph. Without the portal, use an X11 session or the opt-in evdev listener (`SAYGLYPH_KEYS=evdev`, needs the `input` group, which can read every keystroke – see [PLATFORMS.md](PLATFORMS.md#linux-with-wayland)) |
| Settings cannot record a shortcut on Wayland | the desktop owns global shortcuts there | change "Dictate" for Sayglyph in the desktop's keyboard settings |
| On Wayland the text stays on the clipboard and Sayglyph asks you to paste it | no way to send Ctrl+V worked | install `wtype` (Sway, Hyprland and other wlroots compositors), or run `ydotool` with its daemon, or allow "Keyboard input" when GNOME or KDE asks (the RemoteDesktop portal; the onboarding asks for it) |
| The desktop no longer asks about keyboard input, and I want it to | Sayglyph keeps the desktop's restore token | quit Sayglyph, delete `~/.local/share/sayglyph/portal-remote-desktop.token` and start it again; the desktop asks again the next time Sayglyph needs to send a key |
| **Type** does not work on Wayland | typing text on Wayland needs `wtype` | install `wtype`, or use the paste method |
| Nothing appears in a terminal | terminals paste with Ctrl+Shift+V. Sayglyph sends it to the terminals it knows on X11; on Wayland it cannot tell that the focused app is a terminal and sends Ctrl+V | on Wayland use **Type** (with `wtype`), or switch off **Restore the clipboard** and press Ctrl+Shift+V yourself |
| No tray icon on GNOME | GNOME shows tray icons only with an extension | install "AppIndicator and KStatusNotifierItem Support" (preinstalled on Ubuntu) |
| History, dictionary and snippets are unavailable; `doctor` names the Secret Service | no Secret Service is running, so the database key cannot be stored or read. Sayglyph does not fall back to a key file | install and start a keyring that offers the Secret Service (GNOME Keyring, KWallet, or KeePassXC with its Secret Service integration), log in again, restart Sayglyph. Dictation works meanwhile. Headless: set `SAYGLYPH_DB_KEY` (64 hex characters) |
| Command mode changes the wrong text | on Linux it reads the primary selection, which can still hold an earlier selection | select the text right before you speak |
| Text was put into a password field | Linux does not tell apps which field is a password field; only a locked session is refused | do not dictate into password fields on Linux |
| The AppImage does not start | it needs FUSE 2 | install `libfuse2` (the package name varies by distribution) |
| "must belong to root" in `sayglyph doctor` | `/etc/sayglyph/policy.json` or its folder is not owned by root, or is writable by group or others | `sudo chown -R root:root /etc/sayglyph; sudo chmod 755 /etc/sayglyph; sudo chmod 644 /etc/sayglyph/policy.json`. Until then Sayglyph refuses dictation (a policy it cannot trust blocks it) |

## Models and speed

| Symptom | Cause | Fix |
|---|---|---|
| A model download fails | no connection to the download source (huggingface.co by default; usually blocked in mainland China), or your organisation disabled downloads, allows only certain models or fixes the source | check the connection, or switch the download source to ModelScope in Settings → Models (`sayglyph models download --source modelscope <id>`); `sayglyph policy` shows `AllowModelDownload`, `AllowedModels`, `ModelSource` and `ModelMirrorUrl`. Offline machines: [providing models without internet access](enterprise/DEPLOYMENT.md#providing-models-without-internet-access) |
| You suspect a damaged or changed model | before loading, Sayglyph compares only the file size; the full SHA-256 check runs after each download and on request | `sayglyph models verify` (or `sayglyph doctor --verify`): ✗ marks a file that does not match. `sayglyph models remove <id>`, then download it again in the app or with `sayglyph models download <id>` |
| Transcription is slow on Windows or Linux | the models run on the processor (`sayglyph doctor`, *Models run on*) | choose a smaller speech model (Whisper Small, 488 MB, or Base, 148 MB) and the smaller clean-up model (Qwen2.5 1.5B, 1.1 GB) in **Models**, or clean-up level **Light**, which uses no language model. Is there a graphics card? See which ones are used and how to change that: [Graphics card](PLATFORMS.md#graphics-card) |
| The app ends or writes nonsense since it uses the graphics card | a driver problem | update the graphics driver; until then set the variable `SAYGLYPH_GPU` to `off` and restart Sayglyph ([Graphics card](PLATFORMS.md#graphics-card)) |
| Slow on a Mac with 8 GB | the default clean-up model (Qwen3 4B, 2.5 GB) wants more memory | switch the clean-up model to Qwen2.5 1.5B |

## The text is not what I said

| Symptom | Cause | Fix |
|---|---|---|
| Wrong language | the language is detected per dictation by default ("automatic") | Settings → Language: set a fixed language (it may be managed by your organisation) |
| Names come out wrong | Whisper does not know them | add them to the dictionary, with how they were heard ("Seigliff" → "Sayglyph"); a larger speech model also helps |
| The clean-up changed too much | the language model rewrote within its limits | tray or menu bar → **Insert last dictation without clean-up** (also on Home) puts in what was recognised, with only your dictionary spellings; select the cleaned text first to swap it. `sayglyph history raw` prints the same text when the history is on. For the future: style **Verbatim** for that app's category, or clean-up level **Light** |
| Text appears that was never said | Whisper can invent text on noise | dictate closer to the microphone or in a quieter place; keep the voice activity model (Silero VAD) installed |

## Logs

Sayglyph writes its log to standard error only; there is no log file, and log lines carry counts and timings, never dictated text. `RUST_LOG` sets the detail (`RUST_LOG=debug`).

- **macOS**: quit Sayglyph, then run `/Applications/Sayglyph.app/Contents/MacOS/sayglyph-app` in Terminal.
- **Linux**: quit Sayglyph, then run `sayglyph-app` (`.deb`, `.rpm`) or the `.AppImage` file in a terminal.
- **Windows**: the app has no console window, so its log is not visible. Use the command line instead: `sayglyph-cli.exe doctor`, or dictate in a terminal with `sayglyph-cli.exe listen` after `$env:RUST_LOG="info"` in PowerShell.

Sayglyph runs only once: start it from the terminal after quitting it, otherwise the running copy just opens its window.

The audit log (`audit.jsonl` in the data folder, `sayglyph audit`) records events such as dictations and refusals, without text; see [DEPLOYMENT.md](enterprise/DEPLOYMENT.md#audit-log).

When you report a bug, include the output of `sayglyph doctor` and `sayglyph --version`, never recordings or history of real people: [issues](https://github.com/DamienDrash/sayglyph/issues). Security problems go privately to the address in [SECURITY.md](../SECURITY.md).
