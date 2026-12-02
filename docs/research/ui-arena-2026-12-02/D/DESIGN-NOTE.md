# D – Atem

**Idea.** Calm paper and one living shape that breathes. A soft blob is Sayglyph's voice. While you speak it exhales a ribbon that traces your level. When you let go it breathes the ribbon back in, ripples, and becomes a check. In the notch, each state has its own size, colour and silhouette, with the label coming in only once the pill is open. The toggle knob and the sidebar selection share its material and its in-breath.

**Tokens.**
- Paper `#F7F5F0` / night `#17171A`.
- Ink `#1C1B19` / `#ECE9E2`; secondary `#5D594F` / `#A5A197`, AA ≥ 5.9:1.
- Accent: sage `#2E6B61` / `#8FC9BC`.
- Mode tints only on the voice.
- Type: system stack. Titles 26/32 semibold, body 13/18, one light 56 number; mono only on key caps.
- Radius 6/10/16, pills for controls; 4-pt spacing.

**Motion.**
- Everything is a damped spring on a fixed 240 Hz sub-step.
- Signature in-breath: every move gathers first (the knob shrinks for 70 ms, the selection by 3 px for 60 ms), then flows.
- Toggle: velocity stretch and a squash on landing; settled in about 550 ms.
- Selection: a stiff lead edge and a soft trail edge, so it necks.
- Notch: the chin opens first and the shoulders follow 80 ms later.
- Only SVG `d`, transform and opacity change. The rAF loop exists only while a spring moves.
- Reduced motion: springs snap behind a 260 ms fade.

**Svelte.**
- `Voice.svelte` (mode, level) is used by `Overlay`, which becomes the notch pill, and by onboarding.
- `Toggle` is a `role="switch"` button with the knob model.
- `Sidebar` has `Liquid` (axis y) behind the nav; the segmented control uses axis x.
- `PageHeader` is an h1 with one secondary line and no eyebrow.
