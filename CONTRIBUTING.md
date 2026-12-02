# Contributing to Sayglyph

Thank you! Helpful contributions: bug reports with `sayglyph doctor` output, app category mappings, translations, and clean-up examples where the result was wrong (with invented text, never real dictations).

## Building

Requirements: macOS 13+ on Apple silicon, Rust ≥ 1.89, Xcode command line tools, CMake, Node.js 22.

```bash
cargo build --workspace
cargo run -p sayglyph -- models download whisper-large-v3-turbo-q5
cargo run -p sayglyph -- models download silero-vad-v5
cargo run -p sayglyph -- models download qwen3-4b
cargo run -p sayglyph -- doctor

cd app && npm ci && npm run build && cd ..
scripts/build-app.sh              # Sayglyph.app and .dmg in target/release/bundle
```

To look at the interface without the Rust backend: `cd app && npm run preview:mock` serves it at http://localhost:1430 with invented sample data.

## Checks before a pull request

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd app && npm run check && npm run build
scripts/e2e-live.sh               # live test; needs a desktop session, models and permissions
```

New functionality and bug fixes come with tests in the same pull request. Warnings count as errors.

## Rules that are not negotiable

- **Local only.** No code path may send audio, text, settings or usage anywhere. The only network access is a model download from the pinned catalogue and a loopback LLM endpoint.
- **No dictated text in logs**, the audit log, test fixtures or screenshots.
- **The MCP server never gets microphone or insertion tools.**
- **Security first:** when a design choice affects security, take the safer option.

## Translations

UI strings live in `app/src/locales/<lang>.json`; `npm run check:i18n` checks that every language has the same keys.

## Conduct

See [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md). By contributing you agree that your contribution is published under MIT OR Apache-2.0.
