//! What the model host reads: any line gives a request or an error, and a
//! request survives encoding unchanged.
#![no_main]
use libfuzzer_sys::fuzz_target;
use sayglyph_llm_protocol::{encode, parse_request};

fuzz_target!(|data: &[u8]| {
    let Ok(line) = std::str::from_utf8(data) else {
        return;
    };
    if let Ok(req) = parse_request(line) {
        let again = encode(&req);
        assert!(!again.contains('\n'), "an encoded request is one line");
        assert_eq!(parse_request(&again).as_ref(), Ok(&req));
    }
});
