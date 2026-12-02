//! The `--json` output of every command that works without models, as a
//! shape (keys and value types). Fails when a key is renamed or removed;
//! rewrite with `SAYGLYPH_BLESS=1 cargo test` after an intended change
//! (docs/STABILITY.md). Runs the real binary in an empty data folder with a
//! test database key, so it touches neither the keychain nor real data.

use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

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

fn run(home: &Path, args: &[&str]) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_sayglyph"))
        .args(args)
        .arg("--json")
        .env("SAYGLYPH_HOME", home)
        .env("SAYGLYPH_DB_KEY", "11".repeat(32))
        .env("SAYGLYPH_POLICY_FILE", home.join("no-policy.json"))
        .env("RUST_LOG", "off")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "sayglyph {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "sayglyph {args:?} --json is not JSON ({e}): {}",
            String::from_utf8_lossy(&out.stdout)
        )
    })
}

#[test]
fn json_output_shapes() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let file = home.join("import.json");
    std::fs::write(&file, r#"[{"cue": "sig", "text": "Best regards"}]"#).unwrap();
    let file = file.to_str().unwrap();
    let mut v = serde_json::Map::new();
    let mut add = |name: &str, args: &[&str]| {
        v.insert(name.to_string(), shape(&run(home, args)));
    };
    add(
        "dict add",
        &["dict", "add", "Sayglyph", "--heard-as", "Seigliff"],
    );
    add("dict list", &["dict", "list"]);
    add("dict export", &["dict", "export"]);
    add("dict remove", &["dict", "remove", "1"]);
    add(
        "snippets add",
        &["snippets", "add", "my address", "Example Street 1"],
    );
    add("snippets import", &["snippets", "import", file]);
    add("snippets list", &["snippets", "list"]);
    add("snippets export", &["snippets", "export"]);
    add("snippets remove", &["snippets", "remove", "1"]);
    add("history list", &["history", "list"]);
    add("history clear", &["history", "clear", "--yes"]);
    add("stats", &["stats"]);
    add("settings", &["settings"]);
    add("policy", &["policy"]);
    add("shortcut", &["shortcut"]);
    add("shortcut --check", &["shortcut", "right-ctrl", "--check"]);
    add("models list", &["models", "list"]);
    add("models verify", &["models", "verify"]);
    add("audit", &["audit"]);
    add("doctor", &["doctor"]);
    let mut text = serde_json::to_string_pretty(&Value::Object(v)).unwrap() + "\n";
    // The shortcut differs per system; its shape does not.
    text = text.replace("\r\n", "\n");
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots/json-output.json");
    if std::env::var_os("SAYGLYPH_BLESS").is_some() {
        std::fs::write(&path, &text).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(
        expected, text,
        "--json output changed: a public interface changed (docs/STABILITY.md). If intended, run with SAYGLYPH_BLESS=1"
    );
}

#[test]
fn style_accepts_both_spellings() {
    let dir = tempfile::tempdir().unwrap();
    for style in ["very-casual", "very_casual"] {
        let v = run(dir.path(), &["clean", "ähm hallo", "--style", style]);
        assert!(v["text"].is_string(), "{v}");
    }
}

/// An organisation policy that is installed but cannot be used: `policy`,
/// `doctor` and commands that act fail (exit status 1) and name the file;
/// the audit log records `policy_invalid` without the file's contents.
#[test]
fn an_unusable_policy_fails_closed() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let policy = home.join("policy.json");
    std::fs::write(&policy, r#"{"HistoryEnabled": "secret-value""#).unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_sayglyph"))
            .args(args)
            .env("SAYGLYPH_HOME", home)
            .env("SAYGLYPH_DB_KEY", "11".repeat(32))
            .env("SAYGLYPH_POLICY_FILE", &policy)
            .env("RUST_LOG", "off")
            .output()
            .unwrap()
    };
    for args in [
        &["policy"][..],
        &["doctor"],
        &["--json", "doctor"],
        &["clean", "um hello"],
        &["models", "download", "silero-vad-v5"],
    ] {
        let out = run(args);
        assert_eq!(out.status.code(), Some(1), "sayglyph {args:?}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.contains(policy.to_str().unwrap()),
            "sayglyph {args:?}: {err}"
        );
    }
    // Showing things still works.
    assert!(run(&["dict"]).status.success());
    let audit = std::fs::read_to_string(home.join("audit.jsonl")).unwrap();
    assert!(audit.contains("\"policy_invalid\""), "{audit}");
    assert!(audit.contains("\"malformed\""), "{audit}");
    assert!(!audit.contains("secret-value"), "{audit}");
    // Nothing was downloaded.
    assert!(!home.join("models").join("ggml-silero-v5.1.2.bin").exists());
}

/// A policy with single values that cannot be used is in force: `policy`
/// and `doctor` succeed and list them with their fallback, commands work,
/// and the audit log records `policy_value_invalid` without the value.
#[test]
fn invalid_policy_values_get_their_fallback() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let policy = home.join("policy.json");
    std::fs::write(
        &policy,
        r#"{"HistoryEnabled": "secret-value", "UpdatesEnabled": 1, "Organization": "ACME"}"#,
    )
    .unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_sayglyph"))
            .args(args)
            .env("SAYGLYPH_HOME", home)
            .env("SAYGLYPH_DB_KEY", "11".repeat(32))
            .env("SAYGLYPH_POLICY_FILE", &policy)
            .env("RUST_LOG", "off")
            .output()
            .unwrap()
    };
    let out = run(&["--json", "policy"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    // Suspended, not set to false (that would delete the history).
    assert_eq!(v["HistoryEnabled"], Value::Null);
    assert_eq!(v["UpdatesEnabled"], false);
    assert_eq!(v["Organization"], "ACME");
    let invalid = v["invalid_values"].as_array().unwrap();
    let keys: Vec<&str> = invalid.iter().map(|i| i["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["HistoryEnabled", "UpdatesEnabled"]);
    assert_eq!(invalid[0]["fallback"], "restrictive");
    assert!(
        invalid[0]["applied"]
            .as_str()
            .unwrap()
            .contains("suspended")
    );
    assert_eq!(invalid[0]["source"], policy.to_str().unwrap());
    let out = run(&["policy"]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("HistoryEnabled in"));
    let out = run(&["--json", "doctor"]);
    assert!(out.status.success());
    let doctor: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(
        doctor
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["check"] == "Organisation policy values" && c["ok"] == false),
        "{doctor}"
    );
    assert!(run(&["clean", "um hello"]).status.success());
    // The history is suspended, not deleted: not shown, not cleared.
    for args in [&["history", "list"][..], &["history", "clear", "--yes"]] {
        let out = run(args);
        assert_eq!(out.status.code(), Some(1), "sayglyph {args:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("suspended"));
    }
    let audit = std::fs::read_to_string(home.join("audit.jsonl")).unwrap();
    assert!(audit.contains("\"policy_value_invalid\""), "{audit}");
    assert!(audit.contains("\"HistoryEnabled\""), "{audit}");
    assert!(!audit.contains("secret-value"), "{audit}");
    assert!(!audit.contains("\"policy_invalid\""), "{audit}");
}
