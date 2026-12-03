# Contributing to Sayglyph

Thank you! Helpful contributions: bug reports with `sayglyph doctor` output, app category mappings, translations, and clean-up examples where the result was wrong (with invented text, never real dictations).

## Building

Requirements: macOS 13+ on Apple silicon, Rust ≥ 1.89 (rustup installs the exact version in `rust-toolchain.toml`), Xcode command line tools, CMake, Node.js 22.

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
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cd app && npm run check && npm run build
scripts/e2e-live.sh               # live test; needs a desktop session, models and permissions
```

Warnings count as errors. CI runs the same checks on macOS, Windows and Linux for every pull request ([`ci.yml`](.github/workflows/ci.yml)), plus CodeQL and a check of the sign-offs.

## Tests

This is a rule, not a wish:

- **New functionality comes with automated tests** in the same pull request: unit or integration tests in `cargo test --workspace`, contract snapshots when it touches a [stable interface](docs/STABILITY.md), a locale key in every language when it adds text. A pull request that adds a feature without tests is not merged.
- **Every bug fix comes with a regression test** that fails without the fix, unless the bug can only be reproduced by hand (hardware, a desktop session, timing); then the pull request says why and how it was checked.
- What cannot run in CI (microphone, real key presses, insertion into another app) is covered by the live end-to-end tests (`scripts/e2e-live.sh`, `scripts/e2e-app.sh`), run before each release.
- [Coverage](.github/workflows/coverage.yml) of the Rust code (lines, `cargo llvm-cov`, on Linux) is measured in CI and shown in the run summary. The workflow fails below a minimum (`MIN_LINES`, at least 80 %), which is raised to the value reached, rounded down, whenever it goes up; it is never lowered to make a pull request pass. To see it locally: `cargo llvm-cov --workspace --exclude sayglyph-app --summary-only`.
- Left out of the measurement, and only these, because CI has no microphone, display, keyboard or speech model: the desktop app crate (`app/src-tauri`, needs a webview and a desktop session); `crates/core/src/stt.rs` and `stt_parakeet.rs` (whisper.cpp and sherpa-onnx inference, need a speech model of 60 MB or more; which model recognises, the language rule and the splitting of long audio are in `speech.rs`, which is measured); `crates/core/src/context_linux.rs`, `hotkey_linux.rs` and `insert_linux.rs` (X11, Wayland, evdev, desktop portals, clipboard). All of these are covered by the live end-to-end tests; their pure functions keep their unit tests, which run in CI. Adding a file to this list needs the same kind of reason, written here and in the workflow.
- Tests never use the network, the real keychain or real data: they run with `SAYGLYPH_HOME` in a temporary folder, a test database key (`SAYGLYPH_DB_KEY`), `SAYGLYPH_POLICY_FILE`, and for downloads a server on 127.0.0.1 (`SAYGLYPH_MODEL_URL_BASE`). These variables are read only by test builds.

## Coding standards

- **Rust:** [rustfmt](https://github.com/rust-lang/rustfmt) with its default style and the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/); [Clippy](https://doc.rust-lang.org/clippy/) with all default lints as errors. `unsafe` only at operating-system or C-library boundaries, kept small; new `unsafe` blocks state their invariant in a `// SAFETY:` comment.
- **Svelte and TypeScript:** TypeScript `strict`, `svelte-check` without warnings; Svelte 5 runes; no UI framework; every user-visible string in `app/src/locales/`.
- **Shell:** `set -euo pipefail`, quoted variables.
- **Text and docs:** English, short sentences, no marketing words; the changelog follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

CI enforces the formatting and lint rules (`cargo fmt --check`, `cargo clippy -D warnings`, `svelte-check --fail-on-warnings`); review covers the rest.

## What a pull request needs

- One topic per pull request; a description of what and why.
- The checks above green, tests as described, an entry under `## Unreleased` in `CHANGELOG.md` for user-visible changes.
- Every commit signed off ([DCO](#developer-certificate-of-origin)).
- No new network access, no dictated text in logs or fixtures, and no weaker security default (see the rules below).
- New dependencies only when they are maintained, licensed compatibly (checked by [REUSE](.github/workflows/reuse.yml) and the [NOTICE](NOTICE)) and worth their size; lock files updated in the same commit.

The maintainer reviews every pull request ([GOVERNANCE.md](GOVERNANCE.md)).

## Developer Certificate of Origin

Sayglyph uses the [Developer Certificate of Origin 1.1](https://developercertificate.org) (DCO) instead of a contributor licence agreement. By adding a `Signed-off-by` line to a commit you certify that you wrote the change or otherwise have the right to submit it under the project's licences (MIT OR Apache-2.0), as set out in the DCO.

Sign off each commit with `git commit -s`; git adds the line from your configured name and e-mail:

```text
Signed-off-by: Jane Doe <jane@example.com>
```

The e-mail must match the commit's author e-mail (a GitHub `noreply` address is fine). Forgot it? `git commit --amend -s` for the last commit, `git rebase --signoff main` for all commits of your branch, then force-push. The [DCO check](.github/workflows/dco.yml) runs on every pull request; commits by Dependabot are exempt.

## Rules that are not negotiable

- **Local only.** No code path may send audio, text, settings or usage anywhere. The only network access is a model download from the pinned catalogue, the signed update check on GitHub (no identifier) and a loopback LLM endpoint.
- **No dictated text in logs**, the audit log, test fixtures or screenshots.
- **The MCP server never gets microphone or insertion tools.**
- **Security first:** when a design choice affects security, take the safer option.

## Translations

The app is translated into twelve languages, including Arabic from right to left. UI strings live in `app/src/locales/<lang>.json`; `npm run check:i18n` checks that every language has the same keys, and the build fails if one is missing. Every new string needs a value in every language; a careful machine translation is fine as a first version, corrections by native speakers are welcome.

## Conduct

See [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md). By contributing you agree that your contribution is published under MIT OR Apache-2.0.
