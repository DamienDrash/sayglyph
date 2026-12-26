#!/usr/bin/env bash
# Checks the release build of the command line and the model host with the feature `vulkan`
# (scripts/sidecars.sh) on a machine without a graphics card. Used by .github/workflows/gpu.yml.
#
#   scripts/gpu-check.sh processor      no Vulkan driver: both start and use the processor
#   scripts/gpu-check.sh llvmpipe       a software device is seen, not used (Linux)
#   scripts/gpu-check.sh compute <wav>  recognition and clean-up through Vulkan on llvmpipe give
#                                       the same text as on the processor (Linux; the command
#                                       line must be built with the feature `test-hooks`)
#   scripts/gpu-check.sh links <file>   the program does not need the Vulkan loader to start
#
# `compute` downloads the smallest models (checked against their SHA-256).
set -euo pipefail
cd "$(dirname "$0")/.."
bin=target/release
ext=""
[[ "$(uname -s)" == Linux ]] || ext=.exe
fail() { echo "::error::$1"; exit 1; }

no_loader() {
  local needs
  if [[ -z "$ext" ]]; then
    needs="$(readelf -d "$1" | grep NEEDED)"
    if nm -D --defined-only "$1" | grep ' vk[A-Z]'; then fail "$1 exports Vulkan functions"; fi
  else
    needs="$(python3 -I - "$1$ext" <<'PY'
# The DLL names in the import and delay-import tables of a 64-bit PE file.
import struct, sys
d = open(sys.argv[1], "rb").read()
u = lambda f, o: struct.unpack_from(f, d, o)
pe = u("<I", 0x3C)[0]
sections, opt_size = u("<H", pe + 6)[0], u("<H", pe + 20)[0]
opt = pe + 24
assert u("<H", opt)[0] == 0x20B, "not PE32+"
table = [u("<IIII", opt + opt_size + 40 * i + 8) for i in range(sections)]
off = lambda rva: next(rva - va + raw for size, va, rsize, raw in table if va <= rva < va + max(size, rsize))
text = lambda rva: d[off(rva):d.index(b"\0", off(rva))].decode()
for entry, step, name in ((1, 20, 12), (13, 32, 4)):
    rva = u("<I", opt + 112 + 8 * entry)[0]
    o = off(rva) if rva else None
    while o and u("<I", o + name)[0]:
        print(text(u("<I", o + name)[0]))
        o += step
PY
)"
  fi
  echo "$needs"
  if grep -qi vulkan <<<"$needs"; then fail "$1 needs the Vulkan loader to start"; fi
}

if [[ "$1" == links ]]; then no_loader "$2"; exit 0; fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
export SAYGLYPH_HOME="${SAYGLYPH_CHECK_HOME:-$work/home}" SAYGLYPH_DB_KEY
SAYGLYPH_DB_KEY="$(printf '0%.0s' {1..64})"
say="$bin/sayglyph$ext"
host="$bin/sayglyph-llm$ext"

runs_on() { "$say" doctor --json 2>/dev/null | python3 -c 'import json,sys; print(next(c["detail"] for c in json.load(sys.stdin) if c["check"]=="Models run on"))'; }
default_model() { "$say" models list --json | python3 -c 'import json,sys; print(next(m["model"]["id"] for m in json.load(sys.stdin) if m["model"]["recommended"] and m["model"]["kind"]=="speech"))'; }
on_processor() {
  local d m
  d="$(runs_on)"; m="$(default_model)"
  echo "models run on: $d; default speech model: $m"
  [[ "$d" == processor ]] || fail "expected the processor, got $d"
  [[ "$m" == whisper-small-q5 ]] || fail "expected the processor's default model, got $m"
}

case "$1" in
  processor)
    no_loader "$bin/sayglyph"
    no_loader "$bin/sayglyph-llm"
    "$say" --version; "$host" --version
    devices="$("$host" --gpu-devices)"
    echo "devices: $devices"
    on_processor
    ;;
  llvmpipe)
    devices="$("$host" --gpu-devices)"
    echo "devices: $devices"
    grep -q llvmpipe <<<"$devices" || fail "llvmpipe is not listed; is mesa-vulkan-drivers installed?"
    on_processor
    SAYGLYPH_GPU=on on_processor
    ;;
  compute)
    mkdir -p "$SAYGLYPH_HOME"
    echo '{"version":1,"speech_model":"whisper-base-q5","cleanup":"full","language":"en","llm":{"kind":"builtin","model":"qwen2.5-1.5b"}}' \
      > "$SAYGLYPH_HOME/settings.json"
    for m in whisper-base-q5 silero-vad-v5 qwen2.5-1.5b; do "$say" models download "$m" >/dev/null; done
    export RUST_LOG=info
    note="so um lets meet on tuesday no wait on wednesday at three"
    SAYGLYPH_GPU=off "$say" transcribe --raw "$2" > "$work/cpu.txt" 2> "$work/cpu.log"
    SAYGLYPH_GPU=off "$say" clean "$note" > "$work/cpu-clean.txt" 2>> "$work/cpu.log"
    export SAYGLYPH_GPU=software GGML_VK_VISIBLE_DEVICES=0 # ggml itself leaves software devices out
    runs_on | grep llvmpipe || fail "the test build does not accept llvmpipe"
    time "$say" transcribe --raw "$2" > "$work/vk.txt" 2> "$work/vk.log" || { cat "$work/vk.log"; fail "recognition through Vulkan"; }
    time "$say" clean "$note" > "$work/vk-clean.txt" 2>> "$work/vk.log" || { cat "$work/vk.log"; fail "clean-up through Vulkan"; }
    head -50 "$work"/cpu*.txt "$work"/vk*.txt
    grep -i 'vulkan\|graphics card\|processor' "$work/vk.log" || true
    grep -qi 'using Vulkan0 backend' "$work/vk.log" || { cat "$work/vk.log"; fail "whisper.cpp did not use Vulkan"; }
    if grep -q 'the processor r' "$work/vk.log"; then cat "$work/vk.log"; fail "fell back to the processor"; fi
    [[ -s "$work/vk.txt" ]] || fail "nothing recognised"
    diff "$work/cpu.txt" "$work/vk.txt" || fail "Vulkan recognised something else than the processor"
    [[ -s "$work/vk-clean.txt" ]] || fail "nothing cleaned up"
    ;;
  *) fail "unknown check $1" ;;
esac
echo ok
