#!/usr/bin/env bash
# Soak test: thousands of dictations through the engine, checking that memory,
# threads and file descriptors do not grow (crates/core/examples/soak.rs).
# No microphone, no key listener, nothing typed into other apps: the test hooks
# replay speech files in real time and write the text into a file. Runs under
# `nice -n 10` and paces itself (one dictation every few seconds), so it can run
# for hours on a machine that is in use.
#
#   scripts/soak.sh [--minutes 120 | --cycles N] [--cleanup] [other soak options]
#
# SAYGLYPH_MODELS: the folder with the speech model (default: the app's model
#   folder; on Linux ~/.local/share/sayglyph/models).
# SAYGLYPH_SOAK_OUT: folder for the CSV and the summary (default: a new folder
#   under /tmp).
# SAYGLYPH_SOAK_NO_BUILD=1: use the binary that is already built.
# Speech comes from `say` (macOS) or `espeak-ng` (Linux).
# Exit code: 0 passed, 1 a threshold was exceeded, 2 an error.
set -euo pipefail
cd "$(dirname "$0")/.."

case "$(uname -s)" in
  Darwin) models_default="$HOME/Library/Application Support/dev.Sayglyph.Sayglyph/models" ;;
  *) models_default="${XDG_DATA_HOME:-$HOME/.local/share}/sayglyph/models" ;;
esac
models="${SAYGLYPH_MODELS:-$models_default}"
out="${SAYGLYPH_SOAK_OUT:-$(mktemp -d /tmp/sayglyph-soak-out.XXXXXX)}"
mkdir -p "$out"

if [[ -z ${SAYGLYPH_SOAK_NO_BUILD:-} ]]; then
  CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}" nice -n 10 \
    cargo build --release --locked -p sayglyph-core --features test-hooks --example soak
  # The clean-up model runs in its own process (only with --cleanup).
  if [[ " $* " == *" --cleanup "* ]]; then
    CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}" nice -n 10 \
      cargo build --release --locked -p sayglyph-model-host
  fi
fi

speak() { # speak <file> <language> <text>
  if command -v say >/dev/null && [[ "$(uname -s)" == Darwin ]]; then
    local voice=Samantha
    [[ $2 == de ]] && voice=Anna
    say -v "$voice" -o "$1" --data-format=LEI16@16000 "$3"
  elif command -v espeak-ng >/dev/null; then
    espeak-ng -v "$2" -w "$1" "$3"
  else
    echo "soak: needs say (macOS) or espeak-ng (Linux) for the speech files" >&2
    exit 2
  fi
}
speak "$out/a.wav" de "Wir treffen uns am Mittwoch um drei Uhr im Büro."
speak "$out/b.wav" en "Please send me the quarterly report before Friday."
speak "$out/c.wav" de "Äh, bring bitte die Präsentation mit, neue Zeile, danke."

echo "soak: results in $out"
set +e
nice -n 10 target/release/examples/soak --models "$models" --csv "$out/soak.csv" "$@" \
  "$out/a.wav" "$out/b.wav" "$out/c.wav" | tee "$out/summary.txt"
status=${PIPESTATUS[0]}
exit "$status"
