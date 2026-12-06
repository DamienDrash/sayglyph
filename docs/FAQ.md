# Frequently asked questions

Short answers with links to the details. Something not working? See [TROUBLESHOOTING.md](TROUBLESHOOTING.md).

## Privacy

**Does anything I say leave my computer?**
No. Recognition (Whisper) and clean-up (a local language model) run on your computer. Audio is held in memory for one dictation and never written to disk. There is no server, no account, no telemetry and no crash reporting.

**Then what does Sayglyph use the network for?**
Downloading models you start, from their publishers on Hugging Face (which sees your IP address, like any download), and, in the desktop app, checking at most once a day for a signed update on GitHub (`latest.json`, no identifier sent); an update is installed only when you click *Install and restart*. You can switch the check off in the settings (`update_check`), and organisations with the policy key `UpdatesEnabled`. If you choose an OpenAI-compatible server for the clean-up, it must run on your own computer: only loopback addresses (`127.0.0.1`, `::1`, `localhost`) are accepted. Details: [PRIVACY.md](PRIVACY.md).

**Does Sayglyph record when I am not holding the key?**
No. The microphone is open only while you hold the shortcut, or while hands-free is on.

**Does it log my keystrokes?**
No. The key listener only looks for your shortcut (and Esc and Space while you dictate) and stores nothing. How that works on each system, and what remains possible: [THREAT-MODEL.md](THREAT-MODEL.md).

**Where is my history, and who can read it?**
In an encrypted database (SQLCipher) on your computer, with a random key in the system's credential store: Keychain on macOS, Credential Manager on Windows, Secret Service on Linux. You can switch the history off or keep it for 1–3650 days. The audit log contains events and counts, never text.

## Using it offline

**Does Sayglyph work without internet?**
Yes, once the models are downloaded (about 3.1 GB for the default set). Organisations can distribute the model files themselves and turn downloads off: [providing models without internet access](enterprise/DEPLOYMENT.md#providing-models-without-internet-access).

## Cost

**What does it cost?**
Nothing. Sayglyph is free and open source under MIT or Apache-2.0, for private, organisational and commercial use. There is no subscription and no licence check.

**What do sponsors get?**
Sponsoring unlocks nothing in the app: no paid features, no early builds. It pays for code signing, test machines and the AI quotas the project is built with.

## Models

**Which models does Sayglyph use?**

| Model | Use | Size | |
|---|---|---|---|
| Whisper large-v3-turbo (Q5) | speech recognition | 574 MB | default; 99 languages |
| Whisper large-v3-turbo | speech recognition | 1.6 GB | full precision |
| Whisper Small / Base | speech recognition | 488 / 148 MB | faster, less accurate with names and accents |
| Silero VAD v5 | voice activity detection | 0.9 MB | skips silence |
| Qwen3 4B (Q4_K_M) | clean-up and command mode | 2.5 GB | default |
| Qwen2.5 1.5B (Q4_K_M) | clean-up and command mode | 1.1 GB | faster, weaker with self-corrections |

Every download is pinned to a fixed revision and checked against a SHA-256 hash.

**How much memory do I need?**
On macOS 8 GB; 16 GB is recommended for the default clean-up model. On a Mac with 8 GB, choose Qwen2.5 1.5B. On Windows and Linux the released builds run the models on the processor; smaller models or clean-up level *Light* (no language model) make it faster, and builds for a graphics card can be made from source ([GPU builds](PLATFORMS.md#gpu-builds)).

**Can I use my own model server?**
Yes, an OpenAI-compatible server on the same computer (Ollama, LM Studio, llama-server). Your organisation can turn this off.

## Languages

**Which languages can I dictate in?**
The 99 languages Whisper recognises. The language is detected per dictation by default; you can fix it in Settings.

**Which languages is the app in?**
12: English, Chinese (Simplified), Hindi, Spanish, Arabic, French, Bengali, Portuguese, Russian, Indonesian, German and Bulgarian. The app language is independent of the dictation language.

## Systems

**Which systems are supported?**
macOS 13 or later on Apple silicon, Windows 10 and 11 on x64, and Linux with X11 or Wayland, all stable since 1.0 (Windows and Linux are newer and have seen less use on real desktops). What differs between them: [PLATFORMS.md](PLATFORMS.md).

**Is there a mobile app?**
No. Sayglyph also has no text that streams while you speak, no meeting notes and no screen context.

## For organisations

**Can IT manage Sayglyph?**
Yes. The same policy keys come from a configuration profile (MDM) on macOS, Group Policy or the registry on Windows (ADMX template included), and a root-owned `/etc/sayglyph/policy.json` on Linux: history and retention, allowed models, downloads, the local endpoint, clean-up level, language, command mode, reading the selection, the learning dictionary, names from the field, updates, the audit log, the organisation's name and `BlockedApps`, the apps in which dictation is refused. Managed settings are marked in the app and cannot be changed there. Guide: [enterprise/DEPLOYMENT.md](enterprise/DEPLOYMENT.md).

**Is there an audit log?**
Yes, `audit.jsonl` in the data folder: one line per event (dictations, refusals, model downloads, resets) with metadata such as app category, word count and timings, never text. `sayglyph audit` prints the latest entries.

**Does Sayglyph add a processor in the GDPR sense?**
No. Data is processed only on the device.

## AI assistants (MCP)

**What can an AI assistant do with Sayglyph?**
Through `sayglyph mcp` it can clean up text the Sayglyph way, transcribe audio files you name by absolute path, read your stats, and read or maintain your dictionary and snippets. With the history on, it can also search it, unless you start the server with `--no-history`; `--read-only` removes every tool that changes something.

**What can it not do?**
Start the microphone, type or paste into other apps, change settings, delete the history or reach the network. It can accept or dismiss dictionary suggestions and remove dictionary entries and snippets, unless started with `--read-only`. Note that what a tool returns goes to your assistant's provider. Details: [MCP.md](MCP.md).

## Comparison

**How does Sayglyph compare with other dictation apps?**
See [COMPARISON.md](COMPARISON.md): prices, platforms, where audio is processed and policy features, each with its source.

## Versions

**Will my settings and scripts keep working after an update?**
What is covered by semantic versioning from 1.0: see [STABILITY.md](STABILITY.md). Changes per version are in the [changelog](../CHANGELOG.md).

## Reporting problems

**Where do I report a bug?**
In the [issues](https://github.com/DamienDrash/sayglyph/issues). Include the output of `sayglyph doctor` and `sayglyph --version`; never attach recordings or the history of real people.

**Where do I report a security problem?**
Privately, as described in [SECURITY.md](../SECURITY.md), not as a public issue.
