#!/usr/bin/env bash
# Fetches the prebuilt static libraries of sherpa-onnx (with ONNX Runtime) that the Parakeet
# speech engine links (cargo feature `parakeet`), checks their SHA-256 and unpacks them into
# target/sherpa-onnx/lib, where .cargo/config.toml points SHERPA_ONNX_LIB_DIR.
#
#   scripts/sherpa-onnx.sh [<target triple>]    (default: this machine's)
#
# Why: the build script of the sherpa-onnx-sys crate downloads these archives itself, without
# checking a hash, unless SHERPA_ONNX_LIB_DIR is set. .cargo/config.toml always sets it, so the
# build script never reaches the network: a Parakeet build without this script's folder fails
# ("SHERPA_ONNX_LIB_DIR does not exist") instead of downloading. Builds without the feature
# (`cargo build`, `cargo test`) do not need any of this.
#
# Every archive is the official release asset of k2-fsa/sherpa-onnx v2.0.3 (the version the
# sherpa-onnx crate in Cargo.lock binds to), pinned by its SHA-256, which is also the digest
# GitHub lists for the asset. "no-tts": without speech synthesis, which Sayglyph does not use.
# Windows: the build against the dynamic C runtime (/MD), as Rust and whisper.cpp use.
# Updating: docs/PLATFORMS.md#parakeet-libraries.
set -euo pipefail
cd "$(dirname "$0")/.."

version=2.0.3
triple="${1:-$(rustc -vV | sed -n 's/^host: //p')}"
case "$triple" in
  aarch64-apple-darwin)
    name=osx-arm64-static-no-tts-lib
    sha=02d0059b66a8fcd20d711962943b37b59b499536077e6c3a42bb64c3d750455f ;;
  x86_64-unknown-linux-gnu)
    name=linux-x64-static-no-tts-lib
    sha=b8aca5c2772f6234b65b25b8b034b9589db0d862444807431a996b368b0f00f8 ;;
  x86_64-pc-windows-msvc)
    name=win-x64-static-MD-Release-no-tts-lib
    sha=a32de97f136a9cf8e766f4080169f27f8d68abff1e6a8a6cfcdc54e23ae66418 ;;
  *)
    echo "no pinned sherpa-onnx libraries for $triple (Parakeet is not available there)" >&2
    exit 1 ;;
esac
archive="sherpa-onnx-v$version-$name.tar.bz2"
url="https://github.com/k2-fsa/sherpa-onnx/releases/download/v$version/$archive"

dir=target/sherpa-onnx
stamp="$dir/lib/.sha256"
if [[ -f "$stamp" && "$(cat "$stamp")" == "$sha" ]]; then
  echo "$dir/lib ($archive, already there)" >&2
  exit 0
fi

sha256() {
  if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | awk '{print $1}'
}

mkdir -p "$dir"
tmp="$dir/$archive.part"
if [[ ! -f "$dir/$archive" ]] || [[ "$(sha256 "$dir/$archive")" != "$sha" ]]; then
  rm -f "$tmp"
  curl --proto '=https' --tlsv1.2 -fsSL --retry 3 -o "$tmp" "$url"
  got="$(sha256 "$tmp")"
  if [[ "$got" != "$sha" ]]; then
    rm -f "$tmp"
    echo "$archive: SHA-256 $got, expected $sha; nothing unpacked" >&2
    exit 1
  fi
  mv "$tmp" "$dir/$archive"
fi

# Unpack only the checked file, into an empty folder, then move it into place.
rm -rf "$dir/lib" "$dir/unpack"
mkdir -p "$dir/unpack"
tar -xjf "$dir/$archive" -C "$dir/unpack" --strip-components=1
[[ -d "$dir/unpack/lib" ]] || { echo "$archive has no lib folder" >&2; exit 1; }
mv "$dir/unpack/lib" "$dir/lib"
rm -rf "$dir/unpack"
echo "$sha" > "$stamp"
echo "$dir/lib ($archive)" >&2
