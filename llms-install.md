# Installing the Sayglyph MCP server (instructions for AI agents)

Sayglyph is free, local dictation for macOS, Windows and Linux. `sayglyph mcp` is a local MCP server over stdio. It opens no network connection and has no tool that starts the microphone or types into other apps. It can clean up text the way Sayglyph does, transcribe audio files given by absolute path, read dictation stats and maintain the dictionary and snippets. Stage: beta on macOS, alpha on Windows and Linux.

## 1. Find or install the command line program

The command line program ships inside the desktop app. Check first whether Sayglyph is installed:

| Installed with | Absolute path of the program |
|---|---|
| macOS app (DMG) | `/Applications/Sayglyph.app/Contents/MacOS/sayglyph-cli` |
| Homebrew (`brew install --cask damiendrash/tap/sayglyph`) | `/opt/homebrew/bin/sayglyph` (also the path above) |
| Windows installer (`.exe`, per user; also `winget install DamienDrash.Sayglyph`) | `C:\Users\<name>\AppData\Local\Sayglyph\sayglyph-cli.exe` |
| Windows `.msi` | `C:\Program Files\Sayglyph\sayglyph-cli.exe` |
| Scoop (`scoop install sayglyph/sayglyph`) | `C:\Users\<name>\scoop\apps\sayglyph\current\sayglyph-cli.exe` |
| Linux `.deb` / `.rpm` | `/usr/bin/sayglyph-cli` |
| Arch Linux (AUR `sayglyph-bin`) | `/usr/bin/sayglyph` |
| From source (`cargo install --git https://github.com/DamienDrash/sayglyph sayglyph`) | `~/.cargo/bin/sayglyph` (write it out in full) |

If it is not installed, ask the user to install the desktop app from <https://github.com/DamienDrash/sayglyph/releases/latest> (macOS 13+ on Apple silicon, Windows 10/11 x64, Linux x64) or with one of the package managers above, and to start it once: the app downloads the speech and clean-up models (about 3.5 GB) and asks for the permissions dictation needs. Compare downloads with `SHA256SUMS` from the same release. Do not install it for the user without asking.

**Use the absolute path** in the client configuration. AI apps started from the desktop usually do not see the shell's `PATH`, and `~` is not expanded.

Check it: `<path> --version` prints `sayglyph <version>`; `<path> doctor` lists missing models and permissions.

## 2. Configure the MCP client

```json
{
  "mcpServers": {
    "sayglyph": { "command": "/Applications/Sayglyph.app/Contents/MacOS/sayglyph-cli", "args": ["mcp"] }
  }
}
```

On Windows write the path with double backslashes: `"C:\\Users\\<name>\\AppData\\Local\\Sayglyph\\sayglyph-cli.exe"`.

| Client | Configuration |
|---|---|
| Claude Code | `claude mcp add sayglyph -- /Applications/Sayglyph.app/Contents/MacOS/sayglyph-cli mcp` |
| Claude Desktop | `claude_desktop_config.json` (Settings → Developer → Edit Config) |
| Cursor | `~/.cursor/mcp.json` |
| Cline | `cline_mcp_settings.json` (Cline → MCP Servers → Configure) |

Options, added to `args`:

- `"args": ["mcp", "--read-only"]` offers only the reading tools.
- `"args": ["mcp", "--no-history"]` never offers the dictation history (`search_history`, `get_last_raw_text`).

No API keys are needed. The database key is kept in the system keychain (macOS Keychain, Windows Credential Manager, Secret Service on Linux). The first time the AI app starts the program, macOS may ask whether it may use the key: the user should choose "Always Allow".

### Without the desktop app: container

For setups without a desktop (servers, sandboxes), a container image runs the Linux program:

```json
{
  "mcpServers": {
    "sayglyph": {
      "command": "docker",
      "args": ["run", "-i", "--rm", "-v", "sayglyph-data:/data", "-e", "SAYGLYPH_DB_KEY", "ghcr.io/damiendrash/sayglyph:latest"],
      "env": { "SAYGLYPH_DB_KEY": "<64 hex characters, e.g. from: openssl rand -hex 32>" }
    }
  }
}
```

The container has its own, empty data: not the user's dictionary or history. To transcribe files, mount their folder (`-v /path/to/audio:/audio:ro`) and download a model once: `docker run --rm -v sayglyph-data:/data -e SAYGLYPH_DB_KEY=... ghcr.io/damiendrash/sayglyph models download whisper-large-v3-turbo-q5`.

## 3. Verify

The server offers 15 tools: get_status, get_stats, list_dictionary, list_dictionary_suggestions, list_snippets, clean_text, transcribe_file, search_history, get_last_raw_text, add_dictionary_term, remove_dictionary_term, accept_dictionary_suggestion, dismiss_dictionary_suggestion, add_snippet, remove_snippet. `search_history` and `get_last_raw_text` only appear while the history is on and `--no-history` is not set; `--read-only` drops the six add/remove/accept/dismiss tools.

A quick test: ask the assistant "Clean up this text with Sayglyph: um so the meeting is on tuesday no wednesday". It calls `clean_text`. Without the local model (`used_model: false`) only the rules run and the filler goes ("So the meeting is on tuesday no wednesday"); with the model installed the self-correction is resolved too ("So the meeting is on Wednesday.").

## Privacy note

The server runs locally, but whatever a tool returns goes to the AI provider behind the client, for example history search results or transcripts. Use `--no-history` if the dictation history must stay on the computer. Details: <https://github.com/DamienDrash/sayglyph/blob/main/docs/MCP.md>.
