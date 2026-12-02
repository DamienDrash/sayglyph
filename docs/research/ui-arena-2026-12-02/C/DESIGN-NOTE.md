# C · Tropfen & Raster

**Idea.** Containers are liquid, content is dots. The notch pill, sidebar selection, segmented control and toggle knob move like mercury: a leading drop shoots ahead, the rest follows, and the neck pinches. Inside them, glyphs made of dots scatter into a swarm and settle into the next glyph. **Liquid first, dots after.** No cards, only hairlines.

**Tokens.**
- Background `#121214` (dark) and `#FBFBFA` (light).
- Accent amber: `#FFB070` dark; `#EE7F2D` for UI and `#B4530F` for text in light.
- Notch rim and glyph per state: amber hold, cyan hands-free, lilac command, silver processing (narrower, breathing), green done, coral error.
- Toggle: a light knob on a solid track, with the glyph in the track's colour family. Every pair is at least 3:1.
- Type: system 13/12.5, titles 26/600. Radii 6/10/14; spacing 4–64.

**Motion.**
- Closed-form springs (lead ω28 ζ.76, trail ω19 ζ.7) keep `?t=` exact.
- The toggle settles in 480 ms; the neck relaxes on landing.
- The pill buds as a droplet. Between live states it resizes flat.
- Hold → processing: the meter's dots are breathed into the swarm. Done: the swarm becomes the check and the other pool spells the word count.
- Labels cross-dissolve. The meter keeps a 40 % floor.
- Dots are drawn as at most 6 paths. `setA` writes only changed values, and one rAF scheduler runs only while a job lives.
- Reduced motion: CSS cross-fades, no rAF on nav.

**Svelte.**
- `anim.ts` is a singleton. Per-frame values stay out of `$state`; `$effect` cleanup removes the job.
- `Sidebar`: `blobRect` and a line icon that swaps to a dot icon.
- `Toggle`: `role=switch`, `dumbbell` knob and `Dots`.
- `Overlay` becomes `NotchPill`: the pill path, two `Dots` pools and a label.
- `PageHeader`: h1, lead.
