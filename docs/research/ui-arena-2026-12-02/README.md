# UI arena, 2 December 2026

Four design directions for a lighter Sayglyph UI competed in two rounds before three expert jurors, followed by a final polish round for the winner. The reason: the owner found the current UI "too heavy for what the project is" and still wanted organic, morphing motion. His favourite references were two toggle styles from a reel, liquid metal ("Mercury") and glowing dot glyphs ("Dot Matrix"). The reel itself is not stored here; the drafts use its ideas, not its artwork.

The hand test of the same day found that nobody notices the recording overlay at the bottom of the screen, so every draft also designs a recording indicator at the notch.

## Contestants

| Draft | Idea |
|---|---|
| A Punktraster | Dot Matrix only: every state change is a particle re-assembly |
| B Quecksilber | Mercury only: chrome droplets for the toggle, the selection and the notch pill |
| C Tropfen & Raster | Liquid containers, dot content: "liquid first, dots after" |
| D Atem | Quiet paper UI with one breathing blob, spring physics |

## Scores (out of 50 per juror)

| Round | Juror | A | B | C | D |
|---|---|---|---|---|---|
| 1 | Product (macOS) | 36 | 37 | **41** | 40 |
| 1 | Motion | 36 | 35 | **40** | 37 |
| 1 | Engineering and accessibility | 37 | 38 | **39** | 37 |
| 1 | **Total** | 109 | 110 | **120** | 114 |
| 2 | Product (macOS) | 40 | – | 43 | **44** |
| 2 | Motion | 40 | – | **42** | 41 |
| 2 | Engineering and accessibility | 41 | – | **42** | 38 |
| 2 | **Total** | 121 | – | **127** | 123 |

After round 1, B and A were nearly tied. The criterion the arena was started for, whether the notch indicator is noticed, decided it: A's notch scored 8, 8 and 9, B's 5, 5 and 5. B was eliminated.

**Winner: C, Tropfen & Raster.** It is the only direction that joins both favourites in one meaningful rule: the container moves like liquid, then the content re-forms as dots. It was the calmest during long dictation, and every engineering point from round 1 was fixed and checked. The final round also took two ideas from the drafts that lost:
- from D, the "in-breath": on release the meter's dots gather into the processing swarm;
- from A, the word count drawn in dots when the text is inserted.

## Files

- `BRIEF.md` and `JURY.md`: the rules every designer and juror got.
- `jury/r1`, `jury/r2`: the full verdicts, with the porting risks for C.
- `C/`: the winning prototype.
  - `index.html` takes `?view=home|settings|notch|onboarding&theme=dark|light&state=&t=`.
  - `hero.png` is the presentation image.
  - `shots/changes-r2.md` and `shots/changes-r3.md` list what changed in each round.
- `A/`, `B/`, `D/`: the other prototypes, each with two shots.
- `baseline/`: the UI before the arena.

## Porting notes (from the engineering verdict)

- Values that change every frame never go into Svelte's reactive state. One shared animation scheduler writes them straight to the DOM. When nothing changes, no frame runs.
- The notch pill needs its own non-activating panel window above the menu bar, sized from the notch geometry that Rust reads from the screen. It sits at top centre on screens without a notch.
- VoiceOver may not read live text from an unfocused panel, so the state changes are announced from Rust.
- In the hero image, the small notch labels render too tightly spaced. Use normal letter spacing at caption size.
