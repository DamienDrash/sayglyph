//! Deterministic clean-up applied to every transcript (before any LLM pass).

/// Trims whitespace and drops Whisper's non-speech markers such as
/// `[BLANK_AUDIO]` or `(Musik)`.
pub fn tidy(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut depth = 0u32;
    for c in raw.chars() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::tidy;

    #[test]
    fn drops_markers_and_spaces() {
        assert_eq!(tidy(" [BLANK_AUDIO] "), "");
        assert_eq!(tidy("  Hallo   Welt (Musik) "), "Hallo Welt");
    }
}
