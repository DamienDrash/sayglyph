//! The text pipeline on any transcript and any model answer: the input is
//! split at the first 0x00 into the transcript and what the language model
//! "answers". Nothing panics, and the rule-based steps keep their
//! invariants.
#![no_main]
use libfuzzer_sys::fuzz_target;
use sayglyph_core::pipeline::{self, Input};
use sayglyph_core::settings::{Category, CleanupLevel, Style};
use sayglyph_core::text;

fuzz_target!(|data: &[u8]| {
    let Ok(all) = std::str::from_utf8(data) else {
        return;
    };
    let (raw, answer) = all.split_once('\0').unwrap_or((all, ""));

    let tidy = text::tidy(raw);
    assert_eq!(tidy.trim(), tidy, "tidy trims");
    assert!(!tidy.contains("  "), "tidy collapses spaces");
    assert!(
        text::word_count(&text::remove_fillers(raw)) <= text::word_count(raw),
        "removing fillers never adds words"
    );
    assert_eq!(text::apply_replacements(raw, &[]), raw);
    assert_eq!(text::expand_snippets(raw, &[]), (raw.to_string(), 0));
    let _ = text::apply_spoken_commands(raw);
    let _ = text::is_hallucination(raw);
    let _ = text::cleanup_is_faithful(raw, answer);
    let _ = text::same_language(raw, answer);

    for level in [CleanupLevel::Light, CleanupLevel::Full] {
        let out = pipeline::clean(
            &Input {
                raw,
                level,
                style: Style::Formal,
                category: Category::Other,
                language: None,
                app_name: None,
                dictionary: &[],
                snippets: &[],
                context_terms: &[],
            },
            &mut |_| Ok(answer.to_string()),
        );
        let _ = out.text;
    }
});
