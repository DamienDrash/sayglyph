# Security

Sayglyph hears what people say and can type into every app. Please do **not** report vulnerabilities as a public issue, but privately via [GitHub → Security → Report a vulnerability](https://github.com/DamienDrash/sayglyph/security/advisories/new).

## Reporting and disclosure

- **What to include:** affected version (`sayglyph --version`), operating system and its version (macOS, Windows, or the Linux distribution with X11 or Wayland), steps to reproduce and the impact you expect. Never attach recordings or history exports of real people.
- **Response:** acknowledgement within 7 days; an assessment and a fix plan within 30 days.
- **Disclosure:** coordinated. We publish a GitHub security advisory with a fixed release, credit the reporter if they wish, and ask you to wait up to 90 days or until the fix is released, whichever comes first.
- **Supported versions:** the latest release only.

## Threat model (summary)

The full threat model – assets, trust boundaries, STRIDE table with file references, residual risks – is in [docs/THREAT-MODEL.md](docs/THREAT-MODEL.md).

| Threat | Protection |
|---|---|
| Audio or text leaves the computer | No server, no telemetry; the only network use is model download (pinned, hash-checked), the daily update check (no identifier; updates minisign-signed, version-bound, never older, installed only after the user confirms; off by policy or setting) and an optional loopback-only LLM server |
| Stolen disk or backup | History encrypted with SQLCipher, random key in the system credential store (macOS login keychain, Windows Credential Manager, Linux Secret Service); folder 0700 and files 0600 on macOS and Linux, the user-profile ACL on Windows |
| Text typed into a password field or the lock screen | Insertion is refused for a locked screen on every system, for password fields on macOS and Windows, and while another app holds secure input on macOS (Linux cannot detect password fields) |
| Keystroke logging | The key listener (event tap on macOS, keyboard hook on Windows, XInput2, the GlobalShortcuts portal or opt-in evdev on Linux) evaluates the shortcut, Esc and Space only and holds back nothing but the shortcut's own key; nothing is stored |
| Clipboard managers keep dictations | Exclusion markers for clipboard history (transient and concealed types on macOS, the Windows exclusion formats, `x-kde-passwordManagerHint` on Linux); previous clipboard restored |
| Tampered model | Pinned revision; size and SHA-256 checked after the download and again before loading (cached while the file is unchanged) |
| Prompt injection via dictated text | The model has no tools; faithfulness and language guards fall back to rule-based clean-up |
| AI assistant via MCP listens in | No microphone or insertion tools; `--read-only` and `--no-history` |
| A broken organisation policy is silently dropped | Fails closed: dictation, downloads, update checks and data-changing MCP tools are refused until it is fixed; `policy_invalid` in the audit log |
| Malicious content in the UI | Bundled files only, strict CSP, explicit per-command permissions, overlay can only receive events |

## Dependencies

- `Cargo.lock` and `app/package-lock.json` are committed; CI builds with `--locked` and `npm ci`.
- `cargo audit` runs on every push and pull request. Advisories that cannot be fixed yet are listed with a reason in [`.cargo/audit.toml`](.cargo/audit.toml) – nothing is ignored silently.
- Workflow actions are pinned to commit SHAs and kept current by Dependabot.

## Response times

How a private report is handled, step by step. The times are upper limits, counted in calendar days from the report.

| Step | Within |
|---|---|
| Acknowledgement of the report | 7 days |
| Assessment (confirmed or not, severity with [CVSS](https://www.first.org/cvss/)) and a fix plan, shared with the reporter | 30 days |
| Fixed release for a vulnerability of medium severity or higher (CVSS 4.0+) | 60 days |
| Fixed release for a critical vulnerability (CVSS 9.0+) | as fast as possible, target 14 days |
| Public advisory ([GitHub Security Advisories](https://github.com/DamienDrash/sayglyph/security/advisories)) with CVE, affected and fixed versions, and credit | with the fixed release |

The reporter is kept informed at each step and credited in the advisory and the changelog unless they ask to stay anonymous. Fixes of vulnerabilities are listed under **Security** in the [changelog](CHANGELOG.md), with the advisory's identifier.

## Verifying releases

macOS downloads are signed with the maintainer's Developer ID and notarized by Apple; Windows and Linux files carry build-provenance attestations; every release has `SHA256SUMS`; in-app updates are minisign-signed and bound to their version. How to check each one: [docs/VERIFYING.md](docs/VERIFYING.md). What Sayglyph does and does not promise about security, and why: [docs/SECURITY-ASSURANCE.md](docs/SECURITY-ASSURANCE.md).
