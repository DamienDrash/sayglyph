//! Learning dictionary: when the person corrects a word of a dictation
//! shortly after it was inserted, Sayglyph proposes a dictionary entry
//! ("heard as X → write Y"). It never adds one by itself.
//!
//! The engine reads the focused field's text a few times after inserting
//! (Accessibility on macOS, UI Automation on Windows; not available on
//! Linux) and feeds it to a [`Watch`]. Everything here is pure and works on
//! strings, so the rules are unit-tested; the field's text is kept in memory
//! only while watching and never stored or logged.
//!
//! Deliberately conservative: one edited region, inside the inserted text,
//! of one to three words, that looks like a fix of a misheard word (similar
//! in sound or spelling) rather than a rewording.

use std::time::{Duration, Instant};

/// How long after inserting a correction is still learned.
pub const WATCH_FOR: Duration = Duration::from_secs(60);
/// How often the engine reads the field while watching. A change counts once
/// two reads in a row agree, so a word half typed is not taken.
pub const POLL_EVERY: Duration = Duration::from_millis(1500);
/// The inserted text must show up in the field within this time.
const FIND_WITHIN: Duration = Duration::from_secs(6);
/// Larger fields are not watched (documents, long threads).
pub const MAX_FIELD_CHARS: usize = 20_000;
/// Longest phrase on either side of a suggestion.
const MAX_WORDS: usize = 3;
const MAX_CHARS: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Correction {
    /// What the speech model wrote (becomes "heard as").
    pub heard: String,
    /// What the person wrote instead (becomes the term).
    pub written: String,
}

/// Part of a word: letters, digits and the joiners inside names.
fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '-' | '_' | '\'' | '’')
}

fn trim_non_word(s: &str) -> &str {
    s.trim_matches(|c: char| !is_word_char(c))
}

/// Words that are never worth a dictionary entry on their own (articles,
/// pronouns, auxiliaries) in the most common dictation languages.
const STOP_WORDS: &[&str] = &[
    // en
    "a", "an", "and", "are", "as", "at", "be", "but", "by", "can", "do", "for", "from", "had",
    "has", "have", "he", "her", "his", "i", "if", "in", "is", "it", "its", "me", "my", "no", "not",
    "of", "on", "or", "our", "she", "so", "that", "the", "their", "them", "then", "there", "these",
    "they", "this", "to", "too", "us", "was", "we", "were", "what", "when", "which", "who", "will",
    "with", "would", "you", "your", "hi", "hello", "dear", "thanks", "yes", // de
    "aber", "als", "am", "an", "auch", "auf", "aus", "bei", "bin", "bis", "da", "das", "dass",
    "dein", "dem", "den", "der", "des", "die", "dir", "doch", "du", "ein", "eine", "einem",
    "einen", "einer", "er", "es", "für", "hab", "habe", "hat", "ich", "ihr", "im", "in", "ist",
    "ja", "mein", "mich", "mir", "mit", "nach", "nein", "nicht", "noch", "nur", "oder", "sich",
    "sie", "sind", "so", "um", "und", "uns", "von", "vor", "war", "was", "wie", "wir", "wird",
    "zu", "zum", "zur", "hallo", "danke", "liebe", "lieber",
    // fr, es, pt, it (articles and the most frequent function words)
    "le", "la", "les", "un", "une", "des", "du", "et", "est", "je", "tu", "il", "elle", "nous",
    "vous", "ils", "que", "qui", "pour", "dans", "sur", "avec", "pas", "el", "los", "las", "y",
    "es", "en", "con", "por", "para", "una", "uno", "o", "os", "as", "um", "uma", "e", "é", "com",
    "não", "il", "lo", "gli", "di", "che", "per", "non", "sono",
];

pub fn is_stop_word(w: &str) -> bool {
    let w = w.to_lowercase();
    STOP_WORDS.contains(&w.as_str())
}

