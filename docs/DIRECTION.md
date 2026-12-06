# Direction

What Sayglyph intends to do over the next twelve months (December 2026 to December 2027), and what it will not do. The maintainer's working task list, in German and with evidence per item, is [ROADMAP.md](../ROADMAP.md); this page is the public summary. Plans can change; the [changelog](../CHANGELOG.md) records what actually shipped.

## Next: stable 1.0

1.0 is the first release with the [stability promise](STABILITY.md). It ships when all of these are done and a full round of automated end-to-end tests passes on the release candidate:

- **Signed automatic updates** for the macOS app, the Windows installer and the Linux AppImage, switchable off by policy.
- **Frozen interfaces**: command line, `--json` output, MCP tools, policy keys and the settings file, with contract tests, and tested upgrades from 0.2 (settings and encrypted database).
- **Accessibility**: usable with VoiceOver, NVDA and Orca and entirely by keyboard.
- **Threat model** covering Windows and Linux; **fuzz tests** for the policy parsers and the model-host protocol.
- **OpenSSF Best Practices** badge up to silver.
- **Troubleshooting and FAQ** for every system.
- **Long-running test** (hours, sleep, monitor, microphone and keyboard-layout changes) without memory growth.
- **Learning dictionary** from your corrections and **names from the focused field** as spelling hints (already on `main`, see the changelog).
- **Speed on Windows and Linux**: GPU (Vulkan) builds or a smaller default model, aiming for at most 2 seconds from releasing the key to text.

## After 1.0 (within the year)

- **Text while you speak** (streaming recognition), with a faster recognition model such as Parakeet.
- **Windows and Linux as well tried as macOS**: hand-tested on real desktops (X11, Wayland on GNOME and KDE) as users report back; Authenticode signing for Windows once it is funded.
- **More interface languages** beyond the current twelve.
- **More package managers and listings** (Homebrew, Scoop, winget, MCP registries are in place; others as they come).
- **Supply chain**: reproducible builds and signed tags.

## Not planned

These will not change in the coming year, and most of them never:

- **No cloud processing.** Audio and text stay on the device. No server, no sync, no account, no subscription, no licence check.
- **No telemetry, crash reporting or usage statistics.**
- **No microphone or insertion tools in the MCP server.** An AI assistant must never be able to listen in or type for you.
- **No storing of audio.**
- **No mobile apps** and no browser extension.
- **No meeting transcription and no screen capture**; Sayglyph is for dictation where your cursor is.
- **No paid features.** Sponsoring unlocks nothing in the app.
