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

    /// The last `secs` seconds recorded so far as 16 kHz mono, without
    /// stopping (live text).
    pub fn snapshot(&self, secs: usize) -> Vec<f32> {
        let ch = self.channels.max(1) as usize;
        let raw = {
            let b = self.buffer.lock().unwrap();
            let want = secs * self.rate.max(1) as usize * ch;
            // Whole frames only, so channels stay in step.
            let start = b.len().saturating_sub(want) / ch * ch;
            b[start..b.len() / ch * ch].to_vec()
        };
        resample_linear(&downmix(&raw, ch as u16), self.rate.max(1), TARGET_RATE)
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
    let mut reader =
        hound::WavReader::open(path).with_context(|| format!("open {}", path.display()))?;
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
    fn snapshot_keeps_the_last_seconds_in_whole_frames() {
        let r = Recorder {
            channels: 2,
            rate: 48_000,
            ..Recorder::default()
        };
        // 3 s of stereo at 48 kHz: left 1.0, right 0.0, plus half a frame.
        {
            let mut b = r.buffer.lock().unwrap();
            for _ in 0..48_000 * 3 {
                b.extend([1.0, 0.0]);
            }
            b.push(1.0);
        }
        let s = r.snapshot(2);
        assert_eq!(s.len(), 32_000);
        assert!(s.iter().all(|&v| (v - 0.5).abs() < 1e-6));
        assert_eq!(r.snapshot(10).len(), 48_000);
        // Recording goes on: nothing was taken out.
        assert_eq!(r.buffer.lock().unwrap().len(), 48_000 * 6 + 1);
        assert_eq!(Recorder::default().snapshot(5), Vec::<f32>::new());
    }

    #[test]
    fn silence_has_no_speech() {
        assert_eq!(speech_ratio(&vec![0.0; 16_000]), 0.0);
        let tone: Vec<f32> = (0..16_000).map(|i| (i as f32 * 0.05).sin() * 0.1).collect();
        assert!(speech_ratio(&tone) > 0.9);
        assert_eq!(speech_ratio(&[]), 0.0);
    }

    #[test]
    fn mono_and_same_rate_pass_through() {
        assert_eq!(downmix(&[0.1, 0.2], 1), vec![0.1, 0.2]);
        assert_eq!(downmix(&[0.1, 0.2], 0), vec![0.1, 0.2]);
        assert_eq!(
            resample_linear(&[0.5, 0.25], 16_000, 16_000),
            vec![0.5, 0.25]
        );
        assert!(resample_linear(&[], 48_000, 16_000).is_empty());
        // Upsampling interpolates between neighbours and repeats the last sample.
        assert_eq!(
            resample_linear(&[0.0, 1.0], 8_000, 16_000),
            vec![0.0, 0.5, 1.0, 1.0]
        );
    }

    #[test]
    fn captured_samples_set_the_level() {
        let buf = Mutex::new(Vec::new());
        let level = Level::default();
        assert_eq!(level.get(), 0.0);
        push(&buf, &level, [0.1f32, -0.1, 0.1, -0.1].into_iter());
        assert!((level.get() - 0.6).abs() < 1e-6, "{}", level.get());
        // Loud input is clamped to the top of the meter; an empty chunk keeps the level.
        push(&buf, &level, [1.0f32; 4].into_iter());
        assert_eq!(level.get(), 1.0);
        push(&buf, &level, std::iter::empty());
        assert_eq!(level.get(), 1.0);
        assert_eq!(buf.lock().unwrap().len(), 8);
    }

    #[test]
    fn stop_returns_16_khz_mono_and_cancel_discards() {
        let mut r = Recorder::default();
        assert!(!r.is_recording());
        // As a 48 kHz stereo device would deliver one second.
        r.channels = 2;
        r.rate = 48_000;
        r.buffer
            .lock()
            .unwrap()
            .extend((0..96_000).map(|i| (i % 2) as f32));
        assert_eq!(r.seconds(), 1.0);
        r.level.set(0.7);
        let out = r.stop();
        assert_eq!(out.len(), 16_000);
        assert!(out.iter().all(|&s| s == 0.5));
        assert_eq!(r.level.get(), 0.0);
        assert_eq!(r.seconds(), 0.0);

        r.buffer.lock().unwrap().extend([0.3; 100]);
        r.level.set(0.4);
        r.cancel();
        assert_eq!(r.seconds(), 0.0);
        assert_eq!(r.level.get(), 0.0);
        assert!(r.stop().is_empty());
    }

    #[test]
    fn stop_without_a_device_config_does_not_divide_by_zero() {
        let mut r = Recorder::default();
        r.buffer.lock().unwrap().extend([0.25; 10]);
        assert_eq!(r.seconds(), 10.0);
        assert_eq!(r.stop().len(), 160_000);
    }

    fn write_wav(path: &std::path::Path, spec: hound::WavSpec, samples: &[f32]) {
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        for &s in samples {
            match spec.sample_format {
                hound::SampleFormat::Float => w.write_sample(s).unwrap(),
                hound::SampleFormat::Int => w
                    .write_sample((s * ((1i32 << (spec.bits_per_sample - 1)) as f32)) as i32)
                    .unwrap(),
            }
        }
        w.finalize().unwrap();
    }

    #[test]
    fn wav_files_are_read_as_16_khz_mono() {
        let dir = tempfile::tempdir().unwrap();
        let int = dir.path().join("int.wav");
        write_wav(
            &int,
            hound::WavSpec {
                channels: 2,
                sample_rate: 32_000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
            &[0.5, 0.0].repeat(32_000),
        );
        let s = read_wav(&int).unwrap();
        assert_eq!(s.len(), 16_000);
        assert!(s.iter().all(|&v| (v - 0.25).abs() < 1e-3), "{}", s[0]);

        let float = dir.path().join("float.wav");
        write_wav(
            &float,
            hound::WavSpec {
                channels: 1,
                sample_rate: 16_000,
                bits_per_sample: 32,
                sample_format: hound::SampleFormat::Float,
            },
            &[0.125; 1600],
        );
        assert_eq!(read_wav(&float).unwrap(), vec![0.125; 1600]);

        let missing = dir.path().join("missing.wav");
        let err = read_wav(&missing).unwrap_err();
        assert!(format!("{err:#}").contains("missing.wav"), "{err:#}");
        std::fs::write(&missing, b"not a wav file").unwrap();
        assert!(read_wav(&missing).is_err());
    }

    /// Listing devices needs no permission and must not fail without a sound card
    /// (CI machines); the default device, if any, comes first.
    #[test]
    fn device_list_works_without_hardware() {
        let names = input_devices();
        let default = cpal::default_host()
            .default_input_device()
            .and_then(|d| device_name(&d));
        assert_eq!(names.first(), default.as_ref());
    }
}
