//! Microphone capture, converted to 16 kHz mono f32 as Whisper expects.
//! The input stream is only open while recording, so macOS shows the
//! microphone indicator exactly while Sayglyph listens.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, anyhow};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};

pub const TARGET_RATE: u32 = 16_000;

/// Names of the available input devices; the first is the system default.
pub fn input_devices() -> Vec<String> {
    let host = cpal::default_host();
    let default = host.default_input_device().and_then(|d| device_name(&d));
    let mut names: Vec<String> = host
        .input_devices()
        .map(|it| it.filter_map(|d| device_name(&d)).collect())
        .unwrap_or_default();
    if let Some(def) = default {
        names.retain(|n| *n != def);
        names.insert(0, def);
    }
    names
}

#[allow(deprecated)]
fn device_name(d: &cpal::Device) -> Option<String> {
    d.description().ok().map(|desc| desc.name().to_string())
}

/// Shared live input level (0.0–1.0) for the overlay meter.
#[derive(Clone, Default)]
pub struct Level(Arc<AtomicU32>);

impl Level {
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
    fn set(&self, v: f32) {
        self.0.store(v.to_bits(), Ordering::Relaxed);
    }
}

#[derive(Default)]
pub struct Recorder {
    stream: Option<Stream>,
    buffer: Arc<Mutex<Vec<f32>>>,
    channels: u16,
    rate: u32,
    pub level: Level,
}

fn push(buf: &Mutex<Vec<f32>>, level: &Level, samples: impl Iterator<Item = f32>) {
    let mut b = buf.lock().unwrap();
    let start = b.len();
    b.extend(samples);
    let chunk = &b[start..];
    if !chunk.is_empty() {
        let rms = (chunk.iter().map(|s| s * s).sum::<f32>() / chunk.len() as f32).sqrt();
        // Speech RMS is roughly 0.01–0.2; spread it over the meter.
        level.set((rms * 6.0).clamp(0.0, 1.0));
    }
}

impl Recorder {
    /// Opens the named device (or the default) and starts capturing.
    pub fn start(&mut self, device: Option<&str>) -> Result<()> {
        if self.stream.is_some() {
            return Ok(());
        }
        let host = cpal::default_host();
        let dev = match device {
            Some(name) => host
                .input_devices()?
                .find(|d| device_name(d).as_deref() == Some(name))
                .or_else(|| {
                    log::warn!("input device {name} not found, using default");
                    host.default_input_device()
                }),
            None => host.default_input_device(),
        }
        .ok_or_else(|| anyhow!("no microphone found"))?;
        let supported = dev.default_input_config().context("query microphone")?;
        self.channels = supported.channels();
        self.rate = supported.sample_rate();
        let config = supported.config();
        self.buffer.lock().unwrap().clear();
        let err = |e| log::error!("audio stream error: {e}");
        let (buf, level) = (Arc::clone(&self.buffer), self.level.clone());

        let stream = match supported.sample_format() {
            SampleFormat::F32 => dev.build_input_stream(
                config,
                move |d: &[f32], _: &_| push(&buf, &level, d.iter().copied()),
                err,
                None,
            )?,
            SampleFormat::I16 => dev.build_input_stream(
                config,
                move |d: &[i16], _: &_| {
                    push(&buf, &level, d.iter().map(|&s| s as f32 / i16::MAX as f32))
                },
                err,
                None,
            )?,
            SampleFormat::I32 => dev.build_input_stream(
                config,
                move |d: &[i32], _: &_| {
                    push(&buf, &level, d.iter().map(|&s| s as f32 / i32::MAX as f32))
                },
                err,
                None,
            )?,
            other => return Err(anyhow!("unsupported sample format {other:?}")),
        };
        stream.play().context("start microphone")?;
        self.stream = Some(stream);
        Ok(())
    }

    /// Stops and returns 16 kHz mono samples.
    pub fn stop(&mut self) -> Vec<f32> {
        self.stream = None;
        self.level.set(0.0);
        let raw = std::mem::take(&mut *self.buffer.lock().unwrap());
        let mono = downmix(&raw, self.channels.max(1));
        resample_linear(&mono, self.rate.max(1), TARGET_RATE)
    }

    /// Stops and discards everything recorded.
    pub fn cancel(&mut self) {
        self.stream = None;
        self.level.set(0.0);
        self.buffer.lock().unwrap().clear();
    }

    pub fn is_recording(&self) -> bool {
        self.stream.is_some()
    }

    /// Seconds recorded so far.
    pub fn seconds(&self) -> f32 {
        let n = self.buffer.lock().unwrap().len();
        n as f32 / (self.rate.max(1) as f32 * self.channels.max(1) as f32)
    }
}

pub fn downmix(interleaved: &[f32], channels: u16) -> Vec<f32> {
    let ch = channels as usize;
    if ch <= 1 {
        return interleaved.to_vec();
    }
    interleaved
        .chunks_exact(ch)
        .map(|f| f.iter().sum::<f32>() / ch as f32)
        .collect()
}

/// Linear resampling; sufficient for speech recognition input.
pub fn resample_linear(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.is_empty() {
        return input.to_vec();
    }
    let ratio = from as f64 / to as f64;
    let out_len = (input.len() as f64 / ratio).floor() as usize;
    (0..out_len)
        .map(|i| {
            let pos = i as f64 * ratio;
            let idx = pos as usize;
            let frac = (pos - idx as f64) as f32;
            let a = input[idx];
            let b = *input.get(idx + 1).unwrap_or(&a);
            a + (b - a) * frac
        })
        .collect()
}

/// Share of 30 ms frames above a speech energy threshold. Used to skip
/// recognition of pure silence (where Whisper tends to hallucinate).
pub fn speech_ratio(samples: &[f32]) -> f32 {
    const FRAME: usize = 480;
    let frames: Vec<f32> = samples
        .chunks(FRAME)
        .map(|f| (f.iter().map(|s| s * s).sum::<f32>() / f.len() as f32).sqrt())
        .collect();
    if frames.is_empty() {
        return 0.0;
    }
    let loud = frames.iter().filter(|&&r| r > 0.006).count();
    loud as f32 / frames.len() as f32
}

/// Reads a WAV file and returns 16 kHz mono samples.
pub fn read_wav(path: &std::path::Path) -> Result<Vec<f32>> {
    let mut reader = hound::WavReader::open(path)
        .with_context(|| format!("open {}", path.display()))?;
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
    let mono = downmix(&raw, spec.channels);
    Ok(resample_linear(&mono, spec.sample_rate, TARGET_RATE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downmix_averages_channels() {
        assert_eq!(downmix(&[1.0, 0.0, 0.5, 0.5], 2), vec![0.5, 0.5]);
    }

    #[test]
    fn resample_halves_length() {
        let input: Vec<f32> = (0..48_000).map(|i| i as f32).collect();
        let out = resample_linear(&input, 48_000, 16_000);
        assert_eq!(out.len(), 16_000);
        assert_eq!(out[1], 3.0);
    }

    #[test]
    fn silence_has_no_speech() {
        assert_eq!(speech_ratio(&vec![0.0; 16_000]), 0.0);
        let tone: Vec<f32> = (0..16_000).map(|i| (i as f32 * 0.05).sin() * 0.1).collect();
        assert!(speech_ratio(&tone) > 0.9);
    }
}
