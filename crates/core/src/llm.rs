//! Clients for the local language model: the bundled `sayglyph-llm` host
//! process, or an OpenAI-compatible server on loopback (Ollama, LM Studio).

use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use anyhow::{Context, Error, Result, anyhow, bail};
use sayglyph_llm_protocol::{self as protocol, Line, Message, Request, Response};
use serde_json::json;

use crate::settings::LlmProvider;

const TIMEOUT: Duration = Duration::from_secs(45);
const LOAD_TIMEOUT: Duration = Duration::from_secs(120);

/// Accepts only `http(s)://127.0.0.1`, `localhost` or `[::1]` URLs, so the
/// "local only" promise also holds for user-configured servers.
pub fn check_loopback(url: &str) -> Result<()> {
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
        .ok_or_else(|| anyhow!("endpoint must start with http:// or https://"))?;
    let authority = rest.split('/').next().unwrap_or_default();
    if authority.contains('@') {
        bail!("endpoint must not contain credentials");
    }
    let host = if let Some(v6) = authority.strip_prefix('[') {
        v6.split(']').next().unwrap_or_default()
    } else {
        authority.split(':').next().unwrap_or_default()
    };
    match host {
        "127.0.0.1" | "localhost" | "::1" => Ok(()),
        _ => {
            bail!("only endpoints on this Mac are allowed (127.0.0.1, localhost, ::1), not {host}")
        }
    }
}

struct Host {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<Result<String, String>>,
    model_path: Option<PathBuf>,
    next_id: u64,
    on_card: bool,
}

impl Host {
    /// `gpu`: the graphics card to use (`sayglyph_gpu::Device::id`), if any.
    fn spawn(bin: &PathBuf, gpu: Option<&str>) -> Result<Self> {
        let mut cmd = Command::new(bin);
        // Least privilege: the host needs no environment at all, except what
        // a graphics driver looks for.
        cmd.env_clear();
        if let Some(id) = gpu {
            crate::gpu::driver_env(&mut cmd);
            // ggml leaves out software devices unless one is named; only
            // test hooks can have chosen one.
            if crate::gpu::device().is_some_and(|d| d.is_software()) {
                cmd.env("GGML_VK_VISIBLE_DEVICES", "0");
            }
            cmd.args(["--gpu", id]);
        }
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // Windows system DLLs expect SystemRoot; no console window for
            // the host of a GUI app (CREATE_NO_WINDOW).
            if let Some(root) = std::env::var_os("SystemRoot") {
                cmd.env("SystemRoot", root);
            }
            cmd.creation_flags(0x0800_0000);
        }
        let mut child = cmd
            .spawn()
            .with_context(|| format!("start {}", bin.display()))?;
        let stdin = child.stdin.take().context("host stdin")?;
        let stdout = child.stdout.take().context("host stdout")?;
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("sayglyph-llm-reader".into())
            .spawn(move || {
                let mut reader = BufReader::new(stdout);
                loop {
                    let line = match protocol::read_line(&mut reader, protocol::MAX_LINE) {
                        Ok(Line::Text(l)) => Ok(l),
                        Ok(Line::TooLong) => Err("answer of the model host too long".into()),
                        Ok(Line::NotUtf8) => Err("answer of the model host not UTF-8".into()),
                        Ok(Line::Eof) | Err(_) => break,
                    };
                    if tx.send(line).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            child,
            stdin,
            lines: rx,
            model_path: None,
            next_id: 1,
            on_card: false,
        })
    }

    fn generate(
        &mut self,
        messages: &[Message],
        max_tokens: u32,
        timeout: Duration,
    ) -> Result<String> {
        let messages = messages.to_vec();
        let r = self.call(
            |id| Request::Generate {
                id,
                messages,
                max_tokens: Some(max_tokens),
            },
            timeout,
        )?;
        Ok(r.text.unwrap_or_default())
    }

    /// Sends one request and waits for the answer with the same id; a late
    /// answer to an earlier request that timed out is skipped.
    fn call(&mut self, req: impl FnOnce(u64) -> Request, timeout: Duration) -> Result<Response> {
        let id = self.next_id;
        self.next_id += 1;
        writeln!(self.stdin, "{}", protocol::encode(&req(id)))?;
        self.stdin.flush()?;
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let line = self
                .lines
                .recv_timeout(left)
                .map_err(|e| match e {
                    mpsc::RecvTimeoutError::Timeout => Error::new(TimedOut),
                    mpsc::RecvTimeoutError::Disconnected => anyhow!("the model host ended"),
                })?
                .map_err(|e| anyhow!(e))?;
            let resp = protocol::parse_response(&line).map_err(|e| anyhow!(e))?;
            if resp.id != id && resp.id != 0 {
                continue;
            }
            if !resp.ok {
                bail!(
                    "{}",
                    resp.error.unwrap_or_else(|| "language model failed".into())
                );
            }
            return Ok(resp);
        }
    }
}

