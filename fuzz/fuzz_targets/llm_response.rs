//! What the app reads from the model host: any line gives a response or an
//! error, and a response survives encoding unchanged.
#![no_main]
use libfuzzer_sys::fuzz_target;
use sayglyph_llm_protocol::{encode, parse_response};

fuzz_target!(|data: &[u8]| {
    let Ok(line) = std::str::from_utf8(data) else {
        return;
    };
    if let Ok(resp) = parse_response(line) {
        let again = encode(&resp);
        assert!(!again.contains('\n'));
        assert_eq!(parse_response(&again).as_ref(), Ok(&resp));
    }
});
