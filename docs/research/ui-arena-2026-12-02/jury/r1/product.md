# Round r1 — juror `product` (macOS product and visual design)

Judged from all shots and strips at 1×, both themes, RTL, and the code (`index.html`: rAF scheduling, reduced-motion path, focus rings, switch semantics, canvas/SVG cost).

## Scores

| Criterion | A Punktraster | B Quecksilber | C Tropfen & Raster | D Atem |
|---|---|---|---|---|
| 1 Lightness | 7 | 9 | 9 | 8 |
| 2 Organic motion | 8 | 8 | 9 | 7 |
| 3 Notch indicator | 9 | 5 | 7 | 7 |
| 4 macOS fit and craft | 6 | 7 | 8 | 9 |
| 5 Buildability and accessibility | 6 | 8 | 8 | 9 |
| **Total** | **36** | **37** | **41** | **40** |

## A — Punktraster (36)

Strongest
1. The best notch at 1×: a coloured rim light (amber hold, cyan hands-free, lilac command, green done, red error) shows the state before you read a single glyph, even out of the corner of your eye.
2. The dot morph has a meaning: the swarm turns the spinner into the check and the word count, so "done" reads as an arrival.
3. Flat surfaces, no cards, hairlines only. The weekly dot columns are a nice, quiet chart.

Fixes
1. Use the real red, yellow and green traffic lights. The grey ones look like an inactive window, and the window is never meant to look inactive.
2. Toggles: on and off look almost the same (a desaturated blue-grey track with a dot check against a dark track with a dot ring). Raise the on track to the accent at about 85 % opacity and keep a solid knob, so the state reads without the glyph. Shrink the 96×52 hero toggle to 64×36; it shouts in a settings list.
3. Drop the canvas `shadowBlur` per dot (10/18). In WebKit it is the most expensive call there is, made for every dot on every frame. Pre-render one glow sprite, or skip the glow on dots smaller than 2 px. Also replace the dot-matrix "1248" with SF Pro 56/300 tabular figures and keep the dots for glyphs only. At 1× the digits are harder to read than plain type and the most important number gets heavier, not lighter.

## B — Quecksilber (37)

Strongest
1. The lightest and most Apple-like home: SF hierarchy 26/600, 13 body, one 60/300 number, and a slim "average" track that explains the +57 % better than any card did.
2. The mercury toggle is real physics (head runs, neck pulls, tail snaps, 640 ms) drawn with SVG, without blur filters. The neck at 230–400 ms is the best single frame in the round.
3. The bead dripping from the notch (90–270 ms) before the pill springs open is the most organic notch entrance.

Fixes
1. The notch fails its main job. The state glyph is an 8 px chrome bead that is barely visible at 1×, and hold, hands-free, processing and done all show the same white bead; only the text changes. Make the bead at least 14 px, add a per-state colour (rim or glyph) as A does, and put the level ripple on a 3 px band that is actually visible, not on the 1 px bottom edge.
2. The chrome ball with its specular highlight and horizon line is skeuomorphic (2010 iOS, not macOS 26). Flatten it to two gradient stops and keep the stretch, or the toggle will look foreign next to System Settings.
3. Remove the half-chrome bead beside the selected sidebar item. It reads as a stray radio button. Let the selection fill do the stretching alone.

## C — Tropfen & Raster (41)

Strongest
1. It fuses both of the owner's favourites in the right order: "liquid first, dots after". The container moves like mercury (lead spring ω26 ζ.72, trail ω15 ζ.48, 80 ms later) and then the dots settle into the next glyph (720–780 ms). That gives motion a grammar, not decoration.
2. The lightest overall composition: a floating sidebar, no cards, 64/200 number, three AA text levels, generous 48–64 spacing. It reads as a quiet utility.
3. Sound engineering: closed-form springs make `?t=` exact, a single rAF scheduler that stops when idle (0 frames measured), the most complete focus-ring coverage, and a real reduced-motion path (180–240 ms, no scatter).

Fixes
1. Notch: hold (white mic) and processing (white swarm) are too alike in colour and size, and both stay at the 62 px "ear" height. Give processing a neutral silver, give hold a warmer tint, and use a single height for all listening modes so the pill does not jump. Remove the grey halo under the pill (the box-shadow glow); a notch indicator is pure black, without a light underneath.
2. Four bright amber `#EE7F2D` toggles in one list are loud for an app opened dozens of times a day. Lower the on track to about 70 % saturation, or show the amber only during the transition and settle on a calmer tone. Keep the dot I/O glyph in the knob, which is the signature.
3. The dot sidebar icons at 15 px blur into noise at 1× (Stile, Modelle, Einstellungen are hard to tell apart). Use SF-style line icons in the sidebar and keep dots only for the selected item and for state glyphs. Also centre the onboarding column; at present it hugs the left edge and the notch preview floats.

## D — Atem (40)

Strongest
1. The most native and calm: toggles that look like Apple's until they move, a sage accent, warm paper, and the cleanest light theme of the round. It would ship next to System Settings tomorrow.
2. One idea carried everywhere: the blob is the voice (rest, breathe, squircle for command, check, coral dash for error). The notch content sits in the ears beside the camera, which is correct for a real notch, and the glyph plus label are large and legible at 1×.
3. The simplest port: spring classes with a fixed 240 Hz substep, SVG `d`/transform only, rAF only while a spring moves, and AA at 5.9:1 and above.

Fixes
1. The large filled blob behind the word count is the one heavy element left. Remove the fill, or reduce it to a 1 px outline at 8 % opacity, and let the number stand on the paper.
2. Notch: hold and hands-free differ only by a thin orbit ring around the blob, which is easy to miss at a glance. Give hands-free a tint (mint) and a visible level on the ring. The pill is 336 px wide for a one-word label; reduce it to about 260 px so it grows out of the notch instead of covering the menu bar.
3. The motion is pleasant but generic (squash and stretch). It answers the "organic" brief less boldly than the owner's references. Add a meaningful morph to the toggle: let the knob take on the voice shape while it travels, then come back round when it lands.

## Ranking

1. **C — 41**
2. D — 40
3. B — 37
4. A — 36

C wins because it is the only entry that turns both references into one coherent motion system (liquid carries the state, dots carry the meaning) while staying as light and quiet as the most native entry. D is the safer, more Apple-native fallback. Borrow A's coloured rim light for C's notch, and the notch problem is solved.
