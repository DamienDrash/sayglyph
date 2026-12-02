//! Windows registry values as Group Policy writes them. The input is split
//! at 0xFF bytes; each part is the raw value for one name and type.
#![no_main]
use libfuzzer_sys::fuzz_target;
use sayglyph_core::policy::registry_value::{self, Kind};
use sayglyph_core::settings::Settings;

fuzz_target!(|data: &[u8]| {
    let parts: Vec<&[u8]> = data.split(|b| *b == 0xff).collect();
    let pick = |name: &str, salt: usize| -> Option<Vec<u8>> {
        let i = name.bytes().map(usize::from).sum::<usize>() + salt;
        let part = parts.get(i % parts.len().max(1))?;
        (!part.is_empty()).then(|| part.to_vec())
    };
    let get = |name: &str, kind: Kind| pick(name, kind as usize);
    let get_list = |name: &str| -> Vec<Vec<u8>> {
        (0..parts.len().min(64))
            .filter_map(|i| pick(name, 7 + i))
            .collect()
    };
    let policy = registry_value::policy(&get, &get_list);
    let _ = policy.apply(Settings::default());
    for p in &parts {
        let _ = registry_value::dword(p);
        let _ = registry_value::sz(p);
        let _ = registry_value::multi_sz(p);
    }
});
