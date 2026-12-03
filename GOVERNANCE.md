# Governance

How decisions are made in Sayglyph, who does what, and what happens if the maintainer can no longer look after the project.

## Model

Sayglyph is a single-maintainer project. The maintainer decides what is merged and released, guided by the rules in [CONTRIBUTING.md](CONTRIBUTING.md) and the promises in [README.md](README.md#what-sayglyph-deliberately-does-not-do), [SECURITY.md](SECURITY.md) and [docs/STABILITY.md](docs/STABILITY.md). Those promises bind the maintainer too: a change that sends data off the device, adds telemetry or an account, or weakens a security default is not accepted, whoever proposes it.

Decisions are made in public wherever they can be: in issues, pull requests and [Discussions](https://github.com/DamienDrash/sayglyph/discussions). Security reports are the exception; they are handled privately until a fix is released ([SECURITY.md](SECURITY.md)).

Most of the code is written with AI coding assistants. The maintainer reviews it, owns every change merged and every release signed, and the same checks apply to it as to any contribution (tests, lints, review).

## Roles

| Role | Who | Responsibilities |
|---|---|---|
| **Maintainer** | Damien Frigewski ([@DamienDrash](https://github.com/DamienDrash)) | sets the direction ([docs/DIRECTION.md](docs/DIRECTION.md)); reviews and merges pull requests; triages issues and discussions; handles vulnerability reports within the times in [SECURITY.md](SECURITY.md#response-times); keeps dependencies current; cuts, signs and publishes releases ([docs/RELEASING.md](docs/RELEASING.md)); holds the signing keys, the Apple Developer ID and the repository settings; enforces the [Code of Conduct](CODE_OF_CONDUCT.md) |
| **Contributor** | anyone who opens an issue, a discussion or a pull request | follows [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md); signs off commits ([Developer Certificate of Origin](CONTRIBUTING.md#developer-certificate-of-origin)); adds tests with code changes |
| **Security reporter** | anyone who reports a vulnerability privately | follows [SECURITY.md](SECURITY.md); is credited in the advisory unless they ask not to be |

[CODEOWNERS](.github/CODEOWNERS) lists the maintainer as reviewer for every file.

## Becoming a maintainer

A regular contributor whose pull requests have been merged over several months can be invited as a co-maintainer. A co-maintainer gets write access, reviews and merges pull requests and shares triage. Release signing and the repository settings stay with whoever holds the signing keys until a second key holder is agreed. Additions are announced in Discussions and recorded in this file.

## Changing this document

Changes to this file are made by pull request and merged by the maintainer, with at least seven days for comments in a linked discussion unless the change only corrects facts.

## Continuity

The project must be able to keep going if the maintainer cannot. Today:

- **Bus factor: 1.** There is one maintainer. This is a known risk; a second maintainer is welcome (see above).
- **A designated successor.** A named person holds GitHub's [account successor](https://docs.github.com/en/account-and-profile/setting-up-and-managing-your-personal-account-on-github/managing-access-to-your-personal-account/maintaining-ownership-continuity-of-your-personal-accounts-repositories) role for the maintainer's account and has access to a shared password-manager vault that holds the updater signing key and its password. If the maintainer cannot continue, the successor can take over the repository, merge pull requests and publish releases with signed in-app updates for Windows and Linux within a week. A notarized macOS build needs an Apple Developer ID of their own; until then, macOS installations keep their current version.
- **Code, history, issues and releases** are public on GitHub. Anyone may fork and continue the project under its licences (MIT OR Apache-2.0); the licences need no permission from the maintainer.
- **Builds are scripted.** CI ([`.github/workflows/`](.github/workflows/)) builds and tests every system; the release procedure is written down step by step in [docs/RELEASING.md](docs/RELEASING.md), so someone else with access can follow it.
- **Keys and passwords are backed up.** The updater signing key and its password are stored, encrypted, in a password manager as well as in the protected `release` environment of the repository; the Apple notarization credentials sit with the maintainer's Apple Developer account. Nothing that is needed to release is kept only on one computer.
- **What happens if the keys are lost anyway:** a successor can still create and close issues, review and merge pull requests and publish source releases. Signed in-app updates need the updater key; if it is lost, [docs/RELEASING.md](docs/RELEASING.md#if-the-key-leaks-or-is-lost) describes how users move to a new key with one manual download.
