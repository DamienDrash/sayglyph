#!/usr/bin/env bash
# Notarizes and staples the signed .dmg. Needs a Developer ID signature
# (SAYGLYPH_SIGN_IDENTITY="Developer ID Application: …" scripts/build-app.sh)
# and a notarytool keychain profile, created once by the account holder:
#
#   xcrun notarytool store-credentials sayglyph-notary --apple-id … --team-id …
#
# The password never appears in this repository or in any log.
set -euo pipefail
cd "$(dirname "$0")/.."
profile="${SAYGLYPH_NOTARY_PROFILE:-sayglyph-notary}"
dmg="$(ls target/release/bundle/dmg/*.dmg | head -1)"
# Capture first: with pipefail, grep -q closing the pipe early would fail codesign with SIGPIPE,
# and codesign names the signing authority only with --verbose=2.
sig="$(codesign -dv --verbose=2 target/release/bundle/macos/Sayglyph.app 2>&1 || true)"
[[ $sig == *"Authority=Developer ID Application"* ]] \
  || { echo "Sayglyph.app is not signed with a Developer ID; notarization would fail." >&2; exit 1; }
xcrun notarytool submit "$dmg" --keychain-profile "$profile" --wait
xcrun stapler staple "$dmg"
spctl --assess --type open --context context:primary-signature -v "$dmg"