/// The host is still there but did not answer in time.
#[derive(Debug)]
struct TimedOut;

impl std::fmt::Display for TimedOut {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("language model did not answer in time")
    }
}

impl std::error::Error for TimedOut {}

/// The graphics card a host is started on.
#[derive(Clone, Copy)]
struct Card<'a> {
    id: &'a str,
    name: &'a str,
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Finds the `sayglyph-llm` binary next to the running executable (app
/// bundle, packages, release archive, container image) or in the cargo
/// target folder. `SAYGLYPH_LLM_BIN` overrides it in test builds only
/// ([`crate::TEST_HOOKS`]): a release build never starts a program that an
/// environment variable names.
pub fn host_binary() -> Result<PathBuf> {
    if let Some(p) = crate::test_var("SAYGLYPH_LLM_BIN") {
        return Ok(PathBuf::from(p));
    }
    let exe = std::env::current_exe()?;
    let name = format!("sayglyph-llm{}", std::env::consts::EXE_SUFFIX);
    let real = std::fs::canonicalize(&exe).ok();
    let candidates = host_candidates(&exe, real.as_deref(), &name, crate::TEST_HOOKS);
    candidates
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| anyhow!("sayglyph-llm not found next to {}", exe.display()))
}

/// Where `sayglyph-llm` may be: next to the executable as it was started
/// and next to the file it resolves to (a link such as Homebrew's
/// `bin/sayglyph` points into the app bundle). With test hooks also the
/// cargo target folder, as `cargo test` runs from `target/<profile>/deps`.
fn host_candidates(exe: &Path, real: Option<&Path>, name: &str, test_hooks: bool) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    for dir in [Some(exe), real]
        .into_iter()
        .flatten()
        .filter_map(|e| e.parent())
    {
        let p = dir.join(name);
        if !candidates.contains(&p) {
            candidates.push(p);
        }
    }
    if test_hooks && let Some(parent) = exe.parent().and_then(|d| d.parent()) {
        candidates.push(parent.join(name));
        if let Some(target) = parent.parent() {
            candidates.push(target.join("release").join(name));
        }
    }
    candidates
}

pub struct Llm {
    host: Option<Host>,
    last_used: Instant,
    /// The model did not run on the graphics card: the processor computes
    /// for the rest of this run.
    gpu_failed: bool,
}

impl Default for Llm {
    fn default() -> Self {
        Self {
            host: None,
            last_used: Instant::now(),
            gpu_failed: false,
        }
    }
}

impl Llm {
    /// Runs a chat completion with the configured provider.
    pub fn complete(
        &mut self,
        provider: &LlmProvider,
        messages: &[(String, String)],
        max_tokens: u32,
    ) -> Result<String> {
        self.last_used = Instant::now();
        match provider {
            LlmProvider::Builtin { model } => self.builtin(model, messages, max_tokens),
            LlmProvider::LocalEndpoint { url, model } => endpoint(url, model, messages, max_tokens),
        }
    }

    /// Loads the model ahead of the first dictation to hide the load time.
    pub fn warm_up(&mut self, provider: &LlmProvider) -> Result<()> {
        if let LlmProvider::Builtin { model } = provider {
            self.ensure_loaded(model)?;
        }
        Ok(())
    }

    /// Ends the host process after `idle` without use; frees its memory.
    pub fn unload_if_idle(&mut self, idle: Duration) {
        if self.host.is_some() && self.last_used.elapsed() > idle {
            log::info!("unloading idle language model");
            self.host = None;
        }
    }

    pub fn unload(&mut self) {
        self.host = None;
    }

    pub fn is_loaded(&self) -> bool {
        self.host.as_ref().is_some_and(|h| h.model_path.is_some())
    }

    fn ensure_loaded(&mut self, model_id: &str) -> Result<()> {
        let info = crate::models::find(model_id)?;
        anyhow::ensure!(
            info.kind == crate::models::Kind::Language,
            "{model_id} is not a language model"
        );
        let path = crate::models::path(info)?;
        if !crate::models::installed(info) {
            bail!("language model {model_id} is not installed");
        }
        if let Some(h) = &mut self.host
            && h.model_path.as_ref() == Some(&path)
            && matches!(h.child.try_wait(), Ok(None))
        {
            return Ok(());
        }
        // Checked against the catalogue's SHA-256 before the host loads it.
        let path = crate::models::verified_path(info)?;
        let bin = host_binary()?;
        let device = crate::gpu::device().map(|d| (d.id(), d.name.as_str()));
        let card = device.as_ref().map(|(id, name)| Card { id, name });
        self.load(&bin, &path, card)
    }

