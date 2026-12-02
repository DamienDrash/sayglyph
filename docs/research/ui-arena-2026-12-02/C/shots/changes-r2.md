# C · Round 2 changes

Everything that won in round 1 is unchanged: "liquid first, dots after", the closed-form springs, the bud from the notch, the dot glyphs, the light layout and 0 frames when idle.

## Notch: readable at 1× by colour and shape
- Every active state has its own **rim light**: a crisp 1.3 px stroke plus a soft outer stroke on the pill. The colours are amber for hold, cyan for hands-free, lilac for command, silver for processing, green for done and coral for error. The glyph and meter take the same colour.
- The grey halo under the pill is gone, so the pill itself is pure black.
- **Hold and processing differ clearly:**
  - Hold is amber with a mic, a level EQ and the label "Hört zu · loslassen fügt ein".
  - Processing is silver and about 14 % narrower, with a swarm and a wave. Once settled it breathes: 2 % width at 0.5 Hz.
- All active states now have the same height, so the pill no longer jumps between hold, processing and done.
- Changes between live states use a firm spring (ω30 ζ.86): the lower edge settles in about 200 ms with no wobble.

## Notch performance
- Dots are no longer one `<circle>` each. Each dot field is at most **6 `<path>`s**, one per opacity step, and unchanged paths are not written.
- The notch SVG went from 80+ nodes to **24**.
- Once a live state has settled, it redraws at about 30 fps. In hold that measured **4.5 attribute writes per frame** over 2 s.
- Labels and the rim are written only when they change.

## Toggle
- **No pinch seam after landing.** The neck depth and the radius difference scale to 0 once the leading drop is within 2 px of its target. The trail spring is firmer (ζ .48 → .62).
- **No glow at rest.** The dots' drop-shadow is gone. The rim flashes warm only during the move (a 520 ms bump) and then returns to neutral.
- **Quieter on-track:** muted amber `#B57A4E` in dark and `#C07440` in light, instead of `#EE7F2D`.
- **Non-text contrast ≥ 3:1:**
  - Off track: an outlined track, `#7A7A83` (4.4:1 dark) and `#878790` (3.4:1 light).
  - On track: 5.2:1 dark and 3.5:1 light against the page.
  - Knob against track: 4.7:1 dark and 3.6:1 light.
  - Off glyph: `#C4C4CC` on the knob is 9.8:1 in dark; `#6E6E76` on white is 5.1:1 in light.

## Reduced motion
- A nav click or a segmented choice no longer starts a rAF job. The selection jumps and fades in with a 200 ms CSS animation, and the icon cross-fades between its line and dot forms in CSS.
- Measured: **0 frames** for two nav clicks.

## Other
- The sidebar uses SF-style **line icons** at rest. Only the selected item shows its dot icon, which swarms out of the icon's centre.
- The onboarding content is centred, horizontally and vertically.
- `shoot.cjs` now also measures the reduced-motion nav frames and the notch writes per frame.
