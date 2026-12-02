# Round r1 · Juror `engineering`

Viewpoint: principal front-end engineer and accessibility specialist who would build the winner in Svelte 5 inside a Tauri/WebKit WebView. I read every `index.html` and ran my own measurements with Playwright (Chrome, 1100×720, DPR 1). The scripts and raw data are in `/tmp/sg-arena/jury/engineering/` (`measure.cjs` → `raf.json`, `a11y.cjs` → `a11y.json`, `toggles-zoom.png`). The timings come from Chromium, not WebKit, so read them as relative, not absolute.

## Measurements

| | A Punktraster | B Quecksilber | C Tropfen & Raster | D Atem |
|---|---|---|---|---|
| rAF frames idle, 3 s (home, settings, onboarding, light; normal and reduced) | 0 everywhere | 0 everywhere | 0 everywhere | 0 everywhere |
| Running CSS animations while idle | 0 | 0 | 0 | 0 |
| rAF after the animation settles (toggle, nav) | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| Toggle click: frames / time until the loop stops | 27 / 755 ms | 32 / 696 ms | 44 / 775 ms | **76 / 1306 ms** (spring tail) |
| Toggle with reduced motion | 14 f / 292 ms | 1 f (CSS fade) | 15 f / 285 ms | 1 f (CSS fade) |
| Nav click with reduced motion | 1 f | 0 f | **43 f (dot icons still morph)** | 0 f |
| Script per rAF frame, notch cycle (avg / max) | 0.15 / 0.4 ms | 0.57 / 1.9 ms | 0.73 / 2.4 ms | 0.43 / 1.5 ms |
| Notch cycle, 4 s: task / layout / style | **202 / 0.2 / 0.2 ms** (canvas, 2 layouts) | 422 / 34 / 62 ms (223 layouts) | 561 / 53 / 83 ms (240 layouts) | 240 / 28 / 20 ms (211 layouts) |
| Notch render surface | 1 canvas (DPR-aware) + glow | 28 SVG nodes, 7-stop gradients | 80 SVG nodes (dots) | 17 SVG nodes |
| `?state=&t=` frozen: frames | 0 | 0 | 0 | 0 |
| DOM nodes on home (SVG nodes) | 556 (440) | 147 (48) | 285 (193) | **131 (27)** |
| Lowest text contrast, dark / light | 5.19 / 4.72 | 4.93 / **4.60** | 5.26 / 4.81 | **6.45 / 5.24** |
| Toggle state readable without colour (knob against track) | **weak**: dark knob on dark track ≈1.1:1, state only in a 4 px dot glyph | chrome knob, position | dot glyph + colour | white knob ≈10:1, position |
| Focus ring | 2 px outline, all controls | 2 px outline | 2 px outline | 2 px outline |
| Switches | `button[role=switch]` + `aria-labelledby` | same | same | same |
| `aria-live` on the notch | polite | polite | polite | polite |
| Logical properties (count) / physical `left:` | 48 / 0 | 33 / 3 (JS geometry) | 40 / 1 | 26 / 0 |
| RTL shot | mirrors, traffic lights right | mirrors, slider mirrored | mirrors, Arabic-Indic digits | mirrors, Arabic-Indic digits |

All four meet the hard 0 %-idle rule and the WCAG AA rule for text. The differences are in the cost per frame while something moves, the reduced-motion path and the non-text contrast of the toggle.

## Scores

| Criterion | A | B | C | D |
|---|---|---|---|---|
| 1 Lightness | 7 | 9 | 8 | 7 |
| 2 Organic motion | 7 | 8 | 9 | 7 |
| 3 Notch indicator | 9 | 5 | 8 | 6 |
| 4 macOS fit and craft | 7 | 8 | 7 | 8 |
| 5 Buildability and accessibility | 7 | 8 | 7 | 9 |
| **Total** | **37** | **38** | **39** | **37** |

## A · Punktraster

Strongest:
1. Best notch: the rim-light colour (orange hold, cyan hands-free, lilac command, green done, red error) together with a distinct dot glyph makes every state readable at a glance. The pill grows clearly below the notch.
2. Cheapest to animate: one DPR-aware canvas, 0.15 ms of script per frame, 2 layouts in 4 s of notch cycling. The rendering functions are pure `(from, to, t)`, so screenshots are exact.
3. Cleanest reduced-motion path: nav takes 1 frame, the toggle cross-fades its dots in place in 292 ms, and nothing scatters.

Fixes:
1. Toggle non-text contrast: the knob is about 1.1:1 against the track and the off/on state sits in a 4 px dot ring or check. Raise the knob fill to at least 3:1 against the track (for example `#d9dbe2` on `#2a2d36`) or make the on-track the accent at full strength.
2. Drop the 440 static SVG dot nodes on home (the dot-matrix "1248" and the dotted nav icons): draw the big number once into a canvas or a single `<path>`, and use plain line icons in the sidebar. This halves the DOM and reads more like macOS.
3. The hero toggle (about 96×52) is oversized next to 44×24 rows. Use one size (about 38×22) and move the "hero" into the motion, not the scale. Replace the glow from `backdrop-filter`/shadow on the pill with a 1 px stroke plus an opacity-animated outer stroke, which is cheaper in WebKit.

