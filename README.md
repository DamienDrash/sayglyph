# Sayglyph

Local push-to-talk dictation for macOS, written in Rust. Hold Fn (🌐), speak,
release: the text is transcribed on your Mac and pasted into the app you are
typing in. No cloud, no account, no telemetry.

## Status

Early MVP: speech to text with whisper.cpp (Metal) and paste into the focused
app. LLM clean-up, per-app tone, dictionary, snippets and command mode are
planned (see `ROADMAP.md`).

## Build and run

```sh
cargo run --release -- model download        # 574 MB, SHA-256 verified
./scripts/bundle.sh                          # target/release/Sayglyph.app
open target/release/Sayglyph.app
```

The first start asks for three permissions under System Settings → Privacy &
Security: Microphone, Input Monitoring (Fn key) and Accessibility (paste).
Set System Settings → Keyboard → "Press 🌐 key to" → "Do nothing", so Fn does
not open the emoji picker.

## Command line

```text
sayglyph                    run the menu bar app
sayglyph model list         list speech models
sayglyph model download [ID]
sayglyph transcribe FILE    transcribe a WAV file
sayglyph try SECONDS        record from the microphone and print the text
```

Settings for now come from the environment: `SAYGLYPH_MODEL`, `SAYGLYPH_LANG`
(`de`, `en`, … or `auto`) and `SAYGLYPH_VOCAB` (names and terms).

## Privacy

Audio stays in memory and is dropped after transcription. The only network
access is the explicit model download from a pinned Hugging Face revision,
checked against a SHA-256 before use.
