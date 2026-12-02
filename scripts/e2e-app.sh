#!/usr/bin/env bash
# Live test of the bundled app: starts Sayglyph.app in a throwaway home with
# test audio, opens a fresh TextEdit document, presses Fn synthetically and
# checks that the cleaned text arrives in TextEdit. Screenshots of the
# overlay and the main window go to $SAYGLYPH_SHOTS (default: the work dir).
# Needs an app built with scripts/build-app.sh --test-hooks (a normal build
# ignores SAYGLYPH_TEST_AUDIO). Needs an unlocked desktop session; run from a terminal that has
# Accessibility and Input Monitoring.
# SAYGLYPH_E2E_TRIGGER: shortcut spec (default fn), e.g. right-opt, ctrl+shift+space.
# SAYGLYPH_E2E_LANG: app language for the screenshots, e.g. ar, bg (default: the Mac's).
set -euo pipefail
cd "$(dirname "$0")/.."
app="target/release/bundle/macos/Sayglyph.app/Contents/MacOS/sayglyph-app"
cli="target/release/sayglyph"
[[ -x $app && -x $cli ]] || { echo "build first: scripts/build-app.sh --test-hooks" >&2; exit 1; }
models="${SAYGLYPH_MODELS:-$HOME/Library/Application Support/dev.Sayglyph.Sayglyph/models}"

work="$(mktemp -d /tmp/sayglyph-app-e2e.XXXXXX)"
shots="${SAYGLYPH_SHOTS:-$work}"
app_pid="" te_pid=""
cleanup() {
  # SIGTERM takes the app's normal exit path (engine shutdown).
  if [[ -n $app_pid ]] && kill "$app_pid" 2>/dev/null; then
    for _ in $(seq 50); do kill -0 "$app_pid" 2>/dev/null || break; sleep 0.1; done
    grep -q "GGML_ASSERT\|panicked" "$work/app.log" && echo "FAIL: unclean exit" && exit_code=1
  fi
  [[ -n $te_pid ]] && kill "$te_pid" 2>/dev/null || true
  [[ -z ${SAYGLYPH_KEEP:-} ]] && rm -rf "$work"
  exit "${exit_code:-$1}"
}
trap 'cleanup $?' EXIT

ln -s "$models" "$work/models"
export SAYGLYPH_HOME="$work" SAYGLYPH_DB_KEY="$(openssl rand -hex 32)"
trigger="${SAYGLYPH_E2E_TRIGGER:-fn}"
shortcut="$("$cli" --json shortcut "$trigger" --check | /usr/bin/python3 -c 'import json,sys; print(json.dumps(json.load(sys.stdin)["shortcut"]))')"
/usr/bin/python3 - "$shortcut" "${SAYGLYPH_E2E_LANG:-system}" > "$work/settings.json" <<'PY'
import json, sys
print(json.dumps({"onboarding_done": True, "trigger": json.loads(sys.argv[1]), "ui_language": sys.argv[2]}))
PY
key_args="$(/usr/bin/python3 -c 'import json,sys; s=json.loads(sys.argv[1]); print(",".join(s["modifiers"]), s["key"] if s["key"] is not None else -1)' "$shortcut")"
say -v Anna -o "$work/speech.wav" --data-format=LEI16@16000 \
  "Äh, wir treffen uns am Dienstag, nein, ich meine am Mittwoch um drei Uhr. Bring bitte die Präsentation von Seigliff mit. Meine Signatur."
"$cli" dict add Sayglyph --heard-as Seigliff >/dev/null
"$cli" dict add Sayglyph --heard-as Saygliff >/dev/null
"$cli" snippets add "meine Signatur" "Beste Grüße, Damien" >/dev/null

cat > "$work/fn.swift" <<'SWIFT'
import CoreGraphics
import Foundation
// Presses a shortcut: fn.swift <seconds> <modifier,…> <key code or -1>.
let mods: [String: (CGKeyCode, UInt64)] = [
  "fn": (63, 0x800000), "left_control": (59, 0x40001), "right_control": (62, 0x42000),
  "left_option": (58, 0x80020), "right_option": (61, 0x80040), "left_shift": (56, 0x20002),
  "right_shift": (60, 0x20004), "left_command": (55, 0x100008), "right_command": (54, 0x100010),
]
let names = CommandLine.arguments[2].split(separator: ",").map(String.init)
let key = Int(CommandLine.arguments[3])!
var flags: UInt64 = 0
func post(_ code: CGKeyCode, _ down: Bool, flagsChanged: Bool) {
  let e = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down)!
  if flagsChanged { e.type = .flagsChanged }
  e.flags = CGEventFlags(rawValue: flags)
  e.post(tap: .cghidEventTap)
  Thread.sleep(forTimeInterval: 0.02)
}
for n in names { flags |= mods[n]!.1; post(mods[n]!.0, true, flagsChanged: true) }
if key >= 0 { post(CGKeyCode(key), true, flagsChanged: false) }
Thread.sleep(forTimeInterval: Double(CommandLine.arguments[1])!)
if key >= 0 { post(CGKeyCode(key), false, flagsChanged: false) }
for n in names.reversed() { flags &= ~mods[n]!.1; post(mods[n]!.0, false, flagsChanged: true) }
SWIFT
cat > "$work/wins.swift" <<'SWIFT'
import CoreGraphics
let pid = Int(CommandLine.arguments[1])!
let list = CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as! [[String: Any]]
for w in list where (w[kCGWindowOwnerPID as String] as? Int) == pid {
  let width = ((w[kCGWindowBounds as String] as? [String: Any])?["Width"] as? Int) ?? 0
  print(w[kCGWindowNumber as String]!, width, (w[kCGWindowName as String] as? String) ?? "-")
}
SWIFT
cat > "$work/focused.swift" <<'SWIFT'
import ApplicationServices
import AppKit
// Prints the value of the focused text element of the frontmost app.
let app = NSWorkspace.shared.frontmostApplication!
let ax = AXUIElementCreateApplication(app.processIdentifier)
var el: CFTypeRef?
AXUIElementCopyAttributeValue(ax, kAXFocusedUIElementAttribute as CFString, &el)
var v: CFTypeRef?
if let el { AXUIElementCopyAttributeValue(el as! AXUIElement, kAXValueAttribute as CFString, &v) }
print("\(app.localizedName ?? "-")\t\((v as? String) ?? "")")
SWIFT
swiftc -O -o "$work/focused" "$work/focused.swift"
swiftc -O -o "$work/fn" "$work/fn.swift"
swiftc -O -o "$work/wins" "$work/wins.swift"

