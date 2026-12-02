//! Turns a raw transcript into the text that is inserted. Kept free of audio
//! and UI so every rule is unit-tested with a fake language model.

use std::time::Instant;

use anyhow::Result;

use crate::prompt::{self, CleanupRequest};
use crate::settings::{Category, CleanupLevel, Style};
use crate::store::{DictionaryEntry, SnippetEntry};
use crate::text::{self, Replacement, Snippet};

pub struct Input<'a> {
    pub raw: &'a str,
    pub level: CleanupLevel,
    pub style: Style,
    pub category: Category,
    pub language: Option<&'a str>,
    pub app_name: Option<&'a str>,
    pub dictionary: &'a [DictionaryEntry],
    pub snippets: &'a [SnippetEntry],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Output {
    pub text: String,
    pub llm_ms: u32,
    pub used_llm: bool,
    /// Why the model's answer was not used, if it was not.
    pub fallback: Option<String>,
    /// Snippet cues that were expanded.
    pub snippets_used: Vec<String>,
}

pub fn vocabulary(dict: &[DictionaryEntry]) -> Vec<String> {
    let mut v: Vec<String> = dict.iter().map(|d| d.term.clone()).collect();
    v.sort();
    v.dedup();
    v
}

fn replacements(dict: &[DictionaryEntry]) -> Vec<Replacement> {
    dict.iter()
        .filter_map(|d| {
            d.heard_as.as_ref().map(|h| Replacement {
                from: h.clone(),
                to: d.term.clone(),
            })
        })
        .collect()
}

/// The text "Insert raw text" puts in: the transcript as recognised, with
/// the dictionary's corrections of misheard words (they fix recognition, not
/// wording), but without snippets, filler removal, spoken commands or the
/// language model.
pub fn raw_with_dictionary(raw: &str, dict: &[DictionaryEntry]) -> String {
    text::apply_replacements(raw.trim(), &replacements(dict))
}

fn finish_style(text: String, style: Style, category: Category) -> String {
    // Chat styles end without a full stop, as people type in messengers.
    let drop_final_stop = matches!(style, Style::VeryCasual)
        || (style == Style::Casual && category == Category::Personal);
    if drop_final_stop && text.ends_with('.') && !text.ends_with("...") {
        let mut t = text;
        t.pop();
        return t;
    }
    text
}

/// A chat completion: messages as (role, content) in, answer out.
pub type Complete<'a> = dyn FnMut(&[(String, String)]) -> Result<String> + 'a;

