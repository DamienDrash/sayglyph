# Round r1 · juror `motion`

Sources: the shots and strips, each `index.html`, and my own renders in `/tmp/sg-arena/jury/motion/`. These are listening and processing frames at t = 400, 1500 and 3000 ms for each contestant (`mont-*.png`), plus an rAF count after the page settles.

Measured: all four run **0 rAF in 2 s** on `home` and `settings` once settled. The `notch` view ticks at 60 fps while it cycles through the states, which is expected. All four have a `prefers-reduced-motion` path.

## Scores

| Criterion | A Punktraster | B Quecksilber | C Tropfen & Raster | D Atem |
|---|---|---|---|---|
| 1 Lightness | 7 | 8 | 8 | 9 |
| 2 Organic motion | 7 | 8 | 9 | 7 |
| 3 Notch indicator | 8 | 5 | 8 | 5 |
| 4 macOS fit and craft | 7 | 6 | 8 | 8 |
| 5 Buildability and a11y | 7 | 8 | 7 | 8 |
| **Total** | **36** | **35** | **40** | **37** |

## A: Punktraster

**Strongest**
1. The morph means something. On the toggle, a dot ring scatters and re-forms as a check, so off becomes on as a sign, not only a position. On the notch, the processing ring becomes the check and "12" assembles beside it.
2. The notch states are the most distinguishable at a glance. Each has its own rim colour (orange hold, cyan hands-free, lilac command, silver processing, green done, red error), and each has its own glyph and EQ style.
3. Rendering is a pure function `(from, to, t)`, so frozen frames are exact and the rAF loop runs only while something moves.

**Fixes**
1. The dot scatter is too wide and lasts too long. With a 38 % stagger over 640 ms, the frames at 190–340 ms are pure noise. Cap the stagger at about 20 %, keep the scatter radius within the knob, and cut the toggle to about 480 ms.
2. Hold (`h ≈ 36`) and processing (`w 316, h 36`) have nearly the same geometry, so only colour tells them apart. Give hold a second row with a level and the elapsed time, or make processing visibly narrower, about 260 px.
3. Remove the permanent glow halo and rim light on every toggle in Settings. Light the rim only during the transition (fade it out within 200 ms after settle). Replace the dot-matrix "1248" with a real numeral: it reads as a gimmick and its legibility is poor.

## B: Quecksilber

**Strongest**
1. The best physical toggle in the round. The head leads with ease-in-out, the tail snaps with ease-in cubic, and the catenary neck pinches and breaks between 230 and 400 ms. You can read mass and surface tension.
2. The drip-from-notch opening (bead at 90 ms, pill springs open with overshoot by about 450 ms, label fades in afterwards) is well staged: the bead comes first, the container next and the content last.
3. The material is restrained (one droplet and no other ornament) and the code is clean: smooth-max geometry with no blur filter, so it is cheap in WebKit.

**Fixes**
1. The notch states do not read at a glance. Every state is the same black box with a 10 px bead, and the state is told only through text. Scale the bead to at least 18 px and give each state a distinct silhouette (ring for hands-free, a stretched gold capsule for command, a red split pair for error).
2. The bottom-edge ripple runs throughout listening: during a two-minute dictation the whole edge of the pill keeps moving, which is the opposite of calm. Move the level into the bead (scale 0.9–1.15) and keep the edge still, or limit the ripple amplitude to 1 px.
3. The 7-stop chrome gradient with a horizon line is skeuomorphic next to macOS 26. Use 3 stops and drop the specular blob. Make the sidebar bead's vertical thread (`strip-nav`, 112–308 ms) at least 4 px wide, or remove it: at present it looks like a rendering glitch. The page also throws on an unknown `?state=`. Fall back to idle.

## C: Tropfen & Raster (winner)

**Strongest**
1. The choreography is right: **liquid first, dots after**. The container moves on closed-form springs (lead ω26 ζ.72, trail ω15 ζ.48, with an 80 ms lag), and only then do the dots settle into the new glyph. Two layers with two jobs give a clear staging.
2. The notch opening is the best of the round. A droplet buds from the notch's lower edge (60–260 ms) and the wings spread 90 ms later, so the pill clearly grows *out of* the notch. When it closes, the dots leave first.
3. The states read well. The mic and EQ are white for hold, amber with a text line for hands-free, lilac with a cross for command, a swarm for processing, a green check for done and a coral triangle for error. The meter is a calm 7×7 column EQ, and the pill itself does not wobble during long dictation.

**Fixes**
1. The toggle knob keeps a visible pinch seam at 300–420 ms, after it has already arrived (`strip-toggle`). Let the neck relax completely before 280 ms, for example by clamping the neck depth to 0 once the lead spring is within 2 px.
2. Hold and processing share the same small pill. Give processing a narrower width (about −15 %) or a slow width breath of about 2 % at 0.5 Hz, so it reads as "working" even in peripheral vision. The pill's lower edge also wobbles during processing (120–260 ms). Make it settle within 200 ms.
3. The amber track (`#EE7F2D`) on four toggles at once is loud. Use amber only for the "on" dot glyph and a neutral track, or lower the saturation. Check that the light theme's `#EE7F2D` reaches 3:1 for the UI against `#FBFBFA` (it is borderline).

## D: Atem

**Strongest**
1. Textbook squash and stretch on the toggle. Stretch follows velocity, the knob squashes on landing (360 ms) and it settles by 600 ms. It is the most "physical" knob after B's, without B's chrome.
2. The calmest rest state: "breathes only while you speak, one breath on arrival, then still". The motion philosophy is exactly right for long dictation.
3. Everything runs on one spring integrator with a 240 Hz sub-step, used for both live and frozen frames, and the voice blob is reused across the notch, onboarding and the toggle. This is the easiest of the four to port to Svelte.

**Fixes**
1. The notch is the weakest part. All states share the same geometry, at notch height and only wider, and they differ by a 14 px blob and a label. There is no real level meter: blob radius 5→13.5 px is not enough. Add a second row while listening (height +16 px) or a 5-bar level in the right ear.
2. In `strip-notch` the "Hört zu" label is already visible at 60 ms, while the pill is still opening. Delay the label until width ≥ 90 % (about 180 ms) and then fade it over 200 ms.
3. The organic blob behind "1.248" on Home is decoration without a state change. It is noise by the brief's own rule, so drop it or let it react only when the count updates. Also, the page throws on an unknown `?state=`.

## Ranking

1. **C** (40)
2. **D** (37)
3. **A** (36)
4. **B** (35)

C wins because it is the only entry where the motion has a grammar: the liquid carries the change of place and the dots carry the change of meaning. That makes every state change both physical and legible, and the notch truly grows out of the hardware. A Dot Matrix only direction (A) is noisier, and B and D are calmer, but they mute the notch states.
