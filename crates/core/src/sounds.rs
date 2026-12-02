//! Short system sounds for start, stop, cancel and error.
//!
//! macOS plays the system sounds (NSSound). Windows and Linux have no
//! comparable named set everywhere, so Sayglyph synthesises short, quiet
//! tones on the default output device with the audio stack it already uses
//! (cpal): rising for start, falling for stop, one low tone for cancel, two
//! for an error.

#[derive(Debug, Clone, Copy)]
pub enum Cue {
    Start,
    Stop,
    Cancel,
    Error,
}

#[cfg(target_os = "macos")]
pub fn play(cue: Cue) {
    use objc2_app_kit::NSSound;
    use objc2_foundation::NSString;
    let name = match cue {
        Cue::Start => "Tink",
        Cue::Stop => "Pop",
        Cue::Cancel => "Bottle",
        Cue::Error => "Basso",
    };
    if let Some(sound) = NSSound::soundNamed(&NSString::from_str(name)) {
        sound.setVolume(0.35);
        sound.play();
    }
}

/// Tones of a cue: (frequency in Hz, duration in ms); 0 Hz is a pause.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn tones(cue: Cue) -> &'static [(f32, u32)] {
    match cue {
        Cue::Start => &[(880.0, 45), (1318.5, 70)],
        Cue::Stop => &[(1318.5, 45), (880.0, 70)],
        Cue::Cancel => &[(523.3, 90)],
        Cue::Error => &[(311.1, 90), (0.0, 50), (311.1, 120)],
    }
}

/// Mono samples of a cue at `rate`, with short fades so nothing clicks.
#[cfg_attr(target_os = "macos", allow(dead_code))]
fn render(cue: Cue, rate: u32) -> Vec<f32> {
    const VOLUME: f32 = 0.18;
    let mut out = Vec::new();
    for &(freq, ms) in tones(cue) {
        let n = (rate as u64 * u64::from(ms) / 1000) as usize;
        let fade = (rate as usize / 200).max(1).min(n / 2).max(1);
        for i in 0..n {
            let env = (i.min(n - 1 - i) as f32 / fade as f32).min(1.0);
            let t = i as f32 / rate as f32;
            out.push(if freq > 0.0 {
                (t * freq * std::f32::consts::TAU).sin() * VOLUME * env
            } else {
                0.0
            });
        }
    }
    out
}

#[cfg(not(target_os = "macos"))]
pub fn play(cue: Cue) {
    // Never block the dictation on the audio device.
    let _ = std::thread::Builder::new()
        .name("sayglyph-sound".into())
        .spawn(move || {
            if let Err(e) = output::play(cue) {
                log::debug!("sound: {e:#}");
            }
        });
}

#[cfg(not(target_os = "macos"))]
mod output {
    use std::sync::{Arc, Mutex};

    use anyhow::{Context, Result, anyhow};
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{FromSample, SampleFormat, SizedSample};

    use super::{Cue, render};

    fn stream<T: SizedSample + FromSample<f32>>(
        dev: &cpal::Device,
        config: &cpal::StreamConfig,
        samples: Arc<Mutex<std::vec::IntoIter<f32>>>,
    ) -> Result<cpal::Stream> {
        let channels = usize::from(config.channels.max(1));
        Ok(dev.build_output_stream(
            *config,
            move |out: &mut [T], _: &_| {
                let mut it = samples.lock().unwrap_or_else(|e| e.into_inner());
                for frame in out.chunks_mut(channels) {
                    let v = it.next().unwrap_or(0.0);
                    for s in frame {
                        *s = T::from_sample(v);
                    }
                }
            },
            |e| log::debug!("sound stream: {e}"),
            None,
        )?)
    }

    pub fn play(cue: Cue) -> Result<()> {
        let dev = cpal::default_host()
            .default_output_device()
            .ok_or_else(|| anyhow!("no output device"))?;
        let supported = dev.default_output_config().context("output config")?;
        let config: cpal::StreamConfig = supported.config();
        let rate = config.sample_rate;
        let samples = render(cue, rate);
        let ms = samples.len() as u64 * 1000 / u64::from(rate.max(1));
        let it = Arc::new(Mutex::new(samples.into_iter()));
        let s = match supported.sample_format() {
            SampleFormat::F32 => stream::<f32>(&dev, &config, it)?,
            SampleFormat::I16 => stream::<i16>(&dev, &config, it)?,
            SampleFormat::I32 => stream::<i32>(&dev, &config, it)?,
            SampleFormat::U16 => stream::<u16>(&dev, &config, it)?,
            other => return Err(anyhow!("unsupported sample format {other:?}")),
        };
        s.play()?;
        std::thread::sleep(std::time::Duration::from_millis(ms + 80));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cues_are_short_and_quiet() {
        for cue in [Cue::Start, Cue::Stop, Cue::Cancel, Cue::Error] {
            let s = render(cue, 48_000);
            let ms = s.len() * 1000 / 48_000;
            assert!((50..=300).contains(&ms), "{cue:?} {ms} ms");
            assert!(s.iter().all(|v| v.abs() <= 0.18 + 1e-6));
            // Fades: no click at either end.
            assert!(s[0].abs() < 0.01 && s[s.len() - 1].abs() < 0.01);
        }
    }
}
