//! Deterministic text steps around the language model: noise markers,
//! hallucinations on silence, fillers, dictionary, snippets and spoken
//! commands. All matching is case-insensitive on whole words.

/// Whisper's non-speech markers in parentheses that are dropped.
const NOISE_WORDS: &[&str] = &[
    "musik",
    "music",
    "applaus",
    "applause",
    "lachen",
    "laughter",
    "laughs",
    "stille",
    "silence",
    "inaudible",
    "unverständlich",
    "husten",
    "cough",
    "seufzt",
    "sighs",
    "geräusch",
    "noise",
];

/// Phrases Whisper is known to invent on silence or noise (subtitle credits
/// from its training data). A transcript consisting only of these is empty.
const HALLUCINATIONS: &[&str] = &[
    "untertitel im auftrag des zdf",
    "untertitel im auftrag des zdf, 2017",
    "untertitel im auftrag des zdf, 2018",
    "untertitel im auftrag des zdf, 2020",
    "untertitel im auftrag des zdf, 2021",
    "untertitelung des zdf, 2020",
    "untertitel der amara.org-community",
    "untertitel von stephanie geiges",
    "vielen dank fürs zuschauen",
    "vielen dank für's zuschauen",
    "danke fürs zuschauen",
    "bis zum nächsten mal",
    "thank you for watching",
    "thanks for watching",
    "thank you",
    "subtitles by the amara.org community",
    "you",
];

const FILLERS: &[&str] = &[
    "äh", "ähm", "öhm", "ehm", "hm", "hmm", "mhm", "uh", "uhm", "um", "umm", "erm", "er",
];

/// Trims whitespace, drops `[BLANK_AUDIO]`-style markers and noise in
/// parentheses such as `(Musik)`.
pub fn tidy(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let close = match c {
            '[' => Some(']'),
            '(' => Some(')'),
            '*' => Some('*'),
            _ => None,
        };
        if let Some(close) = close
            && let Some(len) = chars[i + 1..].iter().position(|&x| x == close)
        {
            let inner: String = chars[i + 1..i + 1 + len].iter().collect();
            let lower = inner.trim().to_lowercase();
            if c == '[' || NOISE_WORDS.contains(&lower.as_str()) {
                i += len + 2;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    collapse_spaces(&out)
}

fn collapse_spaces(s: &str) -> String {
    s.split(' ')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" \n", "\n")
        .replace("\n ", "\n")
        .trim()
        .to_string()
}

/// True if the transcript is one of Whisper's known silence hallucinations.
pub fn is_hallucination(text: &str) -> bool {
    let norm = text
        .trim()
        .trim_end_matches(['.', '!', '?', ' '])
        .to_lowercase();
    norm.is_empty() || HALLUCINATIONS.contains(&norm.as_str())
}

/// Removes hesitation sounds ("äh", "um") with the punctuation that follows.
pub fn remove_fillers(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut capitalize_next = false;
    for word in text.split(' ') {
        let core: String = word
            .trim_matches(|c: char| c.is_ascii_punctuation() || c == '…')
            .to_lowercase();
        if FILLERS.contains(&core.as_str()) {
            // Keep sentence-ending punctuation attached to the filler.
            if word.ends_with(['.', '?', '!'])
                && let Some(last) = out.last_mut()
            {
                let punct = word.chars().last().unwrap();
                *last = format!("{}{punct}", last.trim_end_matches([',', ';', ':']));
                capitalize_next = true;
            }
            if out.is_empty() {
                capitalize_next = true;
            }
            continue;
        }
        let mut w = word.to_string();
        if capitalize_next {
            w = capitalize_first(&w);
            capitalize_next = false;
        }
        out.push(w);
    }
    collapse_spaces(&out.join(" "))
}

fn capitalize_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '\''
}

/// Finds `needle` in `hay` case-insensitively at word boundaries, starting at
/// char index `from`. Returns the char range.
fn find_word_ci(hay: &[char], needle: &[char], from: usize) -> Option<(usize, usize)> {
    if needle.is_empty() || needle.len() > hay.len() {
        return None;
    }
    let lower = |c: char| c.to_lowercase().next().unwrap_or(c);
    'outer: for start in from..=hay.len() - needle.len() {
        for (k, &n) in needle.iter().enumerate() {
            if lower(hay[start + k]) != lower(n) {
                continue 'outer;
            }
        }
        let end = start + needle.len();
        let left_ok = start == 0 || !is_word_char(hay[start - 1]) || !is_word_char(needle[0]);
        let right_ok =
            end == hay.len() || !is_word_char(hay[end]) || !is_word_char(needle[needle.len() - 1]);
        if left_ok && right_ok {
            return Some((start, end));
        }
    }
    None
}

