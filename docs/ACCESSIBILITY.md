# Accessibility

Sayglyph aims at **WCAG 2.2 level AA** for its windows and at full use with a
screen reader (VoiceOver on macOS, NVDA and Narrator on Windows, Orca on
Linux) and with the keyboard alone. This page says what was checked, how, and
what is still open. Status: 2 December 2026, v1.0 candidate (ROADMAP M9.3).

## What is checked automatically

`npm run a11y` in `app/` ([scripts/a11y-check.mjs](../app/scripts/a11y-check.mjs))
builds the browser preview with invented data (Vite mode `mock`), serves it on
127.0.0.1 and checks every screen and state in four variants: light and dark,
English (left to right) and Arabic (right to left). It runs on every pull
request (CI job *Accessibility*, Linux, Playwright's Chromium) and fails on:

- any **serious or critical** finding of [axe-core](https://github.com/dequelabs/axe-core)
  with the rule sets WCAG 2.0/2.1/2.2 A and AA plus best practice (moderate and
  minor findings are listed; there are none at present);
- a **keyboard problem**: a Tab stop without a visible focus ring, focus that
  cannot move on (a trap outside a dialog);
- **keyboard models** that do not work: arrows, Home and End in a radio group
  and the sidebar, Enter opens a screen and focus lands on its heading, Esc
  closes a dialog and focus returns to the button that opened it, the
  shortcut recorder can be cancelled and says what it waits for;
- **sideways scrolling at 200 % zoom**, for the default window (1180 × 780)
  and the smallest one (920 × 600), WCAG 1.4.4 and 1.4.10;
- a **colour token pair below WCAG AA** in `src/app.css`, light and dark:
  106 pairs, text ≥ 4.5:1 on every surface it is used on, focus rings, field
  edges and switch parts ≥ 3:1. axe cannot measure text on translucent or
  blurred surfaces ("incomplete"); the token check covers them by computation.

States covered (48 × 4 variants): the eight screens; recording and processing;
first run without an organisation; collapsed sidebar; history detail and
"clear" dialogs; history off; model removal dialog and a running download;
the shortcut recorder while it waits; audit log and reset dialogs; an
available update and updates switched off by policy; the dictionary with and
without suggestions; Windows and Linux texts; info and error toasts; every
onboarding step (also on Windows); the recording indicator in all six states;
200 % zoom of Home, History, Settings, Help and onboarding.

`--tree <dir>` also writes the accessibility tree of each state as YAML
(Playwright's ARIA snapshot); CI keeps it as the artifact `a11y-report`.

### Result

| | before this work | now |
|---|---|---|
| axe nodes, all states × 4 variants | 262 serious, 120 moderate | 0 |
| keyboard problems | 76 (focus ring not detected on search fields, no arrow keys in radio groups) | 0 |
| colour tokens below AA | 4 pairs (accent text on grey 4.3:1, field edges 1.5:1, light and dark) | 0 of 106 |
| sideways scrolling at 200 % zoom | Settings, Help | none |

## What changed for this

- **Keyboard.** Segmented controls are radio groups per the
  [APG pattern](https://www.w3.org/WAI/ARIA/apg/patterns/radio/): one Tab
  stop, arrows move the choice (mirrored in right-to-left), Home and End.
  The sidebar takes ↑ ↓ Home End. Every screen action is a button in the
  tab order; dialogs are native `<dialog>` (focus moves in, is trapped,
  Esc closes, focus returns). A screen change moves focus to its heading.
  All app shortcuts are listed in Help with the platform's modifier
  (⌘ on macOS, Ctrl on Windows and Linux) and in `aria-keyshortcuts`.
- **Shortcut recorder.** The recorder listens to the whole system (that is
  how fn or right ⌥ can be recorded), so every key pressed while it waits
  becomes the shortcut. Esc cancels; the button turns into *Cancel recording*
  (pointer; new command `cancel_record_shortcut`) and keeps the focus; a
  status line says what to do and, afterwards, that nothing changed. The
  fully accessible way to set a shortcut is the list of suggestions next to it.
- **Announcements.** Toasts go to two live regions that always exist: info
  politely, warnings and errors at once (`role="alert"`). Toasts stay while
  hovered or focused, and each has a labelled dismiss button. The engine pill
  in the sidebar is no longer a live region: nothing in Sayglyph speaks while
  the microphone is open, or the screen reader's voice would be dictated.
- **Zoom.** ⌘/Ctrl with + − 0 scale the main window (Tauri zoom hotkeys);
  below 720 px of width the sidebar collapses and settings rows put their
  control under the text, so 200 % needs no sideways scrolling.
- **Contrast.** Darker accent text in light mode; text fields and selects
  have an edge of ≥ 3:1; key caps in search fields use the secondary text
  colour.
- **Landmarks and names.** The context bar is a labelled complementary
  landmark; history rows are named by their text (WCAG 2.5.3, label in name);
  the recording indicator page has a `main` and a heading.

## Outside the web view

| | macOS | Windows | Linux |
|---|---|---|---|
| Results of a dictation ("Inserted", "Copied to clipboard", "Nothing heard", errors) | VoiceOver announcement request (`NSAccessibilityAnnouncementRequestedNotification`, high priority) | UI Automation notification event on the indicator window (`UiaRaiseNotificationEvent`, *ImportantMostRecent*) | `role="alert"` inserted in the indicator page per result (best effort, see below) |
| Start and end of a recording | sound cues | sound cues | sound cues |
| Tray / menu-bar menu | native menu, every item labelled; the first item states the engine state | same; the icon's tooltip (its accessible name) carries the state | same where the panel shows menus via AppIndicator; tooltips are not shown there |

"Listening" is never announced, only results: speech while the microphone is
open would end up in the text.

**Sound cues stay on by default for everyone** (Settings → Dictation →
Sounds). We decided against switching them on only when a screen reader is
detected: they are already on by default, detection differs per platform and
is unreliable (Orca and NVDA can start after Sayglyph), and a setting that
changes by itself would surprise people. Help tells screen-reader users to
keep them on.

## Known limitations

- **Real screen readers were not run in this round.** VoiceOver must not be
  started on the maintainer's Mac while it is in use remotely; the scripted
  test plan is in [research/2026-12-02-voiceover-test-plan.md](research/2026-12-02-voiceover-test-plan.md)
  and runs before v1.0. NVDA, Narrator and Orca were checked only through the
  accessibility tree (above), which is what they read in WebView2 and
  WebKitGTK, not with the screen readers themselves.
- **Windows announcements are compile-checked, not heard.** Narrator reads
  UI Automation notifications from any window; NVDA may drop notifications
  from a window that is not in the foreground, depending on its version and
  settings. Sound cues are the fallback. To verify: dictate into Notepad with
  NVDA and with Narrator on, expect "Inserted".
- **Linux announcements are best effort.** AT-SPI has no announcement an app
  can send without an accessible object in focus. WebKitGTK exposes
  `role="alert"` as a notification, which Orca reads from windows without
  focus in our understanding, but this is unverified. On Wayland the
  indicator may not show at all (the compositor decides). Sound cues are the
  reliable signal.
- **The shortcut recorder counts screen-reader keys.** VoiceOver (⌃⌥),
  NVDA (Insert, Caps Lock) or Orca keys pressed while it waits become the
  shortcut, or are rejected as a conflict. Use the suggestions list, or press
  Esc first. On Wayland the desktop owns global shortcuts; Sayglyph cannot
  record one there.
- **Tray tooltip on Linux.** AppIndicator panels do not show tooltips; the
  menu's first item carries the state instead.
- **Charts.** The words-per-day chart is a slider: arrows, Home and End
  pick a day and its value text reads the day and the count. The activity
  heat map is hidden from screen readers and has no keyboard access of its
  own; the same days (the last 12 weeks) can be read one by one in the line
  chart.
- **Accent colour as a fill** (dots, chart line, progress ring) is below
  3:1 on the light window background. It always comes with text that says
  the same (WCAG 1.4.1 and 1.4.11 are met by the text).

## What users should check

If you use Sayglyph with a screen reader, please tell us (an issue with the
label `accessibility`) whether:

1. after a dictation you hear "Inserted" or "Copied to clipboard"
   (NVDA and Narrator on Windows, Orca on Linux);
2. Tab, the arrow keys and Esc reach everything in the window;
3. the onboarding can be finished without a mouse, including the permission
   step (macOS opens System Settings; come back with ⌘Tab).

## How to run the check

```sh
cd app
npm ci
npx playwright install chromium   # once; or use --channel chrome
npm run a11y                       # all states, ~4 min
npm run a11y -- --only settings --verbose
npm run a11y -- --tokens-only      # colour tokens only, no browser
```

The browser preview itself (`npm run preview:mock`, then
`http://localhost:1430/?lang=ar#/settings`, `?platform=windows`, `?first=1`)
is the quickest way to try a change with the keyboard.