    /// Loads the model on the card or, if there is none or it fails, on the
    /// processor.
    fn load(&mut self, bin: &PathBuf, path: &Path, card: Option<Card>) -> Result<()> {
        if let Some(card) = card
            && !self.gpu_failed
        {
            match Self::start(bin, path, Some(card.id)) {
                Ok(host) => {
                    self.host = Some(host);
                    return Ok(());
                }
                Err(e) => self.give_up(card.name, &e),
            }
        }
        self.host = Some(Self::start(bin, path, None)?);
        Ok(())
    }

    fn give_up(&mut self, card: &str, e: &Error) {
        log::warn!("language model on {card}: {e:#}; the processor runs it from now on");
        self.gpu_failed = true;
    }

    /// Starts a host and loads the model. On a graphics card it also has to
    /// answer once: that builds the shaders before the first dictation and
    /// shows whether the card computes at all.
    fn start(bin: &PathBuf, path: &Path, gpu: Option<&str>) -> Result<Host> {
        let mut host = Host::spawn(bin, gpu)?;
        let model = path.to_string_lossy().into_owned();
        host.call(
            |id| Request::Load {
                id,
                model,
                ctx: Some(4096),
            },
            LOAD_TIMEOUT,
        )?;
        if gpu.is_some() {
            host.call(
                |id| Request::Generate {
                    id,
                    messages: vec![Message {
                        role: "user".into(),
                        content: "OK?".into(),
                    }],
                    max_tokens: Some(1),
                },
                LOAD_TIMEOUT,
            )?;
        }
        host.model_path = Some(path.to_path_buf());
        host.on_card = gpu.is_some();
        Ok(host)
    }

    fn builtin(
        &mut self,
        model: &str,
        messages: &[(String, String)],
        max_tokens: u32,
    ) -> Result<String> {
        self.ensure_loaded(model)?;
        let messages: Vec<Message> = messages
            .iter()
            .map(|(role, content)| Message {
                role: role.clone(),
                content: content.clone(),
            })
            .collect();
        self.ask(&host_binary()?, &messages, max_tokens, TIMEOUT)
    }

    /// Asks the loaded model. A host that fails is replaced on the next call.
    /// If it computed on a graphics card, the processor takes over: for this
    /// request too, unless the card has used up its time already.
    fn ask(
        &mut self,
        bin: &PathBuf,
        messages: &[Message],
        max_tokens: u32,
        timeout: Duration,
    ) -> Result<String> {
        let mut host = self.host.take().context("no model loaded")?;
        let e = match host.generate(messages, max_tokens, timeout) {
            Ok(text) => {
                self.host = Some(host);
                return Ok(text);
            }
            Err(e) => e,
        };
        let Some(path) = host.model_path.clone().filter(|_| host.on_card) else {
            return Err(e);
        };
        drop(host);
        if e.is::<TimedOut>() {
            self.give_up("the graphics card", &e);
            return Err(e);
        }
        log::warn!("language model on the graphics card: {e:#}; trying the processor");
        let mut host = Self::start(bin, &path, None)?;
        // A request that no device can answer says nothing about the card.
        let text = host.generate(messages, max_tokens, timeout)?;
        self.give_up("the graphics card", &e);
        self.host = Some(host);
        Ok(text)
    }
}

fn endpoint(
    url: &str,
    model: &str,
    messages: &[(String, String)],
    max_tokens: u32,
) -> Result<String> {
    check_loopback(url)?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .timeout_global(Some(TIMEOUT))
        .build()
        .into();
    let msgs: Vec<_> = messages
        .iter()
        .map(|(r, c)| json!({"role": r, "content": c}))
        .collect();
    let body = json!({
        "model": model,
        "messages": msgs,
        "temperature": 0,
        "max_tokens": max_tokens,
        "stream": false
    });
    let endpoint = format!("{}/chat/completions", url.trim_end_matches('/'));
    let v: serde_json::Value = agent
        .post(&endpoint)
        .send_json(&body)
        .with_context(|| format!("POST {endpoint}"))?
        .body_mut()
        .read_json()?;
    let text = v["choices"][0]["message"]["content"]
        .as_str()
        .ok_or_else(|| anyhow!("unexpected answer from {endpoint}"))?;
    Ok(strip_think(text))
}

