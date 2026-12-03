//! `sayglyph mcp`: a local Model Context Protocol server over stdio.
//!
//! Lets the person's own AI assistant manage the dictionary and snippets,
//! clean up or transcribe text and read statistics. Deliberately absent:
//! starting the microphone (an assistant must never be able to listen) and
//! inserting text into other apps. History tools return dictated text, which
//! then goes to whatever AI provider the client uses; `--no-history` removes
//! them, and they are off when the history is off.

use std::io::{BufRead, Write};

use serde_json::{Value, json};

use sayglyph_core::settings::{Category, Settings, Style};
use sayglyph_core::store::Store;
use sayglyph_core::{engine, llm::Llm, models, pipeline, text};

const PROTOCOLS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "Sayglyph is the person's local dictation app on this computer. \
These tools manage its dictionary (correct spellings of names and terms, and proposals learnt from corrections) and snippets \
(spoken cues that expand to stored text), clean up dictated text with the local model, \
transcribe audio files and read usage statistics. Everything runs on this computer. \
You cannot start the microphone or type into other apps.";

/// The tools that still work while an organisation policy is installed but
/// cannot be used: they only read counts, the dictionary and snippets.
/// Everything that changes data or processes text is refused (fail closed).
const ALLOWED_WITH_INVALID_POLICY: &[&str] = &[
    "get_status",
    "get_stats",
    "list_dictionary",
    "list_dictionary_suggestions",
    "list_snippets",
];

pub struct Server {
    store: Option<Store>,
    /// An organisation policy that cannot be used (see
    /// [`ALLOWED_WITH_INVALID_POLICY`]).
    policy_error: Option<sayglyph_core::policy::PolicyError>,
    open_error: Option<String>,
    settings: Settings,
    read_only: bool,
    history_tools: bool,
    llm: Llm,
}

/// What a tool does to the person's data, for the MCP annotations.
#[derive(Clone, Copy)]
enum Effect {
    /// Reads only; calling it twice gives the same answer.
    Read,
    /// Adds or changes data; `idempotent`: repeating it changes nothing more.
    Write { idempotent: bool },
    /// Deletes or overwrites data.
    Destroy { idempotent: bool },
}

fn tool(name: &str, title: &str, description: &str, schema: Value, effect: Effect) -> Value {
    let (read_only, destructive, idempotent) = match effect {
        Effect::Read => (true, false, true),
        Effect::Write { idempotent } => (false, false, idempotent),
        Effect::Destroy { idempotent } => (false, true, idempotent),
    };
    json!({
        "name": name,
        "title": title,
        "description": description,
        "inputSchema": schema,
        "annotations": {
            "title": title,
            "readOnlyHint": read_only,
            "destructiveHint": destructive,
            "idempotentHint": idempotent,
            "openWorldHint": false
        }
    })
}

fn id_arg(what: &str, from: &str) -> Value {
    json!({
        "type": "integer",
        "minimum": 1,
        "description": format!("Id of the {what}, as returned by `{from}`."),
        "examples": [3]
    })
}

fn obj(props: Value, required: &[&str]) -> Value {
    json!({"type": "object", "properties": props, "required": required, "additionalProperties": false})
}

fn str_arg<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing string argument `{key}`"))
}

impl Server {
    pub fn new(read_only: bool, no_history: bool) -> Self {
        let (policy, policy_error) = sayglyph_core::policy::load_for_run();
        let settings = policy.apply(Settings::load().unwrap_or_default()).settings;
        let (store, open_error) = match Store::open_default() {
            Ok(s) => (Some(s), None),
            Err(e) => (None, Some(format!("{e:#}"))),
        };
        // The history may be what the unusable policy switches off.
        let history_tools = !no_history && settings.history && policy_error.is_none();
        Self {
            store,
            policy_error,
            open_error,
            settings,
            read_only,
            history_tools,
            llm: Llm::default(),
        }
    }

