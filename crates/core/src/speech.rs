//! Which speech model recognises a dictation, and the parts of Parakeet's
//! handling that need no model: the language rule and how long audio is
//! split. The engines themselves are in [`crate::stt`].
//!
//! Parakeet recognises 25 European languages ([`crate::models::PARAKEET_LANGUAGES`])
//! and cannot be told which one is spoken. So:
//! - a dictation language Parakeet does not know: an installed Whisper model
//!   recognises instead, and the Models screen says so;
//! - "auto": Parakeet recognises, and the language of its text is detected;
//!   when that is a language Parakeet does not know, the same audio is
//!   recognised again with an installed Whisper model (loaded the first time
//!   it is needed).

use std::ops::Range;

use anyhow::{Result, bail};

use crate::audio::TARGET_RATE;
use crate::models::{self, Engine, Kind, ModelInfo};

/// Why a Whisper model recognises although Parakeet is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fallback {
    /// The dictation language is not one of Parakeet's.
    Language,
    /// This build has no Parakeet engine (built without the `parakeet` feature).
    Engine,
}

/// The models for one speech-model setting and dictation language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// The model that recognises.
    pub primary: &'static ModelInfo,
    /// With Parakeet and "auto": the Whisper model for a detected language
    /// Parakeet does not know; `None` if no Whisper model is installed.
    pub fallback: Option<&'static ModelInfo>,
    /// Set when `primary` is not the chosen model, and why.
    pub instead: Option<Fallback>,
}

/// The Whisper model that stands in for Parakeet: the default speech model
/// if it is installed and allowed, else the first such Whisper model of the
/// catalogue.
pub fn standby_whisper(
    installed: impl Fn(&ModelInfo) -> bool,
    allowed: impl Fn(&ModelInfo) -> bool,
) -> Option<&'static ModelInfo> {
    let usable = |m: &&ModelInfo| m.engine == Engine::Whisper && installed(m) && allowed(m);
    models::find(models::default_speech(crate::gpu::available()))
        .ok()
        .filter(usable)
        .or_else(|| models::MODELS.iter().find(usable))
}

/// The speech model to recommend for a first download. `languages` are the
/// ones the user is likely to dictate in: the dictation language, or with
/// "auto" the languages of the interface and the system (ISO 639-1 or
/// locale names such as "de-DE").
///
/// With a GPU it is the default there. On the processor it is Parakeet,
/// the faster one there, but only if it knows every one of `languages` and
/// `usable` (it can run, is allowed and the download source has it).
pub fn recommended(gpu: bool, languages: &[String], usable: bool) -> &'static str {
    let known = |l: &String| {
        let code = l.split(['-', '_']).next().unwrap_or_default();
        models::PARAKEET_LANGUAGES.contains(&code.to_ascii_lowercase().as_str())
    };
    if !gpu && usable && !languages.is_empty() && languages.iter().all(known) {
        models::PARAKEET
    } else {
        models::default_speech(gpu)
    }
}

/// Which model recognises for the setting `selected` and the dictation
/// language `language` ("auto" or an ISO 639-1 code).
pub fn plan(
    selected: &str,
    language: &str,
    installed: impl Fn(&ModelInfo) -> bool,
    allowed: impl Fn(&ModelInfo) -> bool,
) -> Result<Plan> {
    let m = models::find(selected)?;
    if m.kind != Kind::Speech {
        bail!("{selected} is not a speech model");
    }
    if m.engine != Engine::Parakeet {
        return Ok(Plan {
            primary: m,
            fallback: None,
            instead: None,
        });
    }
    let whisper = standby_whisper(installed, allowed);
    let instead = if !m.available() {
        Some(Fallback::Engine)
    } else if language != "auto" && !m.supports_language(language) {
        Some(Fallback::Language)
    } else {
        None
    };
    match (instead, whisper) {
        (None, _) => Ok(Plan {
            primary: m,
            fallback: if language == "auto" { whisper } else { None },
            instead: None,
        }),
        (Some(why), Some(w)) => Ok(Plan {
            primary: w,
            fallback: None,
            instead: Some(why),
        }),
        (Some(Fallback::Engine), None) => bail!(
            "this build of Sayglyph cannot run {}; choose a Whisper model",
            m.name
        ),
        (Some(Fallback::Language), None) => bail!(
            "{} does not recognise {}; download a Whisper model or choose another language",
            m.name,
            crate::lang::name(language)
        ),
    }
}

