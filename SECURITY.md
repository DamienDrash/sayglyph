# Security

Sayglyph hears what people say and can type into every app. Please do **not** report vulnerabilities as a public issue, but privately via [GitHub → Security → Report a vulnerability](https://github.com/DamienDrash/sayglyph/security/advisories/new).

## Reporting and disclosure

- **What to include:** affected version (`sayglyph --version`), macOS version, steps to reproduce and the impact you expect. Never attach recordings or history exports of real people.
- **Response:** acknowledgement within 7 days; an assessment and a fix plan within 30 days.
- **Disclosure:** coordinated. We publish a GitHub security advisory with a fixed release, credit the reporter if they wish, and ask you to wait up to 90 days or until the fix is released, whichever comes first.
- **Supported versions:** the latest release only.

## Threat model (summary)

The full threat model – assets, trust boundaries, STRIDE table with file references, residual risks – is in [docs/THREAT-MODEL.md](docs/THREAT-MODEL.md).

| Threat | Protection |
|---|---|
| Audio or text leaves the Mac | No server, no telemetry; the only network use is model download (pinned, hash-checked), the daily update check (no identifier; updates minisign-signed, version-bound, never older, installed only after the user confirms; off by policy or setting) and an optional loopback-only LLM server |
| Stolen disk or backup | History encrypted with SQLCipher, random key in the login keychain; folder 0700, files 0600 |
| Text typed into a password field or the lock screen | Insertion is refused for secure text fields, a locked screen and foreign secure input |
| Keystroke logging | Event tap that evaluates the shortcut, Esc and Space only and holds back nothing but the shortcut's own key; nothing is stored |
| Clipboard managers keep dictations | Transient and concealed pasteboard markers; previous clipboard restored |
| Tampered model | Pinned revision, size and SHA-256 checked before use |
| Prompt injection via dictated text | The model has no tools; faithfulness and language guards fall back to rule-based clean-up |
| AI assistant via MCP listens in | No microphone or insertion tools; `--read-only` and `--no-history` |
| Malicious content in the UI | Bundled files only, strict CSP, explicit per-command permissions, overlay can only receive events |

## Dependencies

- `Cargo.lock` and `app/package-lock.json` are committed; CI builds with `--locked` and `npm ci`.
- `cargo audit` runs on every push and pull request. Advisories that cannot be fixed yet are listed with a reason in [`.cargo/audit.toml`](.cargo/audit.toml) – nothing is ignored silently.
- Workflow actions are pinned to commit SHAs and kept current by Dependabot.
