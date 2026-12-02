#!/usr/bin/env bash
# Builds target/release/Sayglyph.app (ad-hoc signed).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release -p sayglyph
version=$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys;print(json.load(sys.stdin)["packages"][0]["version"])')
app=target/release/Sayglyph.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
cp target/release/sayglyph "$app/Contents/MacOS/sayglyph"
sed "s/__VERSION__/$version/g" packaging/Info.plist > "$app/Contents/Info.plist"
codesign --force --sign - --identifier dev.sayglyph.app "$app"
echo "$app"
