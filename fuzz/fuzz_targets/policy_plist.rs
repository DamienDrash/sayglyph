//! Managed preferences (XML or binary plist): any bytes must give a policy or an error.
#![no_main]
use libfuzzer_sys::fuzz_target;
use sayglyph_core::policy::Policy;
use sayglyph_core::settings::Settings;

fuzz_target!(|data: &[u8]| {
    if let Ok((policy, _unknown)) = Policy::from_plist(data) {
        let _ = policy.apply(Settings::default());
        let _ = policy.app_blocked(None);
    }
});
