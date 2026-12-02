#!/usr/bin/env bash
# Live test of the bundled app: starts Sayglyph.app in a throwaway home with
# test audio, opens a fresh TextEdit document, presses Fn synthetically and
# checks that the cleaned text arrives in TextEdit. Screenshots of the
# overlay and the main window go to $SAYGLYPH_SHOTS (default: the work dir).
# Needs an unlocked desktop session; run from a terminal that has
# Accessibility and Input Monitoring.
set -euo pipefail
cd "$(dirname "$0")/.."
app="target/release/bundle/macos/Sayglyph.app/Contents/MacOS/sayglyph-app"
cli="target/release/sayglyph"
[[ -x $app && -x $cli ]] || { echo "build first: scripts/build-app.sh" >&2; exit 1; }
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
echo '{"onboarding_done": true}' > "$work/settings.json"
say -v Anna -o "$work/speech.wav" --data-format=LEI16@16000 \
  "Äh, wir treffen uns am Dienstag, nein, ich meine am Mittwoch um drei Uhr. Bring bitte die Präsentation von Seigliff mit. Meine Signatur."
"$cli" dict add Sayglyph --heard-as Seigliff >/dev/null
"$cli" dict add Sayglyph --heard-as Saygliff >/dev/null
"$cli" snippets add "meine Signatur" "Beste Grüße, Damien" >/dev/null

cat > "$work/fn.swift" <<'SWIFT'
import CoreGraphics
import Foundation
func fn(_ down: Bool) {
  let e = CGEvent(keyboardEventSource: nil, virtualKey: 63, keyDown: down)!
  e.type = .flagsChanged
  e.flags = down ? CGEventFlags(rawValue: 0x800000) : []
  e.post(tap: .cghidEventTap)
}
fn(true); Thread.sleep(forTimeInterval: Double(CommandLine.arguments[1])!); fn(false)
SWIFT
cat > "$work/wins.swift" <<'SWIFT'
import CoreGraphics
let pid = Int(CommandLine.arguments[1])!
let list = CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as! [[String: Any]]
for w in list where (w[kCGWindowOwnerPID as String] as? Int) == pid {
  print(w[kCGWindowNumber as String]!, (w[kCGWindowName as String] as? String) ?? "-")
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

"$work/fn" 2.5 &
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
"$cli" history list --limit 1
grep '"event":"dictation"' "$work/audit.jsonl" | tail -1

# A second start hands over to the running instance, which shows its window.
"$app" >/dev/null 2>&1 || true
sleep 6
main="$("$work/wins" "$app_pid" | awk '$2=="Sayglyph"{print $1; exit}')"
[[ -n $main ]] && screencapture -x -o -l "$main" "$shots/app-main.png"
echo "PASS – screenshots in $shots"
