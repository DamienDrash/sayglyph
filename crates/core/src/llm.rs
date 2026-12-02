//! Clients for the local language model: the bundled `sayglyph-llm` host
//! process, or an OpenAI-compatible server on loopback (Ollama, LM Studio).

use std::io::{BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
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
}

impl Host {
    fn spawn(bin: &PathBuf) -> Result<Self> {
        let mut cmd = Command::new(bin);
        // Least privilege: the host needs no environment at all.
        cmd.env_clear()
            .stdin(Stdio::piped())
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
        })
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
                .map_err(|_| anyhow!("language model did not answer in time"))?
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

impl Drop for Host {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Finds the `sayglyph-llm` binary: `SAYGLYPH_LLM_BIN`, next to the running
/// executable (app bundle, release archive), or in the cargo target folder.
pub fn host_binary() -> Result<PathBuf> {
    if let Some(p) = std::env::var_os("SAYGLYPH_LLM_BIN").filter(|p| !p.is_empty()) {
        return Ok(PathBuf::from(p));
    }
    let exe = std::env::current_exe()?;
    let dir = exe.parent().context("exe dir")?;
    let name = format!("sayglyph-llm{}", std::env::consts::EXE_SUFFIX);
    let mut candidates = vec![dir.join(&name)];
    // `cargo test` runs from target/<profile>/deps.
    if let Some(parent) = dir.parent() {
        candidates.push(parent.join(&name));
        if let Some(target) = parent.parent() {
            candidates.push(target.join("release").join(&name));
        }
    }
    candidates
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| anyhow!("sayglyph-llm not found next to {}", exe.display()))
}

pub struct Llm {
    host: Option<Host>,
    last_used: Instant,
}

impl Default for Llm {
    fn default() -> Self {
        Self {
            host: None,
            last_used: Instant::now(),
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
        let mut host = Host::spawn(&host_binary()?)?;
        let model = path.to_string_lossy().into_owned();
        host.call(
            |id| Request::Load {
                id,
                model,
                ctx: Some(4096),
            },
            LOAD_TIMEOUT,
        )?;
        host.model_path = Some(path);
        self.host = Some(host);
        Ok(())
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
        let host = self.host.as_mut().expect("loaded");
        let result = host.call(
            |id| Request::Generate {
                id,
                messages,
                max_tokens: Some(max_tokens),
            },
            TIMEOUT,
        );
        match result {
            Ok(r) => Ok(r.text.unwrap_or_default()),
            Err(e) => {
                // A hung or crashed host is replaced on the next call.
                self.host = None;
                Err(e)
            }
        }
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
