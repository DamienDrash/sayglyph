//! Speech to text with whisper.cpp (Metal on Apple Silicon).

use std::path::Path;

use anyhow::{Context, Result, anyhow};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

pub struct Transcriber {
    ctx: WhisperContext,
}

#[derive(Debug, Clone, Default)]
pub struct Options {
    /// ISO code such as "de" or "en"; `None` lets Whisper detect it.
    pub language: Option<String>,
    /// Vocabulary hint (names, jargon) passed as the initial prompt.
    pub vocabulary: Option<String>,
}

impl Transcriber {
    pub fn load(model: &Path) -> Result<Self> {
        // Route whisper.cpp/ggml output into `log` instead of stderr.
        whisper_rs::install_logging_hooks();
        let path = model
            .to_str()
            .ok_or_else(|| anyhow!("model path is not UTF-8"))?;
        let ctx = WhisperContext::new_with_params(path, WhisperContextParameters::default())
            .with_context(|| format!("load whisper model {path}"))?;
        Ok(Self { ctx })
    }

    /// Transcribes 16 kHz mono samples.
    pub fn transcribe(&self, samples: &[f32], opts: &Options) -> Result<String> {
        // Under 0.3 s there is nothing useful to recognise; Whisper tends to
        // hallucinate on near-empty input.
        if samples.len() < crate::audio::TARGET_RATE as usize * 3 / 10 {
            return Ok(String::new());
        }
        let mut state = self.ctx.create_state().context("create whisper state")?;
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_language(Some(opts.language.as_deref().unwrap_or("auto")));
        if let Some(v) = opts.vocabulary.as_deref().filter(|v| !v.is_empty()) {
            params.set_initial_prompt(v);
        }
        params.set_n_threads(std::thread::available_parallelism().map_or(4, |n| n.get()) as i32);
        params.set_no_context(true);
        params.set_suppress_blank(true);
        params.set_no_timestamps(true);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_special(false);
        params.set_print_timestamps(false);

        state.full(params, samples).context("whisper inference")?;
        let mut text = String::new();
        for i in 0..state.full_n_segments() {
            if let Some(seg) = state.get_segment(i) {
                text.push_str(seg.to_str().unwrap_or_default());
            }
        }
        Ok(crate::text::tidy(&text))
    }
}