/// Replaces every whole-word, case-insensitive occurrence of `from` by `to`.
pub fn replace_word_ci(text: &str, from: &str, to: &str) -> String {
    let needle: Vec<char> = from.trim().chars().collect();
    if needle.is_empty() {
        return text.to_string();
    }
    let mut hay: Vec<char> = text.chars().collect();
    let to_chars: Vec<char> = to.chars().collect();
    let mut pos = 0;
    while let Some((s, e)) = find_word_ci(&hay, &needle, pos) {
        hay.splice(s..e, to_chars.iter().copied());
        pos = s + to_chars.len();
    }
    hay.into_iter().collect()
}

/// A dictionary replacement: the recognised spelling and the wanted one.
#[derive(Debug, Clone)]
pub struct Replacement {
    pub from: String,
    pub to: String,
}

pub fn apply_replacements(text: &str, list: &[Replacement]) -> String {
    list.iter()
        .fold(text.to_string(), |t, r| replace_word_ci(&t, &r.from, &r.to))
}

/// A snippet: a spoken cue and the text it expands to.
#[derive(Debug, Clone)]
pub struct Snippet {
    pub trigger: String,
    pub expansion: String,
}

/// Expands snippet cues. A cue that is the whole dictation is replaced
/// without the punctuation the recogniser added around it.
pub fn expand_snippets(text: &str, snippets: &[Snippet]) -> (String, usize) {
    let mut out = text.to_string();
    let mut used = 0;
    for s in snippets {
        let bare = out.trim().trim_end_matches(['.', '!', '?']).trim();
        if bare.eq_ignore_ascii_case(s.trigger.trim())
            || bare.to_lowercase() == s.trigger.trim().to_lowercase()
        {
            return (s.expansion.clone(), 1);
        }
        let replaced = replace_word_ci(&out, &s.trigger, &s.expansion);
        if replaced != out {
            used += 1;
            out = replaced;
        }
    }
    (out, used)
}

/// Spoken layout commands ("new line", "neuer Absatz") with the punctuation
/// the recogniser or model put around them.
const COMMANDS: &[(&str, &str)] = &[
    ("neuer absatz", "\n\n"),
    ("new paragraph", "\n\n"),
    ("neue zeile", "\n"),
    ("new line", "\n"),
];

pub fn apply_spoken_commands(text: &str) -> String {
    let mut out = text.to_string();
    for (phrase, rep) in COMMANDS {
        loop {
            let hay: Vec<char> = out.chars().collect();
            let needle: Vec<char> = phrase.chars().collect();
            let Some((mut s, mut e)) = find_word_ci(&hay, &needle, 0) else {
                break;
            };
            // Swallow ", " before and ". " / ", " after the command.
            while s > 0 && matches!(hay[s - 1], ' ' | ',') {
                s -= 1;
            }
            while e < hay.len() && matches!(hay[e], '.' | ',' | ':' | ' ') {
                e += 1;
            }
            let mut next: Vec<char> = hay[..s].to_vec();
            if s > 0 && !matches!(hay[s - 1], '.' | '!' | '?' | ':' | '\n') {
                // Close the sentence before the break.
                next.push('.');
            }
            next.extend(rep.chars());
            let rest: String = hay[e..].iter().collect();
            next.extend(capitalize_first(&rest).chars());
            out = next.into_iter().collect();
        }
    }
    out.trim().to_string()
}

pub fn word_count(text: &str) -> u32 {
    text.split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .count() as u32
}

