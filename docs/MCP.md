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

| Tool | Effect | What it does | Returns |
|---|---|---|---|
| `get_status` | reads | version, installed models (ids as in `sayglyph models list`, e.g. `whisper-large-v3-turbo-q5`, `parakeet-tdt-0.6b-v3-int8`) and the settings that shape dictation; call it first | `{version, models, speech_model, language, cleanup, history}` |
| `get_stats` | reads | words, wpm, streaks, time saved, words per day, top apps – counts only | the statistics object |
| `list_dictionary` | reads | dictionary terms and their `heard_as` replacements | `{entries: [{id, term, heard_as, created_at}]}` |
| `list_dictionary_suggestions` | reads | entries the learning dictionary proposes after you corrected a dictated word; none is in effect until accepted | `{suggestions: [{id, term, heard_as, created_at}]}` |
| `list_snippets` | reads | snippet cues and texts | `{snippets: [{id, trigger, expansion, created_at, uses}]}` |
| `clean_text` | reads | runs the clean-up on a text (1–20,000 characters) in a style (`formal` by default); rules only if the local model is off or missing | `{text, used_model, words}` |
| `transcribe_file` | reads | transcribes a wav, m4a, mp3, aiff or caf file given by **absolute** path with the chosen speech model (Whisper, or Parakeet with a Whisper model for languages it does not know), cleaned up unless `cleanup` is false; nothing is stored | `{text, raw, language}` |
| `search_history` | reads | case-insensitive search in text, raw transcript and app name, newest first, `limit` 1–50 (10); only if the history is on and `--no-history` is not set | `{entries: [{id, at, app, mode, text, words}]}` |
| `get_last_raw_text` | reads | the last dictation before clean-up (with dictionary spellings) next to the cleaned text; never pastes; offered like `search_history` | `{entry: null}` or `{entry: {id, at, app, raw, text}}` |
| `add_dictionary_term` | writes, idempotent | adds a term (1–100 characters), optionally with a `heard_as` spelling; the same pair again returns the same id | `{id}` |
| `remove_dictionary_term` | deletes | removes an entry by id | `{removed}` |
| `accept_dictionary_suggestion` | writes | turns a suggestion into a dictionary entry | `{id}` of the entry |
| `dismiss_dictionary_suggestion` | writes, idempotent | rejects a suggestion for good | `{dismissed}` |
| `add_snippet` | writes, replaces | stores a cue (2–80 characters, case-insensitive) and its text (up to 10,000); an existing cue's text is replaced | `{id}` |
| `remove_snippet` | deletes | removes a snippet by id | `{removed}` |

Results come as `structuredContent` and as pretty-printed JSON text; a failed call returns `isError: true` with a short message. Every tool has a `title`, a description that says when to use it and what it returns, a description, limits and examples for each argument, and MCP annotations (`readOnlyHint`, `destructiveHint`, `idempotentHint`, `openWorldHint: false`). `--read-only` offers only the reading tools. The names, arguments and result keys are stable from 1.0 ([STABILITY.md](STABILITY.md)).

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
