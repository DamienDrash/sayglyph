# Direction

What Sayglyph intends to do over the next twelve months (December 2026 to December 2027), and what it will not do. The maintainer's working task list, in German and with evidence per item, is [ROADMAP.md](../ROADMAP.md); this page is the public summary. Plans can change; the [changelog](../CHANGELOG.md) records what actually shipped.

## Done: stable 1.0

1.0 shipped on 3 December 2026, the first release with the [stability promise](STABILITY.md): signed automatic updates, frozen interfaces with contract tests, accessibility, a threat model for all three systems, fuzz tests, OpenSSF Best Practices up to silver, reproducible builds of the command line and the model host, the learning dictionary, live text in the recording indicator, and Parakeet as a second speech engine. 1.1 (7 December 2026) added a choice of model download source. Details: [changelog](../CHANGELOG.md).

## Next (within the year)

- **Speed on Windows and Linux**: packages that use the graphics card, aiming for at most 2 seconds from releasing the key to text. Until then the released packages use the processor and clean up by rules; a [GPU build](PLATFORMS.md#gpu-builds) is do-it-yourself.
- **Windows and Linux as well tried as macOS**: hand-tested on real desktops (X11, Wayland on GNOME and KDE) as users report back; Authenticode signing for Windows once it is funded.
- **More interface languages** beyond the current twelve.
- **More package managers and listings** (Homebrew, Scoop and MCP registries are in place, winget is in review; others as they come).
- **Supply chain**: signed tags.

## Not planned

These will not change in the coming year, and most of them never:

- **No cloud processing.** Audio and text stay on the device. No server, no sync, no account, no subscription, no licence check.
- **No telemetry, crash reporting or usage statistics.**
- **No microphone or insertion tools in the MCP server.** An AI assistant must never be able to listen in or type for you.
- **No storing of audio.**
- **No mobile apps** and no browser extension.
- **No meeting transcription and no screen capture**; Sayglyph is for dictation where your cursor is.
- **No paid features.** Sponsoring unlocks nothing in the app.
