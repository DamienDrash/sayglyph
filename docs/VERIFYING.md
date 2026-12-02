# Verifying a download

Every release on [GitHub](https://github.com/DamienDrash/sayglyph/releases) can be checked before you run it. Which checks apply depends on the file.

| File | Checks |
|---|---|
| macOS `.dmg` | Apple Developer ID signature and notarization; `SHA256SUMS` |
| Windows `-setup.exe`, Linux `.AppImage` | updater signature (from 1.0); build provenance; `SHA256SUMS` |
| Windows `.msi`, Linux `.deb` and `.rpm` | build provenance; `SHA256SUMS` |
| Container image `ghcr.io/damiendrash/sayglyph` | build provenance |
| Models | pinned size and SHA-256, checked by Sayglyph itself |

The app checks updates on its own: it installs an update only if the signature verifies against the public key built into it, the signed version matches, and the version is newer ([RELEASING.md](RELEASING.md#overview)). The commands below are for checking a file you downloaded by hand.

## Checksums

Each release has a `SHA256SUMS` file. In the folder with your download:

```sh
shasum -a 256 -c SHA256SUMS --ignore-missing     # macOS
sha256sum -c SHA256SUMS --ignore-missing         # Linux
```

On Windows (PowerShell), compare by eye:

```powershell
Get-FileHash .\Sayglyph_X.Y.Z_x64-setup.exe -Algorithm SHA256
```

A checksum proves the file was not damaged or swapped after the release was published. It comes from the same release page, so for proof of origin use one of the checks below as well. Homebrew, Scoop, winget and the AUR package pin the same checksums in their manifests and refuse a file that does not match.

## macOS: signature and notarization

The app and the disk image are signed with the maintainer's Developer ID (team `Q6QM6CFSPJ`) and notarized by Apple.

```sh
spctl -a -vv -t install Sayglyph_X.Y.Z_aarch64.dmg
# → accepted, source=Notarized Developer ID,
#   origin=Developer ID Application: Damien Frigewski (Q6QM6CFSPJ)

codesign --verify --deep --strict --verbose=2 /Applications/Sayglyph.app
codesign -dv --verbose=2 /Applications/Sayglyph.app 2>&1 | grep -E 'Authority|TeamIdentifier'
spctl -a -vv /Applications/Sayglyph.app
```

Any other team identifier, or `rejected`, means the file is not from this project.

## Build provenance (Windows, Linux, container)

Files built by the [release workflow](../.github/workflows/release.yml) carry a [GitHub artifact attestation](https://docs.github.com/actions/security-for-github-actions/using-artifact-attestations) that records the repository, the workflow, the commit and the tag they were built from. With the [GitHub CLI](https://cli.github.com):

```sh
gh attestation verify Sayglyph_X.Y.Z_amd64.AppImage --repo DamienDrash/sayglyph
gh attestation verify oci://ghcr.io/damiendrash/sayglyph:X.Y.Z --repo DamienDrash/sayglyph
```

The macOS files are built and notarized on the maintainer's Mac, not in GitHub Actions, so they have no attestation; Apple's notarization takes its place.

## Updater signatures (Windows installer, AppImage, macOS app archive)

From version 1.0 each release also contains `latest.json` and, next to each file the app can update itself with, a `.sig` file. The signature is a [minisign](https://jedisct1.github.io/minisign/) signature, base64-encoded by the Tauri updater. The public key (key id `E0785705BFF7F8AF`) is the base64 value of `plugins.updater.pubkey` in [`app/src-tauri/tauri.conf.json`](../app/src-tauri/tauri.conf.json); decoded, it reads:

```text
untrusted comment: minisign public key: E0785705BFF7F8AF
RWSv+Pe/BVd44O8LGIQqIbVLL1xF6nOJ2ls912maQ680YaiQt+GJC0E3
```

To check a file with `minisign`:

```sh
minisign -V -P RWSv+Pe/BVd44O8LGIQqIbVLL1xF6nOJ2ls912maQ680YaiQt+GJC0E3 \
  -m Sayglyph_X.Y.Z_x64-setup.exe \
  -x <(base64 -d < Sayglyph_X.Y.Z_x64-setup.exe.sig)
# → Signature and comment signature verified
#   Trusted comment: … version:X.Y.Z (must match the version in the file name)
```

(On macOS `base64 -D`.) If the key ever changes, the change is announced in the release notes and in [RELEASING.md](RELEASING.md#rotating-the-updater-key), and the release that introduces the new key is still signed with the old one.

## Source

Release tags (`vX.Y.Z`) are annotated tags on `main`. Building from a tag with the [contributing instructions](../CONTRIBUTING.md#building) gives you the same program; the binaries are not yet bit-for-bit reproducible.

## Something does not match

Do not run the file. Report it privately ([SECURITY.md](../SECURITY.md)).