pub fn strip_think(s: &str) -> String {
    let s = match (s.find("<think>"), s.find("</think>")) {
        (Some(a), Some(b)) if b > a => format!("{}{}", &s[..a], &s[b + "</think>".len()..]),
        _ => s.to_string(),
    };
    s.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_host_is_found_next_to_the_program() {
        // Container image: both in /usr/local/bin, no variable needed.
        let c = host_candidates(
            Path::new("/usr/local/bin/sayglyph"),
            Some(Path::new("/usr/local/bin/sayglyph")),
            "sayglyph-llm",
            false,
        );
        assert_eq!(c, vec![PathBuf::from("/usr/local/bin/sayglyph-llm")]);
        // Homebrew's link into the app bundle.
        let c = host_candidates(
            Path::new("/opt/homebrew/bin/sayglyph"),
            Some(Path::new(
                "/Applications/Sayglyph.app/Contents/MacOS/sayglyph-cli",
            )),
            "sayglyph-llm",
            false,
        );
        assert_eq!(
            c,
            vec![
                PathBuf::from("/opt/homebrew/bin/sayglyph-llm"),
                PathBuf::from("/Applications/Sayglyph.app/Contents/MacOS/sayglyph-llm"),
            ]
        );
        // The cargo folders only with test hooks.
        let deps = Path::new("/w/target/debug/deps/core-123");
        assert_eq!(host_candidates(deps, None, "sayglyph-llm", false).len(), 1);
        let c = host_candidates(deps, None, "sayglyph-llm", true);
        assert!(c.contains(&PathBuf::from("/w/target/release/sayglyph-llm")));
    }

    /// A stand-in for `sayglyph-llm` in plain sh (builtins only: the host
    /// runs with an empty environment).
    #[cfg(unix)]
    const FAKE_HOST: &str = r#"#!/bin/sh
while IFS= read -r line; do
  id=${line#*\"id\":}
  id=${id%%[,\}]*}
  case "$line" in
    *'"op":"load"'*) echo "{\"id\":$((id + 100)),\"ok\":true}"; echo "{\"id\":$id,\"ok\":true,\"ms\":1}" ;;
    *fail*) echo "{\"id\":$id,\"ok\":false,\"error\":\"model failed\"}" ;;
    *refuse*) echo "{\"id\":$id,\"ok\":false}" ;;
    *garbage*) echo "not json" ;;
    *hang*) ;;
    *quit*) exit 0 ;;
    *) echo "{\"id\":0,\"ok\":true,\"text\":\"for every request\"}" ;;
  esac
done
"#;

    #[cfg(unix)]
    #[test]
    fn model_host_requests_and_answers() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("fake-llm");
        std::fs::write(&bin, FAKE_HOST).unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(Host::spawn(&dir.path().join("missing"), None).is_err());
        // Another test thread may still hold the freshly written file open
        // for a fork (ETXTBSY on Linux); try again briefly.
        let mut host = None;
        for _ in 0..50 {
            match Host::spawn(&bin, None) {
                Ok(h) => {
                    host = Some(h);
                    break;
                }
                Err(_) => std::thread::sleep(Duration::from_millis(20)),
            }
        }
        let mut host = host.expect("fake host starts");
        let second = Duration::from_secs(5);
        // The answer to another id is skipped.
        let r = host
            .call(
                |id| Request::Load {
                    id,
                    model: "/m.gguf".into(),
                    ctx: Some(4096),
                },
                second,
            )
            .unwrap();
        assert_eq!((r.id, r.ms), (1, Some(1)));
        let generate = |text: &str| {
            let messages = vec![Message {
                role: "user".into(),
                content: text.into(),
            }];
            move |id| Request::Generate {
                id,
                messages,
                max_tokens: Some(8),
            }
        };
        // Id 0 answers whatever was asked.
        let r = host.call(generate("hello"), second).unwrap();
        assert_eq!(r.text.as_deref(), Some("for every request"));
        let err = host.call(generate("fail"), second).unwrap_err();
        assert_eq!(err.to_string(), "model failed");
        let err = host.call(generate("refuse"), second).unwrap_err();
        assert_eq!(err.to_string(), "language model failed");
        let err = host.call(generate("garbage"), second).unwrap_err();
        assert!(err.to_string().contains("unreadable answer"), "{err}");
        let err = host
            .call(generate("hang"), Duration::from_millis(200))
            .unwrap_err();
        assert!(err.to_string().contains("did not answer in time"), "{err}");
        // The host ended: no answer (or a closed pipe), never a hang.
        assert!(host.call(generate("quit"), second).is_err());
        assert!(host.call(generate("hello"), second).is_err());
    }

    /// Whatever goes wrong on the card, the processor runs the model from
    /// then on, and a request that did not use up its time is answered.
    #[cfg(unix)]
    #[test]
    fn the_processor_takes_over_from_a_failing_card() {
        use std::os::unix::fs::PermissionsExt;
        // Started with `--gpu`, it fails as the message says.
        let script = r#"#!/bin/sh
[ "$2" = broken ] && exit 1
where=processor
[ "$1" = --gpu ] && where=card
while IFS= read -r line; do
  id=${line#*\"id\":}
  id=${id%%[,\}]*}
  case "$where $line" in
    *"too long"*) echo "{\"id\":$id,\"ok\":false,\"error\":\"too long\"}" ;;
    card*hang*) ;;
    card*quit*) exit 1 ;;
    card*fail*) echo "{\"id\":$id,\"ok\":false,\"error\":\"decode\"}" ;;
    *) echo "{\"id\":$id,\"ok\":true,\"text\":\"$where\"}" ;;
  esac