/// Guards against a language model that answered, summarised or invented
/// instead of cleaning up: the result must stay close in length and keep
/// most of the content words.
pub fn cleanup_is_faithful(input: &str, output: &str) -> bool {
    let (a, b) = (input.chars().count(), output.chars().count());
    if b == 0 {
        return a == 0;
    }
    if a < 20 {
        return b <= a * 3 + 20;
    }
    let ratio = b as f32 / a as f32;
    if !(0.3..=1.6).contains(&ratio) {
        return false;
    }
    let words = |s: &str| -> Vec<String> {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.chars().count() > 3)
            .map(str::to_lowercase)
            .collect()
    };
    let out_words: std::collections::HashSet<String> = words(output).into_iter().collect();
    let in_words = words(input);
    if in_words.is_empty() {
        return true;
    }
    let kept = in_words.iter().filter(|w| out_words.contains(*w)).count();
    // Self-corrections legitimately drop words; answers drop almost all.
    kept as f32 / in_words.len() as f32 >= 0.3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tidy_drops_markers_keeps_real_parentheses() {
        assert_eq!(tidy(" [BLANK_AUDIO] "), "");
        assert_eq!(tidy("  Hallo   Welt (Musik) "), "Hallo Welt");
        assert_eq!(tidy("Siehe Anhang (Seite 3)."), "Siehe Anhang (Seite 3).");
        assert_eq!(tidy("*Applaus* Danke"), "Danke");
    }

    #[test]
    fn hallucinations_are_detected() {
        assert!(is_hallucination("Untertitel im Auftrag des ZDF, 2017"));
        assert!(is_hallucination(" Thank you. "));
        assert!(!is_hallucination("Thank you for the report."));
    }

    #[test]
    fn fillers_removed() {
        assert_eq!(
            remove_fillers("Äh, wir treffen uns ähm morgen."),
            "Wir treffen uns morgen."
        );
        assert_eq!(remove_fillers("So um I think so"), "So I think so");
        assert_eq!(remove_fillers("Das war's, äh."), "Das war's.");
    }

    #[test]
    fn replacements_are_whole_word_and_case_insensitive() {
        let r = [Replacement {
            from: "seigliff".into(),
            to: "Sayglyph".into(),
        }];
        assert_eq!(
            apply_replacements("Test von Seigliff, seigliffs nicht.", &r),
            "Test von Sayglyph, seigliffs nicht."
        );
        assert_eq!(replace_word_ci("über Über", "über", "x"), "x x");
    }

    #[test]
    fn snippets_expand() {
        let s = [Snippet {
            trigger: "meine Adresse".into(),
            expansion: "Hauptstr. 1, 10115 Berlin".into(),
        }];
        assert_eq!(
            expand_snippets("Meine Adresse.", &s).0,
            "Hauptstr. 1, 10115 Berlin"
        );
        assert_eq!(
            expand_snippets("Schick es an meine Adresse bitte", &s),
            ("Schick es an Hauptstr. 1, 10115 Berlin bitte".into(), 1)
        );
    }

    #[test]
    fn spoken_commands_become_breaks() {
        assert_eq!(
            apply_spoken_commands("Hallo Anna, neue Zeile. wie geht's?"),
            "Hallo Anna.\nWie geht's?"
        );
        assert_eq!(
            apply_spoken_commands("Punkt eins. New paragraph. Punkt zwei."),
            "Punkt eins.\n\nPunkt zwei."
        );
    }

    #[test]
    fn faithfulness_guard() {
        let input = "äh also wir treffen uns am dienstag nein ich meine am mittwoch um drei uhr";
        assert!(cleanup_is_faithful(
            input,
            "Wir treffen uns am Mittwoch um drei Uhr."
        ));
        assert!(!cleanup_is_faithful(
            input,
            "Gerne! Hier ist eine Zusammenfassung Ihres Termins mit allen Details, die Sie brauchen, und noch viel mehr Text."
        ));
        assert!(!cleanup_is_faithful(input, "Okay."));
    }

    #[test]
    fn words_are_counted() {
        assert_eq!(word_count("Hallo, Welt – 3 Dinge."), 4);
    }
}

/// ISO 639-1 code of the text's language when the detection is reliable.
pub fn detect_language(text: &str) -> Option<&'static str> {
    let info = whatlang::detect(text)?;
    if !info.is_reliable() && text.split_whitespace().count() < 4 {
        return None;
    }
    use whatlang::Lang::*;
    Some(match info.lang() {
        Eng => "en",
        Deu => "de",
        Fra => "fr",
        Spa => "es",
        Ita => "it",
        Por => "pt",
        Nld => "nl",
        Pol => "pl",
        Tur => "tr",
        Rus => "ru",
        Ukr => "uk",
        Bul => "bg",
        Ces => "cs",
        Swe => "sv",
        Dan => "da",
        Nob => "no",
        Fin => "fi",
        Ell => "el",
        Ron => "ro",
        Hun => "hu",
        Jpn => "ja",
        Cmn => "zh",
        Kor => "ko",
        Ara => "ar",
        Hin => "hi",
        _ => return None,
    })
}

/// False when the model answered in another language than the input
/// (small models sometimes translate).
pub fn same_language(input: &str, output: &str) -> bool {
    match (detect_language(input), detect_language(output)) {
        (Some(a), Some(b)) => a == b || input.split_whitespace().count() < 5,
        _ => true,
    }
}

#[cfg(test)]
mod lang_tests {
    use super::*;

    #[test]
    fn detects_and_compares_languages() {
        assert_eq!(
            detect_language("Wir treffen uns morgen um drei Uhr im Büro."),
            Some("de")
        );
        assert_eq!(
            detect_language("We are meeting tomorrow at three in the office."),
            Some("en")
        );
        assert!(!same_language(
            "Wir treffen uns morgen um drei Uhr im Büro und besprechen alles.",
            "We are meeting tomorrow at three in the office to discuss everything."
        ));
    }
}
