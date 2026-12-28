#!/usr/bin/env bash
# Puts the two sidecars of the app where Tauri expects them:
# app/src-tauri/binaries/<name>-<target triple>[.exe].
#
#   scripts/sidecars.sh                 build sayglyph-llm and sayglyph (release)
#   scripts/sidecars.sh --placeholder   empty files, enough for cargo check,
#                                       clippy and tests of the app crate
#
# Extra cargo arguments (e.g. --features sayglyph/parakeet) go to the release build.
# Runs on macOS, Linux and in Git Bash on Windows.
set -euo pipefail
cd "$(dirname "$0")/.."

placeholder=0
if [[ "${1:-}" == "--placeholder" ]]; then
  placeholder=1
  shift
fi

triple="$(rustc -vV | sed -n 's/^host: //p')"
ext=""
[[ "$triple" == *windows* ]] && ext=".exe"
dir=app/src-tauri/binaries
mkdir -p "$dir"

if [[ $placeholder == 1 ]]; then
  for name in sayglyph-llm sayglyph-cli; do
    [[ -e "$dir/$name-$triple$ext" ]] || : > "$dir/$name-$triple$ext"
  done
  exit 0
fi

cargo build --release --locked -p sayglyph-model-host -p sayglyph "$@"
target="${CARGO_TARGET_DIR:-target}"
cp "$target/release/sayglyph-llm$ext" "$dir/sayglyph-llm-$triple$ext"
cp "$target/release/sayglyph$ext" "$dir/sayglyph-cli-$triple$ext"
chmod 0755 "$dir"/*
ls -l "$dir"
