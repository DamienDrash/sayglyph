# VoiceOver test plan (M9.3)

Scripted check of Sayglyph with VoiceOver on macOS, to run before v1.0. It
was written on 2 December 2026 without starting VoiceOver; the results go
into [ACCESSIBILITY.md](../ACCESSIBILITY.md) (section *Known limitations*).

## Rules for the run

- **Only while the owner is away from the Mac.** VoiceOver takes over the
  keyboard and the audio and has dropped his remote connection before.
- Always end VoiceOver, also when a step fails: run the whole plan inside
  a shell with a trap (below). Close Notes and TextEdit windows you opened;
  delete the test note.
- Use a build of the branch under test (`npm run tauri build` or the CI
  bundle), not `/Applications/Sayglyph.app`, and quit it afterwards.
- Speech is read back with AppleScript, so the run needs no one listening:
  VoiceOver Utility → General → *Allow VoiceOver to be controlled with
  AppleScript* must be on (one-time; the owner's decision, note it).
- Mute the output (`osascript -e 'set volume output muted true'`) so the
  microphone does not hear VoiceOver; unmute in the trap. Dictation steps
  then use the mock text below instead of a voice where possible.

```sh
#!/bin/zsh
set -u
mkdir -p /tmp/sg-vo && cd /tmp/sg-vo
cleanup() {
  osascript -e 'tell application "VoiceOver" to quit' 2>/dev/null
  osascript -e 'set volume output muted false'
  osascript -e 'tell application "Sayglyph" to quit' 2>/dev/null
}
trap cleanup EXIT INT TERM
said() { osascript -e 'tell application "VoiceOver" to content of last phrase'; }
vo() { osascript -e "tell application \"VoiceOver\" to tell commander to perform command \"$1\""; sleep 0.6; said; }
key() { osascript -e "tell application \"System Events\" to key code $1 ${2:-}"; sleep 0.6; said; }
osascript -e 'set volume output muted true'
open -a /path/to/build/Sayglyph.app && sleep 3
osascript -e 'tell application "VoiceOver" to activate' && sleep 3
# … steps below; append "step | heard | pass/fail" to /tmp/sg-vo/log.txt
```

Key codes: Tab 48, Return 36, Escape 53, Space 49, arrows ← 123 → 124 ↓ 125
↑ 126, Home 115, End 119. `key 48 'using shift down'` is ⇧Tab; `key 18 'using
command down'` is ⌘1.

## Steps

Expected speech is the English UI; wording may differ slightly between
macOS versions. "Contains" is enough.

### A. Main window

| # | Action | Expect (contains) |
|---|---|---|
| A1 | Open the main window from the menu bar menu (*Open Sayglyph*), wait 2 s | "Sayglyph", "Home", "heading level 1" |
| A2 | ⌘2 | "History", "heading level 1" (focus moved to the heading) |
| A3 | ⌘1, then Tab until the sidebar: VO+U (rotor) → Landmarks | landmarks "Main navigation", "Search history", "main", "Actions for this screen" |
| A4 | Focus *Home* in the sidebar, ↓ ↓ | "History, button", "Dictionary, button"; the selected item says "current page" |
| A5 | End, then Return | "Help, button", then "Help, heading level 1" |
| A6 | ⌘B, then VO+Space on the collapse button | "Collapse sidebar, expanded" → "Expand sidebar, collapsed" |
| A7 | ⌘7 (Settings), Tab to the *Recording indicator* radio group | "Notch, selected, radio button, 1 of 3" (one Tab stop for the group) |
| A8 | → | "Bottom, selected"; ← back (in the Arabic UI the arrows are mirrored) |
| A9 | Tab to a switch (*Sounds*) | "Sounds, on, switch"; Space → "off" |
| A10 | Tab to *Record…* (shortcut), Space | "Cancel recording, toggle button, selected" and "Press the keys … (esc cancels)" |
| A11 | Esc | "Recording cancelled. The shortcut is unchanged." Shortcut unchanged in the list |
| A12 | Shortcut list (pop-up button): VO+Space, pick another suggestion | "Shortcut set to …" (toast, polite) |
| A13 | Privacy → *Reset everything*, Space | dialog "Reset Sayglyph?", focus inside the dialog |
| A14 | Esc | dialog gone, focus back on "Reset everything" |
| A15 | History (⌘2), Tab to the first row's text, Space | "dialog", "Dictation", the text; Esc closes, focus back on the row |
| A16 | Copy in the detail dialog | "Copied" toast spoken |
| A17 | Trigger an error toast (Settings → *Minimum press*: type 5, Tab away) | "Error: Use a value between 50 and 2000 ms." spoken at once |
| A18 | ⌘+ three times, then ⌘0 | the page grows (screenshot), no sideways scrolling; ⌘0 back to normal |
| A19 | Help (⌘8): VO+U → Tables | the shortcuts table, rows read as "key – description" |

### B. Onboarding

Start it with Help → *Show the setup again* (nothing is reset).

| # | Action | Expect |
|---|---|---|
| B1 | Window opens | "Speak. It stays here, heading level 1"; list "Setup steps, 5 items", the current one "step" |
| B2 | Tab | the language pop-up button; Tab: "Set up Sayglyph ⏎, button" |
| B3 | Return | "Permissions …, heading level 1"; each permission row has a button "Allow" or "Open System Settings" |
| B4 | Tab to *Later*, Space | "Models …, heading level 1" |
| B5 | *Download all*, Space; wait | progress bars "Downloading …, 40 %"; at the end "Next, button" |
| B6 | Next → Try it | "Try it …, heading level 1"; text area labelled |
| B7 | Skip → Done | "You are ready, heading level 1", the shortcut summary, a button to open Sayglyph |

### C. Dictation results (VoiceOver announcements from Rust)

Open TextEdit with a new document (focus there, not in Sayglyph).

| # | Action | Expect |
|---|---|---|
| C1 | Hold the shortcut, say "test one two", release (unmute the mic only, output stays muted) | after the text appears: "Inserted" in `said` |
| C2 | Same with the cursor in no text field (Finder desktop) | "Copied to clipboard" |
| C3 | Hold the shortcut briefly without speaking | "Nothing heard · try again" |
| C4 | While recording | **no** speech at all (`said` unchanged from before the press) |
| C5 | Menu bar: VO+M twice to the extras, find Sayglyph, VO+Space | menu items with names; the first reads the state ("Ready – hold … to dictate"); the item's help text is "Sayglyph – Ready …" |

### D. Display settings

| # | Setting (System Settings → Accessibility → Display) | Expect |
|---|---|---|
| D1 | Reduce motion on | sidebar selection jumps, no flowing shapes; the indicator pill fades |
| D2 | Increase contrast on | hairlines darker, secondary text darker |
| D3 | Dark appearance | every screen readable; compare with the CI screenshots |

## Report

For each step: pass, fail with what was heard, or skipped with the reason.
Failures become issues with the label `accessibility`; the summary goes into
ACCESSIBILITY.md and the M9.3 evidence in ROADMAP.md.