/// A rough sound key: lower case, letters and digits only, common spellings
/// of the same sound folded together, double letters single. Good enough to
/// see that "Seigliff" and "Sayglyph" are the same word misheard.
pub fn sound_key(s: &str) -> String {
    let mut t: String = s
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    for (from, to) in [
        ("sch", "s"),
        ("ph", "f"),
        ("th", "t"),
        ("dt", "t"),
        ("ck", "k"),
        ("gh", "g"),
        ("qu", "kv"),
        ("ä", "e"),
        ("ö", "o"),
        ("ü", "u"),
        ("ß", "ss"),
        ("ay", "ai"),
        ("ey", "ai"),
        ("ei", "ai"),
        ("ie", "i"),
        ("ee", "i"),
        ("oo", "u"),
        ("ou", "u"),
        ("x", "ks"),
        ("c", "k"),
        ("q", "k"),
        ("z", "s"),
        ("y", "i"),
        ("w", "v"),
        ("h", ""),
    ] {
        t = t.replace(from, to);
    }
    let mut out = String::with_capacity(t.len());
    for c in t.chars() {
        if !out.ends_with(c) {
            out.push(c);
        }
    }
    out
}

/// Levenshtein distance in characters.
pub fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let sub = prev[j] + usize::from(ca != cb);
            cur[j + 1] = sub.min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

fn ratio(a: &str, b: &str) -> f32 {
    let n = a.chars().count().max(b.chars().count());
    if n == 0 {
        return 1.0;
    }
    1.0 - edit_distance(a, b) as f32 / n as f32
}

/// 0 … 1: how alike two phrases are in spelling or in sound.
pub fn similarity(a: &str, b: &str) -> f32 {
    let spelled = ratio(&a.to_lowercase(), &b.to_lowercase());
    let sounded = ratio(&sound_key(a), &sound_key(b));
    spelled.max(sounded)
}

/// Whether `written` plausibly fixes a misheard `heard` (and is worth a
/// dictionary entry) rather than being a rewording, a grammar fix or a
/// change of mind.
pub fn plausible(heard: &str, written: &str) -> bool {
    let (h, w) = (heard.trim(), written.trim());
    if h.is_empty() || w.is_empty() || h == w {
        return false;
    }
    let (hw, ww) = (h.split_whitespace().count(), w.split_whitespace().count());
    if hw > MAX_WORDS || ww > MAX_WORDS || h.chars().count() > MAX_CHARS {
        return false;
    }
    if w.chars().count() > MAX_CHARS || w.chars().count() < 2 {
        return false;
    }
    if w.chars().any(|c| c.is_control()) || h.chars().any(|c| c.is_control()) {
        return false;
    }
    // Numbers and dates are content, not spelling.
    if !w.chars().any(char::is_alphabetic) || !h.chars().any(char::is_alphabetic) {
        return false;
    }
    if is_stop_word(h) || is_stop_word(w) {
        return false;
    }
    let (hl, wl) = (h.to_lowercase(), w.to_lowercase());
    if hl == wl {
        // Only the case changed: "iphone" → "iPhone" is a spelling worth
        // keeping, "monday" → "Monday" (first letter only) is not.
        let first_up = |s: &str| {
            let mut c = s.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        };
        return first_up(h) != first_up(w);
    }
    // Inflection ("meeting" → "meetings", "geht" → "gehts"): grammar, and a
    // replacement rule for it would change every later dictation.
    if hl.starts_with(&wl) || wl.starts_with(&hl) {
        let diff = hl.chars().count().abs_diff(wl.chars().count());
        if diff <= 3 {
            return false;
        }
    }
    // Names and terms: something a plain word does not have (capitals,
    // digits), or several heard words merged into one.
    let termish = w.chars().any(|c| c.is_uppercase() || c.is_numeric()) || hw > ww;
    if !termish {
        return false;
    }
    let sim = similarity(h, w);
    let same_start = sound_key(h).chars().next() == sound_key(w).chars().next();
    sim >= 0.5 || (same_start && sim >= 0.3)
}

