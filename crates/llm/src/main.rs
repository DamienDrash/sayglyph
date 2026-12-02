//! `sayglyph-llm`: a small process that hosts a local GGUF model with
//! llama.cpp (Metal on Apple Silicon; CPU, or Vulkan/CUDA when built with the
//! feature, on Windows and Linux).
//!
//! It lives in its own process for three reasons: whisper.cpp and llama.cpp
//! each bundle their own copy of ggml and must not be linked into one binary;
//! a crash or out-of-memory in the model cannot take the app down; and the
//! memory of a large model is returned to the system when the host exits.
//!
//! Protocol: one JSON object per line on stdin, one per line on stdout.
//! The host opens no files other than the model and no network sockets.

use std::io::{BufRead, Write};
use std::num::NonZeroU32;
use std::time::Instant;

use anyhow::{Context, Result, anyhow, bail};
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::{LlamaChatMessage, LlamaModel};
use llama_cpp_2::sampling::LlamaSampler;
use serde::{Deserialize, Serialize};

/// Upper bound on prompt plus answer; dictation clean-up needs far less.
const MAX_CTX: u32 = 8192;
const MAX_NEW_TOKENS: u32 = 2048;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Request {
    Ping {
        id: u64,
    },
    Load {
        id: u64,
        model: String,
        ctx: Option<u32>,
    },
    Generate {
        id: u64,
        messages: Vec<Message>,
        max_tokens: Option<u32>,
    },
}

#[derive(Deserialize)]
struct Message {
    role: String,
    content: String,
}

#[derive(Serialize, Default)]
struct Response {
    id: u64,
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ms: Option<u128>,
}

struct Loaded {
    model: LlamaModel,
    ctx_len: u32,
}

fn main() -> Result<()> {
    if std::env::args().any(|a| a == "--version") {
        println!("sayglyph-llm {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    llama_cpp_2::send_logs_to_tracing(llama_cpp_2::LogOptions::default().with_logs_enabled(false));
    let backend = LlamaBackend::init().context("init llama backend")?;
    let mut loaded: Option<Loaded> = None;

    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let resp = match serde_json::from_str::<Request>(&line) {
            Err(e) => Response {
                error: Some(format!("bad request: {e}")),
                ..Default::default()
            },
            Ok(Request::Ping { id }) => Response {
                id,
                ok: true,
                ..Default::default()
            },
            Ok(Request::Load { id, model, ctx }) => {
                let started = Instant::now();
                match load(&backend, &model, ctx) {
                    Ok(l) => {
                        loaded = Some(l);
                        Response {
                            id,
                            ok: true,
                            ms: Some(started.elapsed().as_millis()),
                            ..Default::default()
                        }
                    }
                    Err(e) => Response {
                        id,
                        error: Some(format!("{e:#}")),
                        ..Default::default()
                    },
                }
            }
            Ok(Request::Generate {
                id,
                messages,
                max_tokens,
            }) => match &loaded {
                None => Response {
                    id,
                    error: Some("no model loaded".into()),
                    ..Default::default()
                },
                Some(l) => {
                    let started = Instant::now();
                    match generate(
                        &backend,
                        l,
                        &messages,
                        max_tokens.unwrap_or(512).min(MAX_NEW_TOKENS),
                    ) {
                        Ok((text, tokens)) => Response {
                            id,
                            ok: true,
                            text: Some(text),
                            tokens: Some(tokens),
                            ms: Some(started.elapsed().as_millis()),
                            ..Default::default()
                        },
                        Err(e) => Response {
                            id,
                            error: Some(format!("{e:#}")),
                            ..Default::default()
                        },
                    }
                }
            },
        };
        serde_json::to_writer(&mut stdout, &resp)?;
        stdout.write_all(b"\n")?;
        stdout.flush()?;
    }
    Ok(())
}

fn load(backend: &LlamaBackend, path: &str, ctx: Option<u32>) -> Result<Loaded> {
    let params = LlamaModelParams::default().with_n_gpu_layers(u32::MAX);
    let model = LlamaModel::load_from_file(backend, path, &params)
        .map_err(|e| anyhow!("load {path}: {e}"))?;
    Ok(Loaded {
        model,
        ctx_len: ctx.unwrap_or(4096).clamp(512, MAX_CTX),
    })
}

fn generate(
    backend: &LlamaBackend,
    l: &Loaded,
    messages: &[Message],
    max_tokens: u32,
) -> Result<(String, u32)> {
    let model = &l.model;
    let template = model
        .chat_template(None)
        .map_err(|e| anyhow!("chat template: {e}"))?;
    let chat = messages
        .iter()
        .map(|m| LlamaChatMessage::new(m.role.clone(), m.content.clone()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| anyhow!("message: {e}"))?;
    let prompt = model
        .apply_chat_template(&template, &chat, true)
        .map_err(|e| anyhow!("apply chat template: {e}"))?;

    let vocab = model.vocab();
    let tokens = vocab.tokenize(prompt.as_bytes(), false, true);
    if tokens.len() as u32 + max_tokens > l.ctx_len {
        bail!("prompt too long ({} tokens)", tokens.len());
    }
    let ctx_params = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(l.ctx_len))
        .with_n_batch(l.ctx_len);
    let mut ctx = model
        .new_context(backend, ctx_params)
        .map_err(|e| anyhow!("context: {e}"))?;

    let mut batch = LlamaBatch::new(l.ctx_len as usize, 1);
    let last = tokens.len() - 1;
    for (i, t) in tokens.iter().enumerate() {
        batch.add(*t, i as i32, &[0], i == last)?;
    }
    ctx.decode(&mut batch)
        .map_err(|e| anyhow!("decode prompt: {e}"))?;

    // Greedy decoding: clean-up must be deterministic and faithful.
    let mut sampler = LlamaSampler::chain_simple([LlamaSampler::greedy()]);
    let mut pos = tokens.len() as i32;
    let mut out = Vec::new();
    let mut produced = 0;
    while produced < max_tokens {
        let token = sampler.sample(&ctx, batch.n_tokens() - 1);
        sampler.accept(token);
        if vocab.is_eog(token) {
            break;
        }
        out.extend(vocab.token_to_piece(token, false, None));
        produced += 1;
        batch.clear();
        batch.add(token, pos, &[0], true)?;
        pos += 1;
        ctx.decode(&mut batch).map_err(|e| anyhow!("decode: {e}"))?;
    }
    Ok((strip_think(&String::from_utf8_lossy(&out)), produced))
}

/// Removes a `<think>…</think>` block that reasoning models may emit.
fn strip_think(s: &str) -> String {
    let s = match (s.find("<think>"), s.find("</think>")) {
        (Some(a), Some(b)) if b > a => format!("{}{}", &s[..a], &s[b + "</think>".len()..]),
        _ => s.to_string(),
    };
    s.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::strip_think;

    #[test]
    fn strips_reasoning_block() {
        assert_eq!(strip_think("<think>\n\n</think>\n\nHallo."), "Hallo.");
        assert_eq!(strip_think("Hallo."), "Hallo.");
    }
}
