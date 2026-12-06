//! Model downloads and OpenAI-compatible endpoints against a small HTTP server
//! on 127.0.0.1 in this process: no network, no real models. Downloads use
//! the test-build variable `SAYGLYPH_MODEL_URL_BASE`, which release builds
//! ignore.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use sayglyph_core::llm::Llm;
use sayglyph_core::models::{self, ModelInfo, Source};
use sayglyph_core::settings::LlmProvider;
use sha2::{Digest, Sha256};

/// The tests set process-wide variables (data folder, key, URL base).
static ENV: Mutex<()> = Mutex::new(());

struct Reply {
    status: u16,
    body: Vec<u8>,
}

/// Serves `routes` (path → reply) until the test ends; 404 for anything else.
/// Returns the base URL and the request bodies received, by path.
/// Requests received: path and body.
type Seen = Arc<Mutex<Vec<(String, String)>>>;

fn serve(routes: HashMap<String, Reply>) -> (String, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            if reader.read_line(&mut line).is_err() {
                continue;
            }
            let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
            let mut len = 0usize;
            loop {
                let mut h = String::new();
                if reader.read_line(&mut h).is_err() || h.trim().is_empty() {
                    break;
                }
                if let Some(v) = h.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap_or(0);
                }
            }
            let mut body = vec![0u8; len];
            let _ = reader.read_exact(&mut body);
            log.lock()
                .unwrap()
                .push((path.clone(), String::from_utf8_lossy(&body).into_owned()));
            let (status, body) = match routes.get(&path) {
                Some(r) => (r.status, r.body.clone()),
                None => (404, b"not found".to_vec()),
            };
            let head = format!(
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
        }
    });
    (base, seen)
}

fn ok(body: impl Into<Vec<u8>>) -> Reply {
    Reply {
        status: 200,
        body: body.into(),
    }
}

/// A catalogue entry for `content`, under the file name `file`.
fn model(file: &'static str, content: &[u8]) -> ModelInfo {
    let sha: &'static str = Box::leak(hex(&Sha256::digest(content)).into_boxed_str());
    ModelInfo {
        id: file,
        file,
        sha256: sha,
        size: content.len() as u64,
        ..models::MODELS[0]
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Data folder, test database key, no policy, downloads from `base`.
fn env(home: &Path, base: &str) {
    // SAFETY: every test holds `ENV` while it uses the variables.
    unsafe {
        std::env::set_var("SAYGLYPH_HOME", home);
        std::env::set_var("SAYGLYPH_DB_KEY", "11".repeat(32));
        std::env::set_var("SAYGLYPH_POLICY_FILE", home.join("no-policy.json"));
        std::env::set_var("SAYGLYPH_MODEL_URL_BASE", base);
        std::env::set_var("NO_PROXY", "127.0.0.1,localhost");
    }
}

#[test]
fn a_download_is_verified_moved_into_place_and_removable() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let content = b"a small test model".repeat(1000);
    let m = model("good.bin", &content);
    let (base, seen) = serve(HashMap::from([("/good.bin".into(), ok(content.clone()))]));
    let home = tempfile::tempdir().unwrap();
    env(home.path(), &base);

    assert!(!models::installed(&m));
    assert!(models::verified_path(&m).is_err(), "not installed yet");
    let mut progress = Vec::new();
    let path = models::download(
        &m,
        &Source::HuggingFace,
        &AtomicBool::new(false),
        |done, total| progress.push((done, total)),
    )
    .unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), content);
    assert_eq!(progress.last(), Some(&(m.size, m.size)));
    assert!(models::installed(&m));
    assert!(!home.path().join("models/good.bin.part").exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(home.path()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700, "data folder owner-only");
    }

    // Already installed: no second request.
    let requests = seen.lock().unwrap().len();
    models::download(&m, &Source::HuggingFace, &AtomicBool::new(false), |_, _| {}).unwrap();
    assert_eq!(seen.lock().unwrap().len(), requests);

    // Hashed while downloading, so the load check trusts the record; a full
    // re-hash agrees.
    assert_eq!(models::verified_path(&m).unwrap(), path);
    assert!(models::verify(&m).unwrap());
    assert!(
        std::fs::read_to_string(home.path().join("model-verification.json"))
            .unwrap()
            .contains("good.bin")
    );

    // Changed on disk with the same size: verify and the load check refuse it.
    std::thread::sleep(std::time::Duration::from_millis(20));
    let mut bad = content.clone();
    bad[0] ^= 1;
    std::fs::write(&path, &bad).unwrap();
    assert!(models::installed(&m), "same size");
    assert!(!models::verify(&m).unwrap());
    let err = models::verified_path(&m).unwrap_err().to_string();
    assert!(err.contains("failed verification"), "{err}");

    // Wrong size.
    std::fs::write(&path, b"short").unwrap();
    assert!(!models::installed(&m));
    let err = models::verified_path(&m).unwrap_err().to_string();
    assert!(err.contains("wrong size"), "{err}");

    // A correct file again passes the load check (hashed, then recorded).
    std::fs::write(&path, &content).unwrap();
    assert_eq!(models::verified_path(&m).unwrap(), path);
    assert_eq!(models::verified_path(&m).unwrap(), path);

    models::remove(&m).unwrap();
    assert!(!path.exists());
    models::remove(&m).unwrap();
}

