//! Latency measurement from WAV files: the time from the end of a recording
//! until the text is ready, split into recognition and clean-up, without a
//! microphone and without inserting anything. Results feed
//! docs/research/2026-12-02-latency.md.
//!
//! ```text
//! cargo run --release -p sayglyph-core --example latency -- \
//!     [--model whisper-large-v3-turbo-q5] [--file model.bin] [--cpu] [--threads N] [--runs 3] \
//!     [--cleanup] [--llm qwen2.5-1.5b] [--live | --partial] [--language de] a.wav b.wav …
//! ```
//!
//! Parakeet (`--model parakeet-tdt-0.6b-v3-int8`) needs a build with
//! `--features parakeet` and always runs on the processor.
//! `--cpu` keeps whisper.cpp off the GPU (a stand-in for CPU-only Windows and
//! Linux builds); `--cleanup` adds the built-in language model as in a
//! dictation; `--live` plays each file in real time and runs live-text passes
//! while it "records", then measures the final pass as the engine does;
//! `--partial` times one live-text pass over (the last 10 s of) each file.
//! Models come from the normal model folder (`SAYGLYPH_HOME` overrides it).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use sayglyph_core::live::{self, Cadence};
use sayglyph_core::settings::{Category, CleanupLevel, Settings, Style};
use sayglyph_core::stt::{self, Transcriber};
use sayglyph_core::{audio, gpu, llm::Llm, models, pipeline};

struct Args {
    model: String,
    /// A model file outside the catalogue (`--model` then only names it).
    file: Option<PathBuf>,
    cpu: bool,
    threads: Option<usize>,
    runs: usize,
    cleanup: bool,
    /// Clean-up model id (default: the settings default).
    llm: Option<String>,
    live: bool,
    /// Time live-text passes over each whole file instead (display quality).
    partial: bool,
    language: Option<String>,
    files: Vec<PathBuf>,
}

fn args() -> Result<Args> {
    let mut a = Args {
        model: models::default_speech(gpu::available()).into(),
        file: None,
        cpu: false,
        threads: None,
        runs: 3,
        cleanup: false,
        llm: None,
        live: false,
        partial: false,
        language: None,
        files: Vec::new(),
    };
    let mut it = std::env::args().skip(1);
    while let Some(x) = it.next() {
        match x.as_str() {
            "--model" => a.model = it.next().context("--model needs a value")?,
            "--file" => a.file = Some(it.next().context("--file")?.into()),
            "--cpu" => a.cpu = true,
            "--threads" => a.threads = Some(it.next().context("--threads")?.parse()?),
            "--runs" => a.runs = it.next().context("--runs")?.parse()?,
            "--cleanup" => a.cleanup = true,
            "--llm" => {
                a.cleanup = true;
                a.llm = Some(it.next().context("--llm")?);
            }
            "--live" => a.live = true,
            "--partial" => a.partial = true,
            "--language" => a.language = Some(it.next().context("--language")?),
            f if !f.starts_with("--") => a.files.push(f.into()),
            other => bail!("unknown option {other}"),
        }
    }
    if a.files.is_empty() {
        bail!("no WAV files given");
    }
    Ok(a)
}

fn median(mut v: Vec<u128>) -> u128 {
    v.sort_unstable();
    v[v.len() / 2]
}