/// `llm` gets chat messages and returns the model's answer.
pub fn clean(input: &Input, llm: &mut Complete) -> Output {
    let mut out = Output::default();
    let raw = input.raw.trim();
    if raw.is_empty() || input.level == CleanupLevel::None {
        out.text = raw.to_string();
        return out;
    }
    let reps = replacements(input.dictionary);
    let snippets: Vec<Snippet> = input
        .snippets
        .iter()
        .map(|s| Snippet {
            trigger: s.trigger.clone(),
            expansion: s.expansion.clone(),
        })
        .collect();

    let corrected = text::apply_replacements(raw, &reps);
    // A dictation that is only a snippet cue becomes the snippet verbatim.
    let without_fillers = text::remove_fillers(&corrected);
    let bare = without_fillers
        .trim_end_matches(['.', '!', '?'])
        .trim()
        .to_lowercase();
    if let Some(s) = input
        .snippets
        .iter()
        .find(|s| s.trigger.trim().to_lowercase() == bare)
    {
        out.text = s.expansion.clone();
        out.snippets_used.push(s.trigger.clone());
        return out;
    }

    let rules_only = |t: &str| text::apply_spoken_commands(&text::remove_fillers(t));
    let mut cleaned = match input.level {
        CleanupLevel::Light => rules_only(&corrected),
        CleanupLevel::Full => {
            let vocab = vocabulary(input.dictionary);
            let language = input.language.or_else(|| text::detect_language(&corrected));
            let messages = prompt::cleanup_messages(&CleanupRequest {
                text: &corrected,
                style: input.style,
                category: input.category,
                language,
                vocabulary: &vocab,
                app_name: input.app_name,
            });
            let started = Instant::now();
            let answer = llm(&messages);
            out.llm_ms = started.elapsed().as_millis() as u32;
            match answer {
                Ok(a)
                    if text::cleanup_is_faithful(&corrected, a.trim())
                        && text::same_language(&corrected, a.trim()) =>
                {
                    out.used_llm = true;
                    // The model may undo dictionary spellings; apply them again.
                    text::apply_spoken_commands(&text::apply_replacements(a.trim(), &reps))
                }
                Ok(_) => {
                    out.fallback = Some("model answer was not a faithful clean-up".into());
                    rules_only(&corrected)
                }
                Err(e) => {
                    out.fallback = Some(format!("{e:#}"));
                    rules_only(&corrected)
                }
            }
        }
        CleanupLevel::None => unreachable!(),
    };
    let (expanded, _) = text::expand_snippets(&cleaned, &snippets);
    if expanded != cleaned {
        for s in input.snippets {
            if text::replace_word_ci(&cleaned, &s.trigger, "\u{0}") != cleaned {
                out.snippets_used.push(s.trigger.clone());
            }
        }
        cleaned = expanded;
    }
    out.text = finish_style(cleaned, input.style, input.category);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn dict() -> Vec<DictionaryEntry> {
        vec![DictionaryEntry {
            id: 1,
            term: "Sayglyph".into(),
            heard_as: Some("Seigliff".into()),
            created_at: Utc::now(),
        }]
    }

    fn snippets() -> Vec<SnippetEntry> {
        vec![SnippetEntry {
            id: 1,
            trigger: "meine Signatur".into(),
            expansion: "Viele Grüße\nDamien".into(),
            created_at: Utc::now(),
            uses: 0,
        }]
    }

    #[test]
    fn raw_text_keeps_wording_but_fixes_dictionary_spellings() {
        assert_eq!(
            raw_with_dictionary("  ähm Seigliff ist fertig, äh, meine Signatur ", &dict()),
            "ähm Sayglyph ist fertig, äh, meine Signatur"
        );
    }

    fn input<'a>(
        raw: &'a str,
        level: CleanupLevel,
        d: &'a [DictionaryEntry],
        s: &'a [SnippetEntry],
    ) -> Input<'a> {
        Input {
            raw,
            level,
            style: Style::Formal,
            category: Category::Email,
            language: Some("de"),
            app_name: Some("Mail"),
            dictionary: d,
            snippets: s,
        }
    }

    #[test]
    fn full_uses_model_and_reapplies_dictionary() {
        let (d, s) = (dict(), snippets());
        let mut llm = |m: &[(String, String)]| {
            assert!(
                m.last().unwrap().1.contains("Sayglyph"),
                "dictionary applied before the model"
            );
            Ok("Wir testen Seigliff am Mittwoch um drei Uhr.".to_string())
        };
        let out = clean(
            &input(
                "äh wir testen seigliff am dienstag nein mittwoch um drei",
                CleanupLevel::Full,
                &d,
                &s,
            ),
            &mut llm,
        );
        assert!(out.used_llm);
        assert_eq!(out.text, "Wir testen Sayglyph am Mittwoch um drei Uhr.");
    }

    #[test]
    fn unfaithful_or_failing_model_falls_back_to_rules() {
        let (d, s) = (dict(), snippets());
        let mut chatty = |_: &[(String, String)]| {
            Ok("Natürlich! Hier ist Ihr Text in einer schönen, ausführlich überarbeiteten und deutlich längeren Fassung mit Einleitung.".to_string())
        };
        let out = clean(
            &input("äh wir sehen uns morgen", CleanupLevel::Full, &d, &s),
            &mut chatty,
        );
        assert!(!out.used_llm && out.fallback.is_some());
        assert_eq!(out.text, "Wir sehen uns morgen");
        let mut broken = |_: &[(String, String)]| anyhow::bail!("host crashed");
        let out = clean(
            &input("ähm ja klar", CleanupLevel::Full, &d, &s),
            &mut broken,
        );
        assert_eq!(out.text, "Ja klar");
        assert!(out.fallback.unwrap().contains("crashed"));
    }

    #[test]
    fn snippet_alone_is_inserted_verbatim() {
        let (d, s) = (dict(), snippets());
        let mut never = |_: &[(String, String)]| -> Result<String> { panic!("model must not run") };
        let out = clean(
            &input("Meine Signatur.", CleanupLevel::Full, &d, &s),
            &mut never,
        );
        assert_eq!(out.text, "Viele Grüße\nDamien");
        assert_eq!(out.snippets_used, vec!["meine Signatur".to_string()]);
    }

    #[test]
    fn light_and_none_levels() {
        let (d, s) = (dict(), snippets());
        let mut never = |_: &[(String, String)]| -> Result<String> { panic!("model must not run") };
        let out = clean(
            &input(
                "ähm Seigliff, neue Zeile. läuft",
                CleanupLevel::Light,
                &d,
                &s,
            ),
            &mut never,
        );
        assert_eq!(out.text, "Sayglyph.\nLäuft");
        let out = clean(&input(" ähm roh ", CleanupLevel::None, &d, &s), &mut never);
        assert_eq!(out.text, "ähm roh");
    }

    #[test]
    fn personal_chat_drops_final_stop() {
        let mut ok = |_: &[(String, String)]| Ok("Bin gleich da.".to_string());
        let out = clean(
            &Input {
                style: Style::Casual,
                category: Category::Personal,
                ..input("bin gleich da", CleanupLevel::Full, &[], &[])
            },
            &mut ok,
        );
        assert_eq!(out.text, "Bin gleich da");
    }
}