/// The correction between the field as it was after inserting (`before`)
/// and now (`after`), if there is exactly one plausible one inside the
/// inserted text.
pub fn find_correction(inserted: &str, before: &str, after: &str) -> Option<Correction> {
    let ins = inserted.trim();
    if ins.is_empty() || before == after {
        return None;
    }
    let b: Vec<char> = before.chars().collect();
    let a: Vec<char> = after.chars().collect();
    let start_byte = before.rfind(ins)?;
    let s = before[..start_byte].chars().count();
    let e = s + ins.chars().count();

    let p = b.iter().zip(&a).take_while(|(x, y)| x == y).count();
    let max_q = b.len().min(a.len()) - p;
    let q = b
        .iter()
        .rev()
        .zip(a.iter().rev())
        .take(max_q)
        .take_while(|(x, y)| x == y)
        .count();
    let (b_end, a_end) = (b.len() - q, a.len() - q);
    let (raw_b, raw_a) = (&b[p..b_end], &a[p..a_end]);
    // Words changed, nothing else: no punctuation added or removed (that is
    // more text typed, or a sentence rewritten), and text only typed or only
    // deleted counts when it stays inside one word ("Jon" → "John").
    let words_only = |r: &[char]| r.iter().all(|c| is_word_char(*c) || *c == ' ');
    if !words_only(raw_b) || !words_only(raw_a) {
        return None;
    }
    if (raw_b.is_empty() && raw_a.contains(&' ')) || (raw_a.is_empty() && raw_b.contains(&' ')) {
        return None;
    }
    // Whole words on both sides. The prefix and suffix are shared, so the
    // same steps apply to both strings.
    let mut start = p;
    while start > 0 && is_word_char(b[start - 1]) {
        start -= 1;
    }
    let mut grow = 0;
    while b_end + grow < b.len() && is_word_char(b[b_end + grow]) {
        grow += 1;
    }
    let (b_end, a_end) = (b_end + grow, a_end + grow);
    if start < s || b_end > e {
        return None;
    }
    let old: String = b[start..b_end].iter().collect();
    let new: String = a[start..a_end].iter().collect();
    let (heard, written) = (trim_non_word(&old), trim_non_word(&new));
    plausible(heard, written).then(|| Correction {
        heard: heard.to_string(),
        written: written.to_string(),
    })
}

/// What the engine does after a read of the field.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    /// Read again in [`POLL_EVERY`].
    Continue,
    /// Stop watching; with a correction to propose, if one was found.
    Done(Option<Correction>),
}

/// One inserted dictation being watched for a correction.
#[derive(Debug)]
pub struct Watch {
    inserted: String,
    app: Option<String>,
    started: Instant,
    /// The field once it held the inserted text.
    baseline: Option<String>,
    last: Option<String>,
}

impl Watch {
    pub fn new(inserted: &str, app: Option<&str>, now: Instant) -> Self {
        Self {
            inserted: inserted.trim().to_string(),
            app: app.map(str::to_string),
            started: now,
            baseline: None,
            last: None,
        }
    }