fn main() -> Result<()> {
    let a = args()?;
    let path = match &a.file {
        Some(f) => f.clone(),
        None => models::verified_path(models::find(&a.model)?)?,
    };
    let vad = models::find(models::VAD)
        .ok()
        .filter(|m| models::installed(m))
        .and_then(|m| models::path(m).ok());
    let t0 = Instant::now();
    let parakeet = models::find(&a.model).is_ok_and(|m| m.engine == models::Engine::Parakeet);
    let mut t = if parakeet {
        Transcriber::load_parakeet(&a.model, &path)?
    } else {
        Transcriber::load_with(&a.model, &path, vad, !a.cpu)?
    };
    if let Some(n) = a.threads {
        t.set_threads(n);
    }
    let t = Arc::new(t);
    eprintln!(
        "model {} loaded in {} ms (gpu: {}, threads: {})",
        a.model,
        t0.elapsed().as_millis(),
        !a.cpu && gpu::available(),
        a.threads.unwrap_or_else(stt::default_threads)
    );
    let opts = stt::Options {
        language: a.language.clone(),
        vocabulary: Vec::new(),
    };
    let mut settings = Settings::default();
    if let Some(model) = &a.llm {
        settings.llm = sayglyph_core::settings::LlmProvider::Builtin {
            model: model.clone(),
        };
    }
    let mut llm = Llm::default();
    if a.cleanup {
        llm.warm_up(&settings.llm)?;
    }
    println!("file\taudio_s\tstt_ms\tllm_ms\ttotal_ms\tlive_passes\tlive_ms\ttext");
    for f in &a.files {
        let samples = audio::read_wav(f)?;
        let audio_s = samples.len() as f32 / audio::TARGET_RATE as f32;
        // Warm-up: the first pass allocates GPU buffers.
        t.transcribe(&samples, &opts)?;
        let (mut stt_ms, mut llm_ms, mut total_ms) = (Vec::new(), Vec::new(), Vec::new());
        let (mut passes, mut pass_ms) = (0usize, Vec::new());
        let mut last_text = String::new();
        for _ in 0..a.runs {
            let live_run = a.live.then(|| simulate_live(&t, &samples, &opts));
            let released = Instant::now();
            let tr = if a.partial {
                let w = live::window(&samples);
                let mut tr = t.transcribe_partial(w, &opts, &AtomicBool::new(false))?;
                tr.text = live::tail(&tr.text);
                tr
            } else {
                t.transcribe(&samples, &opts)?
            };
            let s_ms = released.elapsed().as_millis();
            if let Some(run) = live_run {
                let (n, ms) = run.finish();
                passes += n;
                pass_ms.extend(ms);
            }
            let mut l_ms = 0;
            let mut text = tr.text.clone();
            if a.cleanup && !tr.text.is_empty() {
                let provider = settings.llm.clone();
                let out = pipeline::clean(
                    &pipeline::Input {
                        raw: &tr.text,
                        level: CleanupLevel::Full,
                        style: Style::Casual,
                        category: Category::Other,
                        language: tr.language.as_deref(),
                        app_name: None,
                        dictionary: &[],
                        snippets: &[],
                        context_terms: &[],
                    },
                    &mut |m| llm.complete(&provider, m, 1024),
                );
                l_ms = out.llm_ms as u128;
                text = out.text;
            }
            stt_ms.push(s_ms);
            llm_ms.push(l_ms);
            total_ms.push(released.elapsed().as_millis());
            last_text = text;
        }
        let live_avg = if pass_ms.is_empty() {
            0
        } else {
            pass_ms.iter().sum::<u128>() / pass_ms.len() as u128
        };
        println!(
            "{}\t{audio_s:.1}\t{}\t{}\t{}\t{}\t{}\t{}",
            f.file_name().unwrap_or_default().to_string_lossy(),
            median(stt_ms),
            median(llm_ms),
            median(total_ms),
            passes / a.runs.max(1),
            live_avg,
            last_text
        );
    }
    Ok(())
}

struct LiveRun {
    abort: Arc<AtomicBool>,
    join: std::thread::JoinHandle<(usize, Vec<u128>)>,
}

impl LiveRun {
    fn finish(self) -> (usize, Vec<u128>) {
        self.abort.store(true, Ordering::Relaxed);
        self.join.join().unwrap_or_default()
    }
}

/// Plays `samples` in real time: blocks for their duration while a second
/// thread runs live passes on the audio "recorded" so far, as the engine
/// does. Returns at the moment of release, with the abort flag set.
fn simulate_live(t: &Arc<Transcriber>, samples: &[f32], opts: &stt::Options) -> LiveRun {
    let abort = Arc::new(AtomicBool::new(false));
    let start = Instant::now();
    let duration = Duration::from_secs_f32(samples.len() as f32 / audio::TARGET_RATE as f32);
    let (t2, abort2, all, opts) = (
        Arc::clone(t),
        Arc::clone(&abort),
        samples.to_vec(),
        opts.clone(),
    );
    let join = std::thread::spawn(move || {
        let mut cadence = Cadence::default();
        let mut ms = Vec::new();
        while !abort2.load(Ordering::Relaxed) {
            let now = start.elapsed();
            if !cadence.due(now) {
                std::thread::sleep(Duration::from_millis(20));
                continue;
            }
            let n = ((now.as_secs_f32() * audio::TARGET_RATE as f32) as usize).min(all.len());
            let window = live::window(&all[..n]);
            let p0 = Instant::now();
            let _ = t2.transcribe_partial(window, &opts, &abort2);
            let took = p0.elapsed();
            cadence.finished(now, took);
            if !abort2.load(Ordering::Relaxed) {
                ms.push(took.as_millis());
            }
        }
        (ms.len(), ms)
    });
    std::thread::sleep(duration.saturating_sub(start.elapsed()));
    abort.store(true, Ordering::Relaxed);
    LiveRun { abort, join }
}
