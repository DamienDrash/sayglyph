//! The commands and their plain-text output, run as the real binary in an
//! empty data folder with a test database key: no keychain, no real data, no
//! network (model downloads go to a closed port on 127.0.0.1), no microphone.
//! `reset --yes` is not run: it deletes the key from the system credential
//! store.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use sayglyph_core::store::{HistoryEntry, Store};

const KEY: [u8; 32] = [0x11; 32];

struct Home {
    dir: tempfile::TempDir,
    policy: PathBuf,
}

impl Home {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let policy = dir.path().join("no-policy.json");
        Self { dir, policy }
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn with_policy(json: &str) -> Self {
        let mut h = Self::new();
        h.policy = h.path().join("policy.json");
        std::fs::write(&h.policy, json).unwrap();
        h
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_sayglyph"));
        c.args(args)
            .env("SAYGLYPH_HOME", self.path())
            .env("SAYGLYPH_DB_KEY", hex(&KEY))
            .env("SAYGLYPH_POLICY_FILE", &self.policy)
            .env("SAYGLYPH_MODEL_URL_BASE", "http://127.0.0.1:9")
            .env("NO_PROXY", "127.0.0.1")
            .env("RUST_LOG", "off");
        c
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    /// Succeeds; returns stdout.
    fn ok(&self, args: &[&str]) -> String {
        let out = self.run(args);
        assert!(
            out.status.success(),
            "sayglyph {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }

    /// Fails with exit status 1; returns stderr.
    fn fails(&self, args: &[&str]) -> String {
        let out = self.run(args);
        assert_eq!(out.status.code(), Some(1), "sayglyph {args:?} should fail");
        String::from_utf8(out.stderr).unwrap()
    }

    fn store(&self) -> Store {
        Store::open(&self.path().join("sayglyph.db"), &KEY).unwrap()
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[test]
fn dictionary_in_plain_text() {
    let h = Home::new();
    assert_eq!(
        h.ok(&["dict", "add", "Sayglyph", "--heard-as", "Seigliff"]),
        "#1\n"
    );
    assert_eq!(h.ok(&["dict", "add", "Kubernetes"]), "#2\n");
    let list = h.ok(&["dict"]);
    assert!(list.contains("#1    Sayglyph  ← Seigliff"), "{list}");
    assert!(list.contains("#2    Kubernetes\n"), "{list}");

    // A text file: one term per line, comments and blank lines skipped.
    let txt = h.path().join("terms.txt");
    std::fs::write(&txt, "# names\nAda Lovelace\n\n  Grace Hopper  \n").unwrap();
    assert_eq!(
        h.ok(&["dict", "import", txt.to_str().unwrap()]),
        "Imported 2 entries.\n"
    );
    // What `dict export` writes reads back.
    let export = h.path().join("dict.json");
    std::fs::write(&export, h.ok(&["dict", "export"])).unwrap();
    let other = Home::new();
    let out = other.ok(&["--json", "dict", "import", export.to_str().unwrap()]);
    assert!(out.contains("\"imported\": 4"), "{out}");
    let terms = other.store().dictionary().unwrap();
    assert!(
        terms
            .iter()
            .any(|d| d.heard_as.as_deref() == Some("Seigliff"))
    );

    assert_eq!(h.ok(&["dict", "remove", "1"]), "");
    let err = h.fails(&["dict", "remove", "1"]);
    assert!(err.contains("no dictionary entry 1"), "{err}");
    let err = h.fails(&["dict", "import", "/no/such/file"]);
    assert!(err.contains("/no/such/file"), "{err}");
}

#[test]
fn snippets_in_plain_text() {
    let h = Home::new();
    assert_eq!(
        h.ok(&["snippets", "add", "sig", "Best regards\nAda"]),
        "#1\n"
    );
    let list = h.ok(&["snippets", "list"]);
    assert!(
        list.contains("sig") && list.contains("Best regards ⏎ Ada"),
        "{list}"
    );
    // `snippets export` (trigger/expansion) reads back; incomplete entries are skipped.
    let file = h.path().join("snippets.json");
    std::fs::write(&file, h.ok(&["snippets", "export"])).unwrap();
    let other = Home::new();
    assert_eq!(
        other.ok(&["snippets", "import", file.to_str().unwrap()]),
        "Imported 1 snippets.\n"
    );
    std::fs::write(
        &file,
        r#"[{"cue": "addr", "text": "Example Street 1"}, {"cue": "x"}]"#,
    )
    .unwrap();
    assert_eq!(
        other.ok(&["snippets", "import", file.to_str().unwrap()]),
        "Imported 1 snippets.\n"
    );
    assert_eq!(other.store().snippets().unwrap().len(), 2);
    std::fs::write(&file, "not json").unwrap();
    other.fails(&["snippets", "import", file.to_str().unwrap()]);
    other.fails(&["snippets", "import", "/no/such/file"]);

    assert!(
        h.ok(&["--json", "snippets", "remove", "1"])
            .contains("\"removed\": true")
    );
    let err = h.fails(&["snippets", "remove", "1"]);
    assert!(err.contains("no snippet 1"), "{err}");
}

fn entry(mode: &str, raw: &str, text: &str) -> HistoryEntry {
    HistoryEntry {
        created_at: chrono::Utc::now(),
        mode: mode.into(),
        app_name: Some("Notes".into()),
        category: "other".into(),
        style: "formal".into(),
        raw_text: raw.into(),
        final_text: text.into(),
        words: 2,
        inserted: true,
        ..Default::default()
    }
}

#[test]
fn history_stats_and_raw_transcripts() {
    let h = Home::new();
    let err = h.fails(&["history", "raw"]);
    assert!(err.contains("no dictation in the history"), "{err}");
    {
        let s = h.store();
        s.add_dictionary("Sayglyph", Some("say glyph")).unwrap();
        s.add_history(&entry("dictate", "hello say glyph", "Hello Sayglyph."))
            .unwrap();
        s.add_history(&entry("command", "make it shorter", "Shorter.\nText"))
            .unwrap();
        s.record_usage(2, 1500, "Notes", "other", 300).unwrap();
    }
    let list = h.ok(&["history"]);
    assert!(
        list.contains("Notes") && list.contains("Hello Sayglyph."),
        "{list}"
    );
    assert!(list.contains("Shorter. ⏎ Text"), "{list}");
    let found = h.ok(&["history", "list", "--search", "Shorter", "--limit", "5"]);
    assert!(!found.contains("Hello"), "{found}");
    let export = h.ok(&["history", "export"]);
    assert_eq!(
        serde_json::from_str::<Vec<serde_json::Value>>(&export)
            .unwrap()
            .len(),
        2
    );

    // The last dictation (not the command), with the dictionary's spelling.
    assert_eq!(h.ok(&["history", "raw"]), "hello Sayglyph\n");
    let raw = h.ok(&["--json", "history", "raw", "2"]);
    assert!(raw.contains("make it shorter"), "{raw}");
    let err = h.fails(&["history", "raw", "99"]);
    assert!(err.contains("no dictation"), "{err}");

    let stats = h.ok(&["stats"]);
    assert!(stats.contains("Words today      2"), "{stats}");
    assert!(stats.contains("Median latency   300 ms"), "{stats}");
    assert!(stats.contains("Notes"), "{stats}");

    assert_eq!(h.ok(&["history", "delete", "2"]), "");
    let err = h.fails(&["history", "delete", "2"]);
    assert!(err.contains("no history entry 2"), "{err}");
    let err = h.fails(&["history", "clear"]);
    assert!(err.contains("--yes"), "{err}");
    assert_eq!(h.ok(&["history", "clear", "--yes"]), "Deleted 1 entries.\n");
    let audit = h.ok(&["audit", "--tail", "5"]);
    assert!(audit.contains("history_cleared"), "{audit}");
}

#[test]
fn clean_reads_arguments_and_stdin() {
    let h = Home::new();
    h.store()
        .upsert_snippet("my signature", "Best regards")
        .unwrap();
    let out = h.ok(&["clean", "um so hello there"]);
    assert!(!out.trim().is_empty());
    let mut child = h
        .command(&["clean", "-", "--style", "verbatim"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"my signature")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("Best regards"));
}

#[test]
fn shortcuts_are_checked_and_saved() {
    let h = Home::new();
    let show = h.ok(&["shortcut"]);
    assert!(
        show.contains("current:") && show.contains("ready-made:"),
        "{show}"
    );
    // The name differs per system (⌃ on macOS).
    let check = h.ok(&["shortcut", "right-ctrl", "--check"]);
    assert!(check.ends_with(": can be used\n"), "{check}");
    assert!(
        !h.path().join("settings.json").exists(),
        "--check saves nothing"
    );
    let set = h.ok(&["shortcut", "right-ctrl"]);
    assert!(set.starts_with("Shortcut set to"), "{set}");
    let saved = std::fs::read_to_string(h.path().join("settings.json")).unwrap();
    let saved: serde_json::Value = serde_json::from_str(&saved).unwrap();
    assert!(
        saved["trigger"].is_object() || saved["trigger"].is_string(),
        "{saved}"
    );
    let json = h.ok(&["--json", "shortcut", "right-ctrl"]);
    assert!(json.contains("\"saved\": true"), "{json}");
    h.fails(&["shortcut", "no-such-key"]);
    let settings = h.ok(&["settings"]);
    assert!(settings.starts_with("# "), "{settings}");
}

#[test]
fn models_without_network() {
    let h = Home::new();
    let list = h.ok(&["models"]);
    assert!(list.contains("whisper-large-v3-turbo-q5"), "{list}");
    assert_eq!(h.ok(&["models", "verify"]), "");
    assert_eq!(
        h.ok(&["models", "remove", "whisper-base"]),
        "Removed whisper-base.\n"
    );
    let err = h.fails(&["models", "remove", "no-such-model"]);
    assert!(err.contains("unknown model"), "{err}");
    let err = h.fails(&["models", "download", "no-such-model"]);
    assert!(err.contains("unknown model"), "{err}");
    // The test server address is a closed port: the download fails, nothing is left.
    let err = h.fails(&["models", "download", "silero-vad-v5"]);
    assert!(err.contains("ggml-silero-v5.1.2.bin"), "{err}");
    // It says what to try from a network that cannot reach Hugging Face.
    assert!(err.contains("--source modelscope"), "{err}");
    assert!(!h.path().join("models/ggml-silero-v5.1.2.bin").exists());
    assert!(!h.path().join("models/ggml-silero-v5.1.2.bin.part").exists());
    let err = h.fails(&[
        "models",
        "download",
        "--source",
        "modelscope",
        "silero-vad-v5",
    ]);
    assert!(
        err.contains("modelscope.cn") && err.contains("--source huggingface"),
        "{err}"
    );
    // Refused before any request: no copy, plain http, an unknown name.
    let err = h.fails(&[
        "models",
        "download",
        "--source",
        "modelscope",
        "parakeet-tdt-0.6b-v3-int8",
    ]);
    assert!(err.contains("has no copy on modelscope.cn"), "{err}");
    let err = h.fails(&[
        "models",
        "download",
        "--source",
        "http://mirror.example.com",
        "silero-vad-v5",
    ]);
    assert!(err.contains("https://"), "{err}");
    let err = h.fails(&["models", "download", "--source", "baidu", "silero-vad-v5"]);
    assert!(err.contains("unknown source"), "{err}");
    let err = h.fails(&["models", "download", "--source", "custom", "silero-vad-v5"]);
    assert!(err.contains("address"), "{err}");

    let doctor = h.run(&["doctor", "--verify"]);
    let text = String::from_utf8_lossy(&doctor.stdout);
    assert!(
        text.contains("Speech model") && text.contains("Encrypted store"),
        "{text}"
    );
    assert!(
        !text.contains("All checks passed"),
        "no models installed: {text}"
    );

    let err = h.fails(&["transcribe", h.path().join("missing.wav").to_str().unwrap()]);
    assert!(!err.is_empty());
}

#[test]
fn an_organisation_policy_is_shown_and_enforced() {
    let h = Home::with_policy(
        r#"{"Organization": "ACME", "BlockedApps": ["com.example.chat"], "UpdatesEnabled": false,
            "AllowModelDownload": false, "HistoryEnabled": false}"#,
    );
    let p = h.ok(&["policy"]);
    assert!(p.contains("ACME"), "{p}");
    assert!(
        p.contains("# dictation refused in: com.example.chat"),
        "{p}"
    );
    assert!(p.contains("# updates: off"), "{p}");
    let s = h.ok(&["settings"]);
    assert!(s.contains("# managed by your organisation:"), "{s}");
    let err = h.fails(&["models", "download", "silero-vad-v5"]);
    assert!(err.contains("disabled by your organisation"), "{err}");
    let doctor = h.ok(&["doctor"]);
    assert!(
        doctor.contains("Organisation policy") && doctor.contains("ACME"),
        "{doctor}"
    );

    let h = Home::with_policy(r#"{"UpdatesEnabled": true, "AllowedModels": ["whisper-base"]}"#);
    let p = h.ok(&["policy"]);
    assert!(p.contains("cannot be switched off"), "{p}");
    let err = h.fails(&["models", "download", "silero-vad-v5"]);
    assert!(err.contains("not allowed by your organisation"), "{err}");

    let h = Home::with_policy(r#"{"ModelSource": "modelscope"}"#);
    let p = h.ok(&["policy"]);
    assert!(p.contains("downloaded from modelscope.cn only"), "{p}");
    let err = h.fails(&[
        "models",
        "download",
        "--source",
        "huggingface",
        "silero-vad-v5",
    ]);
    assert!(
        err.contains("sets the download source to modelscope.cn"),
        "{err}"
    );
    // The policy's source is the default; the error does not offer another.
    let err = h.fails(&["models", "download", "silero-vad-v5"]);
    assert!(
        err.contains("modelscope.cn") && err.contains("ask your administrator"),
        "{err}"
    );

    let h = Home::with_policy(r#"{"ModelMirrorUrl": "http://mirror.example.com"}"#);
    let p = h.ok(&["policy"]);
    assert!(p.contains("model downloads blocked"), "{p}");
    // The value is never repeated (it may go to logs).
    assert!(!p.contains("mirror.example.com"), "{p}");
    let err = h.fails(&["models", "download", "silero-vad-v5"]);
    assert!(err.contains("cannot be used"), "{err}");

    let none = Home::new();
    assert_eq!(none.ok(&["policy"]), "No organisation policy installed.\n");
}

#[test]
fn reset_needs_confirmation() {
    let h = Home::new();
    let err = h.fails(&["reset"]);
    assert!(err.contains("--yes"), "{err}");
}

#[test]
fn mcp_server_over_stdio() {
    let h = Home::new();
    h.store().add_dictionary("Sayglyph", None).unwrap();
    let mut child = h
        .command(&["mcp", "--read-only"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            concat!(
                r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
                "\n\n",
                "this is not json\n",
                r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
                "\n",
                r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"search_history","arguments":{"query":"x","limit":500}}}"#,
                "\n",
            )
            .as_bytes(),
        )
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let replies: Vec<serde_json::Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(replies.len(), 4, "{replies:?}");
    assert_eq!(replies[0]["id"], 1);
    assert_eq!(replies[1]["error"]["code"], -32700);
    assert!(replies[2]["result"]["tools"].as_array().unwrap().len() > 1);
    assert_eq!(replies[3]["id"], 3);
    assert!(replies[3]["result"].is_object(), "{}", replies[3]);
}

/// `sayglyph serve` on a free port; killed when dropped.
struct Serve {
    child: std::process::Child,
    port: u16,
    key: String,
}

impl Serve {
    fn start(h: &Home) -> Self {
        use std::io::BufRead;
        let mut child = h
            .command(&["--json", "serve", "--port", "0"])
            .env_remove("SAYGLYPH_API_KEY")
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut line = String::new();
        std::io::BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let v: serde_json::Value = serde_json::from_str(&line).unwrap();
        let url = v["url"].as_str().unwrap();
        let port = url
            .strip_prefix("http://127.0.0.1:")
            .and_then(|u| u.strip_suffix("/v1"))
            .unwrap()
            .parse()
            .unwrap();
        let key = v["api_key"].as_str().unwrap().to_string();
        Self { child, port, key }
    }

    /// Sends one request; returns the status and the body.
    fn ask(&self, first: &str, headers: &str, body: &[u8]) -> (u16, String) {
        use std::io::Read;
        let mut s = std::net::TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        s.set_read_timeout(Some(std::time::Duration::from_secs(30)))
            .unwrap();
        let head = format!(
            "{first} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Length: {}\r\n{headers}\r\n",
            self.port,
            body.len()
        );
        s.write_all(head.as_bytes()).unwrap();
        s.write_all(body).unwrap();
        let mut answer = String::new();
        s.read_to_string(&mut answer).unwrap();
        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        (head[9..12].parse().unwrap(), body.to_string())
    }
}

impl Drop for Serve {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn the_local_server_answers_programs_with_the_key_only() {
    let h = Home::new();
    let s = Serve::start(&h);
    let auth = format!("Authorization: Bearer {}\r\n", s.key);
    let (status, body) = s.ask("GET /v1/models", &auth, b"");
    assert_eq!(status, 200);
    // An empty data folder: no speech model.
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&body).unwrap(),
        serde_json::json!({"object": "list", "data": []})
    );
    assert_eq!(s.ask("GET /v1/models", "", b"").0, 401);
    let web = format!("{auth}Origin: https://example.com\r\n");
    assert_eq!(s.ask("GET /v1/models", &web, b"").0, 403);
    // A transcription without a model is an error, and the server goes on.
    let mut upload =
        b"--ab\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.wav\"\r\n\r\n"
            .to_vec();
    upload.extend(wav());
    upload.extend(b"\r\n--ab--\r\n");
    let form = format!("{auth}Content-Type: multipart/form-data; boundary=ab\r\n");
    for _ in 0..2 {
        let (status, body) = s.ask("POST /v1/audio/transcriptions", &form, &upload);
        assert_eq!(status, 500, "{body}");
        assert!(body.contains("is not installed"), "{body}");
    }
    let log = std::fs::read_to_string(h.path().join("audit.jsonl")).unwrap();
    assert!(log.contains("local_server_started"), "{log}");
    assert!(!log.contains(&s.key));
}

/// Half a second of silence, 16 kHz mono, 16 bit.
fn wav() -> Vec<u8> {
    let data = vec![0u8; 16_000];
    let mut w = b"RIFF".to_vec();
    w.extend((36 + data.len() as u32).to_le_bytes());
    w.extend(b"WAVEfmt ");
    w.extend(16u32.to_le_bytes());
    w.extend(1u16.to_le_bytes());
    w.extend(1u16.to_le_bytes());
    w.extend(16_000u32.to_le_bytes());
    w.extend(32_000u32.to_le_bytes());
    w.extend(2u16.to_le_bytes());
    w.extend(16u16.to_le_bytes());
    w.extend(b"data");
    w.extend((data.len() as u32).to_le_bytes());
    w.extend(data);
    w
}

#[test]
fn an_organisation_can_forbid_the_local_server() {
    let h = Home::with_policy(r#"{"AllowLocalServer": false}"#);
    let err = h.fails(&["serve", "--port", "0"]);
    assert!(err.contains("AllowLocalServer"), "{err}");
    // A value that cannot be used forbids it too.
    let h = Home::with_policy(r#"{"AllowLocalServer": "yes"}"#);
    h.fails(&["serve", "--port", "0"]);
    let out = Home::new()
        .command(&["serve", "--port", "0"])
        .env("SAYGLYPH_API_KEY", "short")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
}
