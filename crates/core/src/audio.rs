//! Microphone capture, converted to 16 kHz mono f32 as Whisper expects.
//! The input stream is only open while recording, so macOS shows the
//! microphone indicator exactly while Sayglyph listens.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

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

/// No new audio for this long while recording means the input device is
/// gone (unplugged, switched off, taken by another app) even when the
/// system reported no error.
pub const STALL_AFTER: Duration = Duration::from_secs(3);
/// A device may take longer to deliver its first audio (a Bluetooth headset
/// switching to its microphone profile).
pub const FIRST_AUDIO_WITHIN: Duration = Duration::from_secs(6);

/// Watches the recorded sample count for a device that stopped delivering.
#[derive(Debug, Clone, Copy)]
pub struct Stall {
    len: usize,
    since: Instant,
}

impl Stall {
    pub fn new(now: Instant) -> Self {
        Self { len: 0, since: now }
    }

    /// Notes `len` samples recorded at `now`; true once nothing new arrived
    /// for [`STALL_AFTER`].
    pub fn stalled(&mut self, len: usize, now: Instant) -> bool {
        if len != self.len {
            self.len = len;
            self.since = now;
            return false;
        }
        let limit = if self.len == 0 {
            FIRST_AUDIO_WITHIN
        } else {
            STALL_AFTER
        };
        now.saturating_duration_since(self.since) >= limit
    }
}

/// Whether a stream error means the device is gone and the recording must
/// end. Glitches (xruns), an automatic reroute to the new default device and
/// a refused real-time priority keep it going; a device that stops
/// delivering without a fatal error is caught by [`Stall`].
pub fn ends_recording(kind: cpal::ErrorKind) -> bool {
    use cpal::ErrorKind as K;
    matches!(
        kind,
        K::DeviceNotAvailable
            | K::StreamInvalidated
            | K::HostUnavailable
            | K::PermissionDenied
            | K::ResourceExhausted
            | K::Other
    )
}

/// Plays a recording into the buffer in real time instead of a microphone
/// (test hooks only: end-to-end and soak tests).
struct Replay {
    stop: Arc<AtomicBool>,
    join: JoinHandle<()>,
    /// Samples the thread has not played when it is stopped.
    rest: Arc<Mutex<Vec<f32>>>,
}