/// A model of several files in the folder `dir` (as Parakeet).
fn folder_model(dir: &'static str, files: &[(&'static str, &[u8])]) -> ModelInfo {
    let parts: Vec<models::Part> = files
        .iter()
        .map(|(file, content)| models::Part {
            file,
            size: content.len() as u64,
            sha256: Box::leak(hex(&Sha256::digest(content)).into_boxed_str()),
        })
        .collect();
    let parts: &'static [models::Part] = Box::leak(parts.into_boxed_slice());
    ModelInfo {
        id: dir,
        file: dir,
        size: parts.iter().map(|p| p.size).sum(),
        sha256: Box::leak(models::manifest_sha256(parts).into_boxed_str()),
        parts,
        ..models::MODELS[0]
    }
}

#[test]
fn a_model_of_several_files_is_verified_as_a_whole() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let enc = b"encoder weights".repeat(500);
    let tok = b"tokens".to_vec();
    let m = folder_model("multi", &[("enc.onnx", &enc), ("tokens.txt", &tok)]);
    let (base, _) = serve(HashMap::from([
        ("/enc.onnx".into(), ok(enc.clone())),
        ("/tokens.txt".into(), ok(tok.clone())),
    ]));
    let home = tempfile::tempdir().unwrap();
    env(home.path(), &base);

    let mut progress = Vec::new();
    let dir = models::download(&m, &Source::HuggingFace, &AtomicBool::new(false), |d, t| {
        progress.push((d, t))
    })
    .unwrap();
    assert_eq!(dir, home.path().join("models/multi"));
    assert_eq!(std::fs::read(dir.join("enc.onnx")).unwrap(), enc);
    assert_eq!(std::fs::read(dir.join("tokens.txt")).unwrap(), tok);
    // Progress runs over both files up to the total.
    assert_eq!(progress.last(), Some(&(m.size, m.size)));
    assert!(progress.windows(2).all(|w| w[0].0 <= w[1].0));
    assert!(!home.path().join("models/multi.part").exists());
    assert!(models::installed(&m));
    assert_eq!(models::verified_path(&m).unwrap(), dir);
    assert!(models::verify(&m).unwrap());
    let cache = std::fs::read_to_string(home.path().join("model-verification.json")).unwrap();
    assert!(cache.contains("multi/enc.onnx") && cache.contains("multi/tokens.txt"));

    // One part changed with the same size: the model as a whole fails.
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(dir.join("tokens.txt"), b"TOKENS").unwrap();
    assert!(models::installed(&m), "same sizes");
    assert!(!models::verify(&m).unwrap());
    let err = models::verified_path(&m).unwrap_err().to_string();
    assert!(err.contains("failed verification"), "{err}");
    // One part missing: not installed.
    std::fs::remove_file(dir.join("tokens.txt")).unwrap();
    assert!(!models::installed(&m));
    assert!(
        models::verified_path(&m)
            .unwrap_err()
            .to_string()
            .contains("not installed")
    );

    // A new download replaces the incomplete folder as a whole.
    models::download(&m, &Source::HuggingFace, &AtomicBool::new(false), |_, _| {}).unwrap();
    assert!(models::installed(&m));
    assert_eq!(models::verified_path(&m).unwrap(), dir);

    models::remove(&m).unwrap();
    assert!(!dir.exists());
    models::remove(&m).unwrap();
}

