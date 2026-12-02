//! Sayglyph: local push-to-talk dictation for macOS.
//!
//! `sayglyph` runs the menu bar app. Hold Fn (🌐), speak, release: the text
//! is transcribed on this Mac and pasted into the focused app.

mod app;

use std::io::Write;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use sayglyph_core::{audio::Recorder, model, stt};

fn main() -> Result<()> {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("info,whisper_rs=warn"),
    )
    .init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [] | ["run"] => app::run(Config::from_env()),
        ["model", "list"] => {
            for m in model::MODELS {
                let state = if model::path(m)?.exists() {
                    "installed"
                } else {
                    ""
                };
                println!("{:<20} {:>6} MB  {state}", m.id, m.size / 1_000_000);
            }
            Ok(())
        }
        ["model", "download"] => download(model::DEFAULT_MODEL),
        ["model", "download", id] => download(id),
        ["transcribe", file] => transcribe_file(file, &Config::from_env()),
        ["try", secs] => try_once(secs.parse()?, &Config::from_env()),
        ["help" | "--help" | "-h"] => {
            print!("{HELP}");
            Ok(())
        }
        _ => bail!("unknown arguments\n\n{HELP}"),
    }
}

const HELP: &str = "\
sayglyph                    run the menu bar app (hold Fn to dictate)
sayglyph model list         list speech models
sayglyph model download [ID] download and verify a model (default large-v3-turbo-q5)
sayglyph try SECONDS        record for SECONDS, print the transcript
sayglyph transcribe FILE    transcribe a WAV file, print the transcript

Environment: SAYGLYPH_MODEL (model id), SAYGLYPH_LANG (de, en, … or auto),
SAYGLYPH_VOCAB (names and terms to recognise, comma separated)
";

#[derive(Debug, Clone)]
pub struct Config {
    pub model: String,
    pub stt: stt::Options,
}

impl Config {
    fn from_env() -> Self {
        let var = |k| std::env::var(k).ok().filter(|v: &String| !v.is_empty());
        Self {
            model: var("SAYGLYPH_MODEL").unwrap_or_else(|| model::DEFAULT_MODEL.into()),
            stt: stt::Options {
                language: var("SAYGLYPH_LANG").filter(|l| l != "auto"),
                vocabulary: var("SAYGLYPH_VOCAB"),
            },
        }
    }

    pub fn load_transcriber(&self) -> Result<stt::Transcriber> {
        let info = model::find(&self.model)?;
        let path = model::path(info)?;
        if !path.exists() {
            bail!(
                "model {} missing; run `sayglyph model download {}`",
                info.id,
                info.id
            );
        }
        stt::Transcriber::load(&path)
    }
}

fn download(id: &str) -> Result<()> {
    let info = model::find(id)?;
    let mut last = 0;
    let path = model::download(info, |done, total| {
        let pct = done * 100 / total.max(1);
        if pct != last {
            last = pct;
            eprint!("\r{} {pct:>3} %", info.id);
            let _ = std::io::stderr().flush();
        }
    })?;
    eprintln!();
    println!("{}", path.display());
    Ok(())
}

fn try_once(secs: u64, cfg: &Config) -> Result<()> {
    let t = cfg.load_transcriber()?;
    let mut rec = Recorder::default();
    eprintln!("recording {secs} s …");
    rec.start()?;
    std::thread::sleep(Duration::from_secs(secs));
    let samples = rec.stop();
    let start = Instant::now();
    let text = t.transcribe(&samples, &cfg.stt)?;
    eprintln!("transcribed in {} ms", start.elapsed().as_millis());
    println!("{text}");
    Ok(())
}

fn transcribe_file(file: &str, cfg: &Config) -> Result<()> {
    let mut reader = hound::WavReader::open(file)?;
    let spec = reader.spec();
    let raw: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader.samples::<f32>().collect::<Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let max = (1i64 << (spec.bits_per_sample - 1)) as f32;
            reader
                .samples::<i32>()
                .map(|s| s.map(|v| v as f32 / max))
                .collect::<Result<_, _>>()?
        }
    };
    let mono = sayglyph_core::audio::downmix(&raw, spec.channels);
    let samples = sayglyph_core::audio::resample_linear(
        &mono,
        spec.sample_rate,
        sayglyph_core::audio::TARGET_RATE,
    );
    let t = cfg.load_transcriber()?;
    let start = Instant::now();
    let text = t.transcribe(&samples, &cfg.stt)?;
    eprintln!(
        "{:.1} s audio transcribed in {} ms",
        samples.len() as f32 / 16_000.0,
        start.elapsed().as_millis()
    );
    println!("{text}");
    Ok(())
}
