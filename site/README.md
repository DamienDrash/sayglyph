# Website

The source of <https://damiendrash.github.io/sayglyph/>: `template.html` is the start page,
`page.html` the frame of the other pages (`pages/`), `parts/` what both share, `text/` the texts per
language. One stylesheet, no scripts. Pictures come from `assets/`.

```bash
python3 -I site/build.py                              # builds and checks target/site
python3 -m http.server -d target/site 8000            # look at it on http://localhost:8000
cd app && npm ci && node ../site/social-preview.mjs   # renders assets/social-preview.png again
```

Pull requests build and check the site; `main` publishes it (`.github/workflows/pages.yml`). Claims
on the pages must be backed by the documentation, like those in the README.

A new page: add `pages/<name>.<language>.html` for every language and its name to `PAGES` in
`build.py`. The comparison repeats facts from `docs/COMPARISON.md`: change both together. The two
verification tags in `template.html` prove to Google Search Console and Bing Webmaster Tools who
owns the site; without them access to the search figures is lost.