#[test]
fn a_model_of_several_files_with_one_bad_file_is_discarded() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let m = folder_model("halfbad", &[("a.bin", b"first"), ("b.bin", b"second")]);
    let (base, _) = serve(HashMap::from([
        ("/a.bin".into(), ok(b"first".to_vec())),
        ("/b.bin".into(), ok(b"SECOND".to_vec())),
    ]));
    let home = tempfile::tempdir().unwrap();
    env(home.path(), &base);
    let err =
        models::download(&m, &Source::HuggingFace, &AtomicBool::new(false), |_, _| {}).unwrap_err();
    assert!(
        err.to_string().contains("b.bin failed verification"),
        "{err:#}"
    );
    assert!(
        !home.path().join("models/halfbad").exists(),
        "nothing moved into place"
    );
    assert!(
        !home.path().join("models/halfbad.part").exists(),
        "nothing left behind"
    );
    assert!(!models::installed(&m));
}

#[test]
fn a_download_that_does_not_match_is_discarded() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let content = b"expected bytes".to_vec();
    let m = model("swapped.bin", &content);
    let longer = model("longer.bin", &content);
    let (base, _) = serve(HashMap::from([
        // Same size, other bytes.
        ("/swapped.bin".into(), ok(b"EXPECTED BYTES".to_vec())),
        // More bytes than the catalogue says.
        (
            "/longer.bin".into(),
            ok(b"expected bytes and more".to_vec()),
        ),
        (
            "/error.bin".into(),
            Reply {
                status: 500,
                body: b"server error".to_vec(),
            },
        ),
    ]));
    let home = tempfile::tempdir().unwrap();
    env(home.path(), &base);
    let no = AtomicBool::new(false);

    let err = models::download(&m, &Source::HuggingFace, &no, |_, _| {}).unwrap_err();
    assert!(err.to_string().contains("failed verification"), "{err:#}");
    assert!(!models::installed(&m));
    assert!(!home.path().join("models/swapped.bin.part").exists());

    assert!(models::download(&longer, &Source::HuggingFace, &no, |_, _| {}).is_err());
    assert!(!home.path().join("models/longer.bin").exists());

    for missing in [model("error.bin", b"x"), model("missing.bin", b"x")] {
        let err = models::download(&missing, &Source::HuggingFace, &no, |_, _| {}).unwrap_err();
        assert!(
            format!("{err:#}").contains(missing.file),
            "names the file: {err:#}"
        );
        assert!(!models::installed(&missing));
    }
}

#[test]
fn a_cancelled_download_leaves_nothing_behind() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let content = vec![7u8; 3 << 20];
    let m = model("big.bin", &content);
    let (base, _) = serve(HashMap::from([("/big.bin".into(), ok(content))]));
    let home = tempfile::tempdir().unwrap();
    env(home.path(), &base);

    let cancel = AtomicBool::new(false);
    let err = models::download(&m, &Source::HuggingFace, &cancel, |_, _| {
        cancel.store(true, Ordering::Relaxed)
    })
    .unwrap_err();
    assert_eq!(err.to_string(), "cancelled");
    assert!(!models::installed(&m));
    assert!(!home.path().join("models/big.bin.part").exists());
}

#[test]
fn an_unusable_policy_blocks_downloads() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let m = model("blocked.bin", b"bytes");
    let (base, seen) = serve(HashMap::from([(
        "/blocked.bin".into(),
        ok(b"bytes".to_vec()),
    )]));
    let home = tempfile::tempdir().unwrap();
    env(home.path(), &base);
    let policy = home.path().join("policy.json");
    std::fs::write(&policy, "{ not json").unwrap();
    // SAFETY: ENV is held.
    unsafe { std::env::set_var("SAYGLYPH_POLICY_FILE", &policy) };

    assert!(
        models::download(&m, &Source::HuggingFace, &AtomicBool::new(false), |_, _| {}).is_err()
    );
    assert!(seen.lock().unwrap().is_empty(), "nothing fetched");
    assert!(!models::installed(&m));
}

