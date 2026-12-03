#!/usr/bin/env bash
# Builds Sayglyph.app and the .dmg: the model host and the command line as
# sidecars, the Svelte UI and the Tauri shell.
#
#   scripts/build-app.sh             sign with $SAYGLYPH_SIGN_IDENTITY, else ad hoc
#   scripts/build-app.sh --no-sign   unsigned (CI artefact)
#   scripts/build-app.sh --test-hooks  for scripts/e2e-app.sh only: the app honours
#                                      SAYGLYPH_TEST_AUDIO (never for a release)
#
# Notarization is a separate step: scripts/notarize.sh.
set -euo pipefail
cd "$(dirname "$0")/.."

sign=1
features=(--features parakeet)
for arg in "$@"; do
  case $arg in
    --no-sign) sign=0 ;;
    --test-hooks) features=(--features parakeet,test-hooks) ;;
    *) echo "unknown option: $arg" >&2; exit 2 ;;
  esac
done

triple="$(rustc -vV | sed -n 's/^host: //p')"
# Build for every supported Mac, not only this one: the oldest macOS the app declares
# (tauri.conf.json minimumSystemVersion) and the Apple-silicon baseline instead of this
# CPU's features (ggml would otherwise use -mcpu=native).
export MACOSX_DEPLOYMENT_TARGET=13.0
export GGML_NATIVE=OFF
# The Parakeet engine: sherpa-onnx's static libraries, pinned by SHA-256.
scripts/sherpa-onnx.sh
cargo build --release --locked -p sayglyph-model-host -p sayglyph --features sayglyph/parakeet
mkdir -p app/src-tauri/binaries
install -m 0755 target/release/sayglyph-llm "app/src-tauri/binaries/sayglyph-llm-$triple"
install -m 0755 target/release/sayglyph "app/src-tauri/binaries/sayglyph-cli-$triple"

cd app
npm ci --no-audit --no-fund
if [[ $sign == 1 ]]; then
  export APPLE_SIGNING_IDENTITY="${SAYGLYPH_SIGN_IDENTITY:--}"
fi
CI=true npx tauri build --ci ${features[@]+"${features[@]}"} -- --locked
cd ..

app="target/release/bundle/macos/Sayglyph.app"
if [[ $sign == 1 ]]; then
  codesign --verify --deep --strict "$app"
  echo "signed: $(codesign -dv --verbose=2 "$app" 2>&1 | sed -n 's/^Authority=//p;s/^Signature=//p' | head -1)"
fi
du -sh "$app" target/release/bundle/dmg/*.dmg
