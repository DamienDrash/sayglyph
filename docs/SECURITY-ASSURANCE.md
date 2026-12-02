# Security requirements and assurance case

What Sayglyph promises about security, and why we believe it keeps those promises. The threats themselves, with file references per mitigation, are in [THREAT-MODEL.md](THREAT-MODEL.md); how to report a vulnerability is in [SECURITY.md](../SECURITY.md); how to check a download is in [VERIFYING.md](VERIFYING.md).

## Contents

1. [What you can expect](#what-you-can-expect)
2. [What you cannot expect](#what-you-cannot-expect)
3. [Assurance case](#assurance-case)
4. [Secure design principles](#secure-design-principles)
5. [Common weaknesses](#common-weaknesses)
6. [Input validation](#input-validation)
7. [Cryptography](#cryptography)
8. [Hardening](#hardening)
9. [How it is checked](#how-it-is-checked)

## What you can expect

These are Sayglyph's security requirements. A break of any of them is a vulnerability; please report it ([SECURITY.md](../SECURITY.md)).

1. **Nothing leaves the device.** Audio, transcripts, final text, dictionary, snippets, history and settings are never sent over the network. The only network requests are: a model download you start (from the pinned catalogue), the daily update check on GitHub (no identifier; can be switched off by you or by policy), and an optional LLM server you configure, which must be on loopback.
2. **No audio is stored.** Samples exist in memory for one dictation only.
3. **History at rest is encrypted** (SQLCipher) with a random 256-bit key held in the system's credential store; the data folder is readable by its owner only (macOS and Linux).
4. **No text goes into password fields or the lock screen** where the system reports them (see the limits below); the text is only copied then.
5. **Keystrokes of other apps are not recorded.** The key listener evaluates the shortcut, Esc and Space and keeps nothing.
6. **The microphone is open only while you dictate**, and the system's own recording indicator shows it.
7. **An AI assistant connected through MCP cannot listen or type.** The MCP server has no microphone and no insertion tools; `--read-only` and `--no-history` narrow it further.
8. **Downloads are verified.** Models are checked against a pinned size and SHA-256 before use; updates are installed only with a valid signature from the project's key, for a version newer than the installed one, after you confirm.
9. **The interface cannot be turned against the system.** The webview loads bundled files only, under a strict Content Security Policy; each backend command needs an explicit permission.
10. **Organisation policy wins over the user's settings**, and its keys are honoured as documented ([enterprise/DEPLOYMENT.md](enterprise/DEPLOYMENT.md)).
11. **Logs and the audit log contain no dictated text.**

## What you cannot expect

- **Protection from a compromised account, administrator or kernel**, or from malware already running as you. Such software can read your screen, your keys and your keychain without Sayglyph.
- **Password fields that the system does not report as such** are treated as normal fields: custom-drawn fields on Windows, and every field on Linux (only a locked session stops insertion there).
- **Exact wording.** The clean-up model can change meaning within the faithfulness checks; choose the *Verbatim* style or the *Light* level when every word matters.
- **Privacy from the app you dictate into, or from clipboard tools** that ignore the "concealed" and "transient" markers.
- **Signed Windows and Linux binaries at the operating-system level.** They carry no Authenticode or package signature yet; their integrity rests on checksums, build provenance and, for the installer and the AppImage, the updater signature ([VERIFYING.md](VERIFYING.md)).
- **What an MCP client's AI provider does** with what a tool returns.
- **Security of a local LLM server you choose yourself.**

The complete list of residual risks is in [THREAT-MODEL.md](THREAT-MODEL.md#residual-risks).

## Assurance case

**Top claim:** Sayglyph keeps the requirements above for a user whose account and operating system are not compromised.

The argument follows the threat model: identify the assets and trust boundaries, list the threats per boundary (STRIDE), mitigate each one in code, and verify the mitigations continuously.

| Claim | Argument | Evidence |
|---|---|---|
| C1 Data stays on the device | There is no server component. Outgoing requests exist in three places only: model download, update check, loopback LLM endpoint. The loopback rule is enforced in code, and policy can switch off downloads, the endpoint and updates | `crates/core/src/models.rs`, `crates/core/src/llm.rs`, app updater in `app/src-tauri/src/`; [PRIVACY.md](PRIVACY.md); CONTRIBUTING rule "local only" checked in review |
| C2 Data at rest is protected | SQLCipher with a random key from the OS random generator, stored in the keychain / Credential Manager / Secret Service; owner-only files; encrypted backups before upgrades | `crates/core/src/store.rs`, `secrets.rs`, `paths.rs`; tests in `crates/core/tests/upgrade.rs` |
| C3 Insertion goes only where intended | Secure-field, lock-screen and secure-input checks before every insertion; `BlockedApps` checked at the start and again before insertion; clipboard restored | `crates/core/src/context*.rs`, `insert*.rs`; threat model T3; live end-to-end test `scripts/e2e-live.sh` |
| C4 Untrusted input cannot take control | All parsers are memory-safe Rust with size limits; the model host runs as a separate process with a cleared environment and speaks only on its pipes; the model has no tools; output guards fall back to rules | `crates/protocol`, `crates/llm`, `crates/core/src/pipeline.rs`; fuzz targets in `fuzz/` |
| C5 Only genuine software is installed | Models: pinned revision + SHA-256. Updates: minisign signature bound to the version, no downgrade, user confirmation, key rotation and leak procedure | `models.rs`; `tauri.conf.json` (`plugins.updater`); [RELEASING.md](RELEASING.md); threat model T7–T9 |
| C6 The UI is not an attack surface | Bundled assets only, strict CSP, frozen prototypes, per-command permissions generated at build time, overlay can only receive events | `app/src-tauri/tauri.conf.json`, `capabilities/`, `build.rs` |
| C7 The MCP server cannot spy | Its tool list has no microphone or insertion tools; a snapshot test fails if a tool is added unnoticed | `crates/cli/src/mcp.rs`, `crates/cli/tests/snapshots/mcp.json` |
| C8 The supply chain is controlled | Lock files committed and used (`--locked`, `npm ci`); `cargo audit` on every push; Dependabot; actions pinned to commit SHAs; CodeQL; Scorecard; signing secrets only in a protected environment; build provenance attestations | `.github/workflows/`, `.cargo/audit.toml`, `.github/dependabot.yml` |

## Secure design principles

How the classic principles of Saltzer and Schroeder show up in Sayglyph:

- **Economy of mechanism.** One engine thread with one command channel; one process boundary (the model host) with one line-based protocol; no plug-ins, no scripting.
- **Fail-safe defaults.** Insertion is refused for a password field, a locked screen or foreign secure input, and the text is only copied; an unknown app counts as blocked while `BlockedApps` is set; downloads, updates and the LLM endpoint are off when policy says so; a download that fails its size or hash check is never moved into place; an update without a valid signature is not installed. The known exception, a policy file that cannot be read, is listed in the [residual risks](THREAT-MODEL.md#residual-risks).
- **Complete mediation.** `BlockedApps` and the secure-field check run again right before the text is inserted, not only at the start; every IPC command is checked against its permission on every call.
- **Open design.** All code, the threat model and this document are public; security does not rely on secrecy except for the signing keys.
- **Separation of privilege.** A release needs the signing key *and* the maintainer's approval of the protected `release` environment; an update needs a valid signature *and* the user's confirmation.
- **Least privilege.** The macOS hardened runtime allows only microphone input; the overlay window can only receive events; the MCP server gets no microphone, insertion or network; CI workflows run with read-only tokens unless a job needs more; the model host gets no environment and no socket.
- **Least common mechanism.** The language model runs in its own process, so a parser bug in it cannot reach the app's memory or keys.
- **Psychological acceptability.** Secure defaults need no set-up; the system's recording indicator and Sayglyph's own indicator show when the microphone is open; updates show their notes and wait for a click.

## Common weaknesses

How the weaknesses most often found in software like this ([CWE Top 25](https://cwe.mitre.org/top25/), [OWASP](https://owasp.org/www-project-top-ten/)) are countered:

| Weakness | Countermeasure |
|---|---|
| Memory corruption (CWE-787, -125, -416) | Rust; `unsafe` only at operating-system and C-library boundaries; fuzzing with AddressSanitizer of the parsers that see outside input |
| SQL injection (CWE-89) | parameters for every value (`rusqlite` `params!`); search patterns escaped for `LIKE` |
| OS command injection (CWE-78) | helper programs started with an argument list, never through a shell; fixed absolute paths on macOS |
| Cross-site scripting in the UI (CWE-79) | Svelte escapes text by default; release notes and dictated text are shown as plain text; CSP forbids inline and remote scripts |
| Path traversal (CWE-22) | model files are named from the built-in catalogue, not from input; data paths come from the platform's folder APIs or `SAYGLYPH_HOME` |
| Uncontrolled resource consumption (CWE-400) | line-size limit (4 MiB) between app and model host; limits on MCP arguments; the model host unloads after idle time |
| Missing authentication of updates (CWE-494) | minisign signature with the version in the signed comment, checked before install; no downgrades |
| Cleartext storage of sensitive data (CWE-312) | encrypted history; key in the credential store; nothing dictated in logs |
| Hard-coded or leaked credentials (CWE-798) | no credentials in the code; signing keys only in a protected environment and an encrypted backup |
| Improper certificate validation (CWE-295) | HTTPS with the TLS library's default certificate and host-name checks; no option to switch them off |

## Input validation

Every input from outside a trust boundary is checked against an allowlist or a strict format before it is used:

- **Organisation policy** (plist, registry, JSON file): known keys with typed values; a source that does not parse fails closed, a value of the wrong type, out of range or unknown gets its key's fallback (the most restrictive setting for keys that protect data or the network) and is reported, unknown keys are logged; on Linux the file must be owned by root and not writable by others.
- **Settings file**: typed deserialisation; unreadable values fall back to their default, with a backup copy.
- **Shortcuts**: parsed into modifiers and one key; combinations the system uses, or that would swallow typing, are refused.
- **MCP tool arguments**: JSON Schema with types, lengths and ranges; read-only and history switches checked per call.
- **Model-host protocol**: one JSON object per line, bounded size, responses matched to their request.
- **Models and updates**: hash or signature, as above.
- **Language-model output**: length, word-overlap and language checks; anything outside the bounds is discarded in favour of the rule-based result.
- **IPC from the UI**: typed command arguments; only the commands granted to that window.

## Cryptography

Sayglyph implements no cryptographic algorithm itself; it calls published, open-source implementations.

| Use | Algorithm | Implementation |
|---|---|---|
| History at rest | SQLCipher 4 defaults: AES-256 (CBC) with HMAC-SHA512 per page; a random 256-bit raw key, so no password-based key derivation is involved | SQLCipher via `rusqlite` |
| Key generation | 32 bytes from the operating system's random generator | `getrandom` |
| Model integrity | SHA-256 | `sha2` |
| Update signatures | minisign (Ed25519) | Tauri updater / `minisign-verify` |
| Transport | TLS 1.2 or 1.3 with certificate verification | `rustls` (model download), the Tauri updater's HTTP client |

Credentials are kept apart from code and data: the database key lives in the system's credential store and can be replaced by deleting it (a new key means a new, empty history) or set by `SAYGLYPH_DB_KEY`; the update key can be rotated ([RELEASING.md](RELEASING.md#rotating-the-updater-key)). No user passwords are stored. Algorithms are fixed per release; if one weakens, a release can switch to another (SQLCipher settings, the hash in the model catalogue, a new updater key).

## Hardening

- **macOS:** Developer ID signature, notarization, hardened runtime with only the microphone entitlement ([`Entitlements.plist`](../app/src-tauri/Entitlements.plist)).
- **Rust toolchain defaults:** position-independent executables, non-executable stack, full RELRO on Linux, integer-overflow checks in debug and test builds.
- **Webview:** strict CSP, `freezePrototype`, no remote content, per-window capabilities.
- **Processes:** the model host is a separate process with a cleared environment.
- **CI:** read-only `GITHUB_TOKEN` by default, credentials not persisted after checkout, actions pinned to commit SHAs, signing secrets only in the protected `release` environment.

## How it is checked

| Check | When | Where |
|---|---|---|
| `cargo clippy -D warnings`, `cargo fmt --check`, `svelte-check --fail-on-warnings` | every push and pull request, macOS, Windows, Linux | [`ci.yml`](../.github/workflows/ci.yml) |
| Unit, integration and contract tests | every push and pull request | `ci.yml` |
| `cargo audit` with documented exceptions | every push and pull request | `ci.yml`, [`.cargo/audit.toml`](../.cargo/audit.toml) |
| CodeQL (Rust, JavaScript/TypeScript, workflows) | every push, pull request and weekly | [`codeql.yml`](../.github/workflows/codeql.yml) |
| Fuzzing with AddressSanitizer | weekly and on demand | [`fuzz.yml`](../.github/workflows/fuzz.yml) |
| OpenSSF Scorecard | weekly | [`scorecard.yml`](../.github/workflows/scorecard.yml) |
| Live end-to-end test of the bundled app | before each release, on the maintainer's Mac | `scripts/e2e-live.sh`, `scripts/e2e-app.sh` |
| Threat model review | with every feature that crosses a trust boundary, at least once per release | [THREAT-MODEL.md](THREAT-MODEL.md) |
