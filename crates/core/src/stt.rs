//! Speech to text with whisper.cpp (Metal on Apple Silicon), optionally with
//! Silero voice activity detection so silence is skipped.

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result, anyhow};
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperVadParams,
};

/// Whether this build recognises speech on a GPU: Metal on macOS, Vulkan or
/// CUDA where those features are compiled in. A Vulkan build without a
/// working driver still falls back to the CPU at run time.
pub const GPU_BUILD: bool = cfg!(any(
    target_os = "macos",
    feature = "vulkan",
    feature = "cuda"
));

/// Whisper's encoder window: 1500 frames of 20 ms (30 s).
const FULL_AUDIO_CTX: usize = 1500;

pub struct Transcriber {
    ctx: WhisperContext,
    vad_model: Option<PathBuf>,
    pub model_id: String,
    threads: usize,
}

/// Threads for whisper.cpp's CPU work.
pub fn default_threads() -> usize {
    threads_for(
        std::thread::available_parallelism().map_or(4, |n| n.get()),
        GPU_BUILD,
    )
}

/// With a GPU the CPU threads only feed it: all logical cores up to 8. On
/// the processor alone, ggml's threads wait for each other at every step, so
/// one thread too many (a second thread on a hyper-threaded core, a core
/// busy with something else) costs far more than one too few: half the
/// logical cores (the physical cores on most x86 laptops), at least 4 where
/// there are 4, at most 8. Measured in docs/research/2026-12-02-latency.md.
fn threads_for(logical: usize, gpu: bool) -> usize {
    let logical = logical.max(1);
    if gpu {
        logical.min(8)
    } else {
        (logical / 2).max(4).min(logical).min(8)
    }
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
        Self::load_with(model_id, model, vad_model, GPU_BUILD)
    }

    /// Like [`Transcriber::load`]; `gpu: false` keeps everything on the CPU
    /// (measurements of CPU-only platforms on a Mac).
    pub fn load_with(
        model_id: &str,
        model: &Path,
        vad_model: Option<PathBuf>,
        gpu: bool,
    ) -> Result<Self> {
        whisper_rs::install_logging_hooks();
        let path = model
            .to_str()
            .ok_or_else(|| anyhow!("model path is not UTF-8"))?;
        let mut params = WhisperContextParameters::default();
        params.use_gpu(gpu && GPU_BUILD);
        let ctx = WhisperContext::new_with_params(path, params)
            .with_context(|| format!("load speech model {model_id}"))?;
        Ok(Self {
            ctx,
            vad_model,
            model_id: model_id.to_string(),
            threads: default_threads(),
        })
    }

    /// Overrides the CPU thread count (measurements).
    pub fn set_threads(&mut self, threads: usize) {
        self.threads = threads.max(1);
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
        self.run(samples, opts, None)
    }

    /// A quick, display-only pass over the audio recorded so far (live
    /// text): the encoder only covers the audio there is instead of a full
    /// 30 s window, and no VAD model is loaded. Returns early with whatever
    /// was recognised when `abort` is set (the recording ended). Never used
    /// for the text that is inserted.
    pub fn transcribe_partial(
        &self,
        samples: &[f32],
        opts: &Options,
        abort: &AtomicBool,
    ) -> Result<Transcript> {
        self.run(samples, opts, Some(abort))
    }

    fn run(
        &self,
        samples: &[f32],
        opts: &Options,
        partial: Option<&AtomicBool>,
    ) -> Result<Transcript> {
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
        params.set_n_threads(self.threads as i32);
        params.set_no_context(true);
        params.set_suppress_blank(true);
        params.set_no_timestamps(true);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_special(false);
        params.set_print_timestamps(false);
        if let Some(abort) = partial {
            params.set_audio_ctx(partial_audio_ctx(samples.len()) as i32);
            params.set_single_segment(true);
            // One decode, no retries at higher temperatures: a pass must
            // stay short, and its text is only shown.
            params.set_temperature_inc(0.0);
            // A short encoder window makes Whisper repeat its last sentence;
            // about six tokens per second of audio is plenty for speech.
            let secs = samples.len() / crate::audio::TARGET_RATE as usize;
            params.set_max_tokens((secs * 6 + 16) as i32);
            // SAFETY: whisper.cpp only calls the callback during `full`
            // below, and `abort` outlives that call. The safe wrapper of
            // whisper-rs would leak one boxed closure per pass.
            unsafe {
                params.set_abort_callback(Some(abort_requested));
                params.set_abort_callback_user_data(abort as *const AtomicBool as *mut c_void);
            }
        } else if let Some(vad) = self.vad_model.as_deref().and_then(Path::to_str) {
            params.set_vad_model_path(Some(vad));
            params.enable_vad(true);
            let mut vp = WhisperVadParams::new();
            vp.set_threshold(0.5);
            params.set_vad_params(vp);
        }

        let result = state.full(params, samples);
        if partial.is_some_and(|a| a.load(Ordering::Relaxed)) {
            return Ok(Transcript::default());
        }
        result.context("speech recognition")?;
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

unsafe extern "C" fn abort_requested(user_data: *mut c_void) -> bool {
    // SAFETY: set to a live `&AtomicBool` in `Transcriber::run`.
    unsafe { (*(user_data as *const AtomicBool)).load(Ordering::Relaxed) }
}

/// Encoder frames for `samples` of 16 kHz audio plus one second of margin,
/// rounded up to 64 (a GPU-friendly size), at most the full window. Whisper
/// pads every input to 30 s; for live text only the audio there is counts.
fn partial_audio_ctx(samples: usize) -> usize {
    let frames = samples / 320 + 50;
    frames
        .div_ceil(64)
        .saturating_mul(64)
        .clamp(64, FULL_AUDIO_CTX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_threads_leave_room() {
        assert_eq!(threads_for(10, true), 8);
        assert_eq!(threads_for(2, false), 2);
        assert_eq!(threads_for(4, false), 4);
        assert_eq!(threads_for(8, false), 4);
        assert_eq!(threads_for(12, false), 6);
        assert_eq!(threads_for(32, false), 8);
    }

    #[test]
    fn partial_window_covers_the_audio_only() {
        assert_eq!(partial_audio_ctx(0), 64);
        // 4 s = 200 frames + 50 margin → 256.
        assert_eq!(partial_audio_ctx(16_000 * 4), 256);
        assert_eq!(partial_audio_ctx(16_000 * 60), FULL_AUDIO_CTX);
    }
}
