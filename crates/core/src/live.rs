//! Live text: while the person speaks, quick recognition passes over the
//! audio recorded so far show the last words in the recording indicator.
//!
//! The passes are display-only. The text that is inserted always comes from
//! the full pass after the key is released, exactly as without live text.
//! A pass runs on its own thread, at most one at a time, and is aborted the
//! moment the recording ends, so the final pass does not wait for it.
//!
//! When it runs: the setting `live_text` is on, and the device is fast
//! enough, which means a GPU build (Metal, Vulkan, CUDA) or a measured
//! real-time factor of the last dictation below [`FAST_RTF`]. A pass slower
//! than [`MAX_PASS`] (a Vulkan build without a driver, a busy machine) turns
//! live text off until the speech model is loaded again.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::audio::TARGET_RATE;
use crate::engine::{Callback, Event};
use crate::stt::{self, Transcriber};

/// The earliest time between the starts of two passes.
pub const EVERY: Duration = Duration::from_millis(1000);
/// The first pass waits for this much audio.
const FIRST_AFTER: Duration = Duration::from_millis(800);
/// Audio per pass: the last seconds only, enough for the words shown.
pub const WINDOW_SECS: usize = 10;
/// A pass slower than this means the device is too slow for live text.
pub const MAX_PASS: Duration = Duration::from_millis(2500);
/// Real-time factor (recognition time / audio time) below which a CPU-only
/// device counts as fast enough.
pub const FAST_RTF: f32 = 0.3;
/// Words and characters shown at most.
pub const MAX_WORDS: usize = 8;
pub const MAX_CHARS: usize = 60;

/// When the next pass may start. Times are offsets from the start of the
/// recording. Waits at least [`EVERY`] between starts and, after a slow pass,
/// half its duration on top, so passes never queue up behind the audio and
/// the GPU stays free most of the time.
#[derive(Debug, Default, Clone)]
pub struct Cadence {
    next: Option<Duration>,
}

impl Cadence {
    pub fn due(&self, now: Duration) -> bool {
        now >= self.next.unwrap_or(FIRST_AFTER)
    }

    pub fn finished(&mut self, started: Duration, took: Duration) {
        self.next = Some((started + EVERY).max(started + took + took / 2));
    }
}

/// The audio for one pass: the last [`WINDOW_SECS`] of `samples`, starting
/// at the quietest 30 ms within the first 1.5 s of that window, so a pass
/// rarely starts in the middle of a word.
pub fn window(samples: &[f32]) -> &[f32] {
    let max = WINDOW_SECS * TARGET_RATE as usize;
    if samples.len() <= max {
        return samples;
    }
    const FRAME: usize = 480;
    let start = samples.len() - max;
    let search = &samples[start..start + TARGET_RATE as usize * 3 / 2];
    let quietest = search
        .as_chunks::<FRAME>()
        .0
        .iter()
        .enumerate()
        .map(|(i, f)| (i, f.iter().map(|s| s * s).sum::<f32>()))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(0, |(i, _)| i * FRAME);
    &samples[start + quietest..]
}

/// The end of `text` for the indicator: at most [`MAX_WORDS`] words and
/// [`MAX_CHARS`] characters, with "…" in front when something was cut. Works
/// on characters for scripts without spaces (Chinese). The "…" is a neutral
/// character, so right-to-left text keeps its direction (`dir="auto"`).
pub fn tail(text: &str) -> String {
    let text = collapse_repeats(text);
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut cut = words.len() > MAX_WORDS;
    let joined = words[words.len().saturating_sub(MAX_WORDS)..].join(" ");
    let n = joined.chars().count();
    let shown: String = if n > MAX_CHARS {
        cut = true;
        let s: String = joined.chars().skip(n - MAX_CHARS).collect();
        // Start at a word boundary when there is one.
        match s.find(' ') {
            Some(i) if i < s.len() / 2 => s[i + 1..].to_string(),
            _ => s,
        }
    } else {
        joined
    };
    if cut && !shown.is_empty() {
        format!("…{shown}")
    } else {
        shown
    }
}

