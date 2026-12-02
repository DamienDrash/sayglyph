# Round r2 · Juror `engineering`

I re-measured everything. I did not take any claim on trust. Setup: Playwright with Chrome, 1100×720, with an injected rAF counter and timer, a MutationObserver, and CDP `Performance.getMetrics`. The scripts and raw data are in `/tmp/sg-arena/jury/engineering/r2/` (`measure2.cjs` → `raf2.json`, `toggles.cjs` → `sw-*.png`, `a11y2.cjs` → `a11y2.json`, and the robustness screenshots `*-robust-*.png`). The numbers come from Chromium, so read them relative to each other. WebKit repaints SVG more expensively, which widens the gap between SVG and canvas.

## Measurements

| | A Punktraster | C Tropfen & Raster | D Atem |
|---|---|---|---|
| rAF while idle, 3 s: home, settings, onboarding, light, RTL; normal and reduced | 0 | 0 | 0 |
| rAF after a toggle click, a key toggle, a segmented click, a nav click, rapid nav | 0 | 0 | 0 |
| Toggle click: frames / until the loop stops / max frame | 30 / 524 ms / 0.2 ms | 44 / 734 ms / **4.9 ms** (547 DOM writes) | 33 / 587 ms / 0.4 ms |
| Reduced motion: toggle, nav | 14 f / 1 f | 15 f / **0 f** (fixed) | 0 f / 0 f |
| Notch **listening (hold)**, 3 s: task, layouts, DOM writes per frame | **117 ms, 0, 0** (canvas) | 141 ms, 90 (about 30 fps), 5.0 | 238 ms, 180, **26** |
| Notch **processing**, 3 s | **107 ms, 0, 0** | 142 ms, 90, 6.0 | 264 ms, 180, 27 |
| Notch done / error after settling | 0 frames | 0 frames | **60 fps forever** (227 ms per 3 s, 26 writes per frame) |
| Notch hidden | 0 | 0 | 0 |
| Notch render surface | 1 canvas + 1 SVG | 25 SVG nodes | 20 SVG nodes |
| Lowest text contrast, dark / light | 5.19 / 4.72 | 5.26 / 4.81 | 6.45 / 5.24 |
| Toggle 3:1 (non-text), dark: off / on | knob/track 9.1 / 3.7 ✓ | outline/bg 4.4 / knob/track 4.7 ✓ | knob/track 10.2 / 3.6 ✓ |
| Toggle 3:1 (non-text), light: off / on | edge/bg 3.8 / 5.2 ✓ | outline/bg 3.4 / 3.6 ✓ | **track/bg 1.35, knob/track 1.47 ✗** / 6.2 ✓ |
| RTL: layout / toggle mirrors | ✓ / ✓ | ✓ / ✓ | ✓ / **✗ (the knob stays on the physical left)** |
| Unknown `?state=bogus`, bad `t` (−50, abc, 999999), unknown `view`/`theme`/`dir` | falls back, no errors | falls back, no errors | falls back, no errors |
| `?state=__proto__` / `constructor` | **TypeError** (`NS[s]`) | **TypeError** (`NST[s]`) | ✓ (`Set` lookup) |
| Labels, focus rings, `role=switch`, `aria-live` | all ✓ (frozen notch: `aria-live` empty) | all ✓ | all ✓ |

## Which claims held

**A**
- Held:
  - Knob contrast: 9.1 off and 3.7 on in dark, 5.2 on in light, a 3.8 edge when off.
  - Hero 64×36 and rows 40×24.
  - Toggle 480 ms: the loop stops at 524 ms.
  - About 28 SVG nodes on home (was about 440).
  - No `shadowBlur` (it appears only in a comment).
  - Line icons and real traffic lights.
  - Processing is narrower and silver.
  - 0 frames after clicks.
- Not claimed, but found: `__proto__` crashes the notch, and a frozen notch leaves `aria-live` empty.

**C**
- Held:
  - 25 notch nodes (claimed 24).
  - About 5 writes per frame in hold (claimed 4.5).
  - The settled state redraws at about 30 fps: 90 layouts per 3 s.
  - Reduced motion: 0 frames on nav and segmented.
  - Every contrast value matches: outline 4.4 / 3.4, on-track 5.2 / 3.5, knob 4.7 / 3.6.
  - Done and error stop drawing.
  - Rim light and uniform pill height are visible in the shots.
- Not held, or new:
  - A 4.9 ms frame on a toggle click (dot morph, 547 writes). It fits inside 16 ms, but it is the riskiest frame in WebKit.
  - `__proto__` crashes the notch.

**D**
- Held:
  - The toggle settles in 587 ms / 33 frames (claimed about 550 / 35).
  - Unknown names never throw, including `__proto__`.
  - 0 frames with reduced motion.
  - Text contrast.
  - The pill grows its second row; the states have their own colours and silhouettes.
- Did not hold:
  - "0 rAF while idle" is true only for the hidden notch. Done and error keep a 60 fps loop running indefinitely with 26 writes per frame (the breath ribbon or wobble never reaches rest).
  - "Logical properties": the switch does not mirror in RTL.
  - The light-mode off toggle fails 3:1 (no edge, white knob on `#d6d5d0`).
  - The notch is the most expensive of the three: 180 layouts per 3 s, about 2× C and about 2× A in task time.

## Scores

| Criterion | A | C | D |
|---|---|---|---|
| 1 Lightness | 8 | 8 | 8 |
| 2 Organic motion | 7 | 9 | 8 |
| 3 Notch indicator | 9 | 9 | 8 |
| 4 macOS fit and craft | 8 | 8 | 8 |
| 5 Buildability and accessibility | 9 | 8 | 6 |
| **Total** | **41** | **42** | **38** |

