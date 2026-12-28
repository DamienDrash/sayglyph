#!/usr/bin/env bash
# Builds what the cargo feature `vulkan` needs at build time into target/vulkan-sdk, where
# .cargo/config.toml points VULKAN_SDK and CMAKE_PREFIX_PATH:
#   include/   Vulkan-Headers and SPIRV-Headers
#   bin/glslc  the shader compiler (shaderc with glslang and SPIRV-Tools)
#   lib/       an empty library under the name of the Vulkan loader
#
#   scripts/vulkan-sdk.sh      Linux, or Git Bash on Windows; needs git, cmake, python3, a C++ compiler
#
# Why not the LunarG SDK or the distribution's packages: the versions here are the same on every
# system and pinned by commit, which git checks, so the Linux binaries stay reproducible
# (docs/VERIFYING.md). Why an empty loader library: the program must start on computers without
# Vulkan. crates/gpu defines the few functions ggml links directly and opens the real loader at
# run time; if an update of ggml links another one, the build fails here instead of on a user's
# computer. Updating: docs/PLATFORMS.md#building-with-vulkan.
set -euo pipefail
cd "$(dirname "$0")/.."

vulkan_headers=8864cdc896bbc2a9b6eb36b3218fc9ef57908d77 # vulkan-sdk-1.4.350.1
shaderc=d5f08ae5c5a9a45165578445cbd0f9adf0223448        # v2026.2, with the revisions of its DEPS file:
glslang=5ed4003a18a10a9d1bd7e43aaf1664499abffa83
spirv_headers=ad9184e76a66b1001c29db9b0a3e87f646c64de0 # vulkan-sdk-1.4.350.1
spirv_tools=c1cb30bb04e2bf911755a40df1242cc6e3d83e26

sdk="$PWD/target/vulkan-sdk"
want="$vulkan_headers $shaderc $glslang $spirv_headers $spirv_tools 1"
if [[ -f "$sdk/.revisions" && "$(cat "$sdk/.revisions")" == "$want" ]]; then
  echo "$sdk (already there)" >&2
  exit 0
fi
rm -rf "$sdk"
# Windows builds set Ninja for ggml (docs/PLATFORMS.md#building-with-vulkan). That needs the
# compiler's environment, which cargo provides and this script does not have.
unset CMAKE_GENERATOR
work="$sdk/work"
mkdir -p "$work" "$sdk/bin" "$sdk/lib" "$sdk/include"

# One commit of a repository, without its history. git checks the content against the hash.
fetch() {
  git init -q "$2"
  git -C "$2" fetch -q --depth 1 "https://github.com/$1" "$3" ||
    { sleep 10; git -C "$2" fetch -q --depth 1 "https://github.com/$1" "$3"; }
  git -C "$2" -c advice.detachedHead=false checkout -q "$3"
}
fetch KhronosGroup/Vulkan-Headers "$work/vulkan-headers" "$vulkan_headers"
fetch google/shaderc "$work/shaderc" "$shaderc"
fetch KhronosGroup/glslang "$work/shaderc/third_party/glslang" "$glslang"
fetch KhronosGroup/SPIRV-Headers "$work/shaderc/third_party/spirv-headers" "$spirv_headers"
fetch KhronosGroup/SPIRV-Tools "$work/shaderc/third_party/spirv-tools" "$spirv_tools"

cp -R "$work/vulkan-headers/include/." "$sdk/include/"

cmake -S "$work/shaderc/third_party/spirv-headers" -B "$work/spirv-headers-build" \
  -DSPIRV_HEADERS_ENABLE_TESTS=OFF -DCMAKE_INSTALL_PREFIX="$sdk" >&2
cmake --install "$work/spirv-headers-build" >&2

cmake -S "$work/shaderc" -B "$work/shaderc-build" -DCMAKE_BUILD_TYPE=Release \
  -DSHADERC_SKIP_TESTS=ON -DSHADERC_SKIP_EXAMPLES=ON -DSHADERC_SKIP_COPYRIGHT_CHECK=ON \
  -DSHADERC_ENABLE_WERROR_COMPILE=OFF \
  -DSPIRV_SKIP_TESTS=ON -DSPIRV_WERROR=OFF >&2
cmake --build "$work/shaderc-build" --config Release --target glslc_exe --parallel "${JOBS:-4}" >&2
glslc="$(find "$work/shaderc-build/glslc" -type f \( -name glslc -o -name glslc.exe \) | head -1)"
cp "$glslc" "$sdk/bin/"

name=vulkan
if [[ "$(rustc -vV | sed -n 's/^host: //p')" == *windows* ]]; then name=vulkan-1; fi
mkdir -p "$work/empty"
echo "typedef int sayglyph_nothing_here;" > "$work/empty/empty.c"
cat > "$work/empty/CMakeLists.txt" <<CMAKE
cmake_minimum_required(VERSION 3.16)
project(empty C)
add_library($name STATIC empty.c)
install(TARGETS $name ARCHIVE DESTINATION lib)
CMAKE
cmake -S "$work/empty" -B "$work/empty-build" -DCMAKE_INSTALL_PREFIX="$sdk" >&2
cmake --build "$work/empty-build" --config Release >&2
cmake --install "$work/empty-build" --config Release >&2

"$sdk/bin/glslc" --version >&2
rm -rf "$work"
echo "$want" > "$sdk/.revisions"
ls "$sdk" "$sdk/bin" "$sdk/lib" >&2
