//! Speech to text with whisper.cpp (Metal on Apple Silicon), optionally with
//! Silero voice activity detection so silence is skipped, or with NVIDIA
//! Parakeet through sherpa-onnx (feature `parakeet`, see `stt_parakeet`).
//! Which model recognises a dictation is decided in [`crate::speech`].

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result, anyhow};
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperVadParams,
};

/// Whether this build has the Parakeet engine (feature `parakeet`).
pub const PARAKEET_BUILD: bool = cfg!(feature = "parakeet");

/// Whisper's encoder window: 1500 frames of 20 ms (30 s).
const FULL_AUDIO_CTX: usize = 1500;

enum Backend {
    Whisper {
        ctx: WhisperContext,
        vad_model: Option<PathBuf>,
    },
    #[cfg(feature = "parakeet")]
    Parakeet(crate::stt_parakeet::Parakeet),
}

pub struct Transcriber {
    backend: Backend,
    /// The model that recognises.
    pub model_id: String,
    threads: usize,
    /// The speech-model setting this was loaded for, with the plan.
    loaded_for: Option<(String, crate::speech::Plan)>,
    /// With Parakeet and "auto": the Whisper model for other languages,
    /// loaded the first time it is needed.
    standby: Option<(
        &'static crate::models::ModelInfo,
        OnceLock<Option<Box<Transcriber>>>,
    )>,
}