/// Like [`plan`], for a second dictation language as well (the second
/// shortcut): when Parakeet is chosen and does not know that one, an
/// installed Whisper model is on standby for it.
pub fn plan_two(
    selected: &str,
    language: &str,
    second: Option<&str>,
    installed: impl Fn(&ModelInfo) -> bool,
    allowed: impl Fn(&ModelInfo) -> bool,
) -> Result<Plan> {
    let mut p = plan(selected, language, &installed, &allowed)?;
    if p.fallback.is_none()
        && p.primary.engine == Engine::Parakeet
        && second.is_some_and(|l| l == "auto" || !p.primary.supports_language(l))
    {
        p.fallback = standby_whisper(installed, allowed);
    }
    Ok(p)
}

/// The ISO 639-3 codes whatlang gives Parakeet's languages, with their
/// ISO 639-1 code.
const WHATLANG_CODES: &[(&str, &str)] = &[
    ("bul", "bg"),
    ("ces", "cs"),
    ("dan", "da"),
    ("deu", "de"),
    ("ell", "el"),
    ("eng", "en"),
    ("spa", "es"),
    ("est", "et"),
    ("fin", "fi"),
    ("fra", "fr"),
    ("hrv", "hr"),
    ("hun", "hu"),
    ("ita", "it"),
    ("lit", "lt"),
    ("lav", "lv"),
    ("nld", "nl"),
    ("pol", "pl"),
    ("por", "pt"),
    ("ron", "ro"),
    ("rus", "ru"),
    ("slk", "sk"),
    ("slv", "sl"),
    ("swe", "sv"),
    ("ukr", "uk"),
];

/// Fewer words than this are too few to judge the language of.
const MIN_WORDS: usize = 6;

/// What the language of Parakeet's text says about it, for "auto".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Keep the text; the language when it could be told.
    Keep(Option<&'static str>),
    /// The speech was most likely in a language Parakeet does not know.
    Other,
}

/// Judges Parakeet's text: it only writes Latin, Cyrillic and Greek
/// letters, so speech in another language comes out as words of some
/// European language or as gibberish. A reliable detection of a language
/// Parakeet does not know, or gibberish of six words or more that no
/// detection can place among its languages, means the speech was in another
/// language. Short text is kept: too short to tell, and fast matters most.
pub fn judge(text: &str) -> Verdict {
    let words = text.split_whitespace().count();
    if words == 0 {
        return Verdict::Keep(None);
    }
    let Some(info) = whatlang::detect(text) else {
        return if words < MIN_WORDS {
            Verdict::Keep(None)
        } else {
            Verdict::Other
        };
    };
    let ours = WHATLANG_CODES
        .iter()
        .find(|(c, _)| *c == info.lang().code())
        .map(|(_, iso)| *iso);
    match ours {
        Some(iso) if info.is_reliable() || words < MIN_WORDS => Verdict::Keep(Some(iso)),
        Some(_) => Verdict::Keep(None),
        None if info.is_reliable() && words >= 3 => Verdict::Other,
        None if words < MIN_WORDS => Verdict::Keep(None),
        None => Verdict::Other,
    }
}

/// Parakeet recognises audio of this length at most in one piece. Shorter
/// pieces cost accuracy (each cut loses context); longer ones memory, which
/// grows with the square of the length (1.5 GB at 30 s, 4.5 GB for 4 min in
/// one piece). Measured in docs/research/2026-12-03-parakeet.md.
pub const PIECE_SECS: usize = 30;
/// Audio up to this length is recognised whole: a cut just before the end
/// of a 31 s dictation cost a word in the measurements.
pub const WHOLE_SECS: usize = 45;
/// A cut is placed at the quietest 30 ms within this many seconds before
/// the piece's end, so it rarely falls into a word.
const SEARCH_SECS: usize = 4;
const FRAME: usize = 480;

