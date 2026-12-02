# Privacy

**Short version: what you say stays on your Mac.** Sayglyph has no server, no account, no telemetry, no crash reporting and no update check. The developers never see your audio, text, settings or usage.

| Data | Processed where | Stored | How long | Who can see it |
|---|---|---|---|---|
| Audio while the trigger key is held | in memory on your Mac | never | until the dictation is done | nobody |
| Transcript and cleaned text | in memory on your Mac | in the encrypted history, if on | 30 days by default (1–3650, or off) | you |
| Dictionary and snippets | on your Mac | encrypted database | until you delete them | you |
| Stats (word counts, durations, app names) | on your Mac | encrypted database | until reset | you |
| App name and bundle id of the frontmost app | on your Mac | in history and stats | as above | you |
| Selected text (command mode only; can be switched off) | in memory on your Mac | never, unless the result is in the history | one dictation | nobody |
| Audit log (counts and timings, no text) | on your Mac | `audit.jsonl` | rotated at 5 MB | you, your IT if they collect it |

**Network.** Sayglyph opens a connection only when you download a model (to Hugging Face, which sees your IP address like any download) or when you select an OpenAI-compatible server on your own Mac (loopback only).

**AI assistants.** If you connect an AI assistant through the MCP server, the results of the tools it calls go to that assistant's provider. See [MCP.md](MCP.md#privacy).

**Deleting everything.** Settings → Data → Delete all data, or `sayglyph reset --yes`. Uninstalling: delete `Sayglyph.app` and `~/Library/Application Support/dev.Sayglyph.Sayglyph`, and the keychain item *Sayglyph* (Keychain Access).

**For organisations.** Retention, history and model use can be fixed by a configuration profile; see [enterprise/DEPLOYMENT.md](enterprise/DEPLOYMENT.md). Sayglyph processes data only on the device, so it adds no processor or sub-processor in the GDPR sense.
