//! `settings.json`: any bytes give settings or an error; what is read can
//! be saved and read back the same, with nothing dropped.
#![no_main]
use libfuzzer_sys::fuzz_target;
use sayglyph_core::settings::Settings;

fuzz_target!(|data: &[u8]| {
    let Ok((mut s, _dropped)) = Settings::from_json(data) else {
        return;
    };
    s.migrate();
    let _ = s.validate();
    let bytes = serde_json::to_vec(&s).expect("settings serialise");
    let (back, dropped) = Settings::from_json(&bytes).expect("saved settings read back");
    assert!(dropped.is_empty(), "dropped {dropped:?}");
    assert_eq!(back, s);
});
