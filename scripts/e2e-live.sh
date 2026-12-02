#!/usr/bin/env bash
# Live end-to-end test on this Mac (see crates/core/tests/e2e_live.rs).
# Uses a throwaway home folder and database key; models are linked from the
# normal model folder. Needs Accessibility + Input Monitoring for the shell.
set -euo pipefail
cd "$(dirname "$0")/.."
models="${SAYGLYPH_MODELS:-$HOME/Library/Application Support/dev.Sayglyph.Sayglyph/models}"
work="$(mktemp -d /tmp/sayglyph-e2e.XXXXXX)"
trap 'rm -rf "$work"' EXIT
ln -s "$models" "$work/models"
say -v Anna -o "$work/speech.wav" --data-format=LEI16@16000 \
  "Äh, wir treffen uns am Dienstag, nein, ich meine am Mittwoch um drei Uhr. Ähm, bring bitte die Präsentation von Seigliff mit."
cargo build --release -p sayglyph-model-host -p sayglyph
export SAYGLYPH_HOME="$work" SAYGLYPH_E2E_AUDIO="$work/speech.wav"
export SAYGLYPH_DB_KEY="$(openssl rand -hex 32)"
# Dictionary entries for the brand name, as a user would add them.
./target/release/sayglyph dict add Sayglyph --heard-as Seigliff >/dev/null
./target/release/sayglyph dict add Sayglyph --heard-as Saygliff >/dev/null
# test-hooks: the optimised test finds sayglyph-llm in target/release.
cargo test --release -p sayglyph-core --features test-hooks --test e2e_live -- --ignored --nocapture "$@"
