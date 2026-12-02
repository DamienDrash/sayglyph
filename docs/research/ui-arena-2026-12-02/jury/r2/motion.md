# Round r2 · juror `motion`

## What I checked

My renders are in `/tmp/sg-arena/jury/motion/r2/`.

**Idle and settle frames.** I counted rAF calls on `home`, `settings` and `onboarding`, and the frames one toggle click needs to settle.

**Long dictation.** I froze the notch at t = 10.0–10.4 s in 100 ms steps (`long-*.png`) and measured the change from one frame to the next as the mean absolute difference and the share of pixels changed by more than 24 levels.

**C's toggle tail.** I rendered 340–720 ms of C's toggle (`C-toggle-tail.png`).

| | A | C | D |
|---|---|---|---|
| Idle rAF per 2 s (home, settings, onboarding) | 0 / 0 / 0 | 0 / 0 / 0 | 0 / 0 / 0 |
| Frames for one toggle click | 30 | 43 | 33 |
| Unknown `?state=` | no error | no error | no error, falls back to idle |
| Long dictation, hold: mean diff / pixels changed per 100 ms | 0.08 / 0.06 % | **0.03 / 0.05 %** | 1.48 / 0.92 % |
| Hands-free | 0.03 / 0.02 % | 0.03 / 0.05 % | 1.22 / 0.98 % |
| Command | 0.11 / 0.13 % | 0.03 / 0.05 % | 0.54 / 0.50 % |
| Processing | 0.17 / 0.23 % | 0.44 / 0.55 % | 0.16 / 0.25 % |

## Scores

| Criterion | A Punktraster | C Tropfen & Raster | D Atem |
|---|---|---|---|
| 1 Lightness | 8 | 8 | 9 |
| 2 Organic motion | 8 | 9 | 8 |
| 3 Notch indicator | 8 | 9 | 8 |
| 4 macOS fit and craft | 8 | 8 | 8 |
| 5 Buildability and a11y | 8 | 8 | 8 |
| **Total** | **40** (r1 36) | **42** (r1 40) | **41** (r1 37) |

## Fixes that landed

### A
- **Landed.** The toggle takes 480 ms and the scatter stays inside the knob. The knob arrives by about 100 ms and the dots re-form after it, which is clean staging (`strip-toggle`). The rim light is 0 at rest and the track/knob contrast is solid.
- **Landed.** The pill takes 600 ms and the silver → green rim sweep in `strip-notch` is gradual and readable. The "1.248" is real type now.
- **Landed.** Processing is narrower than hold (256 vs 344). The rims read at once: orange, cyan, lilac, silver, green, red.
- **Still open.** Hold is still a single row with no label: the pill hangs only about 8 px below the notch, so at a glance it is "the notch, a bit orange". Processing (silver rim on black) is easy to miss.

### C
- **Landed: seam.** It is gone. From 340 ms on the knob is round and settled by about 560 ms. A faint drop-shadow ghost still trails by 1–2 px at 420–460 ms.
- **Landed: notch.**
  - Each state has its own rim light in six distinct hues; the glyph and meter take the same colour. In `notch-states` you can name every state from its colour alone.
  - All active states share one height, so the pill no longer jumps between them.
  - Processing is about 14 % narrower.
  - The grey halo is gone.
- **Landed: calm.** In listening states the pill is the quietest of the three: 0.05 % of pixels change per 100 ms, and only the 7×7 meter moves. This is exactly right for a two-minute dictation.
- **Landed: reduced motion and DOM.** Nav uses 0 frames under reduced motion. The notch SVG has 24 nodes.
- **Only partly landed: "no wobble, settles in 200 ms".** In `strip-notch` row 2, Schreibt → Eingefügt, the lower edge still shows a visible wave at 60–120 ms.

### D
- **Landed: notch.** It is the biggest change of the round.
  - Each state now has its own geometry: two-row listening, compact processing and done, wide and low error.
  - Each state has its own silhouette: blob, orbit, squircle, ripples, check, dash.
  - The label waits until the pill is open (visible at 320 ms, not 60 ms).
  - The breath ribbon is the best *idea* of the round: the level history becomes a shape, and processing literally inhales it (`strip-notch-inhale`, 0–360 ms). That morph carries meaning.
- **Landed: toggle.** It settles in 33 frames (was 76). The home blob is gone, and an unknown state no longer throws.
- **Not landed: rim colours.**
  - Hold (warm white) and processing (silver) have nearly the same grey rim.
  - Done uses the same mint as hands-free.
  - Colour alone does not tell you the state; you need the shape.
- **New problem: long-dictation calm.** The ribbon changes 15–30× more pixels than C's meter every 100 ms, over a 160 px band right under the camera. For a 10-second note it is lovely; for a 5-minute dictation it is a constant flicker in peripheral vision.

## Before C is built

1. **Notch, processing → done.** Use the live-state spring (ω30 ζ.86) for the height change too, or clamp the lower-edge wave amplitude to 0 when both states have the same height. The edge must be flat by 120 ms.
2. **Toggle.** Move the knob's drop shadow onto the same transform as the knob, so it does not trail at 420–460 ms. Settle by 480 ms rather than about 560 (it is 43 frames today; aim for 30 or fewer).
3. **Off toggle.** Drop either the outlined track or the knob's inner grey ring. Two concentric outlines at rest read as busy at 40×24.
4. **Labels.** Make the hand-over between labels overlap. "Schreibt …" is gone by 180 ms and "Eingefügt" appears at about 260 ms, so 80 ms of the pill has no text. Fade out over 120 ms and start the fade-in at 100 ms.
5. **Borrow D's best idea.** When processing starts, gather the meter's dots into the swarm (the same particles, an "inhale", about 300 ms) instead of starting a fresh swarm. This gives C the one meaningful hold → processing morph it still lacks, and it costs no calm.
6. **Hold meter.** At low input the 7×7 EQ almost vanishes (all columns dim at 10.4 s). Keep the bottom row of the meter always at 40 % opacity, so the user can tell it is listening during silence.

## Winner: C

C wins. Its grammar (liquid carries place, dots carry meaning) held up through the fixes. Its six rim colours make every state readable at a glance, and it is by far the calmest during long dictation, which is the indicator's main job. D is a close second with the stronger hold → processing idea, but its colours do not separate the states and its ribbon flickers.
