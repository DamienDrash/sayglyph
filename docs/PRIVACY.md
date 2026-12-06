# Privacy

**Short version: what you say stays on your computer.** Sayglyph has no server, no account, no telemetry and no crash reporting. The developers never see your audio, text, settings or usage. The only request that does not come from you is the daily update check, described below; it carries no identifier and can be switched off.

| Data | Processed where | Stored | How long | Who can see it |
|---|---|---|---|---|
| Audio while the shortcut is held | in memory on your computer | never | until the dictation is done | nobody |
| Transcript and cleaned text | in memory on your computer | in the encrypted history, if on | 30 days by default (1–3650, or off) | you |
| Dictionary and snippets | on your computer | encrypted database | until you delete them | you |
| Stats (word counts, durations, app names) | on your computer | encrypted database | until reset | you |
| Name and id of the frontmost app (bundle id, executable or window class) | on your computer | in history and stats | as above | you |
| Selected text (command mode only; can be switched off) | in memory on your computer | never, unless the result is in the history | one dictation | nobody |
| Text of the field you dictated into (learning dictionary; on by default, can be switched off) | in memory on your computer, read a few times for up to a minute after inserting | never; only a proposed entry (the misheard and the corrected word) is stored, encrypted, until you accept or dismiss it | one minute | nobody; you see the proposals |
| Text before the cursor (hints from the field; off by default) | in memory on your computer, up to 1000 characters when a dictation starts | never; reduced at once to at most 16 single names and terms, passed to the local speech and clean-up models | one dictation | nobody |
| Audit log (counts and timings, no text) | on your computer | `audit.jsonl` | rotated at 5 MB | you, your IT if they collect it |

**Reading the field you dictate into.** Two features read the text of the focused field in another app, through the same Accessibility (macOS) or UI Automation (Windows) access that inserts text; neither works on Linux, where it would need AT-SPI. Neither reads password fields, a locked screen or apps your organisation blocks, and neither writes the field's text to the history, the logs or the audit log.

- *Suggest dictionary entries from corrections* (Settings → Privacy, on by default): for up to a minute after inserting, Sayglyph compares the field with what it inserted. If you replaced one to three words of the dictation with a similar-sounding name or term, it proposes "heard as X → write Y" under Dictionary → Suggestions. Nothing is added until you accept; a dismissed proposal is not made again.
- *Use names from the field you dictate into* (off by default): when a dictation starts, Sayglyph reads up to 1000 characters before the cursor and keeps only single names and rare terms (at most 16, each at most 32 characters; nothing that looks like a key, a number, an address or a link). They go to the local speech model as hints and to the local clean-up model as a spelling reference, never as instructions; a clean-up result that adds such a word you did not say is discarded.

**Network.** Sayglyph opens a connection only when you download a model (to the download source you chose, which sees your IP address like any download), when you select an OpenAI-compatible server on your own computer (loopback only), and for the update check.

**Model downloads.** A download is one HTTPS GET per file of the model, with no cookie, no account and no identifier; the host sees your IP address, the time, the file and a user agent with the HTTP library's name and version. Which host depends on the download source (Settings → Models, `sayglyph models download --source …`, or your organisation's `ModelSource` and `ModelMirrorUrl`):

| Source | Hosts contacted | Operated by |
|---|---|---|
| Hugging Face (default) | `huggingface.co`, then its content network (hosts under `hf.co`) | Hugging Face, Inc. (USA) |
| ModelScope | `modelscope.cn`, then its content network (for example `cdn-lfs-cn-1.modelscope.cn`) | ModelScope, run by Alibaba (China) |
| Your mirror | the host of the mirror address, and wherever that mirror redirects (HTTPS only) | your organisation |

Only the source you chose is contacted; Sayglyph never tries another one on its own. Whatever the source, a file is kept only if it matches the SHA-256 pinned in the app.

**Update check.** The desktop app asks GitHub at most once a day, and when you choose *Check for updates*, for one file: `https://github.com/DamienDrash/sayglyph/releases/latest/download/latest.json`. The request is a plain HTTPS GET with no cookie, no installation id, no settings and no usage data. Like any HTTPS request it shows GitHub (and the CDN GitHub uses for release files) your IP address, the time and a user agent with the app's name and version; GitHub's own privacy statement covers what it logs. Sayglyph keeps only the time of the last check (`update.json` in its data folder). When a newer version exists, the app shows it and its release notes; nothing is downloaded until you click *Install and restart*. Switch the automatic check off in Settings → Updates; your organisation can switch updates off entirely (`UpdatesEnabled = false`), and then no update request is made at all. The command line and the MCP server never check for updates.

**AI assistants.** If you connect an AI assistant through the MCP server, the results of the tools it calls go to that assistant's provider. See [MCP.md](MCP.md#privacy).

**Deleting everything.** Settings → Data → Delete all data, or `sayglyph reset --yes`; both also delete the database key. Uninstalling by hand: remove the app, its data folder and the database key (service *Sayglyph*, account *database-key*) from the system credential store:

| | Data folder | Database key |
|---|---|---|
| macOS | `~/Library/Application Support/dev.Sayglyph.Sayglyph` | login keychain (Keychain Access) |
| Windows | `%APPDATA%\Sayglyph\Sayglyph\data` | Credential Manager (Windows Credentials) |
| Linux | `~/.local/share/sayglyph` | Secret Service (GNOME Keyring / Seahorse, KWallet, KeePassXC) |

**For organisations.** Retention, history, model use and updates can be fixed by a policy (a configuration profile on macOS, Group Policy or the registry on Windows, `/etc/sayglyph/policy.json` on Linux); see [enterprise/DEPLOYMENT.md](enterprise/DEPLOYMENT.md). Sayglyph processes data only on the device, so it adds no processor or sub-processor in the GDPR sense.
