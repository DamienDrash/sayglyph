# Settings for a reproducible release build: source this file, then build.
#
#   . scripts/repro-env.sh
#   cargo build --release --locked -p sayglyph-model-host -p sayglyph
#
# Two builds of the same commit with the same toolchain (rust-toolchain.toml) and the same
# system compilers then give bit-for-bit identical sayglyph and sayglyph-llm binaries, whatever
# the checkout folder, the user or $HOME (docs/VERIFYING.md#reproducing-a-binary).
# The release workflow and .github/workflows/reproducible.yml use exactly these settings.
#
# - Paths: the checkout and $CARGO_HOME are written as /build and /cargo into the binaries
#   (rustc --remap-path-prefix; -ffile-prefix-map for the C and C++ parts on macOS and Linux).
# - The build target folder is <checkout>/target, so build-script output paths are the same.
# - SOURCE_DATE_EPOCH is the commit time: tools that stamp a date use it, and ggml (whisper.cpp)
#   then builds for a fixed CPU baseline instead of the build machine's CPU (-march=native).
# - No incremental compilation.
# Works in bash and zsh, also in Git Bash on Windows.

_sg_root="$(git -C "$(dirname "${BASH_SOURCE[0]:-${(%):-%x}}")" rev-parse --show-toplevel)" || return 1
_sg_root="$(cd "$_sg_root" && pwd -P)"
_sg_cargo="$(cd "${CARGO_HOME:-$HOME/.cargo}" && pwd -P)" || return 1
case "$_sg_root$_sg_cargo" in
  *[[:space:]]*)
    echo "repro-env.sh: the checkout and CARGO_HOME paths must not contain spaces" >&2
    return 1
    ;;
esac

SOURCE_DATE_EPOCH="$(git -C "$_sg_root" log -1 --format=%ct)"
export SOURCE_DATE_EPOCH
export CARGO_INCREMENTAL=0
export CARGO_TARGET_DIR="$_sg_root/target"
export GGML_NATIVE=OFF

case "$(uname -s)" in
  MINGW* | MSYS* | CYGWIN*)
    # rustc sees Windows paths; MSVC's cl.exe has no -ffile-prefix-map.
    _sg_root_native="$(cygpath -w "$_sg_root")"
    _sg_cargo_native="$(cygpath -w "$_sg_cargo")"
    ;;
  *)
    _sg_root_native="$_sg_root"
    _sg_cargo_native="$_sg_cargo"
    _sg_cmap="-ffile-prefix-map=$_sg_root=/build -ffile-prefix-map=$_sg_cargo=/cargo"
    export CFLAGS="${CFLAGS:+$CFLAGS }$_sg_cmap"
    export CXXFLAGS="${CXXFLAGS:+$CXXFLAGS }$_sg_cmap"
    ;;
esac

# The later --remap-path-prefix wins where both match (CARGO_HOME inside the checkout).
RUSTFLAGS="--remap-path-prefix=$_sg_root_native=/build --remap-path-prefix=$_sg_cargo_native=/cargo${RUSTFLAGS:+ $RUSTFLAGS}"
export RUSTFLAGS
unset CARGO_ENCODED_RUSTFLAGS
unset _sg_root _sg_cargo _sg_root_native _sg_cargo_native _sg_cmap
