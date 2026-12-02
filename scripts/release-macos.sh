#!/usr/bin/env bash
# macOS part of a release: build, sign, notarize and staple Sayglyph on this
# Mac, make the signed updater archive and add everything to the DRAFT release
# that .github/workflows/release.yml opened for the tag.
#
#   scripts/release-macos.sh v1.2.3
#
# Needs, supplied by the maintainer at run time (never stored by this script):
#   SAYGLYPH_SIGN_IDENTITY              "Developer ID Application: … (TEAMID)" in the keychain
#   TAURI_SIGNING_PRIVATE_KEY           the updater's minisign private key (or a path to it)
#   TAURI_SIGNING_PRIVATE_KEY_PASSWORD  its password
#     When these two are not set, they are read from the login keychain (generic
#     passwords, services sayglyph-updater-key and sayglyph-updater-password,
#     account sayglyph-updater) into this process's environment only.
#   a notarytool keychain profile (SAYGLYPH_NOTARY_PROFILE, default sayglyph-notary; see notarize.sh)
#   gh, logged in with write access to the repository
#
# The signing key is passed only to the one command that signs (`tauri signer
# sign`); the build, npm and cargo never see it. Uploads: the DMG, its
# .sha256, Sayglyph_<v>_aarch64.app.tar.gz and its .sig, the merged
# latest.json and SHA256SUMS. Full procedure: docs/RELEASING.md.
set -euo pipefail
cd "$(dirname "$0")/.."

