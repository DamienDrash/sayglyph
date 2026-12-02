//! Speech to text with whisper.cpp (Metal on Apple Silicon), optionally with
//! Silero voice activity detection so silence is skipped.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperVadParams,
};

pub struct Transcriber {
    ctx: WhisperContext,
    vad_model: Option<PathBuf>,
    pub model_id: String,
}

#[derive(Debug, Clone, Default)]
pub struct Options {
    /// ISO code such as "de"; `None` detects the language.
    pub language: Option<String>,
    /// Names and terms (dictionary) passed as the initial prompt.
    pub vocabulary: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Transcript {
    pub text: String,
    /// Detected or forced language code.
    pub language: Option<String>,
}

impl Transcriber {
    pub fn load(model_id: &str, model: &Path, vad_model: Option<PathBuf>) -> Result<Self> {
        whisper_rs::install_logging_hooks();
        let path = model
            .to_str()
            .ok_or_else(|| anyhow!("model path is not UTF-8"))?;
        let ctx = WhisperContext::new_with_params(path, WhisperContextParameters::default())
            .with_context(|| format!("load speech model {model_id}"))?;
        Ok(Self {
            ctx,
            vad_model,
            model_id: model_id.to_string(),
        })
    }

    /// Loads the configured model and, if installed, the VAD model.
    pub fn load_configured(model_id: &str) -> Result<Self> {
        let info = crate::models::find(model_id)?;
        anyhow::ensure!(
            info.kind == crate::models::Kind::Speech,
            "{model_id} is not a speech model"
        );
        anyhow::ensure!(
            crate::models::installed(info),
            "speech model {model_id} is not installed"
        );
        // The SHA-256 is checked before anything is loaded (cached while
        // the files are unchanged); a VAD model that fails is left out.
        let path = crate::models::verified_path(info)?;
        let vad = crate::models::find(crate::models::VAD)
            .ok()
            .filter(|m| crate::models::installed(m))
            .and_then(|m| {
                crate::models::verified_path(m)
                    .map_err(|e| log::warn!("{e:#}"))
                    .ok()
            });
        Self::load(model_id, &path, vad)
    }

    /// Transcribes 16 kHz mono samples.
    pub fn transcribe(&self, samples: &[f32], opts: &Options) -> Result<Transcript> {
        // Under 0.3 s or without any speech energy there is nothing to
        // recognise; Whisper would only hallucinate.
        if samples.len() < crate::audio::TARGET_RATE as usize * 3 / 10
            || crate::audio::speech_ratio(samples) < 0.02
        {
            return Ok(Transcript::default());
        }
        let mut state = self.ctx.create_state().context("create whisper state")?;
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        let lang = opts.language.as_deref().unwrap_or("auto");
        params.set_language(Some(lang));
        let prompt = opts.vocabulary.join(", ");
        if !prompt.is_empty() {
            params.set_initial_prompt(&prompt);
        }
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
        params.set_n_threads(threads as i32);
        params.set_no_context(true);
        params.set_suppress_blank(true);
        params.set_no_timestamps(true);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_special(false);
        params.set_print_timestamps(false);
        if let Some(vad) = self.vad_model.as_deref().and_then(Path::to_str) {
            params.set_vad_model_path(Some(vad));
            params.enable_vad(true);
            let mut vp = WhisperVadParams::new();
            vp.set_threshold(0.5);
            params.set_vad_params(vp);
        }

        state.full(params, samples).context("speech recognition")?;
        let mut text = String::new();
        for i in 0..state.full_n_segments() {
            if let Some(seg) = state.get_segment(i) {
                text.push_str(seg.to_str().unwrap_or_default());
            }
        }
        let language = if lang == "auto" {
            whisper_rs::get_lang_str(state.full_lang_id_from_state()).map(str::to_string)
        } else {
            Some(lang.to_string())
        };
        let mut text = crate::text::tidy(&text);
        if crate::text::is_hallucination(&text) {
            text.clear();
        }
        Ok(Transcript { text, language })
    }
}