- **A** moved the most. It now has the cheapest notch (canvas: no layout, no DOM writes) and solid toggles. Its motion is tidier but less alive: short scatter, no liquid.
- **C** fixed every point I raised in r1 and now has the clearest notch alongside A's, with the only motion that joins Mercury and Dot Matrix meaningfully.
- **D** gained a real notch and a signature ("Atem"), but introduced a loop that never stops, an RTL regression and a light-mode contrast failure.

## Final winner: C

C wins by one point over A. Its motion carries the most meaning (the liquid container moves first, then the dots re-form the content); its notch is now as legible as A's; and every engineering point from r1 is fixed and verified by measurement. A remains the better *renderer*: for the port, take C's design and A's canvas technique for the dot fields if WebKit profiling demands it.

### Must-fix before the port (C)
1. Look up states with `Object.hasOwn(NST, s)` or a `Map`; `?state=__proto__` currently throws.
2. The toggle dot morph: 547 writes and a 4.9 ms max frame. Batch each opacity layer into one `d` string per frame (as the notch already does), with a target below 1.5 ms.
3. The dark-mode off knob against its track is 1.02:1. The state relies on the 4.4:1 outline ring and the glyph, so keep the ring at every size and in the high-contrast setting.

### Porting risks: Svelte 5 components

| Risk | Mitigation |
|---|---|
| Driving per-frame values through `$state` makes Svelte diff on every frame | Components own an `<svg bind:this>`; the springs write `setAttribute` directly. `$state` holds only `mode`, `on`, `selected`. |
| Several rAF loops, or jobs that leak on unmount, break "0 % idle" | One module-singleton `anim.ts` (C's `Anim`); each component registers a job and removes it in the `$effect` cleanup. Add a dev assertion that `Anim.jobs.size === 0` 1 s after the last input. |
| Reduced motion diverges between JS and CSS | One `reducedMotion` rune fed by `matchMedia` with a `change` listener; JS reads it, and CSS uses `@media`. Keep C's 200 ms CSS fades. |
| `?state=&t=` determinism is lost in the port | Keep closed-form springs as pure `(from, to, t)` functions in `motion.ts` and expose a dev-only route for Playwright snapshot tests, also run with `webkit.launch()`. |
| Component split | `Sidebar` (blobRect + `NavIcon`), `Toggle` (role=switch, dumbbell, `Dots`), `Segmented`, `NotchPill` (pill path, two `Dots`, label), `PageHeader` (h1 + lead), plus shared `dots.ts` with the glyph tables. |
| Pill width depends on the label (de, en, ar) | Measure the label with `getComputedTextLength`/`measureText` before the spring targets are set, and give it a maximum width with an ellipsis. In RTL the ears should swap. |

### Porting risks: Tauri overlay window (notch)

| Risk | Mitigation |
|---|---|
| A transparent, non-activating panel above the menu bar | A second `WebviewWindow` with `transparent: true`, `decorations: false`, `focus: false` and `skipTaskbar`. On macOS, convert it to an `NSPanel` (for example the `tauri-nspanel` plugin) with the level above the main menu (`NSMainMenuWindowLevel + 1`) and `canJoinAllSpaces \| fullScreenAuxiliary \| stationary`. It must never steal focus, or the text insertion breaks. Transparency needs `macOSPrivateApi`; check what that means for App Store distribution. |
| Notch geometry | Read `NSScreen.safeAreaInsets` and `auxiliaryTopLeftArea`/`auxiliaryTopRightArea` in Rust (objc2) for the screen with the key window or the cursor; use top-centre on screens without a notch. Recompute on `NSApplicationDidChangeScreenParametersNotification`. |
| Resizing the window per frame stutters | Use a fixed window as large as the biggest pill plus the rim margin (about 380×120 pt) and animate only inside it. Set `ignoreCursorEvents(true)` so clicks pass through. |
| Level-meter stream | Rust emits about 30 Hz events; the webview keeps the latest value in a plain variable that the rAF job reads (no `$state`). Stop the emitter outside listening. |
| Idle CPU of the overlay | When hidden: `orderOut`/`hide()` the window so WebKit throttles it, and make sure the scheduler has no jobs. The 0.5 Hz processing breath must end with the state. Verify with Instruments (Time Profiler and Energy): target 0 % in both processes when idle. |
| WebKit SVG cost | C's notch makes about 5 writes per frame at 30 fps. Profile the real WKWebView; if a frame exceeds 2 ms, move the dot fields to a DPR-aware canvas (A's renderer) and keep the pill path in SVG. |
| Accessibility from a non-key panel | `aria-live` in an unfocused overlay is often not announced by VoiceOver. Post `NSAccessibilityAnnouncementRequested` from Rust on each state change, and keep `aria-live` as a fallback. |
| Reduced motion and increased contrast in the overlay | Read `prefers-reduced-motion` and `prefers-contrast` in the overlay webview too (they are separate windows). |

**Why C wins:** it is the only design whose motion carries meaning in both of the owner's languages. Every r1 engineering issue is fixed and verified (0 frames idle and after clicks, a reduced-motion path with no rAF, ≥3:1 toggles in both themes, a mirrored RTL switch, a 25-node notch at about 5 writes per frame). The risks left are small and named: the `__proto__` lookup, the toggle morph spike, and the WebKit SVG budget, with A's canvas as the fallback.
