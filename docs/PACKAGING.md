# Package managers

The manifests in [`packaging/`](../packaging) are generated per release by
`scripts/packaging/generate.py <tag>` from the release's own `SHA256SUMS` (and the `.sha256` file
of the notarized DMG), and installed and run on real macOS, Windows and Arch Linux machines by the
`Packages` workflow ([`.github/workflows/packaging.yml`](../.github/workflows/packaging.yml)). Do
not edit them by hand.

| Manager | What | File | Where it is published |
|---|---|---|---|
| Homebrew cask | desktop app for macOS (notarized DMG, Apple silicon) and the `sayglyph` command | `homebrew/Casks/sayglyph.rb` | tap [`DamienDrash/homebrew-tap`](https://github.com/DamienDrash/homebrew-tap) |
| winget | desktop app for Windows: NSIS installer per user, MSI per machine | `winget/<version>/` | pull request to `microsoft/winget-pkgs` |
| Scoop | desktop app for Windows (unpacked from the MSI, no installer) and the `sayglyph` command | `scoop/sayglyph.json` | bucket [`DamienDrash/scoop-bucket`](https://github.com/DamienDrash/scoop-bucket) |
| AUR | `sayglyph-bin` for Arch Linux, from the `.deb` | `aur/sayglyph-bin/` | [aur.archlinux.org](https://aur.archlinux.org) (account needed, see below) |
| Container | the MCP server (`sayglyph mcp`) on Linux | `docker/Dockerfile` | `ghcr.io/damiendrash/sayglyph`, by the `Container and MCP Registry` workflow |

There is no Homebrew formula: a release has no standalone command line archive. The cask links
the command line program inside the app as `sayglyph`. A formula would need a CLI archive per
platform in `release.yml` (as 404ME has).

## Why an own tap and bucket

- **homebrew-cask** (official) takes apps that are notable: 30 forks, 30 watchers or 75 stars – three
  times that (90 / 90 / 225) when the author submits – and a repository at least 30 days old. A tap
  has no such rule. Move to homebrew-cask once Sayglyph meets that.
- **Scoop extras** likewise expects established software. A bucket is a plain Git repository; Scoop
  can even install the manifest straight from its URL.
- **winget-pkgs** accepts new publishers. Microsoft's pipeline checks every submission (installer
  scan, silent install). The Windows installer is not code-signed, so SmartScreen warns on first
  start; winget does not require a signature.

## Publishing (maintainer)

After the release is published and the notarized DMG uploaded together with its checksum file:

```bash
shasum -a 256 Sayglyph_0.2.0_aarch64.dmg > Sayglyph_0.2.0_aarch64.dmg.sha256
gh release upload v0.2.0 Sayglyph_0.2.0_aarch64.dmg Sayglyph_0.2.0_aarch64.dmg.sha256 --clobber
python3 scripts/packaging/generate.py v0.2.0
```

`generate.py` compares every checksum with the digest GitHub records for the uploaded file and
stops on a difference (for example a DMG replaced without its `.sha256`). Commit `packaging/`,
wait for a green `Packages` run, then:

- **Homebrew:** copy `packaging/homebrew/Casks/sayglyph.rb` into the tap's `Casks/` and push. Add
  the cask to the tap's install test and README. Users run `brew install --cask damiendrash/tap/sayglyph`
  (Homebrew may ask them to `brew trust damiendrash/tap` first).
- **Scoop:** copy `packaging/scoop/sayglyph.json` into the bucket's `bucket/` folder and push. Users run
  `scoop bucket add sayglyph https://github.com/DamienDrash/scoop-bucket` and `scoop install sayglyph/sayglyph`.
  Without the bucket: `scoop install https://raw.githubusercontent.com/DamienDrash/sayglyph/main/packaging/scoop/sayglyph.json`.
- **winget:** open a pull request to `microsoft/winget-pkgs` that adds
  `manifests/d/DamienDrash/Sayglyph/<version>/` with the four files from `packaging/winget/<version>/`
  (for example `wingetcreate submit packaging/winget/<version>`). Users then run
  `winget install DamienDrash.Sayglyph`.
- **AUR:** with an AUR account and its SSH key:
  ```bash
  git clone ssh://aur@aur.archlinux.org/sayglyph-bin.git && cd sayglyph-bin
  cp ../sayglyph/packaging/aur/sayglyph-bin/{PKGBUILD,.SRCINFO} .
  git add PKGBUILD .SRCINFO && git commit -m "sayglyph-bin 0.2.0" && git push
  ```
  The `Packages` workflow builds the package with `makepkg` in an Arch container, checks `.SRCINFO`
  against `makepkg --printsrcinfo`, runs `namcap`, installs it and runs `sayglyph --version`.
- **Container and MCP Registry:** happen by themselves when the release is published (workflow
  `Container and MCP Registry`). The first push creates the package `ghcr.io/damiendrash/sayglyph`;
  make it public once (package settings → Change visibility), then rerun with
  `gh workflow run container.yml -f tag=v0.2.0 -f publish=true` if the registry step failed because
  the image was private. Update `ARG VERSION` in the Dockerfile and `version` in `server.json` with
  each release.

## Notes

- The cask uses the notarized DMG; Homebrew refuses casks that fail Gatekeeper. Without a
  `.sha256` next to the DMG, `generate.py` uses the DMG built by the release run and says so –
  check that one is notarized before publishing the cask.
- `brew uninstall --cask` stops the app and removes its login item; `--zap` also removes the data
  folders (models, encrypted database, settings). The database key in the login keychain (service
  `Sayglyph`) stays.
- Scoop unpacks the MSI to `~\scoop\apps\sayglyph\current`, links a Start menu shortcut and a
  `sayglyph` shim for the command line. WebView2 is part of Windows 10/11; Scoop suggests
  `extras/webview2` where it is missing.
- winget: the `Packages` workflow validates the manifest with `winget validate`, runs the NSIS
  installer with `/S` as winget does (per user to `%LOCALAPPDATA%\Sayglyph`, uninstall key
  `Sayglyph`) and the MSI with `msiexec /qn`. Microsoft's pipeline tests the submission again.
- Group Policy and MDM templates are not part of any package: see [enterprise/DEPLOYMENT.md](enterprise/DEPLOYMENT.md).

## Container

`packaging/docker/Dockerfile` builds an image with the command line program and the model host
from the released `.deb` (checked against `SHA256SUMS`); it starts `sayglyph mcp`. It is meant for
the official MCP Registry, for registries that test servers automatically (Glama) and for setups
without a desktop. A container has no keychain, so the database key comes from `SAYGLYPH_DB_KEY`;
the image carries a public demo key and an empty data folder. For real use pass your own key and
keep `/data` in a volume:

```bash
docker run -i --rm -v sayglyph-data:/data -e SAYGLYPH_DB_KEY="$(openssl rand -hex 32)" ghcr.io/damiendrash/sayglyph
```

(Generate the key once and keep it; a new key cannot open the old database.) The container sees
none of the desktop app's data, and has no microphone and no text insertion – neither has the MCP
server anywhere.

## Flathub (not yet)

A Flathub package is possible but not useful yet:

- **Sandbox.** Sayglyph's core is typing into *other* apps. Inside the Flatpak sandbox that works
  on X11 (with `--socket=x11`), but on Wayland only through the RemoteDesktop portal (libei);
  `wtype` on the host is out of reach. The global shortcut needs the GlobalShortcuts portal (already
  used on Wayland), the microphone `--socket=pulseaudio`, the database key the Secret portal.
  Focused-app detection (per-app styles) is not available. This needs a libei text insertion path
  in Sayglyph first.
- **Build.** Flathub builds from source, offline: Cargo and npm sources must be generated with
  `flatpak-builder-tools`, and whisper.cpp / llama.cpp build in the GNOME SDK. Repackaging the
  `.deb` (`extra-data`) is possible but frowned upon for open-source apps.
- **Metadata.** An app ID Flathub can verify: `io.github.DamienDrash.Sayglyph` (or `dev.sayglyph.app`
  if the domain `sayglyph.dev` is ours), a MetaInfo file with screenshots and release notes, and
  the Flathub submission pull request to `flathub/flathub` by the maintainer.

Revisit once Windows and Linux have left beta and the Wayland insertion runs through a portal.
