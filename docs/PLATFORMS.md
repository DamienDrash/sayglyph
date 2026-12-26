# Platforms

Sayglyph runs on macOS, Windows and Linux. Recognition and clean-up run on your computer on every platform: no account, no cloud, no telemetry. This page lists what differs between them.

| | macOS | Windows | Linux |
|---|---|---|---|
| Versions | macOS 13 or later, Apple silicon | Windows 10 or 11, x64 | X11 or Wayland desktops with glibc 2.35 or later (Ubuntu 22.04, Debian 12, Fedora 38 and later) |
| Download | `.dmg` | `.exe` (NSIS, per user) or `.msi` | `.deb`, `.rpm` or `.AppImage` |
| Dictation shortcut (default) | hold **fn** | hold **right Ctrl** | hold **right Ctrl** (X11); **Ctrl+Shift+Space** on Wayland, set by the desktop |
| Command mode | shortcut + the first of ⌃, ⌥, ⇧ it does not use | shortcut + **Shift** (right Ctrl+Shift) | as Windows; on Wayland a second shortcut of the desktop |
| Speech model on | GPU (Metal) | [graphics card](#graphics-card) (Vulkan) if there is one with 6 GB, else processor | as Windows |
| New installations start with | Whisper Large v3 Turbo (Q5), clean-up with the local model, live text | without a graphics card: Parakeet if it knows your languages, else Whisper Small (Q5), clean-up by rules, live text once fast enough; with one: as macOS | as Windows |
| Lives in | menu bar | notification area (system tray) | system tray (needs AppIndicator support, see below) |
| Database key in | Keychain | Credential Manager | Secret Service (GNOME Keyring, KWallet, KeePassXC) |
| Organisation policy | configuration profile | Group Policy / registry | `/etc/sayglyph/policy.json` |

## Install

### macOS

Open the `.dmg` and drag Sayglyph into Applications. macOS asks once for the microphone, Input Monitoring and Accessibility; the onboarding walks you through them.

### Windows

Run `Sayglyph_<version>_x64-setup.exe` (installs for your user, no administrator rights) or deploy `Sayglyph_<version>_x64_en-US.msi` with your software distribution tool. Sayglyph needs the WebView2 runtime, which Windows 11 includes; on Windows 10 the installer downloads it once.

**The Windows builds are not signed.** Windows SmartScreen therefore warns the first time you run the installer:

1. "Windows protected your PC" appears. Click **More info**.
2. Check that the publisher reads "Unknown publisher" and the file name is the one you downloaded, then click **Run anyway**.

If the download was blocked by the browser, choose **Keep** (Edge: "…" → Keep → Show more → Keep anyway). Alternatively right-click the downloaded file → **Properties** → tick **Unblock** → OK before running it. Compare the file with `SHA256SUMS` from the release first (`Get-FileHash .\Sayglyph_<version>_x64-setup.exe` in PowerShell) and check its provenance with `gh attestation verify <file> --repo DamienDrash/sayglyph`.

The only permission Windows asks for is the microphone: Settings → Privacy & security → Microphone → "Let desktop apps access your microphone" must be on. The onboarding opens that page when it is off.

### Linux

- Debian, Ubuntu: `sudo apt install ./sayglyph_<version>_amd64.deb`
- Fedora, openSUSE: `sudo dnf install ./sayglyph-<version>-1.x86_64.rpm`
- Any distribution: `chmod +x Sayglyph_<version>_amd64.AppImage` and run it (needs FUSE 2: `libfuse2`).

The packages pull in the tray library (libayatana-appindicator), xkbcommon, ALSA and xdg-desktop-portal. On GNOME, the tray icon needs the "AppIndicator and KStatusNotifierItem Support" extension (preinstalled on Ubuntu). The database key needs a running Secret Service (GNOME Keyring or KWallet; most desktops start one at login).

Sayglyph never asks for root and never changes device permissions.

## The shortcut

Hold the shortcut, speak, let go: the text is inserted where you type. Double-tap it for hands-free; press it again to stop.

**Rules on Windows and Linux.** Up to three keys with at least one of Ctrl, Alt or Shift. Refused, with the reason: the fn key (handled by the keyboard itself, never seen by the computer), the Windows/Super key alone or with a key, Shift alone or left Ctrl alone (typing and app shortcuts), Ctrl or Ctrl+Shift with a letter or digit (app commands), Esc, Return, Tab, Delete, Caps Lock, arrows, Home, End, Page Up/Down, and shortcuts the system uses: Alt+F4, Alt+Space, Alt+\`, Ctrl+Space (input method), Alt+Shift (input language); on Windows Alt alone (menu) and Ctrl+Alt with a character (that is AltGr); on Linux Super alone (overview), Alt+F1 … F3, F7, F8, F10, Ctrl+Alt+T/L/D/Space and Ctrl+Alt with a function key (virtual terminals). Suggestions: right Ctrl, Ctrl+Alt, Ctrl+Shift+Space. The macOS rules are unchanged.

**A second language.** Settings → Language → *Second language* adds a second shortcut that dictates in a language of its own. The same rules apply, and the two shortcuts must not overlap: pressing one may not be, or pass through, the other or its command mode.

A settings file copied from a Mac that still says fn switches to right Ctrl on Windows and Linux.

### Windows

A low-level keyboard hook sees key codes only (never characters), keeps nothing, and needs no permission. It stops the shortcut's own key (for example the space of Ctrl+Shift+Space) from also reaching the app.

Windows keeps the keys typed into apps that run **as administrator** away from normal apps: in those windows the shortcut does nothing unless Sayglyph also runs as administrator. On the secure desktop (lock screen, UAC prompt, Ctrl+Alt+Del) nothing reaches Sayglyph at all, and it inserts nothing there.

### Linux with X11

XInput2 raw key events: every shortcut works, including modifier keys alone (right Ctrl). A shortcut with a key (Ctrl+Shift+Space) is grabbed, so the key does not also reach the app.

### Linux with Wayland

Wayland gives no app the keyboard, by design. Sayglyph registers two shortcuts with the desktop through the xdg-desktop-portal **GlobalShortcuts** interface: "Dictate" and "Command mode". The desktop asks once and owns the key: change it in the desktop's keyboard settings (GNOME 48 or later, KDE Plasma 5.27 or later, Hyprland). Sayglyph suggests your chosen shortcut; a modifier key alone (right Ctrl) cannot be a portal shortcut, so it suggests Ctrl+Shift+Space instead. Esc and Space while holding are not available there: cancel from the tray menu, double-tap for hands-free. With a second language, a third shortcut, "Dictate in the second language", is registered; the desktop asks again when you switch it on.

**evdev (opt-in, for compositors without the portal).** `SAYGLYPH_KEYS=evdev` reads `/dev/input/event*` directly. It works on any compositor but only for members of the `input` group — a group that can read every keystroke of the machine, so add yourself (`sudo usermod -aG input $USER`, log in again) only if you accept that. `SAYGLYPH_KEYS=x11` and `SAYGLYPH_KEYS=portal` force the other listeners.

## Inserting text

The default is paste: the text goes onto the clipboard, Sayglyph presses the paste key and puts your previous clipboard back.

- **Windows**: Ctrl+V. Every clipboard format is saved and restored (text, rich text, HTML, files, images). The dictated text is marked so that it stays out of clipboard history (Win+V), the cloud clipboard and clipboard monitors. "Type" sends the text as Unicode key events instead.
- **Linux, X11**: Ctrl+V through XTest (Ctrl+Shift+V in terminals). The previous clipboard is restored when it was text or an image; other formats (rich text, file lists) are not. The dictated text carries the password-manager hint that Klipper, GPaste and CopyQ use to keep it out of their history.
- **Linux, Wayland**: the clipboard works through the data-control protocol (or XWayland). For the paste key Sayglyph tries, in this order, `wtype` (Sway, Hyprland and other wlroots compositors), `ydotool` (needs its daemon) and the **RemoteDesktop** portal (GNOME, KDE: the desktop asks once whether Sayglyph may send keyboard input; the onboarding shows this as "Keyboard input"). If none works, the text stays on the clipboard and Sayglyph tells you to paste it. "Type" needs `wtype`.

Sayglyph inserts nothing into password fields on macOS and Windows (UI Automation `IsPassword`) and nothing while the screen is locked. **Linux does not tell apps which field is a password field**, so there Sayglyph only refuses while the session is locked (logind `LockedHint`); do not dictate into password fields on Linux.

## Per-app styles and command mode

Styles per app use the focused app: its executable on Windows (for example `outlook.exe` → Email, `slack.exe` → Work) and its window class on Linux with X11. **Wayland does not tell apps which window has the focus**, so per-app styles fall back to "Other" there, and an organisation's `BlockedApps` list refuses dictation in every app there (Sayglyph cannot tell that the focused app is not a blocked one).

Command mode reads the selected text through UI Automation on Windows and from the primary selection on Linux. On Linux the primary selection may still hold an earlier selection when nothing is selected now; select the text you want changed right before you speak.

## Recording indicator

The pill appears at the top centre of the monitor under the mouse pointer (or at the bottom, per Settings), above other windows, without taking the focus and letting clicks through. On Wayland the desktop decides where windows go; most compositors put it at the top centre, some (GNOME) in the centre of the screen.

Sounds: macOS plays system sounds; Windows and Linux play short generated tones through the default output device.

Screen reader announcements of the result ("Inserted 12 words") exist on macOS only; on Windows and Linux the indicator shows them visually.

## Files

| | Windows | Linux |
|---|---|---|
| Data (settings, history, models) | `%APPDATA%\Sayglyph\Sayglyph\data` | `~/.local/share/sayglyph` |
| Database key | Credential Manager, entry "Sayglyph" | Secret Service, service "Sayglyph" |

`SAYGLYPH_HOME` moves the data folder on every platform.

Transcribing a file accepts WAV everywhere; other formats need `ffmpeg` on the `PATH` on Windows and Linux (macOS converts them itself).

## Speed on the processor

Without a [graphics card](#graphics-card), Windows and Linux run the models on the processor. The goal is at most 2 seconds from releasing the shortcut to the text for 10 seconds of speech on a 4–8 core laptop. Measured ([latency notes](research/2026-12-02-latency.md)), the default models of the Mac do not reach that there: Whisper Large v3 Turbo takes 10–20 s for 10 s of speech on the processor, the clean-up model Qwen3 4B another 7–15 s. So computers without a graphics card start with:

- **[Parakeet](#parakeet)** (670 MB), recommended in onboarding if it knows all your likely languages: the dictation language or, with *Automatic*, those of your system and of Sayglyph.
- **Whisper Small (Q5)** (190 MB) otherwise: about 2 s for 10 s of speech on 4 cores, good for English and the large European languages. *Whisper Base (Q5)* (60 MB) takes under 1 s but makes more mistakes; Large v3 Turbo stays available for accuracy over speed. Choose under Models.
- **Clean-up by rules** (fillers, dictionary, snippets, spoken commands). The local language model can be switched on in Settings → Clean-up; on the processor it adds several seconds per dictation.
- **Half the logical cores** for recognition (at least 4, at most 8): whisper.cpp's threads wait for each other at every step, so a second thread on a hyper-threaded core or on a busy core slows it down instead of up.
- **Live text** only after a dictation showed that recognition runs faster than 0.3 × real time on this computer.

Settings that were saved before keep their values.

### Parakeet

**Parakeet TDT 0.6B v3** (NVIDIA, 670 MB) is a second speech engine, in every released build. On the processor it is 2–5 × faster than Whisper Small (0.4–1.2 s for 5–10 s of speech, measured under load) and about as accurate in English and German ([measurements](research/2026-12-03-parakeet.md)). It knows 25 European languages: Bulgarian, Croatian, Czech, Danish, Dutch, English, Estonian, Finnish, French, German, Greek, Hungarian, Italian, Latvian, Lithuanian, Maltese, Polish, Portuguese, Romanian, Russian, Slovak, Slovenian, Spanish, Swedish and Ukrainian.

- Choose it under Models. For a dictation language it does not know, an installed Whisper model recognises instead; with *Automatic*, speech that turns out to be in another language is recognised again with that Whisper model. The Models screen says which one.
- It takes no hints from the dictionary while listening; dictionary spellings are applied to the text afterwards.
- With 30 recordings of people in each of five languages on x86 processors, it made fewer mistakes than Whisper Small in German, French and Russian and about as many in English and Portuguese, in a third to a tenth of the time.
- It dropped single words in two longer samples where Whisper did not. If that happens to you, choose a Whisper model under Models.

#### Parakeet libraries

Parakeet runs on [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) with ONNX Runtime, linked statically (cargo feature `parakeet`). `scripts/sherpa-onnx.sh` downloads the official prebuilt libraries of the pinned sherpa-onnx release for this platform (macOS arm64, Windows x64, Linux x64), checks their SHA-256 and unpacks them into `target/sherpa-onnx/lib`; `.cargo/config.toml` points the build there, so the build itself never downloads anything. Building from source:

```sh
scripts/sherpa-onnx.sh
cargo build --release -p sayglyph --features parakeet
cd app && npx tauri build --features parakeet
```

Without the feature, nothing of this is needed, and choosing Parakeet makes a Whisper model recognise instead. Updating sherpa-onnx: raise the exact version of the `sherpa-onnx` crate in `crates/core/Cargo.toml`, then put the new release's version and the SHA-256 of each archive (the `digest` GitHub lists for the release asset, checked against a download) into the script.

<a id="gpu-builds"></a>

## Graphics card

The Windows and Linux packages carry a Vulkan back end next to the processor's. When Sayglyph first loads a model or sets the defaults of a new installation, it asks the graphics drivers which devices there are and decides once per run:

- **Used**: a graphics card of its own with at least 6 GB of memory (enough for both default models) and a Vulkan 1.2 driver. With several, the one with the most memory; the others get no work.
- **Not used unless you ask**: a graphics unit inside the processor, a card with less memory, and the virtual cards of virtual machines. It is not measured whether they are faster than the processor.
- **Never used**: software devices such as llvmpipe and SwiftShader, which are the processor again, only slower.

Everything else runs on the processor, with the [defaults for it](#speed-on-the-processor). No Vulkan driver is needed to start Sayglyph. With a card, new installations start with the Mac's defaults: Large v3 Turbo, clean-up with the local language model and live text. Settings that were saved before keep their values, also when a card is added or removed; Models marks the speech model recommended for this computer.

`sayglyph doctor` says in the line *Models run on* what is used. The variable `SAYGLYPH_GPU` changes the decision: `off` keeps everything on the processor, `on` also accepts the devices of the second group.

If the card fails, the processor takes over. The devices are listed in a separate process, so a broken driver cannot stop the app. If loading the speech model on the card ends the app twice in a row, Sayglyph leaves the card alone until its driver or Sayglyph is updated. If the language model fails on the card, the processor answers and runs it until the next start; if the card does not answer in time, that one dictation gets the clean-up by rules.

How much faster a card is has not been measured for these packages: the project's test machines have none. CI checks that the packages build, start without Vulkan, stay on the processor without a card, and that through Vulkan on a software device recognition gives the same text and the language model the same words as on the processor (capitals and commas can differ) ([gpu.yml](../.github/workflows/gpu.yml)). Reports are welcome.

### Building with Vulkan

`scripts/vulkan-sdk.sh` builds the headers and the shader compiler from pinned commits into `target/vulkan-sdk` (a few minutes, needs git, CMake, Python 3 and a C++ compiler); the LunarG SDK is not needed. Then, as the release does:

```sh
scripts/vulkan-sdk.sh
scripts/sidecars.sh --features sayglyph/vulkan,sayglyph-model-host/vulkan
cd app && npm ci && npx tauri build --features vulkan
```

On Windows, first set `CMAKE_GENERATOR` to `Ninja` (Visual Studio's CMake component contains it) and `CARGO_TARGET_DIR` to a short folder such as `D:\t`; the installers are then in its `release\bundle`. ggml's build nests two CMake projects: with MSBuild, the paths pass 260 characters.

`target/vulkan-sdk` also holds an empty library in place of the Vulkan loader. The program must not depend on the loader, so `crates/gpu/src/loader.c` defines the four functions ggml links directly and opens the real loader at run time. If an update of whisper.cpp or llama.cpp links another function, the build fails with its name: add it there. Updating the headers and shaderc: change the commits in the script; the revisions of glslang, SPIRV-Headers and SPIRV-Tools are those in shaderc's `DEPS` file.

### Building with CUDA

NVIDIA cards can also use CUDA. That needs the [CUDA toolkit](https://developer.nvidia.com/cuda-downloads) at build time and always uses the card:

```sh
scripts/sidecars.sh --features sayglyph-model-host/cuda
cd app && npm ci && npx tauri build --features cuda
```

The installers are in `target/release/bundle/`. Your own build is not code-signed. It still looks for updates to the official releases, and installing one would replace it with the package described above: switch off *Check for updates automatically* in Settings → Updates and build again for a new version.

## Organisation policy

The same thirteen keys as on macOS ([Deploying Sayglyph](enterprise/DEPLOYMENT.md#policy-keys)) are read from:

- **Windows**: `HKLM\Software\Policies\Sayglyph`, then `HKCU\Software\Policies\Sayglyph` (machine values win). Booleans and numbers are DWORDs, strings REG_SZ, `AllowedModels` and `BlockedApps` a REG_MULTI_SZ or a subkey with one value per entry. Import [`packaging/windows/Sayglyph.admx`](../packaging/windows/Sayglyph.admx) and `en-US/Sayglyph.adml` into `C:\Windows\PolicyDefinitions` (or the central store) to set them with Group Policy; Intune can ingest the same ADMX.
- **Linux**: `/etc/sayglyph/policy.json` with the same keys ([example](../packaging/linux/policy.example.json)). The file and `/etc/sayglyph` must belong to root and must not be writable by group or others (`chown -R root:root /etc/sayglyph; chmod 755 /etc/sayglyph; chmod 644 /etc/sayglyph/policy.json`); otherwise any user could have written it, and Sayglyph refuses it and says so. A refused or malformed policy blocks dictation, downloads and the update check until it is fixed (fail closed; [details](enterprise/DEPLOYMENT.md#policy-keys)).

`SAYGLYPH_POLICY_FILE` is honoured only by debug builds, on every platform, so users cannot replace the organisation's policy with their own file.
