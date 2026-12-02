# C · Round 3 (final polish)

All round 2 measurements still hold: 0 rAF frames when idle, after a toggle, after nav, and for nav and segmented clicks with reduced motion on. No page errors, including for `?state=__proto__` and `?view=__proto__`.

## Motion verdict
1. **Flat lower edge, processing → done.** Between live states there is no bud any more. Width and height share one firm spring (ω34 ζ.9), so the edge stays flat from the first frame (`strip-notch`, row 3).
2. **No trailing shadow.** The separate shadow path is gone; the knob is a single path.
   - The springs are firmer: lead ω28 ζ.76, trail ω19 ζ.7, starting 60 ms later.
   - The morph is shorter: 480 ms, down from 720.
   - A click now takes **30 frames** (it was 43), and the toggle has settled by 480 ms.
3. **No doubled outline when off.** The track is solid (`#6A6A72` dark, `#8A8A92` light). The knob has no ring; its rim appears only as an amber flash while it moves.
4. **Labels overlap.** The hand-over is a true cross-dissolve: the old label fades out over 0–170 ms and the new one fades in over 50–220 ms, so there is no empty frame.
5. **Dim floor on the meter.** The bottom row of the 7×7 meter never drops below 40 % opacity, so silence still reads as "listening".

## Ideas taken from D and A
6. **The in-breath (from D).** On release, the meter's own dots fly from the right ear into the left one and become the processing swarm. The mic dissolves into the same place.
   - Notch dots are now drawn as two pools that can travel between the ears instead of being fixed to one.
   - Row 2 of `strip-notch` shows the in-breath.
7. **Word count in dots (from A).** On done, the swarm settles into the check, while the other pool spells **"14"** in a 3×5 dot font in the right ear. It matches the label "Eingefügt · 14 Wörter".

## Product verdict
8. **Light knob, as on macOS.** The knob is `#F2F2F4` in dark and `#FFFFFF` in light. The dot glyph uses the track's colour family: `#8E5A30` / `#9A5528` when on, `#5E5E66` / `#6E6E76` when off. Contrast:

   | | Dark | Light |
   |---|---|---|
   | Off track vs page | 3.5 | 3.3 |
   | On track vs page | 5.2 | 3.5 |
   | Knob vs off track | 4.8 | 3.4 |
   | Knob vs on track | 3.2 | 3.6 |
   | On glyph vs knob | 5.1 | 5.7 |
   | Off glyph vs knob | 5.8 | 5.1 |

## Engineering verdict
9. **Safe lookups.** States, labels and views are kept in `Map`s, checked with `isState()`, and unknown keys fall back. `?state=__proto__` and `?view=__proto__` render without errors.
10. **Cheaper toggle morph.** `setA()` writes an attribute only when its value changes, and the dots draw as at most 6 paths.
    - Measured per click: **280 writes over 30 frames** (it was 547) and a **0.2 ms worst frame** (it was 4.9).
    - The notch in hold now does about 0.8 writes per rAF frame.
11. **One shared scheduler.** `Anim` is a module singleton: components register a job and return `false` to leave it. Per-frame values live in plain class fields and are written straight to DOM nodes, never into reactive state.
    - In the Svelte port, keep them out of `$state` and let `$effect` cleanup only remove the job.

## Deliverables
- All shots were re-rendered.
- **`shots/hero.png`** is 1600 px wide, built from `hero.html`. It contains:
  - the title and a one-line idea in large type;
  - the dark home window at 1×, next to four frames of the toggle mid-morph at 4.4×;
  - the six active notch states at 1.38× with large captions;
  - home and settings in the light theme.
- `strip-notch` now has three rows: the bud, the in-breath, and the check plus word count.