/// Drops sentences that only repeat the end of the one before: a quick pass
/// over a short window sometimes loops on its last sentence.
pub fn collapse_repeats(text: &str) -> String {
    fn repeats(prev: Option<&&str>, s: &str) -> bool {
        prev.is_some_and(|p| p.to_lowercase().ends_with(&s.to_lowercase()))
    }
    let mut out: Vec<&str> = Vec::new();
    let mut start = 0;
    for (i, c) in text.char_indices() {
        if matches!(c, '.' | '!' | '?' | '。' | '！' | '？' | '।' | '؟') {
            let end = i + c.len_utf8();
            let sentence = text[start..end].trim();
            if !sentence.is_empty() && !repeats(out.last(), sentence) {
                out.push(sentence);
            }
            start = end;
        }
    }
    let rest = text[start..].trim();
    // An unfinished repeat of the last sentence is dropped as well.
    let unfinished_repeat = out.last().is_some_and(|l| {
        let l = l.to_lowercase();
        let r = rest.to_lowercase();
        l.split_inclusive(['.', ',', '!', '?', '。'])
            .any(|part| part.trim_start().starts_with(&r))
    });
    if !rest.is_empty() && !unfinished_repeat {
        out.push(rest);
    }
    out.join(" ")
}

/// The recognition of a pass: a quick Whisper pass with `transcriber`.
pub fn recogniser(
    transcriber: Arc<Transcriber>,
    opts: stt::Options,
) -> impl FnOnce(&[f32], &AtomicBool) -> String + Send + 'static {
    move |samples, abort| match transcriber.transcribe_partial(samples, &opts, abort) {
        Ok(t) => t.text,
        Err(e) => {
            log::debug!("live text pass: {e:#}");
            String::new()
        }
    }
}

struct Pass {
    abort: Arc<AtomicBool>,
    join: JoinHandle<Duration>,
    started: Duration,
}

/// Live passes of one engine. Owned by the engine thread.
#[derive(Default)]
pub struct Live {
    cadence: Cadence,
    recording_since: Option<Instant>,
    pass: Option<Pass>,
    /// A pass was too slow: off until the speech model is loaded again.
    slow: bool,
    /// Real-time factor of the last dictation's full pass.
    rtf: Option<f32>,
}

impl Live {
    /// Whether live passes run for a recording with this setting.
    pub fn enabled(&self, setting: bool) -> bool {
        setting && !self.slow && (crate::gpu::available() || self.rtf.is_some_and(|r| r < FAST_RTF))
    }

    /// A new speech model: forget what was measured with the old one.
    pub fn reset_device(&mut self) {
        self.slow = false;
        self.rtf = None;
    }

    /// Notes how fast the full pass of a dictation was.
    pub fn note_final(&mut self, audio_ms: u32, stt_ms: u32) {
        if audio_ms >= 2000 {
            self.rtf = Some(stt_ms as f32 / audio_ms as f32);
        }
    }

    pub fn begin(&mut self) {
        self.stop();
        self.cadence = Cadence::default();
        self.recording_since = Some(Instant::now());
    }

    /// Called often while recording. Collects a finished pass and starts the
    /// next one when it is due. `snapshot` returns the last seconds of audio
    /// (16 kHz mono) and is only called when a pass starts; `recognise` runs
    /// on the pass's thread with the window and the abort flag (see
    /// [`recogniser`]).
    pub fn tick<F>(&mut self, cb: &Callback, snapshot: impl FnOnce(usize) -> Vec<f32>, recognise: F)
    where
        F: FnOnce(&[f32], &AtomicBool) -> String + Send + 'static,
    {
        let Some(since) = self.recording_since else {
            return;
        };
        if let Some(p) = &self.pass {
            if !p.join.is_finished() {
                return;
            }
            let p = self.pass.take().expect("checked above");
            // A pass that panicked counts as too slow.
            let took = p.join.join().unwrap_or(Duration::MAX);
            self.finished(p.started, took);
        }
        let now = since.elapsed();
        if self.slow || !self.cadence.due(now) {
            return;
        }
        let samples = snapshot(WINDOW_SECS + 2);
        let abort = Arc::new(AtomicBool::new(false));
        let (a, cb) = (Arc::clone(&abort), Arc::clone(cb));
        let spawned = std::thread::Builder::new()
            .name("sayglyph-live".into())
            .spawn(move || {
                let t0 = Instant::now();
                let text = tail(&recognise(window(&samples), &a));
                if !text.is_empty() && !a.load(Ordering::Relaxed) {
                    cb(Event::Partial { text });
                }
                t0.elapsed()
            });
        match spawned {
            Ok(join) => {
                self.pass = Some(Pass {
                    abort,
                    join,
                    started: now,
                })
            }
            Err(e) => log::warn!("live text: {e}"),
        }
    }