#[derive(Default)]
pub struct Recorder {
    stream: Option<Stream>,
    replay: Option<Replay>,
    buffer: Arc<Mutex<Vec<f32>>>,
    channels: u16,
    rate: u32,
    pub level: Level,
    /// Set by the stream's error callback (device disconnected …).
    failure: Arc<Mutex<Option<String>>>,
    stall: Option<Stall>,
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
        if self.is_recording() {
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
        *self.failure.lock().unwrap() = None;
        self.stall = Some(Stall::new(Instant::now()));
        let failure = Arc::clone(&self.failure);
        let err = move |e: cpal::Error| {
            if ends_recording(e.kind()) {
                log::error!("audio stream error: {e}");
                failure.lock().unwrap().get_or_insert_with(|| e.to_string());
            } else {
                log::debug!("audio stream: {e}");
            }
        };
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

    /// Starts "recording" `samples` (16 kHz mono): a thread appends them in
    /// real time, as a microphone would deliver them, so live text and the
    /// level meter work as in a dictation. [`Recorder::stop`] returns the
    /// whole recording even when stopped early. For the test hooks
    /// (`SAYGLYPH_TEST_AUDIO`): end-to-end and soak tests.
    pub fn start_replay(&mut self, samples: Vec<f32>) -> Result<()> {
        if self.is_recording() {
            return Ok(());
        }
        self.channels = 1;
        self.rate = TARGET_RATE;
        self.buffer.lock().unwrap().clear();
        *self.failure.lock().unwrap() = None;
        self.stall = None;
        let stop = Arc::new(AtomicBool::new(false));
        let rest = Arc::new(Mutex::new(Vec::new()));
        let (buf, level, stop2, rest2) = (
            Arc::clone(&self.buffer),
            self.level.clone(),
            Arc::clone(&stop),
            Arc::clone(&rest),
        );
        let join = std::thread::Builder::new()
            .name("sayglyph-replay".into())
            .spawn(move || {
                const CHUNK: usize = TARGET_RATE as usize / 50; // 20 ms
                let start = Instant::now();
                let mut pos = 0;
                while pos < samples.len() {
                    if stop2.load(Ordering::Relaxed) {
                        *rest2.lock().unwrap() = samples[pos..].to_vec();
                        return;
                    }
                    let end = (pos + CHUNK).min(samples.len());
                    push(&buf, &level, samples[pos..end].iter().copied());
                    pos = end;
                    let due = Duration::from_secs_f64(pos as f64 / TARGET_RATE as f64);
                    std::thread::sleep(due.saturating_sub(start.elapsed()));
                }
            })
            .context("start the replay thread")?;
        self.replay = Some(Replay { stop, join, rest });
        Ok(())
    }

    /// Ends a replay; with `keep_rest` the part not played yet is appended.
    fn end_replay(&mut self, keep_rest: bool) {
        if let Some(r) = self.replay.take() {
            r.stop.store(true, Ordering::Relaxed);
            let _ = r.join.join();
            if keep_rest {
                let rest = std::mem::take(&mut *r.rest.lock().unwrap());
                self.buffer.lock().unwrap().extend(rest);
            }
        }
    }

    /// Why the input device stopped during this recording, if it did: the
    /// system reported a stream error, or no audio arrived for
    /// [`STALL_AFTER`]. Called regularly by the engine while recording.
    pub fn failure(&mut self) -> Option<String> {
        if let Some(e) = self.failure.lock().unwrap().clone() {
            return Some(e);
        }
        let len = self.buffer.lock().unwrap().len();
        let stall = self.stall.as_mut()?;
        stall
            .stalled(len, Instant::now())
            .then(|| "the input device delivers no audio".to_string())
    }

    /// Stops and returns 16 kHz mono samples.
    pub fn stop(&mut self) -> Vec<f32> {
        self.stream = None;
        self.stall = None;
        self.end_replay(true);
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
        self.stall = None;
        self.end_replay(false);
        self.level.set(0.0);
        self.buffer.lock().unwrap().clear();
    }

    pub fn is_recording(&self) -> bool {
        self.stream.is_some() || self.replay.is_some()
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

/// Level (RMS) of each 30 ms frame.
fn frame_levels(samples: &[f32]) -> Vec<f32> {
    samples
        .chunks(480)
        .map(|f| (f.iter().map(|s| s * s).sum::<f32>() / f.len() as f32).sqrt())
        .collect()
}

/// Share of 30 ms frames above a speech energy threshold. Used to skip
/// recognition of pure silence (where Whisper tends to hallucinate).
/// Speech from a quiet microphone can stay below it: [`quiet_speech_gain`].
pub fn speech_ratio(samples: &[f32]) -> f32 {
    let frames = frame_levels(samples);
    if frames.is_empty() {
        return 0.0;
    }
    let loud = frames.iter().filter(|&&r| r > 0.006).count();
    loud as f32 / frames.len() as f32
}

/// For a recording below the threshold of [`speech_ratio`]: the gain that
/// brings it to a normal level if it sounds like quiet speech, `None` if it
/// is silence, steady noise or a few clicks.
///
/// Speech stands out from the recording's own background, in stretches of
/// at least 120 ms. Hum and hiss keep one level, and a click is shorter.
pub fn quiet_speech_gain(samples: &[f32]) -> Option<f32> {
    /// Below this even a silent room of a normal microphone is louder.
    const FAINTEST: f32 = 0.0008;
    /// How far above the background speech must be (about 10 dB).
    const ABOVE: f32 = 3.0;
    const STRETCH: usize = 4;
    /// At least 0.3 s of such stretches.
    const ENOUGH: usize = 10;
    const TARGET: f32 = 0.05;
    const MAX_GAIN: f32 = 32.0;

    let levels = frame_levels(samples);
    let mut sorted = levels.clone();
    sorted.sort_unstable_by(f32::total_cmp);
    let background = *sorted.get(sorted.len() / 10)?;
    let threshold = (background * ABOVE).max(FAINTEST);
    let mut speech: Vec<f32> = levels
        .chunk_by(|a, b| (*a > threshold) == (*b > threshold))
        .filter(|c| c[0] > threshold && c.len() >= STRETCH)
        .flatten()
        .copied()
        .collect();
    if speech.len() < ENOUGH {
        return None;
    }
    speech.sort_unstable_by(f32::total_cmp);
    let loud = speech[speech.len() * 9 / 10];
    let peak = samples.iter().fold(0.0f32, |p, s| p.max(s.abs()));
    // Never clip, never make it quieter.
    Some((TARGET / loud).min(0.9 / peak).clamp(1.0, MAX_GAIN))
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

    /// `secs` of noise at `level` (RMS), the same on every run.
    fn noise(secs: f32, level: f32) -> Vec<f32> {
        let mut x = 0x2545_F491u32;
        (0..(secs * 16_000.0) as usize)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                (x as f32 / u32::MAX as f32 - 0.5) * 12f32.sqrt() * level
            })
            .collect()
    }

    /// Syllables of 0.2 s with pauses of 0.1 s over background noise.
    fn syllables(level: f32, background: f32) -> Vec<f32> {
        noise(4.0, background)
            .into_iter()
            .enumerate()
            .map(|(i, n)| {
                let on = i % 4_800 < 3_200;
                n + if on {
                    (i as f32 * 0.08).sin() * level * 1.414
                } else {
                    0.0
                }
            })
            .collect()
    }

    #[test]
    fn quiet_speech_is_found_and_raised() {
        for (level, background) in [(0.005, 0.0005), (0.002, 0.0003), (0.0015, 0.0)] {
            let s = syllables(level, background);
            assert!(speech_ratio(&s) < 0.02, "{level}: would not need this");
            let gain = quiet_speech_gain(&s).expect("quiet speech");
            let raised: Vec<f32> = s.iter().map(|v| v * gain).collect();
            assert!(speech_ratio(&raised) > 0.3, "{level}: gain {gain}");
            assert!(raised.iter().all(|v| v.abs() <= 0.9 + 1e-3));
        }
    }

    #[test]
    fn silence_noise_and_clicks_are_not_quiet_speech() {
        assert_eq!(quiet_speech_gain(&[]), None);
        assert_eq!(quiet_speech_gain(&vec![0.0; 48_000]), None);
        for level in [0.0002, 0.001, 0.003, 0.005] {
            assert_eq!(quiet_speech_gain(&noise(4.0, level)), None, "{level}");
        }
        // Mains hum.
        let hum: Vec<f32> = (0..64_000)
            .map(|i| (i as f32 * 50.0 * std::f32::consts::TAU / 16_000.0).sin() * 0.004)
            .collect();
        assert_eq!(quiet_speech_gain(&hum), None);
        // Typing: 40 ms clicks, four a second.
        let mut typing = noise(5.0, 0.0004);
        for (i, v) in typing.iter_mut().enumerate() {
            if i % 4_000 < 640 {
                *v *= 12.0;
            }
        }
        assert_eq!(quiet_speech_gain(&typing), None);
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

    #[test]
    fn a_device_that_stops_delivering_counts_as_stalled() {
        let t0 = Instant::now();
        let mut s = Stall::new(t0);
        // Waiting for the first audio takes longer.
        assert!(!s.stalled(0, t0 + STALL_AFTER));
        assert!(s.stalled(0, t0 + FIRST_AUDIO_WITHIN));
        assert!(!s.stalled(480, t0 + FIRST_AUDIO_WITHIN));
        let t1 = t0 + FIRST_AUDIO_WITHIN;
        assert!(!s.stalled(480, t1 + STALL_AFTER / 2));
        assert!(!s.stalled(960, t1 + STALL_AFTER));
        assert!(!s.stalled(960, t1 + STALL_AFTER + STALL_AFTER / 2));
        assert!(s.stalled(960, t1 + STALL_AFTER * 2));
        // A clock that goes backwards never stalls.
        assert!(!s.stalled(960, t0));
    }

    #[test]
    fn only_fatal_stream_errors_end_a_recording() {
        use cpal::ErrorKind as K;
        for k in [
            K::DeviceNotAvailable,
            K::StreamInvalidated,
            K::HostUnavailable,
            K::PermissionDenied,
        ] {
            assert!(ends_recording(k), "{k:?}");
        }
        for k in [
            K::Xrun,
            K::DeviceChanged,
            K::RealtimeDenied,
            K::DeviceBusy,
            K::BackendError,
        ] {
            assert!(!ends_recording(k), "{k:?}");
        }
    }

    #[test]
    fn a_stream_error_ends_the_recording_with_its_reason() {
        let mut r = Recorder::default();
        assert_eq!(r.failure(), None);
        r.stall = Some(Stall::new(Instant::now()));
        assert_eq!(r.failure(), None);
        *r.failure.lock().unwrap() = Some("device not available".into());
        assert_eq!(r.failure().as_deref(), Some("device not available"));
        // A stalled stream without an error is reported, too.
        *r.failure.lock().unwrap() = None;
        r.stall = Some(Stall {
            len: 5,
            since: Instant::now() - STALL_AFTER * 2,
        });
        r.buffer.lock().unwrap().extend([0.0; 5]);
        assert!(r.failure().unwrap().contains("no audio"));
        // Stopping ends the watch.
        r.stop();
        assert_eq!(r.failure(), None);
    }

    #[test]
    fn a_replay_plays_in_real_time_and_stop_returns_all_of_it() {
        let samples: Vec<f32> = (0..TARGET_RATE as usize * 2)
            .map(|i| (i as f32 * 0.01).sin() * 0.2)
            .collect();
        let mut r = Recorder::default();
        r.start_replay(samples.clone()).unwrap();
        assert!(r.is_recording());
        // A second start while running changes nothing.
        r.start_replay(Vec::new()).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let so_far = r.seconds();
        assert!(so_far > 0.1 && so_far < 1.5, "{so_far}");
        assert!(r.level.get() > 0.0);
        assert!(!r.snapshot(10).is_empty());
        assert_eq!(r.failure(), None);
        let out = r.stop();
        assert!(!r.is_recording());
        assert_eq!(out, samples);

        // Cancel drops everything, including what was not played yet.
        r.start_replay(samples.clone()).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        r.cancel();
        assert!(!r.is_recording());
        assert!(r.stop().is_empty());

        // A short recording plays to its end on its own.
        r.start_replay(vec![0.1; 800]).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(r.seconds(), 0.05);
        assert_eq!(r.stop(), vec![0.1; 800]);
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
