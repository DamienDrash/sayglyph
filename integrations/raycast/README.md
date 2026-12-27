# Sayglyph for Raycast (experimental)

Uses the Sayglyph app on the same computer. The extension itself contacts nothing: it runs `sayglyph-cli`, which comes with the app. On macOS and Windows.

| Command | What it does |
|---|---|
| Clean up Selected Text | replaces the selection with a cleaned-up version, in the style you choose |
| Transcribe Audio File | turns a file into text to copy or paste |
| Search Dictations | finds an earlier dictation, if you keep a history |
| Add Dictionary Term | teaches Sayglyph the spelling of a name |

It cannot start the microphone: dictate with Sayglyph's own shortcut.

It is not in the Raycast Store yet. To try it, install [Sayglyph](https://github.com/DamienDrash/sayglyph) 1.0 or later and Node 22.22 or later, then run in this folder:

```bash
npm ci && npm run dev
```

If Sayglyph is not in the usual place, set the path of `sayglyph-cli` in the extension's settings. The first search may make macOS ask whether `sayglyph-cli` may read the key of your history.

Text you copy or paste from here goes through the clipboard, so Raycast's own clipboard history may keep it.

## Tests

```bash
SAYGLYPH_CLI=/Applications/Sayglyph.app/Contents/MacOS/sayglyph-cli npm test
```

They use an empty data folder of their own, never yours. Without `SAYGLYPH_CLI` the tests that need the tool are skipped.