/// Splits 16 kHz audio longer than [`WHOLE_SECS`] into pieces of at most
/// [`PIECE_SECS`], each cut at the quietest 30 ms in the last
/// [`SEARCH_SECS`] before the limit.
pub fn pieces(samples: &[f32]) -> Vec<Range<usize>> {
    let rate = TARGET_RATE as usize;
    if samples.len() <= WHOLE_SECS * rate {
        return std::iter::once(0..samples.len()).collect();
    }
    let max = PIECE_SECS * rate;
    let mut out = Vec::new();
    let mut start = 0;
    while samples.len() - start > max {
        let search_from = start + max - SEARCH_SECS * rate;
        let search = &samples[search_from..start + max];
        let quietest = search
            .as_chunks::<FRAME>()
            .0
            .iter()
            .enumerate()
            .map(|(i, f)| (i, f.iter().map(|s| s * s).sum::<f32>()))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(0, |(i, _)| i * FRAME);
        // Cut in the middle of the quiet frame.
        let cut = search_from + quietest + FRAME / 2;
        out.push(start..cut);
        start = cut;
    }
    out.push(start..samples.len());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(_: &ModelInfo) -> bool {
        true
    }

    fn none(_: &ModelInfo) -> bool {
        false
    }

    #[test]
    fn parakeet_is_recommended_only_where_it_fits() {
        let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        for ok in [&["de"][..], &["de-DE", "en_US"], &["PT-br"]] {
            assert_eq!(recommended(false, &l(ok), true), models::PARAKEET, "{ok:?}");
            // With a GPU, Whisper is as fast and more accurate.
            assert_eq!(recommended(true, &l(ok), true), models::SPEECH_GPU);
            // Not in this build, not allowed, or not on the download source.
            assert_eq!(recommended(false, &l(ok), false), models::SPEECH_CPU);
        }
        // One language it does not know is enough to keep Whisper.
        for other in [&[][..], &["zh-Hans-CN"], &["en-IN", "hi-IN"], &[""], &["C"]] {
            assert_eq!(
                recommended(false, &l(other), true),
                models::SPEECH_CPU,
                "{other:?}"
            );
        }
    }

    #[test]
    fn whisper_is_used_as_chosen() {
        let p = plan("whisper-base-q5", "zh", none, none).unwrap();
        assert_eq!(p.primary.id, "whisper-base-q5");
        assert_eq!((p.fallback, p.instead), (None, None));
        assert!(plan("qwen3-4b", "en", all, all).is_err());
        assert!(plan("nope", "en", all, all).is_err());
    }

    #[test]
    fn a_second_language_keeps_whisper_on_standby_if_parakeet_needs_it() {
        let two = |sel, l, second| plan_two(sel, l, second, all, all).unwrap();
        // Whisper takes any language per dictation: nothing to add.
        assert_eq!(
            two("whisper-base-q5", "de", Some("zh")),
            two("whisper-base-q5", "de", None)
        );
        if crate::stt::PARAKEET_BUILD {
            assert_eq!(two(models::PARAKEET, "de", Some("en")).fallback, None);
            for second in ["zh", "auto"] {
                let p = two(models::PARAKEET, "de", Some(second));
                assert_eq!(p.primary.id, models::PARAKEET);
                assert_eq!(
                    p.fallback.unwrap().id,
                    models::default_speech(crate::gpu::available())
                );
                let p = plan_two(models::PARAKEET, "de", Some(second), none, all).unwrap();
                assert_eq!(p.fallback, None);
            }
        }
        // The first language already needs Whisper: it does both.
        let p = two(models::PARAKEET, "zh", Some("de"));
        assert_eq!(
            p.primary.id,
            models::default_speech(crate::gpu::available())
        );
        assert_eq!(p.fallback, None);
    }

    #[test]
    fn parakeet_falls_back_to_whisper_for_other_languages() {
        let only = |id: &'static str| move |m: &ModelInfo| m.id == id;
        if crate::stt::PARAKEET_BUILD {
            // A language of its own: Parakeet alone.
            let p = plan(models::PARAKEET, "de", all, all).unwrap();
            assert_eq!(p.primary.id, models::PARAKEET);
            assert_eq!((p.fallback, p.instead), (None, None));
            // "auto": Parakeet, with the installed Whisper model on standby.
            let p = plan(models::PARAKEET, "auto", only("whisper-base-q5"), all).unwrap();
            assert_eq!(p.primary.id, models::PARAKEET);
            assert_eq!(p.fallback.unwrap().id, "whisper-base-q5");
            assert_eq!(p.instead, None);
            // No Whisper model installed: Parakeet without a standby.
            let p = plan(models::PARAKEET, "auto", none, all).unwrap();
            assert_eq!(p.fallback, None);
            // Chinese: Whisper instead, the default speech model first.
            let p = plan(models::PARAKEET, "zh", all, all).unwrap();
            let default = models::default_speech(crate::gpu::available());
            assert_eq!(p.primary.id, default);
            assert_eq!(p.instead, Some(Fallback::Language));
            // An organisation that does not allow it: the next one.
            let p = plan(models::PARAKEET, "zh", all, |m: &ModelInfo| m.id != default).unwrap();
            assert_ne!(p.primary.id, default);
            assert_eq!(p.primary.engine, Engine::Whisper);
            let e = plan(models::PARAKEET, "zh", none, all).unwrap_err();
            assert!(e.to_string().contains("does not recognise 中文"), "{e}");
        } else {
            let p = plan(models::PARAKEET, "de", only("whisper-small-q5"), all).unwrap();
            assert_eq!(p.primary.id, "whisper-small-q5");
            assert_eq!(p.instead, Some(Fallback::Engine));
            let e = plan(models::PARAKEET, "de", none, all).unwrap_err();
            assert!(e.to_string().contains("cannot run"), "{e}");
        }
    }

    #[test]
    fn the_language_of_parakeets_text_decides() {
        assert_eq!(judge(""), Verdict::Keep(None));
        assert_eq!(judge("Okay."), Verdict::Keep(None));
        assert_eq!(
            judge("Bitte schick mir den Bericht bis morgen früh, damit ich ihn lesen kann."),
            Verdict::Keep(Some("de"))
        );
        assert_eq!(
            judge("Please send me the report by tomorrow morning so that I can read it."),
            Verdict::Keep(Some("en"))
        );
        assert!(matches!(
            judge("Пожалуйста, пришлите мне отчёт до завтрашнего утра, чтобы я его прочитал."),
            Verdict::Keep(Some("ru") | None)
        ));
        // What Parakeet made of Indonesian and Chinese speech (macOS voices
        // Damayanti and Tingting): recognise again.
        assert_eq!(
            judge(
                "Tolong Kirim Kanlaporan I tusablum Harijum at dan imat kan saya bahwarapat nya dipindakka harislasa."
            ),
            Verdict::Other
        );
        assert_eq!(
            judge("Ting tai sin si ujis ympa u gawage wo, pin tising wi ga dawla sin siar sa wu."),
            Verdict::Other
        );
        // Turkish and Indonesian text is not Parakeet's either.
        assert_eq!(
            judge("Lütfen raporu yarın sabaha kadar bana gönder, böylece okuyabilirim."),
            Verdict::Other
        );
        assert_eq!(
            judge(
                "Tolong kirimkan laporan itu kepada saya besok pagi supaya saya bisa membacanya."
            ),
            Verdict::Other
        );
    }

    #[test]
    fn short_audio_is_one_piece() {
        let rate = TARGET_RATE as usize;
        assert_eq!(pieces(&[]), vec![0..0]);
        let s = vec![0.1f32; WHOLE_SECS * rate];
        assert_eq!(pieces(&s), vec![0..s.len()]);
    }

    #[test]
    fn long_audio_is_cut_in_quiet_places() {
        let rate = TARGET_RATE as usize;
        // 75 s of "speech" with a pause at 27.5 s and at 55 s.
        let mut s = vec![0.3f32; 75 * rate];
        let pause = |s: &mut Vec<f32>, at: f32| {
            let a = (at * rate as f32) as usize;
            s[a..a + rate / 5].fill(0.0);
        };
        pause(&mut s, 27.5);
        pause(&mut s, 55.0);
        let p = pieces(&s);
        assert_eq!(p.len(), 3);
        assert_eq!(p[0].start, 0);
        assert_eq!(p[2].end, s.len());
        for w in p.windows(2) {
            assert_eq!(w[0].end, w[1].start);
        }
        for r in &p[..2] {
            assert_eq!(s[r.end], 0.0, "cut inside the pause at {}", r.end);
            assert!(r.len() <= PIECE_SECS * rate);
        }
    }
}