/// An organisation's mirror gets the layout of Hugging Face
/// (`<base>/<repo>/resolve/<revision>/<file>`), and its own address even
/// when the test variable for the built-in sources is set.
#[test]
fn a_mirror_is_asked_with_the_layout_of_hugging_face() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let content = b"mirrored model".repeat(100);
    let m = model("mirrored.bin", &content);
    let route = format!("/hf/{}/resolve/{}/mirrored.bin", m.repo, m.revision);
    let (mirror, seen) = serve(HashMap::from([(route.clone(), ok(content.clone()))]));
    let (other, other_seen) = serve(HashMap::new());
    let home = tempfile::tempdir().unwrap();
    env(home.path(), &other);

    let source = Source::new(models::ModelSource::Custom, Some(&format!("{mirror}/hf/"))).unwrap();
    let path = models::download(&m, &source, &AtomicBool::new(false), |_, _| {}).unwrap();
    assert_eq!(std::fs::read(path).unwrap(), content);
    let paths: Vec<String> = seen
        .lock()
        .unwrap()
        .iter()
        .map(|(p, _)| p.clone())
        .collect();
    assert_eq!(paths, vec![route]);
    assert!(other_seen.lock().unwrap().is_empty());
    models::remove(&m).unwrap();

    // A mirror without the file: the error names it and what to try.
    let missing = model("absent.bin", b"x");
    let err = models::download(&missing, &source, &AtomicBool::new(false), |_, _| {}).unwrap_err();
    let msg = format!("{err:#}");
    assert!(
        msg.contains("absent.bin") && msg.contains("127.0.0.1"),
        "{msg}"
    );
    assert!(msg.contains("Check the mirror address"), "{msg}");
    assert!(!models::installed(&missing));
}

/// ModelScope: models with a copy download (from the test server), a model
/// without one is refused before anything is fetched.
#[test]
fn modelscope_downloads_only_models_it_has() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let content = b"model on modelscope".to_vec();
    let with = ModelInfo {
        modelscope: Some(models::Mirror {
            repo: "owner/repo",
            revision: "0123456789012345678901234567890123456789",
        }),
        ..model("copied.bin", &content)
    };
    let without = ModelInfo {
        modelscope: None,
        ..model("nocopy.bin", &content)
    };
    let (base, seen) = serve(HashMap::from([
        ("/copied.bin".into(), ok(content.clone())),
        ("/nocopy.bin".into(), ok(content.clone())),
    ]));
    let home = tempfile::tempdir().unwrap();
    env(home.path(), &base);

    let no = AtomicBool::new(false);
    models::download(&with, &Source::ModelScope, &no, |_, _| {}).unwrap();
    assert!(models::installed(&with));
    let err = models::download(&without, &Source::ModelScope, &no, |_, _| {}).unwrap_err();
    assert!(
        err.to_string().contains("has no copy on modelscope.cn"),
        "{err}"
    );
    assert!(!models::installed(&without));
    let paths: Vec<String> = seen
        .lock()
        .unwrap()
        .iter()
        .map(|(p, _)| p.clone())
        .collect();
    assert_eq!(
        paths,
        vec!["/copied.bin".to_string()],
        "nothing fetched for nocopy"
    );
}

/// A source that cannot be reached: the error suggests the other one.
#[test]
fn an_unreachable_source_suggests_the_other_one() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    // A port that was free a moment ago: nothing listens there.
    let closed = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", l.local_addr().unwrap())
    };
    let home = tempfile::tempdir().unwrap();
    env(home.path(), &closed);
    let m = ModelInfo {
        modelscope: Some(models::Mirror {
            repo: "owner/repo",
            revision: "0123456789012345678901234567890123456789",
        }),
        ..model("far.bin", b"bytes")
    };
    let no = AtomicBool::new(false);
    let hf = format!(
        "{:#}",
        models::download(&m, &Source::HuggingFace, &no, |_, _| {}).unwrap_err()
    );
    assert!(
        hf.contains("huggingface.co") && hf.contains("--source modelscope"),
        "{hf}"
    );
    let ms = format!(
        "{:#}",
        models::download(&m, &Source::ModelScope, &no, |_, _| {}).unwrap_err()
    );
    assert!(
        ms.contains("modelscope.cn") && ms.contains("--source huggingface"),
        "{ms}"
    );
    assert!(!models::installed(&m));
    assert!(!home.path().join("models/far.bin.part").exists());
}