    /// A pass that started at `started` (into the recording) took `took`.
    fn finished(&mut self, started: Duration, took: Duration) {
        if took > MAX_PASS {
            log::info!("live text off: a pass took {} ms", took.as_millis());
            self.slow = true;
        } else {
            self.cadence.finished(started, took);
        }
    }

    /// The recording ended: abort a running pass without waiting for it.
    pub fn stop(&mut self) {
        self.recording_since = None;
        if let Some(p) = self.pass.take() {
            p.abort.store(true, Ordering::Relaxed);
        }
    }

    /// Aborts a running pass and waits for it (before models are freed).
    pub fn shutdown(&mut self) {
        self.recording_since = None;
        if let Some(p) = self.pass.take() {
            p.abort.store(true, Ordering::Relaxed);
            let _ = p.join.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn cadence_waits_for_audio_and_never_queues() {
        let mut c = Cadence::default();
        assert!(!c.due(S(500)));
        assert!(c.due(S(800)));
        // A fast pass: the next starts one interval after the last.
        c.finished(S(800), S(200));
        assert!(!c.due(S(1700)));
        assert!(c.due(S(1800)));
        // A slow pass of 900 ms: 1.5 times its duration before the next.
        c.finished(S(1800), S(900));
        assert!(!c.due(S(3100)));
        assert!(c.due(S(3150)));
    }

    #[test]
    fn tail_keeps_the_last_words() {
        assert_eq!(tail("  hello   world "), "hello world");
        assert_eq!(
            tail("one two three four five six seven eight nine ten"),
            "…three four five six seven eight nine ten"
        );
        assert_eq!(tail(""), "");
    }

    #[test]
    fn repeated_sentences_are_shown_once() {
        assert_eq!(
            collapse_repeats("Hi Mark. Please start. Please start. Please start. Please sta"),
            "Hi Mark. Please start."
        );
        assert_eq!(
            collapse_repeats("Hallo, bitte fang an. Bitte fang an."),
            "Hallo, bitte fang an."
        );
        assert_eq!(collapse_repeats("no punctuation yet"), "no punctuation yet");
        assert_eq!(collapse_repeats("我们开会。我们开会。好"), "我们开会。 好");
    }

    #[test]
    fn tail_caps_characters_without_spaces() {
        let zh = "我们今天下午三点在会议室讨论新版本的发布计划然后把结果发给所有同事请大家准时参加谢谢大家的支持和帮助我们一起努力完成这个项目";
        let t = tail(zh);
        assert!(t.starts_with('…'));
        assert_eq!(t.chars().count(), MAX_CHARS + 1);
        assert!(zh.ends_with(&t['…'.len_utf8()..]));
    }

    #[test]
    fn tail_keeps_right_to_left_text_intact() {
        let ar = "مرحبا يا ماريا سأصل إلى المكتب متأخرا قليلا اليوم من فضلك ابدئي بدوني";
        let t = tail(ar);
        assert!(t.starts_with('…'));
        assert!(ar.ends_with(&t['…'.len_utf8()..]));
        assert_eq!(t.split_whitespace().count(), MAX_WORDS);
    }

    #[test]
    fn window_takes_the_tail_from_a_quiet_point() {
        let rate = TARGET_RATE as usize;
        assert_eq!(window(&vec![0.1; rate * 3]).len(), rate * 3);
        // 20 s of "speech" with one silent frame about 1 s into the last 10 s.
        let mut s = vec![0.1f32; rate * 20];
        let quiet = rate * 10 + 480 * 33;
        for x in &mut s[quiet..quiet + 480] {
            *x = 0.0;
        }
        let w = window(&s);
        assert_eq!(w.len(), s.len() - quiet);
    }

    type Seen = Arc<std::sync::Mutex<Vec<String>>>;

    fn sink() -> (Callback, Seen) {
        let seen: Seen = Arc::default();
        let s = Arc::clone(&seen);
        let cb: Callback = Arc::new(move |e| {
            if let Event::Partial { text } = e {
                s.lock().unwrap().push(text);
            }
        });
        (cb, seen)
    }

    /// A Live that has been recording for `secs`.
    fn recording(secs: u64) -> Live {
        let mut l = Live::default();
        l.begin();
        l.recording_since = Some(Instant::now() - Duration::from_secs(secs));
        l
    }

    fn wait(l: &Live) {
        let p = l.pass.as_ref().expect("a pass runs");
        while !p.join.is_finished() {
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn nothing_runs_outside_a_recording() {
        let (cb, seen) = sink();
        let mut l = Live::default();
        l.tick(&cb, |_| panic!("no snapshot"), |_, _| unreachable!());
        assert!(l.pass.is_none() && seen.lock().unwrap().is_empty());
    }

    #[test]
    fn a_pass_shows_the_last_words_and_sets_the_next_start() {
        let (cb, seen) = sink();
        let mut l = recording(2);
        let words = "one two three four five six seven eight nine ten";
        l.tick(
            &cb,
            |secs| {
                assert_eq!(secs, WINDOW_SECS + 2);
                vec![0.1; 16_000]
            },
            move |samples, _| {
                assert_eq!(samples.len(), 16_000);
                words.to_string()
            },
        );
        wait(&l);
        assert_eq!(
            *seen.lock().unwrap(),
            ["…three four five six seven eight nine ten"]
        );
        // Collected on the next tick; the following pass is not due yet.
        l.tick(&cb, |_| panic!("not due"), |_, _| unreachable!());
        assert!(l.pass.is_none());
        assert!(l.cadence.next.is_some());
    }

    #[test]
    fn one_pass_at_a_time() {
        let (cb, _) = sink();
        let mut l = recording(2);
        let gate = Arc::new(AtomicBool::new(false));
        let g = Arc::clone(&gate);
        l.tick(
            &cb,
            |_| Vec::new(),
            move |_, _| {
                while !g.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(1));
                }
                String::new()
            },
        );
        l.tick(&cb, |_| panic!("still running"), |_, _| unreachable!());
        gate.store(true, Ordering::Relaxed);
        l.shutdown();
        assert!(l.pass.is_none());
    }

    #[test]
    fn stopping_aborts_and_drops_the_text() {
        let (cb, seen) = sink();
        let mut l = recording(2);
        let done = Arc::new(AtomicBool::new(false));
        let d = Arc::clone(&done);
        l.tick(
            &cb,
            |_| Vec::new(),
            move |_, abort| {
                while !abort.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(1));
                }
                d.store(true, Ordering::Relaxed);
                "too late".into()
            },
        );
        l.stop();
        while !done.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(1));
        }
        std::thread::sleep(Duration::from_millis(20));
        assert!(seen.lock().unwrap().is_empty());
        assert!(l.pass.is_none() && l.recording_since.is_none());
    }

    #[test]
    fn a_slow_pass_switches_live_text_off() {
        let mut l = recording(5);
        l.finished(S(800), S(400));
        assert!(!l.slow);
        l.finished(S(2000), MAX_PASS + S(1));
        assert!(l.slow && !l.enabled(true));
        let (cb, _) = sink();
        l.tick(&cb, |_| panic!("off"), |_, _| unreachable!());
        assert!(l.pass.is_none());
    }

    #[test]
    fn enabled_follows_setting_device_and_speed() {
        let mut l = Live::default();
        assert!(!l.enabled(false));
        assert_eq!(l.enabled(true), crate::gpu::available());
        l.note_final(10_000, 2_000);
        assert!(l.enabled(true));
        l.note_final(10_000, 5_000);
        assert_eq!(l.enabled(true), crate::gpu::available());
        l.slow = true;
        assert!(!l.enabled(true));
        l.reset_device();
        assert_eq!(l.enabled(true), crate::gpu::available());
    }
}
