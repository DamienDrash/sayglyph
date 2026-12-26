//! `sayglyph-llm`: a small process that hosts a local GGUF model with
//! llama.cpp (Metal on Apple Silicon; on Windows and Linux the CPU, or the
//! graphics card named with `--gpu`).
//!
//! It lives in its own process for three reasons: whisper.cpp and llama.cpp
//! each bundle their own copy of ggml and must not be linked into one binary;
//! a crash or out-of-memory in the model cannot take the app down; and the
//! memory of a large model is returned to the system when the host exits.
//!
//! Protocol: one JSON object per line on stdin, one per line on stdout
//! (`sayglyph-llm-protocol`; lines are bounded, malformed ones get an error).
//! The host opens no files other than the model and no network sockets.

use std::io::Write;
use std::num::NonZeroU32;
use std::time::Instant;

use anyhow::{Context, Result, anyhow, bail};
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::{LlamaChatMessage, LlamaModel};
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::{LlamaBackendDevice, LlamaBackendDeviceType, list_llama_ggml_backend_devices};
use sayglyph_llm_protocol::{Line, MAX_LINE, Message, Request, Response};

/// Upper bound on prompt plus answer; dictation clean-up needs far less.
const MAX_CTX: u32 = 8192;
const MAX_NEW_TOKENS: u32 = 2048;

struct Loaded {
    model: LlamaModel,
    ctx_len: u32,
}

fn main() -> Result<()> {
    if std::env::args().any(|a| a == "--version") {
        println!("sayglyph-llm {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    // The list of Vulkan devices, for the app to choose from. In this process
    // because it loads the graphics drivers.
    if std::env::args().any(|a| a == "--gpu-devices") {
        println!("{}", sayglyph_gpu::encode_devices(&sayglyph_gpu::list()));
        return Ok(());
    }
    // `--gpu <id>`: compute on this device. Before llama.cpp lists its own.
    let gpu = match std::env::args().skip_while(|a| a != "--gpu").nth(1) {
        Some(id) if sayglyph_gpu::enable(&id) => true,
        Some(id) => bail!("graphics card {id} cannot be used"),
        None => cfg!(any(target_os = "macos", feature = "cuda")),
    };
    llama_cpp_2::send_logs_to_tracing(llama_cpp_2::LogOptions::default().with_logs_enabled(false));
    let backend = LlamaBackend::init().context("init llama backend")?;
    // Without this, a card that llama.cpp leaves out would mean the processor,
    // with the settings of a card and nobody told.
    let card = |d: &LlamaBackendDevice| {
        matches!(
            d.device_type,
            LlamaBackendDeviceType::Gpu | LlamaBackendDeviceType::IntegratedGpu
        )
    };
    if gpu && !list_llama_ggml_backend_devices().iter().any(card) {
        bail!("llama.cpp does not use the graphics card");
    }
    let mut loaded: Option<Loaded> = None;

    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    let mut stdout = std::io::stdout().lock();
    loop {
        let resp = match sayglyph_llm_protocol::read_line(&mut input, MAX_LINE)? {
            Line::Eof => break,
            Line::TooLong => Response::error(0, "bad request: line too long"),
            Line::NotUtf8 => Response::error(0, "bad request: not UTF-8"),
            Line::Text(line) if line.trim().is_empty() => continue,
            Line::Text(line) => match sayglyph_llm_protocol::parse_request(&line) {
                Err(e) => Response::error(0, e),
                Ok(req) => handle(&backend, &mut loaded, req, gpu),
            },
        };
        stdout.write_all(sayglyph_llm_protocol::encode(&resp).as_bytes())?;
        stdout.write_all(b"\n")?;
        stdout.flush()?;
    }
    Ok(())
}

fn handle(
    backend: &LlamaBackend,
    loaded: &mut Option<Loaded>,
    req: Request,
    gpu: bool,
) -> Response {
    let started = Instant::now();
    let ms = || Some(started.elapsed().as_millis().min(u64::MAX as u128) as u64);
    match req {
        Request::Ping { id } => Response::ok(id),
        Request::Load { id, model, ctx } => match load(backend, &model, ctx, gpu) {
            Ok(l) => {
                *loaded = Some(l);
                Response {
                    ms: ms(),
                    ..Response::ok(id)
                }
            }
            Err(e) => Response::error(id, format!("{e:#}")),
        },
        Request::Generate {
            id,
            messages,
            max_tokens,
        } => match loaded.as_ref() {
            None => Response::error(id, "no model loaded"),
            Some(l) => match generate(
                backend,
                l,
                &messages,
                max_tokens.unwrap_or(512).min(MAX_NEW_TOKENS),
            ) {
                Ok((text, tokens)) => Response {
                    text: Some(text),
                    tokens: Some(tokens),
                    ms: ms(),
                    ..Response::ok(id)
                },
                Err(e) => Response::error(id, format!("{e:#}")),
            },
        },
    }
}

fn load(backend: &LlamaBackend, path: &str, ctx: Option<u32>, gpu: bool) -> Result<Loaded> {
    // llama-cpp-2 panics on a path that does not exist; answer with an error instead.
    if !std::path::Path::new(path).is_file() {
        bail!("load {path}: no such file");
    }
    let params = LlamaModelParams::default().with_n_gpu_layers(if gpu { u32::MAX } else { 0 });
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
    if tokens.is_empty() {
        bail!("empty prompt");
    }
    if tokens.len() as u64 + u64::from(max_tokens) > u64::from(l.ctx_len) {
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