tag="${1:-}"
[[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] || { echo "usage: $0 vX.Y.Z" >&2; exit 2; }
version="${tag#v}"
repo="DamienDrash/sayglyph"
die() { echo "release-macos: $*" >&2; exit 1; }

# ------------------------------------------------------------------ checks
# The updater key from the keychain, if not given: into variables only, never
# into a file, never printed.
keychain() { security find-generic-password -a sayglyph-updater -s "$1" -w 2>/dev/null; }
if [[ -z "${TAURI_SIGNING_PRIVATE_KEY:-}" ]]; then
  TAURI_SIGNING_PRIVATE_KEY="$(keychain sayglyph-updater-key)" || die "no updater key in the keychain (docs/RELEASING.md)"
  export TAURI_SIGNING_PRIVATE_KEY
fi
if [[ -z "${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-}" ]]; then
  TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$(keychain sayglyph-updater-password)" || die "no updater key password in the keychain"
  export TAURI_SIGNING_PRIVATE_KEY_PASSWORD
fi
[[ "$(uname -s)" == Darwin && "$(uname -m)" == arm64 ]] || die "run on an Apple silicon Mac"
for v in SAYGLYPH_SIGN_IDENTITY TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD; do
  [[ -n "${!v:-}" ]] || die "$v is not set (docs/RELEASING.md)"
done
[[ "$SAYGLYPH_SIGN_IDENTITY" == "Developer ID Application:"* ]] \
  || die "SAYGLYPH_SIGN_IDENTITY must be a Developer ID Application identity"
if grep -q SAYGLYPH_UPDATER_PUBKEY_PLACEHOLDER app/src-tauri/tauri.conf.json; then
  die "plugins.updater.pubkey in app/src-tauri/tauri.conf.json is still the placeholder"
fi
cargo_version="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p' Cargo.toml)"
[[ "$cargo_version" == "$version" ]] || die "Cargo.toml says $cargo_version, the tag $tag"
[[ -z "$(git status --porcelain --untracked-files=no)" ]] || die "uncommitted changes; build from the tagged commit"
[[ "$(git rev-parse HEAD)" == "$(git rev-parse "$tag^{commit}")" ]] || die "HEAD is not $tag (git checkout $tag)"
[[ "$(gh release view "$tag" -R "$repo" --json isDraft -q .isDraft)" == true ]] \
  || die "$tag has no draft release (wait for the Release workflow; never change a published one)"

work="$(mktemp -d "${TMPDIR:-/tmp}/sayglyph-release.XXXXXX")"
trap 'rm -rf "$work"' EXIT

# ------------------------------------------------------------------ build
# notarize.sh takes the first DMG it finds: no DMG of an earlier version may remain.
[[ -d target/release/bundle/dmg ]] && find target/release/bundle/dmg -maxdepth 1 -name '*.dmg' -delete
# Without the updater key: build scripts of dependencies never see it.
env -u TAURI_SIGNING_PRIVATE_KEY -u TAURI_SIGNING_PRIVATE_KEY_PASSWORD \
  SAYGLYPH_RELEASE=1 scripts/build-app.sh

app="target/release/bundle/macos/Sayglyph.app"
dmg="target/release/bundle/dmg/Sayglyph_${version}_aarch64.dmg"
[[ -d "$app" && -f "$dmg" ]] || die "build did not produce $app and $dmg"

# ------------------------------------------------------------------ notarize
# Notarizes and staples the DMG; Apple's ticket covers the app inside it too.
env -u TAURI_SIGNING_PRIVATE_KEY -u TAURI_SIGNING_PRIVATE_KEY_PASSWORD scripts/notarize.sh
# The updater installs the bare app, so it carries its own stapled ticket.
if ! xcrun stapler staple "$app"; then
  echo "No ticket for the app from the DMG submission; notarizing the app on its own."
  ditto -c -k --keepParent "$app" "$work/app.zip"
  xcrun notarytool submit "$work/app.zip" --keychain-profile "${SAYGLYPH_NOTARY_PROFILE:-sayglyph-notary}" --wait
  xcrun stapler staple "$app"
fi
xcrun stapler validate "$app"
spctl --assess --type execute -v "$app"

# ------------------------------------------------------------------ updater archive
archive_name="Sayglyph_${version}_aarch64.app.tar.gz"
archive="$work/$archive_name"
# The updater drops the first path component: the archive holds Sayglyph.app/.
COPYFILE_DISABLE=1 tar --no-mac-metadata -C "$(dirname "$app")" -czf "$archive" Sayglyph.app
# What users get must still be a valid, notarized app.
mkdir "$work/check"
tar -C "$work/check" -xzf "$archive"
codesign --verify --deep --strict "$work/check/Sayglyph.app"
xcrun stapler validate "$work/check/Sayglyph.app"
rm -rf "$work/check"

# The key reaches only this command, from the environment (never argv, never a file).
(cd app && npx tauri signer sign --app-version "$version" "$archive")
[[ -s "$archive.sig" ]] || die "no signature written"

# ------------------------------------------------------------------ manifest and checksums
cp "$dmg" "$work/"
dmg_name="$(basename "$dmg")"
(cd "$work" && shasum -a 256 "$dmg_name" > "$dmg_name.sha256")
gh release download "$tag" -R "$repo" -p latest.json -p SHA256SUMS -D "$work/remote"
cp "$work/remote/latest.json" "$work/latest.json"
python3 -I scripts/updater-manifest.py add-macos "$work/latest.json" "$version" "$archive"

new_files=("$dmg_name" "$dmg_name.sha256" "$archive_name" "$archive_name.sig" latest.json)
{
  # Every line of the CI run except the files this script replaces or adds.
  grep -v -E "  (${dmg_name//./\\.}(\.sha256)?|${archive_name//./\\.}(\.sig)?|latest\.json)\$" "$work/remote/SHA256SUMS" || true
  (cd "$work" && shasum -a 256 "${new_files[@]}")
} > "$work/SHA256SUMS"
cat "$work/SHA256SUMS"

# ------------------------------------------------------------------ upload
(cd "$work" && gh release upload "$tag" -R "$repo" --clobber "${new_files[@]}" SHA256SUMS)
echo
echo "Added macOS to the draft $tag. Check it, then publish: docs/RELEASING.md, step 6."
