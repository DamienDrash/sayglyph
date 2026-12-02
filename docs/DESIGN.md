# Design

Sayglyph's interface follows the design language of [404ME](https://github.com/DamienDrash/404me) (`docs/DESIGN-LANGUAGE.md` there), so the two apps feel like one family:

- **Shell:** a glass sidebar with "liquid" tabs (the active tab flows into a white rail with the screen's actions), a mono tagline with a blinking lime cursor, a "Today" card at the bottom.
- **Colours:** deep navy glass (`#325a95` → `#151e2d` → `#141620`), mint for voice and progress (`#66d9bc`, `#9cfcde`), lime for things that need you (`#ccf04e`). Light and dark follow the system.
- **Type:** Manrope for text, JetBrains Mono for numbers, keys and labels (both SIL OFL, bundled).
- **Icons:** Lucide (ISC), bundled.
- **Motion:** short, physical, always off with "reduce motion"; transparency off with "reduce transparency"; forced colours respected.

Sayglyph-specific parts:

| Part | Where | Notes |
|---|---|---|
| Recording pill | `app/src/Overlay.svelte` | 244×48 on a transparent, click-through, non-focusable window; level bars, timer, `esc` hint; states recording, hands-free, command, processing, done, notice |
| Key caps | `Home`, `Help`, `Onboarding` | `fn`, `space`, `⌃`, `esc` drawn as caps, so shortcuts read at a glance |
| Managed rows | `components/Locked.svelte` | a shield and the organisation's name; the control is disabled |
| Words chart and heatmap | `components/WordsChart.svelte`, `Heatmap.svelte` | every chart has a table view for screen readers |

Screenshots for documentation come from the mock backend: `cd app && npm run preview:mock`, routes `#/home` … `#/help`, `#/onboarding`; the recording indicator at `overlay.html?state=hold|handsfree|command|processing|done|error`, with `&t=<ms>` for a still frame that long after the change and `&geom=top|bottom` for screens without a notch.
