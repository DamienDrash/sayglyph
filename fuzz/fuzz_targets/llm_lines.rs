//! Line framing on both sides: whatever arrives (huge, partial, not UTF-8),
//! the reader ends, never returns more than the limit, and loses no line
//! that fits.
#![no_main]
use std::io::BufReader;

use libfuzzer_sys::fuzz_target;
use sayglyph_llm_protocol::{Line, read_line};

fuzz_target!(|data: &[u8]| {
    let Some((&cfg, input)) = data.split_first() else {
        return;
    };
    let max = usize::from(cfg % 64) + 1;
    let cap = usize::from(cfg / 64) + 1;
    let mut reader = BufReader::with_capacity(cap, input);
    let mut lines = 0;
    loop {
        match read_line(&mut reader, max).unwrap() {
            Line::Eof => break,
            Line::Text(t) => assert!(t.len() <= max),
            Line::TooLong | Line::NotUtf8 => {}
        }
        lines += 1;
        assert!(lines <= input.len(), "more lines than bytes: the reader is stuck");
    }
    let expected = input.split(|b| *b == b'\n').count() - usize::from(input.ends_with(b"\n"));
    assert_eq!(lines, if input.is_empty() { 0 } else { expected });
});