done
"#;
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("fake-llm");
        std::fs::write(&bin, script).unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        // See above: the file may be busy for a moment.
        for _ in 0..50 {
            if Host::spawn(&bin, None).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let path = Path::new("/m.gguf");
        let message = |text: &str| {
            vec![Message {
                role: "user".into(),
                content: text.into(),
            }]
        };
        let second = Duration::from_secs(5);
        let loaded = |id: &str| {
            let mut llm = Llm::default();
            llm.load(&bin, path, Some(Card { id, name: "card" }))
                .unwrap();
            llm
        };
        let card = Some(Card {
            id: "good",
            name: "card",
        });

        // It does not start on the card.
        let mut llm = loaded("broken");
        assert!(llm.gpu_failed);
        assert_eq!(
            llm.ask(&bin, &message("hi"), 8, second).unwrap(),
            "processor"
        );

        // It works; then the host ends or the card reports an error.
        for problem in ["quit", "fail"] {
            let mut llm = loaded("good");
            assert_eq!(llm.ask(&bin, &message("hi"), 8, second).unwrap(), "card");
            let text = llm.ask(&bin, &message(problem), 8, second).unwrap();
            assert_eq!(text, "processor", "{problem}");
            assert!(llm.gpu_failed, "{problem}");
            assert_eq!(
                llm.ask(&bin, &message("hi"), 8, second).unwrap(),
                "processor"
            );
        }

        // It hangs: this request is lost, the next one is not.
        let mut llm = loaded("good");
        let e = llm
            .ask(&bin, &message("hang"), 8, Duration::from_millis(200))
            .unwrap_err();
        assert!(e.is::<TimedOut>(), "{e}");
        assert!(llm.gpu_failed);
        llm.load(&bin, path, card).unwrap();
        assert_eq!(
            llm.ask(&bin, &message("hi"), 8, second).unwrap(),
            "processor"
        );

        // A request nothing can answer does not count against the card.
        let mut llm = loaded("good");
        assert!(llm.ask(&bin, &message("too long"), 8, second).is_err());
        assert!(!llm.gpu_failed);
        llm.load(&bin, path, card).unwrap();
        assert_eq!(llm.ask(&bin, &message("hi"), 8, second).unwrap(), "card");
    }

    #[test]
    fn think_blocks_are_removed() {
        assert_eq!(strip_think("<think>a</think> b "), "b");
        assert_eq!(strip_think("x<think>a</think>y"), "xy");
        assert_eq!(strip_think(" </think>a<think> "), "</think>a<think>");
        assert_eq!(strip_think("plain"), "plain");
    }

    #[test]
    fn idle_model_is_unloaded() {
        let mut llm = Llm::default();
        assert!(!llm.is_loaded());
        llm.unload_if_idle(Duration::ZERO);
        llm.unload();
        assert!(!llm.is_loaded());
    }

    #[test]
    fn loopback_only() {
        for ok in [
            "http://127.0.0.1:11434/v1",
            "http://localhost:1234/v1",
            "http://[::1]:8080/v1",
        ] {
            check_loopback(ok).unwrap();
        }
        for bad in [
            "http://192.168.1.2:11434/v1",
            "https://api.openai.com/v1",
            "http://localhost.evil.com/v1",
            "http://user@127.0.0.1/v1",
            "ftp://127.0.0.1",
            "http://127.0.0.1.nip.io/v1",
        ] {
            assert!(check_loopback(bad).is_err(), "{bad}");
        }
    }
}
