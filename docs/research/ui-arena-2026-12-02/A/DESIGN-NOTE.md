# A – Punktraster

**Idea.** Dots are the only ornament. Every glyph (mic, loop, spark, check, warning, nav icons, today's word count) is drawn on a small dot grid; surfaces stay flat, with hairlines and no cards. When state changes, the dots of the old glyph scatter and spring into the new one, and a rim light changes colour.

**Tokens.**
- Toggle: solid light knob on neutral (off) or accent (on) track, ≥3:1.
- Colour: dark bg `#141517`, sidebar `#1a1b1e`, text `#ececee`, muted `#a3a5ac`, accent `#7a9bff`. Light: `#fbfbfa`, accent `#2f62e6`.
- Pill states: hold `#ff9f5a`, hands-free `#5ac8ff`, command `#b98cff`, processing silver, done `#4ade80`, error `#ff5f57`.
- Type: system stack; body 13, title 26/600, count 56/300 tabular.
- Radius 6–14; 4-pt spacing, page padding 44/56.

**Motion.**
- Particle morph: dots paired by angle fly a short arc (scatter ≤1.2 grid units), staggered ≤20 %, spring with ~10 % overshoot. Toggle 480 ms, pill 600 ms.
- The pill's width leads its height. The toggle knob stretches while moving; its rim light exists only during the move.
- Sidebar: the leading edge of the highlight moves first and the trailing edge follows 18 % later, so the highlight stretches and then contracts.
- Canvas, SVG, transform, opacity only. `requestAnimationFrame` runs only while something moves; measured at 0 frames when idle.
- `prefers-reduced-motion`: dots cross-fade in place (220–260 ms), no scatter, no stretch.
- Pure `(from, to, t)` rendering makes `?state=&t=` exact.

**Svelte mapping.**
- `Toggle.svelte` → `<button role="switch">` plus a canvas, using `renderToggle` and `morph`.
- `Overlay.svelte` → a window at the notch that draws `renderNotch` from the phase store.
- `Sidebar.svelte` → an SVG highlight path driven by the two-edge spring.
- `PageHeader.svelte` → title and one muted line. A shared `dots.ts` holds the glyphs, the dot font and the morph.
