# Releasing Sayglyph

How a version gets from a tag to every installation: who builds what, how the updates are signed, and what to do when the signing key has to change or has leaked.

## Contents

1. [Overview](#overview)
2. [One-time set-up](#one-time-set-up)
3. [Each release](#each-release)
4. [Rotating the updater key](#rotating-the-updater-key)
5. [If the key leaks or is lost](#if-the-key-leaks-or-is-lost)
6. [Safeguards](#safeguards)

## Overview

| Platform | Built by | Signed with | Updater file |
|---|---|---|---|
| macOS (Apple silicon) | the maintainer's Mac: [`scripts/release-macos.sh`](../scripts/release-macos.sh) | Developer ID, notarized and stapled; minisign | `Sayglyph_<v>_aarch64.app.tar.gz` + `.sig` |
| Windows | [`release.yml`](../.github/workflows/release.yml) on GitHub Actions | minisign (no Authenticode yet) | `Sayglyph_<v>_x64-setup.exe` (NSIS) + `.sig` |
| Linux | `release.yml` | minisign | `Sayglyph_<v>_amd64.AppImage` + `.sig` |

The desktop app reads `https://github.com/DamienDrash/sayglyph/releases/latest/download/latest.json`: the manifest of the newest **published** (not draft, not pre-release) release. It lists, per platform, the download URL and the minisign signature. The app installs a file only if

- the signature verifies against the public key compiled into the app (`plugins.updater.pubkey` in [`tauri.conf.json`](../app/src-tauri/tauri.conf.json)),
- the version inside the signature's signed trusted comment equals the version the manifest announces (`requireSignedVersion`), and
- that version is newer than the running one (no downgrades).

The MSI, `.deb` and `.rpm` packages have no updater entry: they are updated by whoever installed them. Privacy of the check: [PRIVACY.md](PRIVACY.md#update-check); threats: [THREAT-MODEL.md](THREAT-MODEL.md) (T7–T9).

## One-time set-up

Done once by the maintainer, never by an agent or CI.

**Already done (2026-12-02).** The key pair exists, key id `E0785705BFF7F8AF`. The public key is in `tauri.conf.json`; the private key and its password are the secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` of the `release` environment, and on the maintainer's Mac generic passwords in the login keychain (account `sayglyph-updater`, services `sayglyph-updater-key` and `sayglyph-updater-password`). The backup is in Vaultwarden, entry **"Sayglyph Updater-Signaturschlüssel"**.

For reference, or for a new key (see [rotation](#rotating-the-updater-key)):

```sh
cd app
# Prompts for a password: long and random, stored in Vaultwarden with the key.
npx tauri signer generate -w ~/.tauri/sayglyph-updater.key
cat ~/.tauri/sayglyph-updater.key.pub          # → plugins.updater.pubkey (one base64 line)

# GitHub (reads from stdin; nothing lands in the shell history):
gh secret set TAURI_SIGNING_PRIVATE_KEY -R DamienDrash/sayglyph < ~/.tauri/sayglyph-updater.key
gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD -R DamienDrash/sayglyph   # type it at the prompt

# Mac keychain for scripts/release-macos.sh (-w without a value prompts):
security add-generic-password -a sayglyph-updater -s sayglyph-updater-key -w   # paste the key file's one line
security add-generic-password -a sayglyph-updater -s sayglyph-updater-password -w

# Back up key file and password in Vaultwarden ("Sayglyph Updater-Signaturschlüssel"),
# then delete the key file from disk:
rm -P ~/.tauri/sayglyph-updater.key
```

**The `release` environment is protected (2026-12-02).** The build job of `release.yml` runs in it; it admits tags `v*` only, needs the maintainer's approval (no admin bypass), and holds the two signing secrets, which are not repository secrets: no other workflow and no unapproved run can read them. To change them: `printf %s "$(security find-generic-password -s sayglyph-updater-key -w)" | gh secret set TAURI_SIGNING_PRIVATE_KEY --env release -R DamienDrash/sayglyph` (likewise the password).

Apple: a Developer ID Application certificate in the login keychain and a notarytool profile (`xcrun notarytool store-credentials sayglyph-notary …`, see [`scripts/notarize.sh`](../scripts/notarize.sh)).

## Each release

1. **Prepare** on `main`: `CHANGELOG.md` section `## Sayglyph vX.Y.Z — YYYY-MM-DD` (it becomes the release notes in the app), `[workspace.package] version` in `Cargo.toml` and `Cargo.lock`, `app/package.json`. Merge.
2. **Tag**: `git tag -a vX.Y.Z -m "Sayglyph vX.Y.Z" && git push origin vX.Y.Z`. The Release workflow checks that the public key is not the placeholder, that the secrets exist and that the tag equals the workspace version, builds Windows and Linux, signs the NSIS installer and the AppImage (`tauri signer sign --app-version`), writes `latest.json` with [`scripts/updater-manifest.py`](../scripts/updater-manifest.py) (which refuses a signature by another key or without the version), `SHA256SUMS` and provenance, and opens a **draft** release. Approve the run: GitHub asks for a review of the `release` environment (Actions → the run → *Review deployments*).
3. **macOS** on the Mac, from the tagged commit:

   ```sh
   git fetch --tags && git checkout vX.Y.Z
   SAYGLYPH_SIGN_IDENTITY="Developer ID Application: … (TEAMID)" scripts/release-macos.sh vX.Y.Z
   ```

   The script reads the updater key from the keychain (or from `TAURI_SIGNING_PRIVATE_KEY` / `…_PASSWORD` if set) into its own environment only, builds without the key, notarizes and staples the DMG and the app, packs and verifies `Sayglyph_X.Y.Z_aarch64.app.tar.gz`, signs it, merges the `darwin-aarch64` entries into `latest.json`, rewrites `SHA256SUMS` and uploads everything to the draft. It refuses a published release.
4. **Check the draft**: `latest.json` has `windows-x86_64-nsis`, `linux-x86_64-appimage`, `darwin-aarch64-app` and `darwin-aarch64`; `gh attestation verify <file> --repo DamienDrash/sayglyph` for the CI files; `shasum -a 256 -c SHA256SUMS` after downloading. Ideally update a test machine from the previous version once the release is published (step 5).
5. **Publish**: `gh release edit vX.Y.Z -R DamienDrash/sayglyph --draft=false --latest`. From this moment `releases/latest/download/latest.json` points to the new manifest and installations find it within a day. Never mark a stable release as pre-release: GitHub's "latest" skips pre-releases, so the updater does too.
6. **Packages**: `python3 -I scripts/packaging/generate.py vX.Y.Z` ([PACKAGING.md](PACKAGING.md)).

If macOS cannot be built, do not publish: installations on macOS would find no entry for their platform and report that their installation is not updated by Sayglyph.

## Rotating the updater key

The app trusts exactly one public key, the one compiled in. A rotation therefore takes two releases:

1. Generate the new key pair (commands above); keep the old key.
2. **Release N**: put the **new** public key into `tauri.conf.json`, but sign release N with the **old** key (the secrets and the keychain still hold the old one). Installations verify N with the old key they have and from then on trust the new one.
3. Replace the secrets, the keychain entries and the Vaultwarden backup with the new key.
4. **Release N+1** and later: signed with the new key.
5. Keep the old key in Vaultwarden until no supported installation is older than N; then destroy it.

Installations that skip release N cannot verify N+1. Announce the rotation in the release notes and keep N as the newest release long enough (a few weeks); afterwards, such installations need a manual download once.

## If the key leaks or is lost

A leaked key alone does not let anyone update installations: they also need to serve `latest.json` from the project's GitHub releases (account or repository access) or break HTTPS to github.com. Treat it as an incident anyway.

**Leaked (or suspected):**

1. Remove the secrets at once (`gh secret delete TAURI_SIGNING_PRIVATE_KEY -R DamienDrash/sayglyph`, same for the password), revoke GitHub tokens and sessions that could have been exposed, enforce 2FA, and check the release list and the audit log for releases or assets nobody made. Delete anything unauthorised and its tag.
2. Generate a new key and ship an emergency release signed with the **old** key that carries the **new** public key (rotation step 2), as fast as possible; then switch to the new key for every later release. The attacker can sign with the old key too, which is why speed matters and why the new key must never touch the machine or account that leaked.
3. Publish a GitHub security advisory ([SECURITY.md](../SECURITY.md)). Tell organisations they can set `UpdatesEnabled = false` until they have installed the emergency release from a verified download.
4. Write down how it leaked and close that path before the next release.

**Lost (no copy left, nothing leaked):** installations can no longer be updated by the app. Generate a new key, release the next version with the new public key, and tell users in the release notes, README and on the website to download it once by hand; from then on updates work again.

## Safeguards

- `tauri.conf.json` held a placeholder (`SAYGLYPH_UPDATER_PUBKEY_PLACEHOLDER`) until the key existed. The guards stay: `app/src-tauri/build.rs` refuses a release build (`SAYGLYPH_RELEASE=1`, set by `release.yml` and `release-macos.sh`) with the placeholder; both release paths check it again; `updater-manifest.py` refuses it; and an app built with the placeholder never checks for updates.
- The private key reaches only `tauri signer sign`: never `npm ci`, `cargo build` or any dependency's build script, never a command line, log or file in the repository.
- `latest.json` and the release notes in it are not signed. The notes are shown as plain text only; the files they point to must pass the signature and version checks.
