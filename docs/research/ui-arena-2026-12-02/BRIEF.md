# Sayglyph UI arena: design brief

## Product
Sayglyph is a local-only dictation app for macOS (menu bar app plus a main window). You hold a shortcut (default fn), speak and let go; the text is transcribed and cleaned up on the Mac and inserted at the cursor. Built with Tauri 2 and Svelte 5, so the UI is HTML/CSS/JS in a WebKit WebView. Main window about 1100×720. Source of the current UI: `~/Projects/sayglyph/app/src` (read only, do not change the repo). German texts: `~/Projects/sayglyph/app/src/locales/de.json`.

## The owner's verdict on the current UI
"Too heavy for what the project is." See `baseline/*.png`: a saturated blue sidebar block, many cards, big numbers, mono labels everywhere. He still wants **organic shapes and transitions, dynamic and morphing motion**.

The inspiration is a reel of toggle switches (`ref-video-all.jpg`). His favourites:
- **Mercury** (`ref-mercury-4fps.jpg`): a liquid-metal ball that stretches into a dumbbell and flows to the other side.
- **Dot Matrix** (`ref-dotmatrix-4fps.jpg`): glyphs made of glowing dots (moon, sunrise, sun). Their dots scatter into a swarm and re-assemble into the next glyph while the knob glides and the rim light shifts colour.

He thinks the final direction may be Dot Matrix. Take the ideas, not the pixels: no copies of the reel's artwork.

He also found today that the recording overlay at the bottom of the screen goes unnoticed. The new recording indicator therefore lives **at the notch**: a black pill grows out of the MacBook notch, top centre on screens without a notch. Its states:
- idle (hidden)
- listening: hold mode and hands-free mode look different; a live level meter reacts to the voice
- command mode (a third look)
- processing
- inserted/done
- error

## Deliverable (your own folder `/tmp/sg-arena/<id>/`, nothing outside it)
1. `index.html`: self-contained, with inline CSS and JS, no network, no web fonts. Use the system stack (`-apple-system, "SF Pro Text"`, `ui-monospace`). It shows these views, switchable by `?view=`:
   - `home`: main window with sidebar navigation (Start, Verlauf, Wörterbuch, Textbausteine, Stile, Modelle, Einstellungen, Hilfe). It shows today's word count and the three ways to dictate with key caps.
   - `settings`: a section with at least three toggles, a segmented control and a select. Your toggle is the hero element and is animated.
   - `notch`: the recording indicator on a mock menu bar with a notch. It cycles through all states; the level meter is simulated.
   - `onboarding`: the step "Ausprobieren" (text field, "fn halten und sprechen", result box).
   - `?theme=light|dark`, default dark. Both themes must work.
   - `?state=<name>&t=<ms>` freezes the notch or toggle animation at a moment, so screenshots are deterministic.
   - Navigation between sidebar items animates (morphing selection).
2. `shots/`: PNGs rendered with Playwright (`require('/Users/damien/Projects/baby-shop/node_modules/playwright')`, `chromium.launch({channel:'chrome'})`, deviceScaleFactor 1):
   - `home-dark.png`, `home-light.png`, `settings-dark.png`, `onboarding-dark.png`
   - `notch-states.png`: every state side by side
   - `strip-toggle.png` and `strip-notch.png`: about 8 frames across one transition, side by side
   - `rtl-home.png`: the same with `dir="rtl"` and Arabic placeholder labels, to show the layout survives
3. `DESIGN-NOTE.md`, at most 300 words:
   - the idea, tokens (colour, type, radius, spacing), motion principles (durations, easing, what morphs and why)
   - how it maps onto the Svelte components (Sidebar, Toggle, Overlay, PageHeader)

## Hard constraints
- It must feel at home on macOS 26/27 and be **lighter** than the baseline: less chrome, fewer boxes, more air.
- Motion: transform, opacity, SVG or canvas only, aiming for 60 fps.
  - No animation loop runs while nothing changes (an idle app must use 0 % CPU).
  - `prefers-reduced-motion` gives a calm cross-fade version.
- Accessibility: WCAG AA contrast for text, visible focus rings, real `<button>`/`<input>` elements with labels.
- RTL: logical CSS properties, so the layout mirrors correctly.
- Kill any process you start; no background servers left running.
