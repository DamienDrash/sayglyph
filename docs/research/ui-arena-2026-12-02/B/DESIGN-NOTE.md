# B – Quecksilber

**Idea.** One calm, neutral material everywhere; liquid metal is the only ornament. Wherever state moves (toggle, selection, recording), a chrome droplet carries it: it stretches, pulls a neck, snaps and settles.

**Tokens.**
- Colour: dark `#1c1c1e` / sidebar `#212123`, light `#f7f7f5` / `#efefec`; text `#f5f5f7 · #b0b0b6 · #8e8e93` (light `#1d1d1f · #55555a · #6b6b70`, all AA); hairlines at 8 % alpha; one accent `#2f6fe8` (toggle track, primary button `#2563eb`). Mercury: a 7-stop chrome gradient with a dark horizon line, plus gold (command) and oxidised red (error).
- Type: system stack. 26/600 titles, 13 body, 60/300 tabular for the one big number. No mono labels.
- Radius 6 (key caps), 8 (rows, selection), 10 (fields); spacing 4-8-12-16-24-32-48.

**Motion.**
- Toggle, 640 ms: the head runs ahead (ease-in-out), the tail stays and then snaps after it (ease-in cubic), a damped wobble at the end. The neck is a sampled smooth union (smooth-max of circles plus a catenary waist), so no blur filter.
- Sidebar, 560 ms: same physics on the vertical axis; the selection fill stretches with the bead.
- Notch: a bead drips from the notch, then the pill springs open (overshoot, 700 ms). The bottom edge ripples with the voice level. Hold = chrome drop, hands-free = chrome ring with a dotted rim, command = gold drop with a gold rim. Processing = three beads churning (metaball bridges). Done = beads merge into one drop that squashes and settles, then a check mark draws. Error = the drop splits red and the pill shakes.
- Only transform, opacity and SVG attributes change. The rAF loop runs only while something moves (an idle window has 0 rAF). With `prefers-reduced-motion`: cross-fades, no ripple; the level shows as droplet opacity.

**Svelte mapping.**
- `Toggle.svelte`: the SVG with its `toggleModel(p)`, driven by a tween.
- `Sidebar.svelte`: an overlay `<svg>` with `navModel` and a neutral list.
- `Overlay.svelte` becomes `NotchPill`: `notchGeom` plus `earContent` per phase, with the level from the existing meter stream.
- `PageHeader.svelte`: title and sub line only, no eyebrow or chips.