    /// `app` is the focused app now, `value` the focused field's text (None
    /// when there is no readable field, or it is a password field).
    pub fn observe(&mut self, now: Instant, app: Option<&str>, value: Option<&str>) -> Step {
        let elapsed = now.saturating_duration_since(self.started);
        if elapsed > WATCH_FOR || app != self.app.as_deref() {
            return Step::Done(None);
        }
        let Some(value) = value.filter(|v| v.chars().count() <= MAX_FIELD_CHARS) else {
            return Step::Done(None);
        };
        let Some(baseline) = &self.baseline else {
            if !self.inserted.is_empty() && value.contains(&self.inserted) {
                self.baseline = Some(value.to_string());
                self.last = Some(value.to_string());
                return Step::Continue;
            }
            return if elapsed > FIND_WITHIN {
                Step::Done(None)
            } else {
                Step::Continue
            };
        };
        let stable = self.last.as_deref() == Some(value);
        if value != baseline
            && stable
            && let Some(c) = find_correction(&self.inserted, baseline, value)
        {
            return Step::Done(Some(c));
        }
        self.last = Some(value.to_string());
        Step::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fix(heard: &str, written: &str) -> Option<Correction> {
        Some(Correction {
            heard: heard.into(),
            written: written.into(),
        })
    }

    #[test]
    fn sound_keys_fold_spellings() {
        assert_eq!(sound_key("Seigliff"), sound_key("Sayglyph"));
        assert_eq!(sound_key("Philipp"), sound_key("Filip"));
        assert_eq!(sound_key("Meier"), sound_key("Meyer"));
        assert_ne!(sound_key("Monday"), sound_key("Tuesday"));
    }

    #[test]
    fn edit_distance_basics() {
        assert_eq!(edit_distance("", "abc"), 3);
        assert_eq!(edit_distance("kitten", "sitting"), 3);
        assert_eq!(edit_distance("größe", "grösse"), 2);
    }

    #[test]
    fn single_word_correction_is_found() {
        let ins = "Wir testen Seigliff am Mittwoch.";
        let before = format!("Hallo Anna, {ins}");
        let after = "Hallo Anna, Wir testen Sayglyph am Mittwoch.";
        assert_eq!(
            find_correction(ins, &before, after),
            fix("Seigliff", "Sayglyph")
        );
    }

    #[test]
    fn correction_at_start_and_end_of_insertion() {
        let ins = "Seigliff works.";
        assert_eq!(
            find_correction(ins, ins, "Sayglyph works."),
            fix("Seigliff", "Sayglyph")
        );
        let ins = "We use Kuber Nettis";
        assert_eq!(
            find_correction(ins, ins, "We use Kubernetes"),
            fix("Kuber Nettis", "Kubernetes")
        );
        // Trailing punctuation is not part of the word.
        let ins = "Ask Jon.";
        assert_eq!(find_correction(ins, ins, "Ask John."), fix("Jon", "John"));
    }

    #[test]
    fn multi_word_heard_merged_into_one_term() {
        let ins = "deploy it on cooper nettis today";
        assert_eq!(
            find_correction(ins, ins, "deploy it on Kubernetes today"),
            fix("cooper nettis", "Kubernetes")
        );
    }

    #[test]
    fn case_changes() {
        let ins = "my new iphone is great";
        assert_eq!(
            find_correction(ins, ins, "my new iPhone is great"),
            fix("iphone", "iPhone")
        );
        // Capitalising the first letter only is style, not spelling.
        let ins = "see you monday then";
        assert_eq!(find_correction(ins, ins, "see you Monday then"), None);
    }

    #[test]
    fn edits_outside_the_inserted_text_are_ignored() {
        let ins = "we ship Seigliff";
        let before = format!("Draft from Jon: {ins}");
        let after = format!("Draft from John: {ins}");
        assert_eq!(find_correction(ins, &before, &after), None);
    }

    #[test]
    fn typing_more_or_deleting_is_no_correction() {
        let ins = "Thanks Anna";
        assert_eq!(find_correction(ins, ins, "Thanks Anna, see you"), None);
        assert_eq!(find_correction(ins, ins, "Thanks"), None);
        assert_eq!(find_correction(ins, ins, ins), None);
    }

    #[test]
    fn large_edits_are_ignored() {
        let ins = "please send me the quarterly numbers by Friday";
        assert_eq!(
            find_correction(ins, ins, "please forward the Q3 report to Finance tomorrow"),
            None
        );
        // A correction plus text typed after it: two regions, too unsure.
        let ins = "Seigliff is ready";
        assert_eq!(
            find_correction(ins, ins, "Sayglyph is ready to ship now"),
            None
        );
    }

    #[test]
    fn rewording_grammar_and_stop_words_are_not_learned() {
        for (ins, after) in [
            ("we meet on Monday", "we meet on Tuesday"),
            ("the meeting is long", "the meetings is long"),
            ("I saw the car", "I saw a car"),
            ("Wir sehen uns morgen", "Wir sehen uns übermorgen"),
            ("call me at 3", "call me at 4"),
            ("it costs 10 dollars", "it costs 12 dollars"),
            ("the big house", "the large house"),
            ("Das ist gut", "Das ist schlecht"),
        ] {
            assert_eq!(find_correction(ins, ins, after), None, "{ins} → {after}");
        }
    }

    #[test]
    fn names_and_terms_are_learned() {
        for (ins, after, heard, written) in [
            ("Hi Anna,", "Hi Hanna,", "Anna", "Hanna"),
            (
                "Treffen mit Herrn Meier",
                "Treffen mit Herrn Meyer",
                "Meier",
                "Meyer",
            ),
            ("open the jason file", "open the JSON file", "jason", "JSON"),
            ("push to get hub", "push to GitHub", "get hub", "GitHub"),
            ("Grüße an Philipp", "Grüße an Filip", "Philipp", "Filip"),
            (
                "we use post gress",
                "we use Postgres",
                "post gress",
                "Postgres",
            ),
        ] {
            assert_eq!(
                find_correction(ins, ins, after),
                fix(heard, written),
                "{ins} → {after}"
            );
        }
    }

    #[test]
    fn plausibility_limits() {
        assert!(!plausible("", "X"));
        assert!(!plausible("a b c d", "Abcd"));
        assert!(!plausible("x", &"Y".repeat(41)));
        assert!(!plausible("Jon", "J"));
        assert!(!plausible("Jon", "Jo\nn"));
        assert!(plausible("Jon", "John"));
    }

    #[test]
    fn repeated_text_uses_the_last_occurrence() {
        let ins = "Seigliff";
        let before = "Seigliff and Seigliff";
        assert_eq!(
            find_correction(ins, before, "Seigliff and Sayglyph"),
            fix("Seigliff", "Sayglyph")
        );
        assert_eq!(find_correction(ins, before, "Sayglyph and Seigliff"), None);
    }

    #[test]
    fn watch_needs_a_stable_change() {
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_millis(s);
        let app = Some("com.apple.mail");
        let mut w = Watch::new(" Wir testen Seigliff.", app, t0);
        // Paste not landed yet.
        assert_eq!(w.observe(at(500), app, Some("Hallo")), Step::Continue);
        assert_eq!(
            w.observe(at(1500), app, Some("Hallo Wir testen Seigliff.")),
            Step::Continue
        );
        // Half typed, then deleted: keep watching.
        assert_eq!(
            w.observe(at(3000), app, Some("Hallo Wir testen Say.")),
            Step::Continue
        );
        assert_eq!(
            w.observe(at(4500), app, Some("Hallo Wir testen .")),
            Step::Continue
        );
        assert_eq!(
            w.observe(at(6000), app, Some("Hallo Wir testen .")),
            Step::Continue
        );
        assert_eq!(
            w.observe(at(7500), app, Some("Hallo Wir testen Sayglyph.")),
            Step::Continue
        );
        assert_eq!(
            w.observe(at(9000), app, Some("Hallo Wir testen Sayglyph.")),
            Step::Done(fix("Seigliff", "Sayglyph"))
        );
    }

    #[test]
    fn watch_stops_on_app_switch_password_field_timeout() {
        let t0 = Instant::now();
        let app = Some("com.apple.mail");
        let text = Some("Seigliff");
        let mut w = Watch::new("Seigliff", app, t0);
        assert_eq!(w.observe(t0, app, text), Step::Continue);
        assert_eq!(
            w.observe(t0 + POLL_EVERY, Some("com.other"), Some("Sayglyph")),
            Step::Done(None)
        );
        let mut w = Watch::new("Seigliff", app, t0);
        assert_eq!(w.observe(t0, app, None), Step::Done(None));
        let mut w = Watch::new("Seigliff", app, t0);
        assert_eq!(w.observe(t0, app, text), Step::Continue);
        assert_eq!(
            w.observe(t0 + WATCH_FOR + POLL_EVERY, app, Some("Sayglyph")),
            Step::Done(None)
        );
        // The insertion never showed up in the field.
        let mut w = Watch::new("Seigliff", app, t0);
        assert_eq!(
            w.observe(t0 + FIND_WITHIN + POLL_EVERY, app, Some("other")),
            Step::Done(None)
        );
        // Huge fields are not watched.
        let mut w = Watch::new("Seigliff", app, t0);
        let big = "x".repeat(MAX_FIELD_CHARS + 1);
        assert_eq!(w.observe(t0, app, Some(&big)), Step::Done(None));
    }
}
