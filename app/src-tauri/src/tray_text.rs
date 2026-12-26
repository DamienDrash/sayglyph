//! Texts of the menu-bar menu and of VoiceOver announcements in the UI
//! language. They come from the same locale files as the windows
//! (app/src/locales, sections "tray", "keys", "overlay" and "notice";
//! plain strings only, no plural forms), compiled in, so a translation lives
//! in one place.

use std::collections::HashMap;
use std::sync::OnceLock;

use sayglyph_core::settings::UI_LANGUAGES;
use serde_json::Value;

macro_rules! locales {
    ($($code:literal),*) => {
        [$(($code, include_str!(concat!("../../src/locales/", $code, ".json")))),*]
    };
}

const FILES: [(&str, &str); 12] = locales!(
    "en", "zh", "hi", "es", "ar", "fr", "bn", "pt", "ru", "id", "de", "bg"
);

fn tables() -> &'static HashMap<&'static str, HashMap<String, String>> {
    static T: OnceLock<HashMap<&'static str, HashMap<String, String>>> = OnceLock::new();
    T.get_or_init(|| {
        FILES
            .iter()
            .map(|(code, json)| {
                let root = serde_json::from_str::<Value>(json).unwrap_or_default();
                let mut map = HashMap::new();
                for section in ["tray", "keys", "overlay", "notice"] {
                    if let Some(obj) = root.get(section).and_then(Value::as_object) {
                        for (k, v) in obj {
                            if let Some(s) = v.as_str() {
                                map.insert(format!("{section}.{k}"), s.to_string());
                            }
                        }
                    }
                }
                (*code, map)
            })
            .collect()
    })
}

/// "system" → the first preferred macOS language we have, else English.
pub fn resolve(pref: &str) -> &'static str {
    if let Some(code) = UI_LANGUAGES.iter().find(|c| **c == pref) {
        return code;
    }
    for lang in preferred_languages() {
        let base = lang.split(['-', '_']).next().unwrap_or("").to_lowercase();
        if let Some(code) = UI_LANGUAGES.iter().find(|c| **c == base) {
            return code;
        }
    }
    "en"
}

/// The user's languages as the system lists them ("de-DE", "en-US" …).
#[cfg(target_os = "macos")]
pub fn preferred_languages() -> Vec<String> {
    objc2_foundation::NSLocale::preferredLanguages()
        .iter()
        .map(|s| s.to_string())
        .collect()
}

#[cfg(not(target_os = "macos"))]
pub fn preferred_languages() -> Vec<String> {
    sys_locale::get_locales().collect()
}

/// The text for `key` in `lang` (falls back to English), with `{name}`
/// placeholders filled from `params`.
pub fn text(lang: &str, key: &str, params: &[(&str, &str)]) -> String {
    let t = tables();
    let mut s = t
        .get(lang)
        .and_then(|m| m.get(key))
        .filter(|s| !s.is_empty())
        .or_else(|| t.get("en").and_then(|m| m.get(key)))
        .cloned()
        .unwrap_or_else(|| key.to_string());
    for (name, value) in params {
        s = s.replace(&format!("{{{name}}}"), value);
    }
    s
}

/// Key caps of the shortcut for running text, e.g. "⌃+right ⌥", isolated
/// left to right (U+2066 … U+2069) so the order holds inside Arabic text.
pub fn keys(lang: &str, caps: &[String]) -> String {
    let keys = caps
        .iter()
        .map(|c| match c.strip_prefix("right ") {
            Some(k) => text(lang, "keys.right", &[("key", k)]),
            None => c.clone(),
        })
        .map(|k| {
            // Mac key caps are lower-case words ("space"); Windows and Linux
            // write "Ctrl", "Space".
            if cfg!(target_os = "macos")
                && k.len() >= 3
                && k.chars().all(|c| c.is_ascii_alphabetic())
            {
                k.to_lowercase()
            } else {
                k
            }
        })
        .collect::<Vec<_>>()
        .join("+");
    format!("\u{2066}{keys}\u{2069}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_every_tray_text() {
        let en = &tables()["en"];
        assert!(en.len() >= 10, "tray section missing in en.json");
        for (code, map) in tables() {
            for k in en.keys() {
                assert!(map.contains_key(k), "{code}.json lacks tray.{k}");
            }
        }
    }

    #[test]
    fn falls_back_and_fills_placeholders() {
        assert_eq!(text("de", "nope", &[]), "nope");
        assert!(text("xx", "tray.ready", &[("key", "fn")]).contains("fn"));
        let space = if cfg!(target_os = "macos") {
            "space"
        } else {
            "Space"
        };
        assert_eq!(
            keys("de", &["⌃".into(), "right ⌥".into(), "Space".into()]),
            format!("\u{2066}⌃+rechte ⌥+{space}\u{2069}")
        );
        assert_eq!(resolve("bg"), "bg");
    }
}
