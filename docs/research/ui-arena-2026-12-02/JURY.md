# Arena jury: rules

Contestants are folders in `/tmp/sg-arena/` (A, B, C, D, …). Each folder holds `index.html`, `shots/*.png` and `DESIGN-NOTE.md`. Read `BRIEF.md` and look at `baseline/*.png`, the current UI the owner calls "too heavy". The owner leans towards Dot Matrix, but judge honestly: your job is to find the best direction, not to confirm his guess.

Judge from the shots and the strips, and read the code (`index.html`) to check how the motion is really built: the easing, the durations, whether anything loops while idle, and the reduced-motion path. You may render extra frames yourself with Playwright (`require('/Users/damien/Projects/baby-shop/node_modules/playwright')`, `chromium.launch({channel:'chrome'})`) and the `?view=&state=&t=` parameters. Write any extra files only under `/tmp/sg-arena/jury/<your id>/`.

Score each contestant from 1 to 10 on these criteria:
1. **Lightness**: clearly lighter than the baseline, with air and little chrome.
2. **Organic motion**: the morphing feels alive, physical and meaningful, not decorative noise.
3. **Notch indicator**: noticed instantly, and every state is distinguishable at a glance.
4. **macOS fit and craft**: typography, hierarchy and consistency, and whether it would ship next to Apple's apps.
5. **Buildability and accessibility**: performance in a WebKit WebView, 0 % CPU when idle, reduced motion, contrast, RTL, and the effort of porting it to Svelte components.

Write `/tmp/sg-arena/jury/<round>/<your id>.md` containing:
- a table of scores (criteria × contestants), with totals
- for each contestant, its three strongest points and its three most important fixes, concrete enough to act on (a value, an element, a timing)
- your ranking and one sentence on why the winner wins
