//! Contract tests: they fail when a public interface changes, so that a
//! change is a decision (docs/STABILITY.md), not an accident. After an
//! intended change, rewrite the snapshots with `SAYGLYPH_BLESS=1 cargo test`
//! and review the diff.

use std::path::Path;

use sayglyph_core::policy::Policy;
use sayglyph_core::settings::Settings;
use sayglyph_core::store::{DictionaryEntry, HistoryEntry, SnippetEntry, Store};
use serde_json::{Value, json};

fn snapshot(name: &str, actual: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(name);
    if std::env::var_os("SAYGLYPH_BLESS").is_some() {
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!(
            "missing snapshot {}; run with SAYGLYPH_BLESS=1",
            path.display()
        )
    });
    assert_eq!(
        expected.replace("\r\n", "\n"),
        actual,
        "{} changed: a public interface changed (docs/STABILITY.md). If intended, run with SAYGLYPH_BLESS=1",
        path.display()
    );
}

/// The shape of a JSON value: every leaf replaced by its type name, arrays by
/// the shape of their first element.
fn shape(v: &Value) -> Value {
    match v {
        Value::Null => json!("null"),
        Value::Bool(_) => json!("bool"),
        Value::Number(n) if n.is_f64() => json!("float"),
        Value::Number(_) => json!("int"),
        Value::String(_) => json!("string"),
        Value::Array(a) => json!([a.first().map(shape).unwrap_or(json!("…"))]),
        Value::Object(m) => Value::Object(m.iter().map(|(k, v)| (k.clone(), shape(v))).collect()),
    }
}

fn pretty(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap() + "\n"
}

#[test]
fn policy_keys() {
    snapshot("policy-keys.txt", &(Policy::keys().join("\n") + "\n"));
}

/// What each key falls back to when its value cannot be used. A fallback is
/// never made less restrictive in a 1.x release (docs/STABILITY.md).
#[test]
fn policy_fallbacks() {
    let text: String = sayglyph_core::policy::KEYS
        .iter()
        .map(|k| format!("{}: {:?} -> {:?}\n", k.key, k.ty, k.on_invalid))
        .collect();
    snapshot("policy-fallbacks.txt", &text);
}

/// The settings file with every default. The shortcut differs per system
/// (fn on macOS, right Ctrl elsewhere), and so do the speech model and the
/// clean-up level (GPU builds and CPU-only builds); all are shown for macOS.
#[test]
fn settings_defaults() {
    let mut v = serde_json::to_value(Settings::default()).unwrap();
    v["trigger"] = json!({"modifiers": ["fn"], "key": null});
    v["speech_model"] = json!("whisper-large-v3-turbo-q5");
    v["cleanup"] = json!("full");
    snapshot("settings-default.json", &pretty(&v));
}

#[test]
fn database_schema() {
    let store = Store::open_in_memory().unwrap();
    snapshot(
        "schema.sql",
        &(store.schema_sql().unwrap().join(";\n") + ";\n"),
    );
}

/// JSON of history entries, dictionary entries, snippets and statistics, as
/// `--json`, exports and the MCP server return them.
#[test]
fn data_shapes() {
    let store = Store::open_in_memory().unwrap();
    store
        .add_history(&HistoryEntry {
            created_at: chrono::Utc::now(),
            app_bundle: Some("com.apple.mail".into()),
            app_name: Some("Mail".into()),
            language: Some("en".into()),
            ..Default::default()
        })
        .unwrap();
    store.add_dictionary("Sayglyph", Some("Seigliff")).unwrap();
    store
        .upsert_snippet("my address", "Example Street 1")
        .unwrap();
    store.record_usage(3, 1000, "Mail", "email", 900).unwrap();
    store.add_suggestion("Priya", "Pria").unwrap();
    let h: Vec<HistoryEntry> = store.history(None, 1, 0).unwrap();
    let d: Vec<DictionaryEntry> = store.dictionary().unwrap();
    let s: Vec<SnippetEntry> = store.snippets().unwrap();
    let v = json!({
        "history_entry": shape(&serde_json::to_value(&h[0]).unwrap()),
        "dictionary_entry": shape(&serde_json::to_value(&d[0]).unwrap()),
        "snippet": shape(&serde_json::to_value(&s[0]).unwrap()),
        "dictionary_suggestion": shape(&serde_json::to_value(&store.suggestions().unwrap()[0]).unwrap()),
        "stats": shape(&serde_json::to_value(store.stats().unwrap()).unwrap()),
    });
    snapshot("data-shapes.json", &pretty(&v));
}
