#!/usr/bin/env bash
# Builds the command line (sayglyph) and the model host (sayglyph-llm) reproducibly and prints
# their SHA-256. Two runs for the same commit, on the same system with the same compilers, give
# bit-for-bit identical files, whatever the checkout folder, the user or $HOME
# (docs/VERIFYING.md#reproducing-a-binary; checked by .github/workflows/reproducible.yml).
#
#   scripts/reproducible-build.sh [--install] [<commit>]    (default: HEAD)
#
# --install  also puts both binaries where the app bundle expects its sidecars, as
#            scripts/sidecars.sh does (used by the release workflow on Linux).
#
# How: the committed tree of <commit> (`git archive`, so local changes and untracked files are
# left out) is unpacked into a fixed folder, $SAYGLYPH_REPRO_DIR (default /tmp/sayglyph-repro),
# and built there with its own CARGO_HOME. The vendored OpenSSL writes its build folder into the
# binary and the C compiler flags into its version string, so the build path must be the same on
# every machine; the fixed folder makes it so. On top of that:
# - rustc --remap-path-prefix and -ffile-prefix-map write the source paths as /build and /cargo,
#   the toolchain's as /sysroot;
# - SOURCE_DATE_EPOCH is the commit time: tools that stamp a date use it, and ggml
#   (whisper.cpp) then builds for a fixed CPU baseline instead of the build machine's CPU;
# - the toolchain is the one in rust-toolchain.toml, dependencies are --locked, no incremental
#   compilation; on macOS the deployment target is fixed (13.0, as the app).
# The folder is emptied first: nothing of an earlier build is reused.
set -euo pipefail
cd "$(dirname "$0")/.."

install=0
if [[ "${1:-}" == "--install" ]]; then
  install=1
  shift
fi
rev="$(git rev-parse --verify "${1:-HEAD}^{commit}")"
work="${SAYGLYPH_REPRO_DIR:-/tmp/sayglyph-repro}"
case "$work" in
  /*) ;;
  *) echo "SAYGLYPH_REPRO_DIR must be an absolute path" >&2; exit 1 ;;
esac
case "$work" in
  *[[:space:]]*) echo "SAYGLYPH_REPRO_DIR must not contain spaces" >&2; exit 1 ;;
esac

# Never empty a folder this script did not create.
if [[ -e "$work" && ! -e "$work/.sayglyph-repro" ]] && [[ -n "$(ls -A "$work")" ]]; then
  echo "$work exists and was not made by this script; choose another SAYGLYPH_REPRO_DIR" >&2
  exit 1
fi
rm -rf "$work"
mkdir -p "$work"
work="$(cd "$work" && pwd -P)" # macOS: /tmp is /private/tmp, and cargo sees the real path
: > "$work/.sayglyph-repro"
src="$work/src"
mkdir -p "$src" "$work/cargo"
git archive --format=tar "$rev" | tar -x -C "$src"

SOURCE_DATE_EPOCH="$(git log -1 --format=%ct "$rev")"
export SOURCE_DATE_EPOCH
export CARGO_HOME="$work/cargo"
export CARGO_TARGET_DIR="$src/target"
export CARGO_INCREMENTAL=0
export GGML_NATIVE=OFF
# Only what this script sets reaches the compilers.
unset RUSTUP_TOOLCHAIN RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_RUSTFLAGS RUSTC_WRAPPER CARGO_BUILD_RUSTC_WRAPPER \
  CFLAGS CXXFLAGS LDFLAGS CPPFLAGS VULKAN_SDK CMAKE_PREFIX_PATH
case "$(uname -s)" in
  Darwin) export MACOSX_DEPLOYMENT_TARGET=13.0 ;;
esac
map="-ffile-prefix-map=$src=/build -ffile-prefix-map=$CARGO_HOME=/cargo"
export CFLAGS="$map" CXXFLAGS="$map"

cd "$src"
# The toolchain of rust-toolchain.toml lives under the builder's RUSTUP_HOME. Its path must not
# reach the binary either: macOS's linker hashes the object paths of the standard library into the
# program's LC_UUID, so they are cut off there (-oso_prefix).
sysroot="$(rustc --print sysroot)"
RUSTFLAGS="--remap-path-prefix=$src=/build --remap-path-prefix=$CARGO_HOME=/cargo --remap-path-prefix=$sysroot=/sysroot"
case "$(uname -s)" in
  Darwin) RUSTFLAGS="$RUSTFLAGS -C link-arg=-Wl,-oso_prefix,$sysroot/" ;;
esac
export RUSTFLAGS
# The command line includes the Parakeet engine as released: sherpa-onnx's static libraries,
# fetched into this checkout and checked against the SHA-256 pinned in the script. They are fixed
# bytes, linked like any object file.
scripts/sherpa-onnx.sh >&2
features=sayglyph/parakeet
# Linux: with Vulkan, as released. The headers and the shader compiler are built here from pinned
# commits, so the shaders in the binaries are the same everywhere, too.
if [[ "$(uname -s)" == Linux ]]; then
  scripts/vulkan-sdk.sh >&2
  features="$features,sayglyph/vulkan,sayglyph-model-host/vulkan"
fi
cargo build --release --locked -p sayglyph-model-host -p sayglyph --features "$features" >&2

out=("$CARGO_TARGET_DIR/release/sayglyph" "$CARGO_TARGET_DIR/release/sayglyph-llm")
if command -v sha256sum >/dev/null; then sha256sum "${out[@]}"; else shasum -a 256 "${out[@]}"; fi

if [[ $install == 1 ]]; then
  cd - >/dev/null
  triple="$(rustc -vV | sed -n 's/^host: //p')"
  dir=app/src-tauri/binaries
  mkdir -p "$dir"
  install -m 0755 "${out[1]}" "$dir/sayglyph-llm-$triple"
  install -m 0755 "${out[0]}" "$dir/sayglyph-cli-$triple"
  ls -l "$dir" >&2
fi