SAYGLYPH_TEST_AUDIO="$work/speech.wav" RUST_LOG=warn "$app" >"$work/app.log" 2>&1 &
app_pid=$!
sleep 12 # models load

doc="$work/target.txt"; : > "$doc"
# TextEdit is quit at the end, so it must not hold anyone's documents now.
pgrep -x TextEdit >/dev/null && { echo "TextEdit is running; close it first" >&2; exit 1; }
open -F -a TextEdit "$doc"
sleep 3
te_pid="$(pgrep -n -x TextEdit)"
front="$("$work/focused" | cut -f1)"
[[ $front == TextEdit ]] || { echo "TextEdit is not frontmost ($front); refusing to dictate into another app" >&2; exit 1; }

# shellcheck disable=SC2086 # two words: modifiers and key code
"$work/fn" 2.5 $key_args &
fn_pid=$!
sleep 1.2
overlay="$("$work/wins" "$app_pid" | awk '/overlay/{print $1; exit}')"
[[ -n $overlay ]] && screencapture -x -o -l "$overlay" "$shots/app-overlay-recording.png"
wait "$fn_pid"
sleep 0.4
[[ -n $overlay ]] && screencapture -x -o -l "$overlay" "$shots/app-overlay-processing.png"
sleep 7

text="$("$work/focused" | cut -f2-)"
echo "in TextEdit: $text"
grep -q "Mittwoch" <<<"$text" || { echo "FAIL: dictation did not arrive"; exit 1; }
grep -q "Dienstag" <<<"$text" && { echo "FAIL: self-correction kept"; exit 1; }
grep -q "Sayglyph" <<<"$text" || { echo "FAIL: dictionary not applied"; exit 1; }
grep -q "Beste Grüße, Damien" <<<"$text" || { echo "FAIL: snippet not expanded"; exit 1; }
# A shortcut with a key must not type that key into the app.
grep -q "^ \| $" <<<"$text" && { echo "FAIL: shortcut key reached the app: [$text]"; exit 1; }
"$cli" history list --limit 1
grep '"event":"dictation"' "$work/audit.jsonl" | tail -1

# A second start hands over to the running instance, which shows its window.
"$app" >/dev/null 2>&1 || true
sleep 6
main="$("$work/wins" "$app_pid" | awk '$3=="Sayglyph" && $2>600 {print $1; exit}')"
[[ -n $main ]] && screencapture -x -o -l "$main" "$shots/app-main.png"
# Menu bar menu texts in the app language (read through Accessibility).
cat > "$work/tray.swift" <<'SWIFT'
import ApplicationServices
import Foundation
// Opens Sayglyph's menu bar menu, prints its item titles, closes it again.
func attr(_ e: AXUIElement, _ name: String) -> CFTypeRef? {
  var v: CFTypeRef?
  AXUIElementCopyAttributeValue(e, name as CFString, &v)
  return v
}
let ax = AXUIElementCreateApplication(pid_t(Int(CommandLine.arguments[1])!))
guard let bar = attr(ax, "AXExtrasMenuBar"), let icons = attr(bar as! AXUIElement, "AXChildren") as? [AXUIElement],
  let icon = icons.first else { print("no menu bar item"); exit(1) }
AXUIElementPerformAction(icon, kAXPressAction as CFString)
Thread.sleep(forTimeInterval: 0.6)
if let menus = attr(icon, "AXChildren") as? [AXUIElement], let menu = menus.first,
  let items = attr(menu, "AXChildren") as? [AXUIElement] {
  for i in items { if let t = attr(i, "AXTitle") as? String, !t.isEmpty { print("  menu: \(t)") } }
  AXUIElementPerformAction(menu, kAXCancelAction as CFString)
}
SWIFT
swiftc -O -o "$work/tray" "$work/tray.swift" && "$work/tray" "$app_pid"
echo "PASS – screenshots in $shots"