    #[cfg(test)]
    pub fn with_store(store: Store, read_only: bool) -> Self {
        Self {
            store: Some(store),
            policy_error: None,
            open_error: None,
            settings: Settings {
                cleanup: sayglyph_core::settings::CleanupLevel::Light,
                ..Settings::default()
            },
            read_only,
            history_tools: true,
            llm: Llm::default(),
        }
    }

    fn store(&self) -> Result<&Store, String> {
        self.store.as_ref().ok_or_else(|| {
            format!(
                "Sayglyph store not available: {}",
                self.open_error.clone().unwrap_or_default()
            )
        })
    }

    pub fn tools(&self) -> Vec<Value> {
        let styles = ["formal", "casual", "very_casual", "excited", "verbatim"];
        let mut t = vec![
            tool(
                "get_status",
                "Sayglyph status",
                "Report Sayglyph's version, which speech, voice-activity and language models are installed, and the settings that shape dictation (speech model, recognition language, clean-up level, whether the history is kept). Use it first to check that Sayglyph is set up before `transcribe_file` or `clean_text`. Read-only. Returns {version, models: [{id, kind, installed}], speech_model, language, cleanup, history}.",
                obj(json!({}), &[]),
                Effect::Read,
            ),
            tool(
                "get_stats",
                "Dictation statistics",
                "Return the person's dictation statistics: words today, this week and in total, number of dictations, words per minute, minutes saved against typing, current and longest streak in days, median time from release to text, words per day and the top apps and categories. Counts only, never text. Read-only. Returns {total_words, total_dictations, words_today, words_week, wpm, minutes_saved, current_streak, longest_streak, median_latency_ms, days: [{day, words, dictations}], apps: [{name, words}], categories: [{name, words}]}.",
                obj(json!({}), &[]),
                Effect::Read,
            ),
            tool(
                "list_dictionary",
                "List dictionary",
                "List the person's dictionary: terms Sayglyph always spells exactly (names, products, jargon), each optionally with a `heard_as` misrecognition it replaces. Use it before `add_dictionary_term` to avoid duplicates, or to find the id for `remove_dictionary_term`. Pending proposals are not included (see `list_dictionary_suggestions`). Read-only. Returns {entries: [{id, term, heard_as, created_at}]}, sorted by term.",
                obj(json!({}), &[]),
                Effect::Read,
            ),
            tool(
                "list_dictionary_suggestions",
                "List dictionary suggestions",
                "List dictionary entries Sayglyph proposes because the person corrected a dictated word soon after it was inserted (learning dictionary). They are pending: none is in effect until accepted with `accept_dictionary_suggestion`; `dismiss_dictionary_suggestion` rejects one. Read-only. Returns {suggestions: [{id, term, heard_as, created_at}]}; empty when there is nothing to review.",
                obj(json!({}), &[]),
                Effect::Read,
            ),
            tool(
                "list_snippets",
                "List snippets",
                "List the person's snippets: spoken cues (`trigger`) that Sayglyph replaces with stored text (`expansion`) when they are dictated, e.g. \"my address\". Use it to find a snippet's id for `remove_snippet` or to check a cue before `add_snippet`. Read-only. Returns {snippets: [{id, trigger, expansion, created_at, uses}]}.",
                obj(json!({}), &[]),
                Effect::Read,
            ),
            tool(
                "clean_text",
                "Clean up text",
                "Clean up text the way Sayglyph cleans a dictation before inserting it: removes fillers (\"um\", \"äh\"), keeps only the last version of a self-correction, adds punctuation, applies the dictionary and expands snippets, in the chosen style. Uses the local language model if the clean-up level is full and the model is installed, otherwise rules only (`used_model` is false then). Runs entirely on this computer; stores nothing and inserts nothing. Returns {text, used_model, words}. Errors if the text is empty or longer than 20,000 characters.",
                obj(
                    json!({
                        "text": {
                            "type": "string",
                            "minLength": 1,
                            "maxLength": 20000,
                            "description": "Raw, spoken-style text to clean up.",
                            "examples": ["um so the deploy is moving to friday uh I'll update the release notes"]
                        },
                        "style": {
                            "type": "string",
                            "enum": styles,
                            "default": "formal",
                            "description": "Tone of the result: formal (complete sentences), casual, very_casual (chat, no final full stop), excited, or verbatim (punctuation and fillers only, no rewording). Default: formal."
                        }
                    }),
                    &["text"],
                ),
                Effect::Read,
            ),
            tool(
                "transcribe_file",
                "Transcribe an audio file",
                "Transcribe an audio file on this computer with Sayglyph's local speech model (Whisper or Parakeet), optionally followed by the same clean-up as `clean_text`. Formats: wav, m4a, mp3, aiff, caf. Nothing is uploaded and nothing is stored in the history. Needs the speech model to be installed (see `get_status`); long files take a while. Read-only. Returns {text, raw, language}: the final text, the transcript before clean-up, and the detected language code.",
                obj(
                    json!({
                        "path": {
                            "type": "string",
                            "minLength": 1,
                            "description": "Absolute path of the audio file on this computer; relative paths are refused.",
                            "examples": ["/Users/alex/Recordings/meeting.m4a"]
                        },
                        "cleanup": {
                            "type": "boolean",
                            "default": true,
                            "description": "true (default): clean up the transcript; false: return it as recognised."
                        }
                    }),
                    &["path"],
                ),
                Effect::Read,
            ),
        ];
        if self.history_tools {
            t.push(tool(
                "search_history",
                "Search dictation history",
                "Search the person's own recent dictations, newest first. Matches the query as a case-insensitive substring of the inserted text, the raw transcript and the app name; without a query returns the latest dictations. Only offered when the person keeps a history and the server was not started with --no-history. The returned text goes to your AI provider. Read-only. Returns {entries: [{id, at, app, mode, text, words}]} where `mode` is \"dictate\" or \"command\".",
                obj(
                    json!({
                        "query": {
                            "type": "string",
                            "maxLength": 200,
                            "description": "Text to look for. Omit for the latest dictations.",
                            "examples": ["invoice"]
                        },
                        "limit": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 50,
                            "default": 10,
                            "description": "Most entries to return (1–50, default 10)."
                        }
                    }),
                    &[],
                ),
                Effect::Read,
            ));
            t.push(tool(
                "get_last_raw_text",
                "Last dictation before clean-up",
                "Return the person's last dictation as it was recognised, before clean-up (with their dictionary spellings applied), next to the cleaned text that was inserted. Use it when the clean-up changed too much and the person wants their own words back. Command-mode answers are skipped. Returns text only; it never pastes. Read-only. Returns {entry: null} when there is no dictation, else {entry: {id, at, app, raw, text}}.",
                obj(json!({}), &[]),
                Effect::Read,
            ));
        }
        if !self.read_only {
            t.extend([
                tool(
                    "add_dictionary_term",
                    "Add dictionary term",
                    "Teach Sayglyph to spell a term exactly in future dictations (a name, product or jargon). With `heard_as`, that misrecognised spelling is replaced by the term. Writes to the person's encrypted dictionary; adding the same pair again changes nothing and returns the existing id. Returns {id}. Errors if `term` is empty or longer than 100 characters.",
                    obj(
                        json!({
                            "term": {
                                "type": "string",
                                "minLength": 1,
                                "maxLength": 100,
                                "description": "The correct spelling.",
                                "examples": ["Kubernetes"]
                            },
                            "heard_as": {
                                "type": "string",
                                "maxLength": 100,
                                "description": "Optional: how recognition writes it wrongly; replaced by `term` (whole words, case-insensitive).",
                                "examples": ["cooper netties"]
                            }
                        }),
                        &["term"],
                    ),
                    Effect::Write { idempotent: true },
                ),
                tool(
                    "remove_dictionary_term",
                    "Remove dictionary term",
                    "Delete one entry from the person's dictionary by id (see `list_dictionary`). Cannot be undone. Returns {removed}: false if there was no entry with that id.",
                    obj(json!({"id": id_arg("dictionary entry", "list_dictionary")}), &["id"]),
                    Effect::Destroy { idempotent: true },
                ),
                tool(
                    "accept_dictionary_suggestion",
                    "Accept dictionary suggestion",
                    "Accept a pending suggestion from `list_dictionary_suggestions`: it becomes a dictionary entry (term with its heard_as spelling) and leaves the list. Ask the person first; this changes how their future dictations are written. Returns {id} of the new dictionary entry. Errors if there is no pending suggestion with that id.",
                    obj(
                        json!({"id": id_arg("suggestion", "list_dictionary_suggestions")}),
                        &["id"],
                    ),
                    Effect::Write { idempotent: false },
                ),
                tool(
                    "dismiss_dictionary_suggestion",
                    "Dismiss dictionary suggestion",
                    "Reject a pending suggestion from `list_dictionary_suggestions`: it leaves the list and the same pair is not proposed again. Nothing is added to the dictionary. Returns {dismissed}: false if there was no pending suggestion with that id.",
                    obj(
                        json!({"id": id_arg("suggestion", "list_dictionary_suggestions")}),
                        &["id"],
                    ),
                    Effect::Write { idempotent: true },
                ),
                tool(
                    "add_snippet",
                    "Add or replace snippet",
                    "Store a snippet: when the person dictates `cue`, Sayglyph inserts `text` instead. Cues are matched case-insensitively; adding a cue that exists replaces its text (the old text is lost). Writes to the person's encrypted store. Returns {id}. Errors if the cue is not 2–80 characters or the text is empty or longer than 10,000 characters.",
                    obj(
                        json!({
                            "cue": {
                                "type": "string",
                                "minLength": 2,
                                "maxLength": 80,
                                "description": "The spoken phrase that triggers the snippet.",
                                "examples": ["my address"]
                            },
                            "text": {
                                "type": "string",
                                "minLength": 1,
                                "maxLength": 10000,
                                "description": "The text inserted for the cue; may contain line breaks.",
                                "examples": ["Example Street 1\n12345 Berlin"]
                            }
                        }),
                        &["cue", "text"],
                    ),
                    Effect::Destroy { idempotent: true },
                ),
                tool(
                    "remove_snippet",
                    "Remove snippet",
                    "Delete one snippet by id (see `list_snippets`). Cannot be undone. Returns {removed}: false if there was no snippet with that id.",
                    obj(json!({"id": id_arg("snippet", "list_snippets")}), &["id"]),
                    Effect::Destroy { idempotent: true },
                ),
            ]);
        }
        t
    }

    fn call(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        let allowed = self.tools().iter().any(|t| t["name"] == name);
        if !allowed {
            return Err(format!("unknown tool {name}"));
        }
        if let Some(pe) = &self.policy_error
            && !ALLOWED_WITH_INVALID_POLICY.contains(&name)
        {
            return Err(format!("{name} is refused: {pe}"));
        }
        let e = |e: anyhow::Error| format!("{e:#}");
        match name {
            "get_status" => Ok(json!({
                "version": sayglyph_core::VERSION,
                "models": models::MODELS.iter().map(|m| json!({"id": m.id, "kind": m.kind, "installed": models::installed(m)})).collect::<Vec<_>>(),
                "speech_model": self.settings.speech_model,
                "language": self.settings.language,
                "cleanup": self.settings.cleanup,
                "history": self.settings.history,
            })),
            "get_stats" => Ok(serde_json::to_value(self.store()?.stats().map_err(e)?).unwrap()),
            "list_dictionary" => Ok(json!({"entries": self.store()?.dictionary().map_err(e)?})),
            "list_dictionary_suggestions" => {
                Ok(json!({"suggestions": self.store()?.suggestions().map_err(e)?}))
            }
            "accept_dictionary_suggestion" => {
                let id = args
                    .get("id")
                    .and_then(Value::as_i64)
                    .ok_or("missing integer `id`")?;
                match self.store()?.accept_suggestion(id).map_err(e)? {
                    Some(entry) => Ok(json!({"id": entry})),
                    None => Err(format!("no pending suggestion {id}")),
                }
            }
            "dismiss_dictionary_suggestion" => {
                let id = args
                    .get("id")
                    .and_then(Value::as_i64)
                    .ok_or("missing integer `id`")?;
                Ok(json!({"dismissed": self.store()?.dismiss_suggestion(id).map_err(e)?}))
            }
            "list_snippets" => Ok(json!({"snippets": self.store()?.snippets().map_err(e)?})),
            "search_history" => {
                let q = args.get("query").and_then(Value::as_str);
                let limit = args
                    .get("limit")
                    .and_then(Value::as_u64)
                    .unwrap_or(10)
                    .clamp(1, 50) as u32;
                let rows = self.store()?.history(q, limit, 0).map_err(e)?;
                Ok(json!({"entries": rows.iter().map(|h| json!({
                    "id": h.id, "at": h.created_at, "app": h.app_name, "mode": h.mode, "text": h.final_text, "words": h.words
                })).collect::<Vec<_>>()}))
            }
            "get_last_raw_text" => {
                let store = self.store()?;
                let Some(h) = store.last_dictation().map_err(e)? else {
                    return Ok(json!({"entry": null}));
                };
                let dict = store.dictionary().map_err(e)?;
                Ok(json!({"entry": {
                    "id": h.id, "at": h.created_at, "app": h.app_name,
                    "raw": pipeline::raw_with_dictionary(&h.raw_text, &dict),
                    "text": h.final_text,
                }}))
            }
            "clean_text" => {
                let text = str_arg(args, "text")?;
                let style: Style = match args.get("style") {
                    Some(v) => serde_json::from_value(v.clone())
                        .map_err(|_| "unknown style".to_string())?,
                    None => Style::Formal,
                };
                let store = self.store()?;
                let (dict, snippets) =
                    (store.dictionary().map_err(e)?, store.snippets().map_err(e)?);
                let provider = self.settings.llm.clone();
                let llm = &mut self.llm;
                let out = pipeline::clean(
                    &pipeline::Input {
                        raw: text,
                        level: self.settings.cleanup,
                        style,
                        category: Category::Other,
                        language: None,
                        app_name: None,
                        dictionary: &dict,
                        snippets: &snippets,
                        context_terms: &[],
                    },
                    &mut |m| llm.complete(&provider, m, 4096),
                );
                Ok(
                    json!({"text": out.text, "used_model": out.used_llm, "words": text::word_count(&out.text)}),
                )
            }
            "transcribe_file" => {
                let path = std::path::Path::new(str_arg(args, "path")?);
                if !path.is_absolute() {
                    return Err("path must be absolute".into());
                }
                let cleanup = args.get("cleanup").and_then(Value::as_bool).unwrap_or(true);
                let (text, raw, lang) =
                    engine::transcribe_file(path, &self.settings, cleanup, self.store.as_ref())
                        .map_err(e)?;
                Ok(json!({"text": text, "raw": raw, "language": lang}))
            }
            "add_dictionary_term" => {
                let id = self
                    .store()?
                    .add_dictionary(
                        str_arg(args, "term")?,
                        args.get("heard_as").and_then(Value::as_str),
                    )
                    .map_err(e)?;
                Ok(json!({"id": id}))
            }
            "remove_dictionary_term" => {
                let id = args
                    .get("id")
                    .and_then(Value::as_i64)
                    .ok_or("missing integer `id`")?;
                Ok(json!({"removed": self.store()?.delete_dictionary(id).map_err(e)?}))
            }
            "add_snippet" => {
                let id = self
                    .store()?
                    .upsert_snippet(str_arg(args, "cue")?, str_arg(args, "text")?)
                    .map_err(e)?;
                Ok(json!({"id": id}))
            }
            "remove_snippet" => {
                let id = args
                    .get("id")
                    .and_then(Value::as_i64)
                    .ok_or("missing integer `id`")?;
                Ok(json!({"removed": self.store()?.delete_snippet(id).map_err(e)?}))
            }
            _ => Err(format!("unknown tool {name}")),
        }
    }

    /// Handles one JSON-RPC message; `None` for notifications.
    pub fn handle(&mut self, msg: &Value) -> Option<Value> {
        let id = msg.get("id").cloned()?;
        let method = msg
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let params = msg.get("params").cloned().unwrap_or(json!({}));
        let result: Result<Value, Value> = match method {
            "initialize" => {
                let asked = params
                    .get("protocolVersion")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let version = PROTOCOLS
                    .iter()
                    .find(|p| **p == asked)
                    .copied()
                    .unwrap_or(PROTOCOLS[0]);
                Ok(json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {"listChanged": false}},
                    "serverInfo": {"name": "sayglyph", "title": "Sayglyph", "version": sayglyph_core::VERSION},
                    "instructions": INSTRUCTIONS
                }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": self.tools()})),
            "tools/call" => {
                let name = params
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                if !args.is_object() {
                    Err(json!({"code": -32602, "message": "arguments must be an object"}))
                } else {
                    Ok(match self.call(&name, &args) {
                        Ok(v) => json!({
                            "content": [{"type": "text", "text": serde_json::to_string_pretty(&v).unwrap()}],
                            "structuredContent": v,
                            "isError": false
                        }),
                        Err(m) => {
                            json!({"content": [{"type": "text", "text": m}], "isError": true})
                        }
                    })
                }
            }
            _ => Err(
                json!({"code": -32601, "message": format!("method not found: {}", method.chars().take(80).collect::<String>())}),
            ),
        };
        Some(match result {
            Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
            Err(err) => json!({"jsonrpc": "2.0", "id": id, "error": err}),
        })
    }
}

