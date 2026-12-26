#!/usr/bin/env bash
# Starts the app on a fresh account and checks that it stays alive, shows its window, and that
# the recording indicator lets clicks through, also when it is shown a second time.
#
#   xvfb-run -a scripts/linux-start-check.sh <AppImage or sayglyph-app>
#
# Needs an X server, xdotool, xwininfo (x11-utils) and python3. The home folder is a new empty
# one and there is no D-Bus session, so no keyring: the app must start and say what is missing.
# To check the start without network too, run it in `unshare --net` (.github/workflows/ci.yml).
set -euo pipefail

app="$(realpath "$1")"
work="$(mktemp -d)"
log="$work/app.log"
pid=""
cleanup() {
  if [[ -n "$pid" ]]; then kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; fi
  rm -rf "$work"
}
trap cleanup EXIT
fail() {
  echo "::error::$1"
  echo "--- log"; cat "$log"
  echo "--- windows"; xwininfo -root -tree || true
  exit 1
}
alive() { kill -0 "$pid" 2>/dev/null || fail "the app ended $1"; }

mkdir -p "$work/home" "$work/run"
chmod 700 "$work/run"
env -u DBUS_SESSION_BUS_ADDRESS -u WAYLAND_DISPLAY -u SAYGLYPH_DB_KEY \
  -u XDG_CONFIG_HOME -u XDG_DATA_HOME -u XDG_CACHE_HOME \
  HOME="$work/home" XDG_RUNTIME_DIR="$work/run" GDK_BACKEND=x11 APPIMAGE_EXTRACT_AND_RUN=1 \
  "$app" >"$log" 2>&1 &
pid=$!

# The id of a mapped window with exactly this title; empty if there is none.
visible() { xdotool search --onlyvisible --name "^$1\$" 2>/dev/null | head -1 || true; }
wait_visible() {
  for _ in $(seq 1 "$2"); do
    alive "before the window \"$1\" appeared"
    id="$(visible "$1")"
    if [[ -n "$id" ]]; then return 0; fi
    sleep 0.5
  done
  fail "no window \"$1\" after $(($2 / 2)) s"
}

wait_visible "Sayglyph" 120
echo "window shown: $id"

# Pixels of the window that take clicks (the X server's input shape).
input_area() {
  python3 -I - "$1" <<'PY'
import ctypes as c, sys
class Rect(c.Structure):
    _fields_ = [("x", c.c_short), ("y", c.c_short), ("w", c.c_ushort), ("h", c.c_ushort)]
x11, ext = c.CDLL("libX11.so.6"), c.CDLL("libXext.so.6")
x11.XOpenDisplay.restype = c.c_void_p
ext.XShapeGetRectangles.restype = c.POINTER(Rect)
ext.XShapeGetRectangles.argtypes = [c.c_void_p, c.c_ulong, c.c_int, c.POINTER(c.c_int), c.POINTER(c.c_int)]
n, order = c.c_int(), c.c_int()
r = ext.XShapeGetRectangles(x11.XOpenDisplay(None), int(sys.argv[1]), 2, c.byref(n), c.byref(order))
print(sum(r[i].w * r[i].h for i in range(n.value)))
PY
}

# No model is installed: holding the shortcut shows the indicator with "not ready".
for round in 1 2; do
  xdotool keydown Control_R; sleep 0.7; xdotool keyup Control_R
  wait_visible "Sayglyph overlay" 20
  area="$(input_area "$id")"
  echo "indicator shown ($round): $area px take clicks"
  ((area <= 1)) || fail "the recording indicator catches clicks ($area px)"
  for _ in $(seq 1 30); do [[ -z "$(visible "Sayglyph overlay")" ]] && break; sleep 0.5; done
  [[ -z "$(visible "Sayglyph overlay")" ]] || fail "the recording indicator stays on the screen"
done

sleep 5
alive "within a few seconds"
grep -q "no Secret Service is running" "$log" || fail "the missing keyring is not explained in the log"
if grep -n "panicked at" "$log"; then fail "a panic in the log"; fi
echo "ok: alive, window shown, clicks pass through the indicator"
