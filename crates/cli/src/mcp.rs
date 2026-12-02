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

use sayglyph_core::policy::Policy;
use sayglyph_core::settings::{Category, Settings, Style};
use sayglyph_core::store::Store;
use sayglyph_core::{engine, llm::Llm, models, pipeline, text};

const PROTOCOLS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "Sayglyph is the person's local dictation app on this computer. \
These tools manage its dictionary (correct spellings of names and terms) and snippets \
(spoken cues that expand to stored text), clean up dictated text with the local model, \
transcribe audio files and read usage statistics. Everything runs on this computer. \
You cannot start the microphone or type into other apps.";

pub struct Server {
    store: Option<Store>,
    open_error: Option<String>,
    settings: Settings,
    read_only: bool,
    history_tools: bool,
    llm: Llm,
}

fn tool(name: &str, description: &str, schema: Value, read_only: bool) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": schema,
        "annotations": {
            "readOnlyHint": read_only,
            "destructiveHint": name.starts_with("remove_"),
            "idempotentHint": read_only,
            "openWorldHint": false
        }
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
        let settings = Policy::load()
            .unwrap_or_default()
            .apply(Settings::load().unwrap_or_default())
            .settings;
        let (store, open_error) = match Store::open_default() {
            Ok(s) => (Some(s), None),
            Err(e) => (None, Some(format!("{e:#}"))),
        };
        let history_tools = !no_history && settings.history;
        Self {
            store,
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
                "Sayglyph version, installed models and the active settings that matter for dictation.",
                obj(json!({}), &[]),
                true,
            ),
            tool(
                "get_stats",
                "Dictation statistics: words today, this week and in total, words per minute, streaks, top apps.",
                obj(json!({}), &[]),
                true,
            ),
            tool(
                "list_dictionary",
                "Terms Sayglyph spells exactly, and misrecognised spellings it replaces.",
                obj(json!({}), &[]),
                true,
            ),
            tool(
                "list_dictionary_suggestions",
                "Dictionary entries Sayglyph proposes because the person corrected a dictated word (learning dictionary). Pending only; none is in effect until accepted.",
                obj(json!({}), &[]),
                true,
            ),
            tool(
                "list_snippets",
                "Spoken cues and the text each expands to.",
                obj(json!({}), &[]),
                true,
            ),
            tool(
                "clean_text",
                "Clean up dictated text like Sayglyph does before inserting it: fillers, self-corrections, punctuation, dictionary spellings, snippets.",
                obj(
                    json!({
                        "text": {"type": "string", "minLength": 1, "maxLength": 20000},
                        "style": {"type": "string", "enum": styles, "description": "Default: formal"}
                    }),
                    &["text"],
                ),
                true,
            ),
            tool(
                "transcribe_file",
                "Transcribe an audio file on this computer (wav, m4a, mp3, aiff, caf) with the local speech model.",
                obj(
                    json!({
                        "path": {"type": "string", "description": "Absolute path of the audio file"},
                        "cleanup": {"type": "boolean", "description": "Also clean up the text (default true)"}
                    }),
                    &["path"],
                ),
                true,
            ),
        ];
        if self.history_tools {
            t.push(tool(
                "search_history",
                "Search the person's recent dictations (text as inserted, app, time).",
                obj(
                    json!({
                        "query": {"type": "string", "maxLength": 200},
                        "limit": {"type": "integer", "minimum": 1, "maximum": 50}
                    }),
                    &[],
                ),
                true,
            ));
            t.push(tool(
                "get_last_raw_text",
                "The person's last dictation as recognised, before clean-up (with their dictionary spellings), next to the cleaned text. Returns text only; it never pastes.",
                obj(json!({}), &[]),
                true,
            ));
        }
        if !self.read_only {
            t.extend([
                tool(
                    "add_dictionary_term",
                    "Teach Sayglyph a term. With `heard_as`, that misrecognised spelling is replaced by the term.",
                    obj(json!({
                        "term": {"type": "string", "minLength": 1, "maxLength": 100},
                        "heard_as": {"type": "string", "maxLength": 100}
                    }), &["term"]),
                    false,
                ),
                tool("remove_dictionary_term", "Remove a dictionary entry by id.", obj(json!({"id": {"type": "integer"}}), &["id"]), false),
                tool(
                    "accept_dictionary_suggestion",
                    "Add a proposed entry (by id from list_dictionary_suggestions) to the dictionary.",
                    obj(json!({"id": {"type": "integer"}}), &["id"]),
                    false,
                ),
                tool(
                    "dismiss_dictionary_suggestion",
                    "Dismiss a proposed entry by id; it is not proposed again.",
                    obj(json!({"id": {"type": "integer"}}), &["id"]),
                    false,
                ),
                tool(
                    "add_snippet",
                    "Add or replace a snippet: saying `cue` inserts `text`.",
                    obj(json!({
                        "cue": {"type": "string", "minLength": 2, "maxLength": 80},
                        "text": {"type": "string", "minLength": 1, "maxLength": 10000}
                    }), &["cue", "text"]),
                    false,
                ),
                tool("remove_snippet", "Remove a snippet by id.", obj(json!({"id": {"type": "integer"}}), &["id"]), false),
            ]);
        }
        t
    }

    fn call(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        let allowed = self.tools().iter().any(|t| t["name"] == name);
        if !allowed {
            return Err(format!("unknown tool {name}"));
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