/// Threads for whisper.cpp's CPU work.
pub fn default_threads() -> usize {
    threads_for(
        std::thread::available_parallelism().map_or(4, |n| n.get()),
        crate::gpu::available(),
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
    /// The Whisper model on standby recognised it: Parakeet's text was in
    /// a language Parakeet does not know ("auto").
    pub fell_back: bool,
}

impl Transcriber {
    pub fn load(model_id: &str, model: &Path, vad_model: Option<PathBuf>) -> Result<Self> {
        Self::load_with(model_id, model, vad_model, crate::gpu::available())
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
        let load = |gpu: bool| -> Result<Self> {
            let mut params = WhisperContextParameters::default();
            params.use_gpu(gpu);
            let ctx = WhisperContext::new_with_params(path, params)
                .with_context(|| format!("load speech model {model_id}"))?;
            Ok(Self {
                backend: Backend::Whisper {
                    ctx,
                    vad_model: vad_model.clone(),
                },
                model_id: model_id.to_string(),
                threads: default_threads(),
                loaded_for: None,
                standby: None,
            })
        };
        // A graphics card found at run time has to prove itself: load the
        // model and recognise a second of silence, which also builds the
        // shaders before the first dictation.
        if gpu && let Some(d) = crate::gpu::device() {
            let tried = crate::gpu::trial(|| {
                anyhow::ensure!(sayglyph_gpu::enable(&d.id()), "no Vulkan loader");
                let t = load(true)?;
                t.warm_up()?;
                Ok(t)
            });
            match tried {
                Ok(t) => return Ok(t),
                Err(e) => log::warn!("{}: {e:#}; the processor recognises", d.name),
            }
        }
        load(gpu && crate::gpu::BUILT_IN)
    }

    /// Recognises a second of silence and ignores the result.
    fn warm_up(&self) -> Result<()> {
        match &self.backend {
            Backend::Whisper { ctx, .. } => {
                let silence = vec![0.0; crate::audio::TARGET_RATE as usize];
                let opts = Options {
                    language: Some("en".into()),
                    ..Options::default()
                };
                self.whisper(ctx, None, &silence, &opts, Some(&AtomicBool::new(false)))
                    .map(drop)
            }
            #[cfg(feature = "parakeet")]
            Backend::Parakeet(_) => Ok(()),
        }
    }

    /// Loads a Parakeet model from its folder. It runs on the processor, with
    /// the thread count of CPU-only builds.
    #[cfg(feature = "parakeet")]
    pub fn load_parakeet(model_id: &str, dir: &Path) -> Result<Self> {
        let threads = threads_for(
            std::thread::available_parallelism().map_or(4, |n| n.get()),
            false,
        );
        let p = crate::stt_parakeet::Parakeet::load(dir, threads)
            .with_context(|| format!("load speech model {model_id}"))?;
        Ok(Self {
            backend: Backend::Parakeet(p),
            model_id: model_id.to_string(),
            threads,
            loaded_for: None,
            standby: None,
        })
    }

    /// Without the feature there is no Parakeet engine.
    #[cfg(not(feature = "parakeet"))]
    pub fn load_parakeet(model_id: &str, _dir: &Path) -> Result<Self> {
        anyhow::bail!("this build of Sayglyph has no Parakeet engine ({model_id})")
    }

    /// Overrides the CPU thread count of whisper.cpp (measurements).
    pub fn set_threads(&mut self, threads: usize) {
        self.threads = threads.max(1);
    }

    /// Loads what recognises for the speech-model setting `selected` and
    /// the dictation language ([`crate::speech::plan`]); `allowed` is the
    /// organisation's model rule, for the Whisper model standing in.
    pub fn load_configured(
        selected: &str,
        language: &str,
        allowed: impl Fn(&crate::models::ModelInfo) -> bool,
    ) -> Result<Self> {
        let plan = crate::speech::plan(selected, language, crate::models::installed, allowed)?;
        Self::load_plan(selected, plan)
    }

    /// Loads the models of `plan`, made for the setting `selected`.
    pub fn load_plan(selected: &str, plan: crate::speech::Plan) -> Result<Self> {
        if let Some(why) = plan.instead {
            log::info!(
                "{selected}: {} recognises instead ({why:?})",
                plan.primary.id
            );
        }
        let mut t = Self::load_model(plan.primary)?;
        t.standby = plan.fallback.map(|m| (m, OnceLock::new()));
        t.loaded_for = Some((selected.to_string(), plan));
        Ok(t)
    }

    /// Whether this was loaded for `selected` and would load the same
    /// models for `plan` (the engine reloads otherwise).
    pub fn serves(&self, selected: &str, plan: &crate::speech::Plan) -> bool {
        self.loaded_for
            .as_ref()
            .is_some_and(|(s, p)| s == selected && p == plan)
    }

    /// Why another model recognises than the chosen one, if it does.
    pub fn instead(&self) -> Option<crate::speech::Fallback> {
        self.loaded_for.as_ref().and_then(|(_, p)| p.instead)
    }

    /// Loads one installed speech model and, for Whisper, the VAD model.
    fn load_model(info: &crate::models::ModelInfo) -> Result<Self> {
        anyhow::ensure!(
            info.kind == crate::models::Kind::Speech,
            "{} is not a speech model",
            info.id
        );
        anyhow::ensure!(
            crate::models::installed(info),
            "speech model {} is not installed",
            info.id
        );
        // The SHA-256 is checked before anything is loaded (cached while
        // the files are unchanged); a VAD model that fails is left out.
        let path = crate::models::verified_path(info)?;
        if info.engine == crate::models::Engine::Parakeet {
            return Self::load_parakeet(info.id, &path);
        }
        let vad = crate::models::find(crate::models::VAD)
            .ok()
            .filter(|m| crate::models::installed(m))
            .and_then(|m| {
                crate::models::verified_path(m)
                    .map_err(|e| log::warn!("{e:#}"))
                    .ok()
            });
        Self::load(info.id, &path, vad)
    }

    /// The Whisper model on standby, loaded now if it is not yet.
    pub fn standby(&self) -> Option<&Transcriber> {
        let (info, cell) = self.standby.as_ref()?;
        cell.get_or_init(|| match Self::load_model(info) {
            Ok(t) => Some(Box::new(t)),
            Err(e) => {
                log::warn!("standby speech model: {e:#}");
                None
            }
        })
        .as_deref()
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
        if samples.len() < crate::audio::TARGET_RATE as usize * 3 / 10 {
            return Ok(Transcript::default());
        }
        // A quiet microphone: raised to a normal level, because the voice
        // activity detection would miss it too.
        let raised: Vec<f32>;
        let samples = if crate::audio::speech_ratio(samples) >= 0.02 {
            samples
        } else if let Some(gain) = crate::audio::quiet_speech_gain(samples) {
            raised = samples.iter().map(|s| s * gain).collect();
            &raised
        } else {
            return Ok(Transcript::default());
        };
        match &self.backend {
            Backend::Whisper { ctx, vad_model } => {
                self.whisper(ctx, vad_model.as_deref(), samples, opts, partial)
            }
            #[cfg(feature = "parakeet")]
            Backend::Parakeet(p) => self.parakeet(p, samples, opts, partial),
        }
    }

    /// Parakeet: no prompt (the dictionary is applied to the text
    /// afterwards), no forced language. Long audio is recognised in pieces
    /// cut at pauses ([`crate::speech::pieces`]); a live-text pass is one
    /// piece and cannot be aborted, but takes a fraction of a second.
    #[cfg(feature = "parakeet")]
    fn parakeet(
        &self,
        p: &crate::stt_parakeet::Parakeet,
        samples: &[f32],
        opts: &Options,
        partial: Option<&AtomicBool>,
    ) -> Result<Transcript> {
        use crate::speech::{Verdict, judge, pieces};
        if partial.is_some_and(|a| a.load(Ordering::Relaxed)) {
            return Ok(Transcript::default());
        }
        // The second shortcut's language may be one Parakeet does not know.
        if let Some(l) = opts.language.as_deref()
            && !crate::models::PARAKEET_LANGUAGES.contains(&l)
        {
            if partial.is_some() {
                return Ok(Transcript::default());
            }
            return self
                .standby()
                .ok_or_else(|| {
                    anyhow!(
                        "Parakeet does not recognise {}; download a Whisper model",
                        crate::lang::name(l)
                    )
                })?
                .transcribe(samples, opts);
        }
        let slices: Vec<&[f32]> = if partial.is_some() {
            vec![samples]
        } else {
            pieces(samples).into_iter().map(|r| &samples[r]).collect()
        };
        let raw = p.recognise(&slices)?.join(" ");
        let mut text = crate::text::tidy(&raw);
        if crate::text::is_hallucination(&text) {
            text.clear();
        }
        let language = match &opts.language {
            Some(l) => Some(l.clone()),
            // Nothing from a second or more of speech: most likely a
            // language Parakeet does not know (Turkish came out empty).
            None if text.is_empty() && samples.len() < crate::audio::TARGET_RATE as usize => None,
            None => match judge(&text) {
                Verdict::Keep(l) if !text.is_empty() => l.map(str::to_string),
                Verdict::Keep(_) | Verdict::Other => {
                    if partial.is_none()
                        && let Some(w) = self.standby()
                    {
                        let mut t = w.transcribe(samples, opts)?;
                        t.fell_back = true;
                        return Ok(t);
                    }
                    None
                }
            },
        };
        Ok(Transcript {
            text,
            language,
            fell_back: false,
        })
    }

    fn whisper(
        &self,
        ctx: &WhisperContext,
        vad_model: Option<&Path>,
        samples: &[f32],
        opts: &Options,
        partial: Option<&AtomicBool>,
    ) -> Result<Transcript> {
        let mut state = ctx.create_state().context("create whisper state")?;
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
        } else if let Some(vad) = vad_model.and_then(Path::to_str) {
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
        Ok(Transcript {
            text,
            language,
            fell_back: false,
        })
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