pub fn serve(read_only: bool, no_history: bool) -> anyhow::Result<()> {
    let mut server = Server::new(read_only, no_history);
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => server.handle(&msg),
            Err(_) => Some(
                json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "parse error"}}),
            ),
        };
        if let Some(r) = reply {
            writeln!(out, "{r}")?;
            out.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rpc(s: &mut Server, id: i64, method: &str, params: Value) -> Value {
        s.handle(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .unwrap()
    }

    #[test]
    fn handshake_and_tools() {
        let mut s = Server::with_store(Store::open_in_memory().unwrap(), false);
        let init = rpc(
            &mut s,
            1,
            "initialize",
            json!({"protocolVersion": "2025-06-18"}),
        );
        assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
        assert!(
            s.handle(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
                .is_none()
        );
        let names: Vec<String> = rpc(&mut s, 2, "tools/list", json!({}))["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect();
        assert!(names.contains(&"add_snippet".to_string()));
        assert!(
            !names
                .iter()
                .any(|n| n.contains("record") || n.contains("dictate")),
            "no microphone tools"
        );
        assert_eq!(rpc(&mut s, 3, "nope", json!({}))["error"]["code"], -32601);
    }

    #[test]
    fn last_raw_text_skips_commands_and_never_pastes() {
        let store = Store::open_in_memory().unwrap();
        store.add_dictionary("Sayglyph", Some("Seigliff")).unwrap();
        let entry = |mode: &str, raw: &str, text: &str| sayglyph_core::store::HistoryEntry {
            created_at: chrono::Utc::now(),
            mode: mode.into(),
            category: "other".into(),
            style: "formal".into(),
            raw_text: raw.into(),
            final_text: text.into(),
            ..Default::default()
        };
        let mut s = Server::with_store(store, true);
        let empty = rpc(
            &mut s,
            1,
            "tools/call",
            json!({"name": "get_last_raw_text", "arguments": {}}),
        );
        assert!(
            empty["result"]["structuredContent"]["entry"].is_null(),
            "{empty}"
        );
        s.store
            .as_ref()
            .unwrap()
            .add_history(&entry(
                "dictate",
                "ähm Seigliff ist fertig",
                "Sayglyph ist fertig.",
            ))
            .unwrap();
        s.store
            .as_ref()
            .unwrap()
            .add_history(&entry("command", "make it shorter", "Fertig."))
            .unwrap();
        let r = rpc(
            &mut s,
            2,
            "tools/call",
            json!({"name": "get_last_raw_text", "arguments": {}}),
        );
        let e = &r["result"]["structuredContent"]["entry"];
        assert_eq!(e["raw"], "ähm Sayglyph ist fertig", "{r}");
        assert_eq!(e["text"], "Sayglyph ist fertig.");
    }

    #[test]
    fn an_unusable_policy_refuses_writes_and_text() {
        let mut s = Server::with_store(Store::open_in_memory().unwrap(), false);
        s.policy_error = Some(sayglyph_core::policy::PolicyError {
            source: "/etc/sayglyph/policy.json".into(),
            kind: sayglyph_core::policy::PolicyErrorKind::Untrusted,
            reason: "must belong to root".into(),
        });
        for (name, args) in [
            ("add_dictionary_term", json!({"term": "Sayglyph"})),
            ("add_snippet", json!({"cue": "my address", "text": "x"})),
            ("remove_snippet", json!({"id": 1})),
            ("clean_text", json!({"text": "um hello"})),
            ("transcribe_file", json!({"path": "/tmp/x.wav"})),
            ("search_history", json!({})),
        ] {
            let r = rpc(
                &mut s,
                1,
                "tools/call",
                json!({"name": name, "arguments": args}),
            );
            assert_eq!(r["result"]["isError"], true, "{name}: {r}");
            let text = r["result"]["content"][0]["text"].as_str().unwrap();
            assert!(text.contains("/etc/sayglyph/policy.json"), "{name}: {text}");
        }
        for name in ALLOWED_WITH_INVALID_POLICY {
            let r = rpc(
                &mut s,
                2,
                "tools/call",
                json!({"name": name, "arguments": {}}),
            );
            assert_ne!(r["result"]["isError"], true, "{name}: {r}");
        }
        assert!(
            s.store.as_ref().unwrap().dictionary().unwrap().is_empty(),
            "nothing was written"
        );
    }

    #[test]
    fn dictionary_suggestions() {
        let store = Store::open_in_memory().unwrap();
        let id = store
            .add_suggestion("Sayglyph", "Seigliff")
            .unwrap()
            .unwrap();
        let other = store
            .add_suggestion("Kubernetes", "cooper nettis")
            .unwrap()
            .unwrap();
        let mut s = Server::with_store(store, false);
        let r = rpc(
            &mut s,
            1,
            "tools/call",
            json!({"name": "list_dictionary_suggestions", "arguments": {}}),
        );
        let text = r["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("Seigliff") && text.contains("Kubernetes"));
        let r = rpc(
            &mut s,
            2,
            "tools/call",
            json!({"name": "accept_dictionary_suggestion", "arguments": {"id": id}}),
        );
        assert_ne!(r["result"]["isError"], true, "{r}");
        let r = rpc(
            &mut s,
            3,
            "tools/call",
            json!({"name": "accept_dictionary_suggestion", "arguments": {"id": id}}),
        );
        assert_eq!(r["result"]["isError"], true);
        let r = rpc(
            &mut s,
            4,
            "tools/call",
            json!({"name": "dismiss_dictionary_suggestion", "arguments": {"id": other}}),
        );
        assert!(
            r["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("true")
        );
        let r = rpc(
            &mut s,
            5,
            "tools/call",
            json!({"name": "list_dictionary", "arguments": {}}),
        );
        let text = r["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("Seigliff") && !text.contains("Kubernetes"));
        // Read-only: only the list.
        let ro = Server::with_store(Store::open_in_memory().unwrap(), true);
        let names: Vec<String> = ro
            .tools()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect();
        assert!(names.contains(&"list_dictionary_suggestions".to_string()));
        assert!(!names.iter().any(|n| n.ends_with("_suggestion")));
    }

    #[test]
    fn read_only_hides_writes() {
        let mut s = Server::with_store(Store::open_in_memory().unwrap(), true);
        let r = rpc(
            &mut s,
            1,
            "tools/call",
            json!({"name": "add_snippet", "arguments": {"cue": "ab", "text": "x"}}),
        );
        assert_eq!(r["result"]["isError"], true);
    }

    #[test]
    fn dictionary_snippets_and_cleanup() {
        let mut s = Server::with_store(Store::open_in_memory().unwrap(), false);
        let r = rpc(
            &mut s,
            1,
            "tools/call",
            json!({"name": "add_dictionary_term", "arguments": {"term": "Sayglyph", "heard_as": "Seigliff"}}),
        );
        assert_eq!(r["result"]["isError"], false);
        rpc(
            &mut s,
            2,
            "tools/call",
            json!({"name": "add_snippet", "arguments": {"cue": "mein Gruß", "text": "Beste Grüße"}}),
        );
        let r = rpc(
            &mut s,
            3,
            "tools/call",
            json!({"name": "clean_text", "arguments": {"text": "ähm Seigliff ist fertig"}}),
        );
        assert_eq!(
            r["result"]["structuredContent"]["text"],
            "Sayglyph ist fertig"
        );
        let r = rpc(
            &mut s,
            4,
            "tools/call",
            json!({"name": "list_snippets", "arguments": {}}),
        );
        assert_eq!(
            r["result"]["structuredContent"]["snippets"][0]["expansion"],
            "Beste Grüße"
        );
        let r = rpc(
            &mut s,
            5,
            "tools/call",
            json!({"name": "transcribe_file", "arguments": {"path": "relative.wav"}}),
        );
        assert_eq!(r["result"]["isError"], true);
    }

    /// Tool names, descriptions, argument schemas and hints, and the
    /// handshake (without the version).
    #[test]
    fn tools_contract() {
        let mut s = Server::with_store(Store::open_in_memory().unwrap(), false);
        let mut init = rpc(&mut s, 1, "initialize", json!({}))["result"].clone();
        init["serverInfo"]["version"] = json!("<version>");
        let tools = rpc(&mut s, 2, "tools/list", json!({}))["result"].clone();
        let v = json!({"initialize": init, "tools/list": tools});
        crate::snapshot(
            "mcp.json",
            &(serde_json::to_string_pretty(&v).unwrap() + "\n"),
        );
        // --read-only offers no writing tool; --no-history no history tool.
        let names = |s: &Server| -> Vec<String> {
            s.tools()
                .iter()
                .map(|t| t["name"].as_str().unwrap().to_string())
                .collect()
        };
        let ro = Server::with_store(Store::open_in_memory().unwrap(), true);
        assert!(
            ro.tools()
                .iter()
                .all(|t| t["annotations"]["readOnlyHint"] == true),
            "{:?}",
            names(&ro)
        );
        let mut nh = Server::with_store(Store::open_in_memory().unwrap(), false);
        nh.history_tools = false;
        assert!(
            !names(&nh)
                .iter()
                .any(|n| n.contains("history") || n.contains("raw"))
        );
    }
}
