# Verifying a download

Every release on [GitHub](https://github.com/DamienDrash/sayglyph/releases) can be checked before you run it. Which checks apply depends on the file.

| File | Checks |
|---|---|
| macOS `.dmg` | Apple Developer ID signature and notarization; `SHA256SUMS` |
| Windows `-setup.exe`, Linux `.AppImage` | updater signature (from 1.0); build provenance; `SHA256SUMS` |
| Windows `.msi`, Linux `.deb` and `.rpm` | build provenance; `SHA256SUMS` |
| Container image `ghcr.io/damiendrash/sayglyph` | build provenance |
| Models | pinned size and SHA-256, checked by Sayglyph itself |
| Linux `sayglyph-cli` and `sayglyph-llm` (inside the packages) | rebuild them bit for bit from the tag ([below](#reproducing-a-binary)) |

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

Release tags (`vX.Y.Z`) are annotated tags on `main`. Building from a tag with the [contributing instructions](../CONTRIBUTING.md#building) gives you the same program; on Linux you can also rebuild the two program files of a release bit for bit, see below.

## Reproducing a binary

The command line program (`sayglyph`, installed as `sayglyph-cli`) and the language-model host (`sayglyph-llm`) are built reproducibly: the same commit, built with the same compilers, gives files with exactly the same SHA-256, whatever folder you check the source out to, which user builds it and what `$HOME`, time zone or locale they have. The [reproducible-build workflow](../.github/workflows/reproducible.yml) checks this on every change to the Rust code and weekly, by building twice and comparing.

[`scripts/reproducible-build.sh`](../scripts/reproducible-build.sh) does the build:

- the compiler is the one pinned in [`rust-toolchain.toml`](../rust-toolchain.toml) (rustup installs it), and every dependency is the version in `Cargo.lock` (`--locked`);
- it builds the committed tree of the commit (`git archive`; local changes are left out) in a fixed folder, `/tmp/sayglyph-repro`, with its own Cargo home there. The vendored OpenSSL (for SQLCipher) stores its build folder and the C compiler flags in the program, so the build path has to be the same everywhere;
- source paths are written as `/build` and `/cargo` into the program (`--remap-path-prefix`, `-ffile-prefix-map`);
- `SOURCE_DATE_EPOCH` is the commit time; ggml (whisper.cpp) then builds for a fixed x86-64 baseline (AVX2, FMA, F16C) instead of the build machine's own processor;
- no incremental compilation, no `RUSTFLAGS`, `CFLAGS` or compiler wrappers from your environment.

To check the programs of a Linux release, on Ubuntu 22.04 for x86-64 (the system the [release workflow](../.github/workflows/release.yml) builds on, with the packages it installs):

```sh
sudo apt-get install -y --no-install-recommends build-essential pkg-config cmake clang libclang-dev \
  libssl-dev libasound2-dev libxkbcommon-dev libxdo-dev libdbus-1-dev
curl https://sh.rustup.rs -sSf | sh -s -- --default-toolchain none -y   # if rustup is missing
git clone https://github.com/DamienDrash/sayglyph && cd sayglyph
git checkout vX.Y.Z
scripts/reproducible-build.sh
# → <sha256>  /tmp/sayglyph-repro/src/target/release/sayglyph
#   <sha256>  /tmp/sayglyph-repro/src/target/release/sayglyph-llm

# The same files from the release's .deb:
dpkg-deb -x Sayglyph_X.Y.Z_amd64.deb deb
sha256sum deb/usr/bin/sayglyph-cli deb/usr/bin/sayglyph-llm
```

The hashes must be equal. Rebuilding needs network access once, for the crates in `Cargo.lock`; it empties `/tmp/sayglyph-repro` first (`SAYGLYPH_REPRO_DIR` chooses another folder, but then the OpenSSL path in the program differs from the release's). Releases before the first one built this way cannot be reproduced.

The same script works on macOS and gives identical files on the same Mac with the same Xcode command line tools.

What is not reproducible, and why:

- **The macOS app and disk image.** They carry the maintainer's Developer ID signature and Apple's notarization ticket, which only the key holder and Apple can produce, and they are built on the maintainer's Mac with its Xcode version. Check them with the signature and notarization above.
- **The Windows installers (`-setup.exe`, `.msi`).** The MSVC toolchain on the Windows runner changes with the runner image, and the installers contain timestamps; they are checked by build provenance and the updater signature instead.
- **The Linux packages as a whole (`.deb`, `.rpm`, AppImage).** The packaging tools write file dates and archive metadata, and the AppImage contains the desktop app, built with the system's WebKitGTK headers. The two program files inside are the reproducible part; the packages are checked by build provenance, checksums and (AppImage) the updater signature.
- **The desktop app binary (`sayglyph-app`).** It embeds the web interface built with Node.js and npm packages, which the script does not pin bit for bit yet.
- **Builds with CUDA** (`--features cuda`): they depend on the installed toolkit. The Vulkan back end of the released Linux binaries is reproducible: its headers and shader compiler are built from pinned commits (`scripts/vulkan-sdk.sh`).

## Something does not match

Do not run the file. Report it privately ([SECURITY.md](../SECURITY.md)).
