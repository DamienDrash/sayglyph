# Design

Sayglyph's main window follows "Tropfen & Raster" (drops and dots), the direction that won the [UI arena of 2 December 2026](research/ui-arena-2026-12-02/README.md). The rule is **liquid first, dots after**: containers move like liquid mercury, and their content is made of dots that scatter and re-assemble.

- **Shell:** a quiet sidebar panel with line icons. The selection flows to the next item like a drop (the leading edge first, then a neck, then a snap) and the selected icon re-forms from dots. A screen's own actions sit as small icon buttons at the top end of the window.
- **Layout:** no cards. Sections are a small semibold heading, rows and hairlines, with a lot of air; one large number on Home.
- **Colours:** `#121214` (dark) and `#FBFBFA` (light) backgrounds, one warm accent (`#FFB070` in dark; `#EE7F2D` for shapes and `#B4530F` for text in light). Light and dark follow the system; text pairs reach 4.5:1 and controls 3:1.
- **Controls:** the switch is a near-white knob on a solid track that stretches into a dumbbell and settles in 480 ms; its dot glyph (I or O) takes the track's colour. Segmented controls use the same liquid selection (`use:liquidSelect`).
- **Type:** the system font (SF Pro), 13 px body, 26/600 titles; numbers with tabular figures. Monospace only for code, paths and identifiers.
- **Icons:** own line icons in the sidebar, Lucide (ISC) elsewhere, bundled.
- **Motion:** one shared scheduler (`app/src/lib/anim.ts`) runs frames only while something moves and keeps per-frame values out of Svelte state; dots are drawn as at most six SVG paths per field (`app/src/lib/dots.ts`). With "reduce motion" the selection jumps and fades in CSS without any frame job; forced colours and increased contrast are respected.

Sayglyph-specific parts:

| Part | Where | Notes |
|---|---|---|
| Recording pill | `app/src/Overlay.svelte` | 244×48 on a transparent, click-through, non-focusable window; level bars, timer, `esc` hint; states recording, hands-free, command, processing, done, notice |
| Key caps | `Home`, `Help`, `Onboarding` | `fn`, `space`, `⌃`, `esc` drawn as caps, so shortcuts read at a glance |
| Managed rows | `components/Locked.svelte` | a shield and the organisation's name; the control is disabled |
| Words chart and heatmap | `components/WordsChart.svelte`, `Heatmap.svelte` | every chart has a table view for screen readers |

Screenshots for documentation come from the mock backend: `cd app && npm run preview:mock`, routes `#/home` … `#/help`, `#/onboarding`; the recording indicator at `overlay.html?state=hold|handsfree|command|processing|done|error`, with `&t=<ms>` for a still frame that long after the change and `&geom=top|bottom` for screens without a notch.
