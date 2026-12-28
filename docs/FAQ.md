# Frequently asked questions

Short answers with links to the details. Something not working? See [TROUBLESHOOTING.md](TROUBLESHOOTING.md).

## Privacy

**Does anything I say leave my computer?**
No. Recognition (Whisper) and clean-up (a local language model) run on your computer. Audio is held in memory for one dictation and never written to disk. There is no server, no account, no telemetry and no crash reporting.

**Then what does Sayglyph use the network for?**
Downloading models you start, from their publishers on Hugging Face, or from ModelScope or your organisation's mirror if you choose (the source sees your IP address, like any download), and, in the desktop app, checking at most once a day for a signed update on GitHub (`latest.json`, no identifier sent); an update is installed only when you click *Install and restart*. You can switch the check off in the settings (`update_check`), and organisations with the policy key `UpdatesEnabled`. If you choose an OpenAI-compatible server for the clean-up, it must run on your own computer: only loopback addresses (`127.0.0.1`, `::1`, `localhost`) are accepted. Details: [PRIVACY.md](PRIVACY.md).

**Does Sayglyph record when I am not holding the key?**
No. The microphone is open only while you hold the shortcut, or while hands-free is on.

**Does it log my keystrokes?**
No. The key listener only looks for your shortcut (and Esc and Space while you dictate) and stores nothing. How that works on each system, and what remains possible: [THREAT-MODEL.md](THREAT-MODEL.md).

**Where is my history, and who can read it?**
In an encrypted database (SQLCipher) on your computer, with a random key in the system's credential store: Keychain on macOS, Credential Manager on Windows, Secret Service on Linux. You can switch the history off or keep it for 1–3650 days. The audit log contains events and counts, never text.

## Using it offline

**Does Sayglyph work without internet?**
Yes, once the models are downloaded (about 3.1 GB for the default set on macOS, about 190 MB on Windows and Linux). Organisations can distribute the model files themselves and turn downloads off: [providing models without internet access](enterprise/DEPLOYMENT.md#providing-models-without-internet-access).

## Cost

**What does it cost?**
Nothing. Sayglyph is free and open source under MIT or Apache-2.0, for private, organisational and commercial use. There is no subscription and no licence check.

**What do sponsors get?**
Sponsoring unlocks nothing in the app: no paid features, no early builds. It pays for code signing, test machines and the AI quotas the project is built with.

## Models

**Which models does Sayglyph use?**

| Model | Use | Size | |
|---|---|---|---|
| Whisper large-v3-turbo (Q5) | speech recognition | 574 MB | default on macOS; 99 languages |
| Whisper large-v3-turbo | speech recognition | 1.6 GB | full precision |
| Whisper Small (Q5) | speech recognition | 190 MB | default on Windows and Linux; 99 languages |
| Whisper Base (Q5) | speech recognition | 60 MB | fastest Whisper, more mistakes |
| Whisper Small / Base | speech recognition | 488 / 148 MB | full precision |
| Parakeet TDT 0.6B v3 | speech recognition | 671 MB | faster on the processor; 25 European languages |
| Silero VAD v5 | voice activity detection | 0.9 MB | skips silence |
| Qwen3 4B (Q4_K_M) | clean-up and command mode | 2.5 GB | default on macOS; optional on Windows and Linux |
| Qwen2.5 1.5B (Q4_K_M) | clean-up and command mode | 1.1 GB | faster, weaker with self-corrections |

Every download is pinned to a fixed revision and checked against a SHA-256 hash.

**Where are models downloaded from?**
From Hugging Face by default. In Settings → Models (or `sayglyph models download --source …`) you can choose ModelScope or your organisation's mirror instead. Whatever the source, a file is accepted only if it matches the same pinned SHA-256; a mirror can be slow or missing a file, but it cannot give you different bytes.

**Can I use Sayglyph in mainland China?**
Mostly, yes. Recognition and clean-up run on your computer and need no network.

- *Models*: Hugging Face is usually not reachable from mainland China. Choose **ModelScope** (modelscope.cn) as the download source in Settings → Models, or run `sayglyph models download --source modelscope <id>`. ModelScope has byte-identical copies of the Whisper models, Silero VAD and both Qwen clean-up models. The **Parakeet** model has no identical copy there; use a Whisper model, or get Parakeet through your organisation's mirror. The Whisper copies on ModelScope are kept by a ModelScope user, not by the whisper.cpp project; if they disappear, the download fails (it can never install something else).
- *Updates and app downloads*: the update check and the installers come from GitHub, which may be slow or blocked. Switch the automatic check off in Settings → Updates if it only fails; install new versions by hand when GitHub is reachable, or have your organisation distribute them.
- *Organisations*: point Sayglyph at your own model mirror with the policy keys `ModelSource` and `ModelMirrorUrl` (an `https://` address laid out like Hugging Face), or distribute the model files yourself and switch downloads off: [enterprise/DEPLOYMENT.md](enterprise/DEPLOYMENT.md#download-source-and-model-mirror).

**How much memory do I need?**
On macOS 8 GB; 16 GB is recommended for the default clean-up model. On a Mac with 8 GB, choose Qwen2.5 1.5B. On Windows and Linux the models run on a graphics card with 6 GB or more if there is one ([details](PLATFORMS.md#graphics-card)), otherwise on the processor; there, smaller models or clean-up level *Light* (no language model) make it faster.

**Can I use my own model server?**
Yes, an OpenAI-compatible server on the same computer (Ollama, LM Studio, llama-server). Your organisation can turn this off.

## Languages

**Which languages can I dictate in?**
The 99 languages Whisper recognises. The language is detected per dictation by default; you can fix it in Settings. If you switch between two languages, give the second one its own shortcut there.

**Which languages is the app in?**
12: English, Chinese (Simplified), Hindi, Spanish, Arabic, French, Bengali, Portuguese, Russian, Indonesian, German and Bulgarian. The app language is independent of the dictation language.

## Systems

**Which systems are supported?**
macOS 13 or later on Apple silicon, Windows 10 and 11 on x64, and Linux with X11 or Wayland, all stable since 1.0 (Windows and Linux are newer and have seen less use on real desktops). What differs between them: [PLATFORMS.md](PLATFORMS.md).

**Is there a mobile app?**
No. Sayglyph also has no meeting notes and no screen context.

**Does the text appear while I speak?**
As a preview: the recording indicator shows the last words recognised so far, where the computer is fast enough (Settings → Dictation → *Live text*). The text is inserted into your app after you let go, from the full recognition.

**Is the clean-up the same on Windows and Linux?**
With a [graphics card](PLATFORMS.md#graphics-card) of 6 GB or more, yes. Without one, not from the start: on the processor the language model takes several seconds per dictation, so clean-up starts with rules (level *Light*): fillers, punctuation, dictionary, snippets and spoken commands. Self-corrections, tone and command mode need the language model; download it under Models and set the clean-up level to *Full*. Details: [speed on the processor](PLATFORMS.md#speed-on-the-processor).

## For organisations

**Can IT manage Sayglyph?**
Yes. The same policy keys come from a configuration profile (MDM) on macOS, Group Policy or the registry on Windows (ADMX template included), and a root-owned `/etc/sayglyph/policy.json` on Linux: history and retention, allowed models, downloads and their source (Hugging Face, ModelScope or an own mirror), the local endpoint, clean-up level, language, command mode, reading the selection, the learning dictionary, names from the field, updates, the audit log, the organisation's name and `BlockedApps`, the apps in which dictation is refused. Managed settings are marked in the app and cannot be changed there. Guide: [enterprise/DEPLOYMENT.md](enterprise/DEPLOYMENT.md).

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
