//! Microphone capture, converted to 16 kHz mono f32 as Whisper expects.

use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, anyhow};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};

pub const TARGET_RATE: u32 = 16_000;

/// Captures from the default input device between [`Recorder::start`] and
/// [`Recorder::stop`]. The stream is only open while recording, so the
/// microphone indicator is off when idle.
#[derive(Default)]
pub struct Recorder {
    stream: Option<Stream>,
    buffer: Arc<Mutex<Vec<f32>>>,
    channels: u16,
    rate: u32,
}

impl Recorder {
    pub fn start(&mut self) -> Result<()> {
        if self.stream.is_some() {
            return Ok(());
        }
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or_else(|| anyhow!("no input device"))?;
        let supported = device
            .default_input_config()
            .context("query default input config")?;
        self.channels = supported.channels();
        self.rate = supported.sample_rate();
        let config = supported.config();
        self.buffer.lock().unwrap().clear();
        let buf = Arc::clone(&self.buffer);
        let err = |e| log::error!("audio stream error: {e}");

        let stream = match supported.sample_format() {
            SampleFormat::F32 => device.build_input_stream(
                config,
                move |d: &[f32], _: &_| buf.lock().unwrap().extend_from_slice(d),
                err,
                None,
            )?,
            SampleFormat::I16 => device.build_input_stream(
                config,
                move |d: &[i16], _: &_| {
                    buf.lock()
                        .unwrap()
                        .extend(d.iter().map(|&s| s as f32 / i16::MAX as f32))
                },
                err,
                None,
            )?,
            SampleFormat::I32 => device.build_input_stream(
                config,
                move |d: &[i32], _: &_| {
                    buf.lock()
                        .unwrap()
                        .extend(d.iter().map(|&s| s as f32 / i32::MAX as f32))
                },
                err,
                None,
            )?,
            other => return Err(anyhow!("unsupported sample format {other:?}")),
        };
        stream.play().context("start input stream")?;
        self.stream = Some(stream);
        Ok(())
    }

    /// Stops recording and returns 16 kHz mono samples.
    pub fn stop(&mut self) -> Vec<f32> {
        self.stream = None; // dropping closes the device
        let raw = std::mem::take(&mut *self.buffer.lock().unwrap());
        let mono = downmix(&raw, self.channels.max(1));
        resample_linear(&mono, self.rate.max(1), TARGET_RATE)
    }

    pub fn is_recording(&self) -> bool {
        self.stream.is_some()
    }
}

pub fn downmix(interleaved: &[f32], channels: u16) -> Vec<f32> {
    let ch = channels as usize;
    if ch == 1 {
        return interleaved.to_vec();
    }
    interleaved
        .chunks_exact(ch)
        .map(|f| f.iter().sum::<f32>() / ch as f32)
        .collect()
}

/// Linear resampling; good enough for speech recognition input.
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
}
