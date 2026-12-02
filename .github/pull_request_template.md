## Change

## Checklist
- [ ] `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` pass
- [ ] `cd app && npm run check && npm run build` pass (if the app changed)
- [ ] No network access added outside model downloads and the loopback endpoint
- [ ] No dictated text, audio or personal data in logs, tests, fixtures or screenshots
- [ ] New functionality has automated tests; a bug fix has a regression test (or the description says why it cannot)
- [ ] Every commit is signed off (`git commit -s`, [DCO](../CONTRIBUTING.md#developer-certificate-of-origin))
- [ ] User-visible change: entry in `CHANGELOG.md` under `## Unreleased`
