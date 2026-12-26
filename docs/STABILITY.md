# Stability and versioning

From version 1.0, Sayglyph follows [Semantic Versioning](https://semver.org): a release that breaks one of the interfaces below is a new major version. Minor releases add things; patch releases fix things. This page says what that promise covers, what it does not, and how something is retired.

## Covered from 1.0

| Interface | What stays | Checked by |
|---|---|---|
| **Command line** (`sayglyph`, `sayglyph-cli` in the app) | command and subcommand names, flags, positional arguments and their accepted values; exit status 0 on success, 1 on an error, 2 on a usage error | `crates/cli/tests/snapshots/cli.txt` |
| **`--json` output** | every key and the type of its value, for every command | `crates/cli/tests/snapshots/json-output.json` |
| **MCP server** (`sayglyph mcp`) | server name, tool names, argument names and types, the keys of each result, the read-only and destructive hints, `--read-only` and `--no-history` | `crates/cli/tests/snapshots/mcp.json` |
| **Organisation policy** | key names and meaning in managed preferences (`dev.sayglyph.app`), the registry (`Software\Policies\Sayglyph`, HKLM over HKCU) and `/etc/sayglyph/policy.json`, with its ownership rule; the ADMX template's policy names; a policy source that exists but cannot be used as a whole blocks dictation, downloads and update checks (fail closed); a single value that cannot be used gets its key's documented fallback ([table](enterprise/DEPLOYMENT.md#policy-keys)), and a fallback is never made less restrictive in a 1.x release; unknown keys are only a warning; `sayglyph policy` exits with status 0 when values only got their fallback and lists them as `invalid_values` in `--json` | `crates/core/tests/snapshots/policy-keys.txt`, `policy-fallbacks.txt`, a test that compares the templates with the keys |
| **Settings file** (`settings.json`) | key names and values; every later 1.x reads a file of an earlier version, from 0.2.0 on | `crates/core/tests/snapshots/settings-default.json`, `crates/core/tests/upgrade.rs` |
| **Encrypted database** (`sayglyph.db`) | every later 1.x opens and upgrades the database of an earlier version, from 0.2.0 on, and keeps its data | `crates/core/tests/upgrade.rs`, `crates/core/tests/snapshots/schema.sql` |
| **Export and import files** | the JSON of `history export`, `dict export` and `snippets export`; each `import` reads what the matching `export` wrote | `crates/core/tests/snapshots/data-shapes.json` |
| **Audit log** (`audit.jsonl`) | one JSON object per line with `ts`, `event` and `version`; event names and their fields | – |
| **Data folder and variables** | where the files live ([PLATFORMS.md](PLATFORMS.md#files)); `SAYGLYPH_HOME`, `SAYGLYPH_DB_KEY` and `SAYGLYPH_GPU` | – |

The snapshots list every current name, including the learning dictionary's policy keys (`LearnFromCorrections`, `ContextFromField`), settings and MCP tools (`list_dictionary_suggestions`, `accept_dictionary_suggestion`, `dismiss_dictionary_suggestion`), and the updater's policy key `UpdatesEnabled`, setting `update_check` and audit event `update_installed`, the live-text setting `live_text`, and the download source: policy keys `ModelSource` and `ModelMirrorUrl`, settings `model_source` and `model_mirror_url`, `models download --source`, and each catalogue entry's `modelscope` (its pinned copy on ModelScope, or `null`). The model catalogue's `--json` entries carry `engine`, `languages` and `parts` (the files of a model of several files, such as `parakeet-tdt-0.6b-v3-int8`).

Adding is not breaking: a new command, flag, MCP tool, optional argument, result key, policy key, settings key or audit event can come in any minor release. Clients should ignore keys they do not know. A new MCP tool can appear in `tools/list`; a client that pins the list should expect that.

## Not covered

- **The Rust crates** (`sayglyph-core`, `sayglyph-llm-protocol` …) are not published and have no stable API.
- **The desktop app's internal interface**: the Tauri commands and events between the Rust backend and the Svelte UI ([APP-API.md](APP-API.md)). Both ship in the same app and change together.
- **The updater's state file** (`update.json`) and its Tauri commands (`update_status`, `check_update`, `install_update`): internal to the app. What is covered: `UpdatesEnabled` switches every update request off, and updates stay signed.
- **The protocol between the app and `sayglyph-llm`**, the model host. It is bundled with the app and always matches it.
- **Text meant for people**: the plain output of commands without `--json`, error and log messages, MCP tool descriptions and server instructions, the app's wording.
- **Defaults**: the default shortcut, models, clean-up level, styles and other default values can change. A choice you made is kept.
- **The model catalogue**: models can be added or retired in a minor release. A model id always means the same file; it is never reused for another one.
- **What the clean-up writes**: the language model and its prompts improve; the same dictation can come out differently.
- **The database schema itself**: tables and columns are private. The promise is that Sayglyph upgrades it, not that other programs can read it.
- **Variables for tests and development**: `SAYGLYPH_POLICY_FILE` (debug builds only), `SAYGLYPH_TEST_AUDIO` and `SAYGLYPH_LLM_BIN` (debug builds and builds with the `test-hooks` feature only; release builds ignore them), `SAYGLYPH_E2E_*`. `SAYGLYPH_KEYS` (Linux key listener) works in every build but may change.
- **The model verification cache** (`model-verification.json`): internal; deleting it only makes the next load hash the models again.
- **The local server** (`sayglyph serve`, [LOCAL-SERVER.md](LOCAL-SERVER.md)): experimental, including its flags.
- Anything marked experimental or alpha in its documentation.

## Upgrades and going back

- Settings: values a version cannot read keep their default and the rest stays; keys of a newer version are kept and written back unchanged. Before a file of an older layout or with unreadable values is changed, a copy is kept next to it (`settings.json.bak-v<n>`, `settings.json.bak-unreadable`, readable by the owner only).
- Database: each schema step runs in a transaction together with its version number, so a failed step changes nothing. Before an existing database is upgraded, an encrypted copy is kept (`sayglyph.db.bak-v<n>`, owner only, never overwritten).
- Going back to an older version is not supported for the database: an older Sayglyph refuses a database a newer one has upgraded and leaves it untouched. Install the newer version again.

## Retiring something

1. A name that has to change gets an alias first: the old and the new name both work. The changelog says which one is deprecated, and so do `--help` or the MCP tool description.
2. The deprecated name keeps working for at least one minor release and at least six months.
3. It is removed only in the next major version, listed under "Breaking" in the changelog.

Policy keys are never renamed in a 1.x release: a policy that an organisation has rolled out must keep its effect.

## Aliases

| Interface | Name | Also accepted | Since |
|---|---|---|---|
| Command line | `clean --style very-casual` | `very_casual` (the spelling of the settings file and the MCP tool) | 1.0 |
| `snippets import` | `trigger`, `expansion` (what `snippets export` writes) | `cue`, `text` (the names of `snippets add` and the MCP tool `add_snippet`) | 1.0 |
| Settings file | `trigger` as an object `{"modifiers": […], "key": …}` | the strings of earlier versions: `"fn"`, `"right_option"`, `"right_command"`, `"right_control"` and specs such as `"ctrl+shift+space"` | 0.2 |

## For contributors

The snapshots above fail when a public interface changes. If the change is intended, rewrite them with `SAYGLYPH_BLESS=1 cargo test --workspace`, review the diff, and say in the changelog what changed. A change that is not additive needs an alias and the steps above, or a major version. A new settings layout raises `SETTINGS_VERSION` and adds a migration step; a new database layout adds a step to `MIGRATIONS` in `crates/core/src/store.rs`. Both add a fixture or test to `crates/core/tests/upgrade.rs`.