## B · Quecksilber

Strongest:
1. Lightest and most native screen: line icons, no mono, one accent, a real section hierarchy. Next to Apple's System Settings it would not stand out.
2. A physically convincing toggle: the head leads, the neck pinches (smooth-max union, no blur filter), then a damped wobble over 640 ms. Reduced motion turns it into a 1-frame CSS fade.
3. A small DOM (147 nodes) and one generic `animate()`/`tick` scheduler that maps 1:1 onto a Svelte `tweened`/store.

Fixes:
1. The notch states differ mostly by text: hold and hands-free are both a 10 px chrome bead. Give each mode its own silhouette at 18 px or more (drop, ring, gold drop), and colour the bottom ripple per mode, as command already does.
2. Per-frame cost: the notch rewrites `d` on gradient-filled paths (223 layouts, 62 ms of style recalculation in 4 s). Cache the 7-stop `<linearGradient>` once in `<defs>` and animate only `transform` on the bead group; rebuild the path only on the ripple edge.
3. Contrast is the tightest: 4.60:1 for 11.5 px footer text in light. Darken `#6b6b70` to `#5f5f64` (≥5:1). The chrome knob on a 28 px toggle reads skeuomorphic: flatten it to two stops at small sizes.

## C · Tropfen & Raster

Strongest:
1. Takes both of the owner's favourites without collage: "liquid first, dots after". The container necks like mercury (lead ω26 ζ.72, trail ω15 ζ.48, 80 ms delay) and the content re-forms as dots. This is the most alive and meaningful motion.
2. Good notch: it buds out of the notch (380 ms), then the wings spread 90 ms later; each state has its own dot glyph and colour. Closed-form springs keep `?t=` deterministic.
3. Code already shaped as components: `class Toggle`, `Sidebar`, `Segmented`, `Notch`, `Dots` and one `Anim` job scheduler, which become `.svelte` files almost 1:1.

Fixes:
1. Reduced motion is incomplete: a nav click still runs 43 rAF frames because the dotted nav icon morphs for 720 ms. Under `REDUCED`, swap the icon with a 200 ms opacity cross-fade and do not start a `Dots` job.
2. Most expensive notch: 80 SVG `<circle>`s are rewritten per frame (561 ms of task and 83 ms of style in 4 s, 2.4 ms script max). Draw the dots into one `<path>` per glyph (circles as arc segments) or a single canvas, which brings it down to A's level.
3. The amber `#EE7F2D` on-tracks on every toggle shout on a settings page. Keep amber for the notch and the selection, and use a quieter on-track (amber at 70 % on a neutral, or the system accent). The hold pill has no text label: add "Hört zu" so that hold and hands-free also differ in words.

## D · Atem

Strongest:
1. The best accessibility numbers: minimum text contrast 6.45:1 dark and 5.24:1 light, a white knob about 10:1 against its track, reduced motion as a 1-frame snap behind a 260 ms fade.
2. The leanest build: 131 DOM nodes, 27 SVG nodes, a 240 ms notch task per 4 s. One `Spring` class with fixed 240 Hz sub-steps drives live and frozen frames from the same code.
3. One clear metaphor (`Voice.svelte` used by the notch and onboarding), a small API surface and the lowest porting risk.

Fixes:
1. The notch is too quiet for the problem it must solve (the overlay goes unnoticed): the pill only widens at menu-bar height and the voice blob is about 16 px. Let it grow 10–14 px below the notch and give the level a visible range (blob scale 0.8–1.4).
2. Add a rest threshold to `Spring` (|v| < 0.01 and |x − target| < 0.1 px, then stop): the toggle keeps rAF alive for 1306 ms / 76 frames when the visible motion ends around 600 ms.
3. The blob card behind "1.248" is the one heavy element on home: drop the fill, or use it only when it means something (for example during dictation). The motion is pleasant but tame against the owner's Mercury/Dot Matrix wish: add a visible neck or stretch to the selection at 2× speed.

## Ranking

1. **C · 39**: the most alive motion, a strong notch and the most componentised code. Its two engineering debts, the dots as many SVG nodes and the reduced-motion path of the nav icons, are fixable in a day.
2. **B · 38**: the lightest and most native screens, but a weak notch.
3. **A · 37**: the best notch and the cheapest per frame, but the toggle contrast and the dot ornament are heavy.
4. **D · 37**: the safest to build and the most accessible, but the notch and the motion are too timid.

**Why C wins:** it is the only design that turns both of the owner's references into one system with a meaning (the container flows, the content re-forms), keeps idle at 0 frames, and is already shaped as components. Port its dots to A's renderer (one canvas or one path per glyph) and it is also cheap per frame.
