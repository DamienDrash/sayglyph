//! Shortcut specs ("ctrl+shift+space") from the command line and settings:
//! parsing never panics, checks run on every system, and a parsed
//! shortcut's spec parses back to the same shortcut.
#![no_main]
use libfuzzer_sys::fuzz_target;
use sayglyph_core::platform::Os;
use sayglyph_core::shortcut::Shortcut;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    if let Ok(sc) = text.parse::<Shortcut>() {
        for os in [Os::Macos, Os::Windows, Os::Linux] {
            let _ = sc.check_for(os);
            let _ = sc.caps_for(os);
            let _ = sc.command_modifier_for(os);
        }
        let _ = sc.to_string();
        let spec = sc.spec();
        assert_eq!(spec.parse::<Shortcut>().as_ref(), Ok(&sc), "spec {spec:?}");
    }
    // The settings file form, including the strings of earlier versions.
    if let Ok(sc) = serde_json::from_slice::<Shortcut>(data) {
        let _ = sc.check();
        let _ = sc.spec();
    }
});