/// The policy decides the source: another one is refused before anything
/// is fetched, and a source value that cannot be used blocks all of them.
#[test]
fn the_policy_decides_the_download_source() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let content = b"policy model".to_vec();
    let m = ModelInfo {
        modelscope: Some(models::Mirror {
            repo: "owner/repo",
            revision: "0123456789012345678901234567890123456789",
        }),
        ..model("policy.bin", &content)
    };
    let (base, seen) = serve(HashMap::from([("/policy.bin".into(), ok(content.clone()))]));
    let home = tempfile::tempdir().unwrap();
    env(home.path(), &base);
    let policy = home.path().join("policy.json");
    // SAFETY: ENV is held.
    unsafe { std::env::set_var("SAYGLYPH_POLICY_FILE", &policy) };
    let no = AtomicBool::new(false);

    std::fs::write(&policy, r#"{"ModelSource":"modelscope"}"#).unwrap();
    let err = models::download(&m, &Source::HuggingFace, &no, |_, _| {}).unwrap_err();
    assert!(
        err.to_string().contains("sets the download source"),
        "{err}"
    );
    assert!(seen.lock().unwrap().is_empty(), "nothing fetched");

    std::fs::write(&policy, r#"{"ModelMirrorUrl":"http://mirror.example.com"}"#).unwrap();
    for s in [Source::HuggingFace, Source::ModelScope] {
        assert!(models::download(&m, &s, &no, |_, _| {}).is_err());
    }
    assert!(seen.lock().unwrap().is_empty(), "nothing fetched");

    std::fs::write(&policy, r#"{"ModelSource":"modelscope"}"#).unwrap();
    models::download(&m, &Source::ModelScope, &no, |_, _| {}).unwrap();
    assert!(models::installed(&m));
}

#[test]
fn local_endpoints_answer_chat_completions() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let (base, seen) = serve(HashMap::from([
        (
            "/v1/chat/completions".into(),
            ok(r#"{"choices":[{"message":{"content":"<think>hmm</think> Clean text. "}}]}"#),
        ),
        ("/bad/chat/completions".into(), ok(r#"{"choices":[]}"#)),
    ]));
    let home = tempfile::tempdir().unwrap();
    env(home.path(), &base);
    let mut llm = Llm::default();
    let messages = vec![
        ("system".to_string(), "Clean up.".to_string()),
        ("user".to_string(), "ähm clean text".to_string()),
    ];
    let provider = LlmProvider::LocalEndpoint {
        url: format!("{base}/v1/"),
        model: "test-model".into(),
    };
    assert_eq!(
        llm.complete(&provider, &messages, 64).unwrap(),
        "Clean text."
    );
    let (path, body) = seen.lock().unwrap()[0].clone();
    assert_eq!(path, "/v1/chat/completions");
    let body: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["model"], "test-model");
    assert_eq!(body["max_tokens"], 64);
    assert_eq!(body["stream"], false);
    assert_eq!(body["messages"][1]["content"], "ähm clean text");

    // An endpoint without a usable answer, one that is not there, and one
    // that is not on this machine.
    for url in [
        format!("{base}/bad"),
        format!("{base}/missing"),
        "http://192.0.2.1:11434/v1".to_string(),
    ] {
        let p = LlmProvider::LocalEndpoint {
            url,
            model: "m".into(),
        };
        assert!(llm.complete(&p, &messages, 8).is_err());
    }
    // Endpoints load nothing ahead of time.
    llm.warm_up(&provider).unwrap();
    assert!(!llm.is_loaded());
    llm.unload_if_idle(std::time::Duration::ZERO);
    llm.unload();
}

#[test]
fn the_builtin_model_must_be_an_installed_language_model() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let home = tempfile::tempdir().unwrap();
    env(home.path(), "http://127.0.0.1:9");
    let mut llm = Llm::default();
    let msgs = [("user".to_string(), "hi".to_string())];
    for (model, expected) in [
        ("no-such-model", "unknown model"),
        (models::DEFAULT_SPEECH, "not a language model"),
        (models::DEFAULT_LLM, "not installed"),
    ] {
        let p = LlmProvider::Builtin {
            model: model.into(),
        };
        let err = llm.complete(&p, &msgs, 8).unwrap_err().to_string();
        assert!(err.contains(expected), "{model}: {err}");
        assert!(llm.warm_up(&p).is_err());
    }
    assert!(!llm.is_loaded());
}

#[test]
fn the_update_check_remembers_its_last_run() {
    use sayglyph_core::update::{self, State};
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let home = tempfile::tempdir().unwrap();
    env(home.path(), "http://127.0.0.1:9");
    assert_eq!(State::load(), State::default());
    assert!(update::due(None, true), "never checked");
    State::record_now().unwrap();
    assert!(State::load().last_check.is_some());
    assert!(!update::due(None, true), "just checked");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(home.path().join("update.json"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    std::fs::write(home.path().join("update.json"), "garbage").unwrap();
    assert_eq!(State::load(), State::default(), "unreadable is empty");
}
