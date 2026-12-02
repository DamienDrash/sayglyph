# Privacy

**Short version: what you say stays on your Mac.** Sayglyph has no server, no account, no telemetry and no crash reporting. The developers never see your audio, text, settings or usage. The only request that does not come from you is the daily update check, described below; it carries no identifier and can be switched off.

| Data | Processed where | Stored | How long | Who can see it |
|---|---|---|---|---|
| Audio while the shortcut is held | in memory on your Mac | never | until the dictation is done | nobody |
| Transcript and cleaned text | in memory on your Mac | in the encrypted history, if on | 30 days by default (1–3650, or off) | you |
| Dictionary and snippets | on your Mac | encrypted database | until you delete them | you |
| Stats (word counts, durations, app names) | on your Mac | encrypted database | until reset | you |
| App name and bundle id of the frontmost app | on your Mac | in history and stats | as above | you |
| Selected text (command mode only; can be switched off) | in memory on your Mac | never, unless the result is in the history | one dictation | nobody |
| Audit log (counts and timings, no text) | on your Mac | `audit.jsonl` | rotated at 5 MB | you, your IT if they collect it |

**Network.** Sayglyph opens a connection only when you download a model (to Hugging Face, which sees your IP address like any download), when you select an OpenAI-compatible server on your own Mac (loopback only), and for the update check.

**Update check.** The desktop app asks GitHub at most once a day, and when you choose *Check for updates*, for one file: `https://github.com/DamienDrash/sayglyph/releases/latest/download/latest.json`. The request is a plain HTTPS GET with no cookie, no installation id, no settings and no usage data. Like any HTTPS request it shows GitHub (and the CDN GitHub uses for release files) your IP address, the time and a user agent with the app's name and version; GitHub's own privacy statement covers what it logs. Sayglyph keeps only the time of the last check (`update.json` in its data folder). When a newer version exists, the app shows it and its release notes; nothing is downloaded until you click *Install and restart*. Switch the automatic check off in Settings → Updates; your organisation can switch updates off entirely (`UpdatesEnabled = false`), and then no update request is made at all. The command line and the MCP server never check for updates.

**AI assistants.** If you connect an AI assistant through the MCP server, the results of the tools it calls go to that assistant's provider. See [MCP.md](MCP.md#privacy).

**Deleting everything.** Settings → Data → Delete all data, or `sayglyph reset --yes`. Uninstalling: delete `Sayglyph.app` and `~/Library/Application Support/dev.Sayglyph.Sayglyph`, and the keychain item *Sayglyph* (Keychain Access).

**For organisations.** Retention, history, model use and updates can be fixed by a configuration profile; see [enterprise/DEPLOYMENT.md](enterprise/DEPLOYMENT.md). Sayglyph processes data only on the device, so it adds no processor or sub-processor in the GDPR sense.
