## Change

## Checklist
- [ ] `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` pass
- [ ] `cd app && npm run check && npm run build` pass (if the app changed)
- [ ] No network access added outside model downloads and the loopback endpoint
- [ ] No dictated text, audio or personal data in logs, tests, fixtures or screenshots
- [ ] User-visible change: entry in `CHANGELOG.md` under `## Unreleased`
