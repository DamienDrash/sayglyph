# Sayglyph as an MCP server

`sayglyph mcp` is a local [Model Context Protocol](https://modelcontextprotocol.io) server on stdio. An AI assistant you already use (Claude Desktop, Claude Code, Cursor or any MCP client) can then clean up text the way Sayglyph does, transcribe audio files on your Mac, look at your dictation stats and maintain your dictionary and snippets.

## Set-up

```bash
claude mcp add sayglyph -- /Applications/Sayglyph.app/Contents/MacOS/sayglyph-cli mcp
```

Any other client: command `/Applications/Sayglyph.app/Contents/MacOS/sayglyph-cli`, arguments `["mcp"]`, transport stdio. Built from source, the binary is `target/release/sayglyph`.

| Flag | Effect |
|---|---|
| `--read-only` | only reading tools; nothing can be added or removed |
| `--no-history` | `search_history` and `get_last_raw_text` are not offered, even when the history is on |

Protocol versions 2025-11-25, 2025-06-18, 2025-03-26 and 2024-11-05.

## Tools

| Tool | Reads or changes | What it does |
|---|---|---|
| `get_status` | reads | version, installed models and the active settings that matter for dictation |
| `get_stats` | reads | words, wpm, streaks, time saved, top apps – counts only |
| `list_dictionary` | reads | dictionary terms and replacements |
| `list_dictionary_suggestions` | reads | entries the learning dictionary proposes after you corrected a dictated word; none is in effect until accepted |
| `list_snippets` | reads | snippet cues and texts |
| `clean_text` | reads | runs the clean-up pipeline on a text (dictionary, snippets, fillers, local model) in a chosen style |
| `transcribe_file` | reads | transcribes an audio file given by **absolute** path, optionally cleaned up |
| `search_history` | reads | searches the dictation history; only offered if the history is on and `--no-history` is not set |
| `get_last_raw_text` | reads | the last dictation before clean-up (with dictionary spellings) next to the cleaned text; returns text, never pastes; offered like `search_history` |
| `add_dictionary_term` / `remove_dictionary_term` | changes | maintain the dictionary |
| `accept_dictionary_suggestion` / `dismiss_dictionary_suggestion` | changes | add a proposed entry to the dictionary, or dismiss it for good |
| `add_snippet` / `remove_snippet` | changes | maintain snippets |

Every tool carries MCP annotations (`readOnlyHint`, `destructiveHint`, `idempotentHint`, `openWorldHint: false`).

## What the assistant cannot do

| Not offered | Why |
|---|---|
| Start the microphone or listen | Only you start a recording, with your shortcut. An assistant must never be able to listen in. |
| Type or paste into other apps | Insertion stays tied to your key press. |
| Change settings, models or permissions | Configuration belongs to you or your organisation's policy. |
| Delete the history or reset | Destructive actions stay in the app and the command line. |
| Reach the network | Every tool is local; `openWorldHint` is false. |

## Privacy

The server runs on your Mac, but **what a tool returns goes to your assistant's AI provider** as part of the conversation – for example the text of `search_history` or `get_last_raw_text` results or a transcript. Use `--no-history` if your history must stay on the Mac, and `--read-only` if the assistant should not change anything. Organisation policy applies to the server as it does to the app: with `HistoryEnabled = false` there is no history to search.
