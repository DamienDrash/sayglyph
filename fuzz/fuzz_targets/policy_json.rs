//! `/etc/sayglyph/policy.json`: any bytes must give a policy or an error.
#![no_main]
use libfuzzer_sys::fuzz_target;
use sayglyph_core::policy::Policy;
use sayglyph_core::settings::Settings;

fuzz_target!(|data: &[u8]| {
    if let Ok((policy, _unknown)) = Policy::from_json(data) {
        let eff = policy.apply(Settings::default());
        let _ = policy.app_blocked(Some("notepad.exe"));
        let _ = policy.model_allowed("qwen3-4b");
        let _ = serde_json::to_string(&eff);
    }
});
