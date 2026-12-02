# Round r2 — juror `product` (macOS product and visual design)

Checked against each `changes-r2.md`: all new shots at 1× in both themes, the strips, and the code. I measured idle cost myself with Playwright (`/tmp/sg-arena/jury/product/idle.cjs`). On home (dark), settings (light) and notch (dark), I clicked a nav item or toggle, waited for it to settle, and counted `requestAnimationFrame` calls over the next 2 s. A, C and D all scored **0**, with no page errors.

## Scores

| Criterion | A Punktraster | C Tropfen & Raster | D Atem |
|---|---|---|---|
| 1 Lightness | 8 (+1) | 9 | 9 (+1) |
| 2 Organic motion | 8 | 9 | 8 (+1) |
| 3 Notch indicator | 9 | 9 (+2) | 9 (+2) |
| 4 macOS fit and craft | 7 (+1) | 8 | 9 |
| 5 Buildability and accessibility | 8 (+2) | 8 | 9 |
| **Total** | **40** | **43** | **44** |

## Which fixes really landed

**A**
- Landed: the real traffic lights. The toggles: a solid light knob on a solid `#4a72f0` track against a neutral off track, which now reads at a glance in both themes. The hero toggle is now 64×36. `shadowBlur` is gone and the glow is 0 at rest. "1.248" is SF 56/300 with a dot row underneath that carries meaning. The sidebar uses line icons. Processing is narrower and silver.
- Partly landed: the hero toggle (64×36) still sits in the same list as 40×24 rows, so one list has two sizes. The selected nav item still swaps to a fuzzy dot glyph at 15 px (Einstellungen in `settings-light.png`). The "Freihändig diktieren" button icon is still a dot glyph that reads as a smudge at 1×.

**C**
- Landed: a rim light per state (amber, cyan, lilac, silver, green, coral). It is the clearest fix of the round, and every state is now distinguishable at 1× in both themes. The grey halo is gone. All active states share one height, so the pill no longer jumps. Processing is silver and narrower. The on track is muted (`#B57A4E`), and the off track has an outline at ≥3:1. The pinch seam after landing is gone. The sidebar uses line icons with a dot icon only on the selected item. Onboarding is centred.
- Not quite landed: the knob in dark mode is still a dark disc with amber dots on an amber track. It reads, but it is the one control that does not look like macOS. Done and error still show an empty right ear, and processing shows a faint 6-dot wave there, so the right side is the least legible part of the pill.

**D**
- Landed: each state now has its own geometry, colour and silhouette. Listening grows a second row, processing and done are compact, error is wide and low. The breath ribbon is the best level meter in the round: at 1× it shows the voice, not a bar chart. The label waits until the pill is 90 % open, so no text ever crawls out of the notch. The in-breath before every move gives the motion a signature of its own. The blob fill behind "1.248" is gone. The toggle settles in about 550 ms instead of 1306 ms. Unknown `?state=` values fall back safely.
- Not landed (and not raised by me in r1, my miss): the traffic lights are still grey in both themes, so the window looks inactive in every shot.

## What still has to change before D is built

1. Use the real red, yellow and green traffic lights in the mocks. In Tauri, use the native titlebar (`titleBarStyle: Overlay`) so the system draws them, and inset the sidebar header by 28 px.
2. Notch copy: "Kein Mikrofon" and "Befehl" are too terse. Use the label to tell people what to do next ("Kein Mikrofon · in Einstellungen wählen", "Befehl · sag, was sich ändert"), at 12/600 with a maximum pill width of 300 px. Keep the timer in the right ear, but drop it for hold under 3 s so a short dictation is not noisy.
3. Hold is warm white and done is mint, but hands-free is also mint. Give hands-free a distinct tint (for example a cool cyan `#8FD3E8`), so that "still listening" and "finished" never share a colour.
4. The 14-day ribbon on home shows the shape language but not the data. Mark the average as a 1 px hairline, and show the value of the hovered day as a tooltip. The `aria-label` must list the actual numbers, not only "last 14 days".
5. Reduced motion: the ribbon must not trace the level in real time. Show a static blob scaled in 3 steps (quiet, speaking, loud), updated at most every 250 ms.
6. Port: one `Spring.ts`, a `Voice.svelte` that takes the mode and level props, and `NotchPill.svelte` as a separate `NSPanel` window at level `.statusBar` and above. That pill window is the one place where the WebView must be transparent and click-through.

## Final winner

**D — Atem (44)**, one point ahead of C. Both now have a notch that works at 1×. D wins for a quiet utility opened dozens of times a day: it is the calmest and most native in both themes, its breath ribbon makes the voice itself the level meter, and it is the cheapest to port and keep at 0 % CPU when idle. C remains the bolder answer to the owner's Dot Matrix lean. If he wants the dots, C is a fully valid winner, and the margin is within taste.

## What the losers could give the winner

- **C:** adopt its instructive pill labels ("Hört zu · loslassen fügt ein") and its rule that every active state shares one height, because both remove guesswork at a glance; leave its dot glyphs, which would clash with D's soft shapes.
- **A:** adopt one element, the word count in the right ear on "done" (the green "12"), which confirms how much was inserted without opening the app.
