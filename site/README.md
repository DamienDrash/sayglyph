# Website

The source of <https://damiendrash.github.io/sayglyph/>: one template, one text file per language
(`text/`), one stylesheet, no scripts. Pictures come from `assets/`.

```bash
python3 -I site/build.py                              # builds and checks target/site
python3 -m http.server -d target/site 8000            # look at it on http://localhost:8000
cd app && npm ci && node ../site/social-preview.mjs   # renders assets/social-preview.png again
```

Pull requests build and check the site; `main` publishes it (`.github/workflows/pages.yml`). Claims
on the page must be backed by the documentation, like those in the README.
