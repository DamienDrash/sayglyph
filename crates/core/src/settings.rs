//! User settings, stored as JSON next to the database. Missing fields and
//! fields with a value this version cannot read fall back to defaults, so old
//! files keep working after upgrades. Keys this version does not know (from
//! a newer version) are kept and written back unchanged, so going back to an
//! older version and forward again loses nothing.
//!
//! Before anything changes a file that is unreadable, has unreadable values
//! or comes from an older layout, a copy is kept next to it
//! (`settings.json.bak-…`, owner-only).

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::paths;
pub use crate::shortcut::Shortcut;

/// Dictating in a second language with a shortcut of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecondLanguage {
    pub trigger: Shortcut,
    /// "auto" or an ISO 639-1 code.
    pub language: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    Formal,
    #[default]
    Casual,
    VeryCasual,
    Excited,
    /// No rewording at all: punctuation and fillers only (code, terminals).
    Verbatim,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Personal,
    Work,
    Email,
    Code,
    Other,
}

impl Category {
    pub const ALL: [Category; 5] = [
        Category::Personal,
        Category::Work,
        Category::Email,
        Category::Code,
        Category::Other,
    ];
    pub fn as_str(self) -> &'static str {
        match self {
            Category::Personal => "personal",
            Category::Work => "work",
            Category::Email => "email",
            Category::Code => "code",
            Category::Other => "other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CleanupLevel {
    /// Transcript as recognised, only whitespace and noise markers removed.
    None,
    /// Rules only: fillers, dictionary, snippets, spoken commands. No model.
    Light,
    /// Rules plus the local language model (fillers, self-corrections, lists, style).
    #[default]
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum InsertMethod {
    /// Clipboard plus ⌘V (Ctrl+V on Windows and Linux); the previous
    /// clipboard is restored afterwards.
    #[default]
    Paste,
    /// Synthetic typing; slower, but leaves the clipboard alone.
    Type,
}

/// Where the recording indicator appears. The stored names stay as they
/// were; `Top` now means "at the notch" (or top centre below the menu bar on
/// screens without one).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OverlayPosition {
    Bottom,
    /// At the notch; top centre below the menu bar without a notch.
    #[default]
    Top,
    Hidden,
}

/// Version of the settings file layout. Files without a version are 0.
/// 1: the recording indicator moved to the notch; a stored "bottom" (the old
/// default) becomes "top" once. (Sayglyph 0.2.x writes 1.)
///
/// A new version adds a step to [`Settings::migrate`] and a fixture under
/// `crates/core/tests/fixtures/`.
pub const SETTINGS_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LlmProvider {
    /// Bundled llama.cpp host with a downloaded GGUF model.
    Builtin { model: String },
    /// An OpenAI-compatible server on this machine (Ollama, LM Studio,
    /// llama-server). Only loopback addresses are accepted.
    LocalEndpoint { url: String, model: String },
}

impl Default for LlmProvider {
    fn default() -> Self {
        LlmProvider::Builtin {
            model: crate::models::DEFAULT_LLM.into(),
        }
    }
}

/// Languages of the app's own interface (app/src/locales): the ten most
/// spoken languages, plus German and Bulgarian.
pub const UI_LANGUAGES: [&str; 12] = [
    "en", "zh", "hi", "es", "ar", "fr", "bn", "pt", "ru", "id", "de", "bg",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default = "Settings::file_defaults")]
pub struct Settings {
    /// File layout version, see [`SETTINGS_VERSION`]. Missing means 0 (a
    /// file from before versions existed); `save` always writes the current one.
    #[serde(default)]
    pub version: u32,
    pub trigger: Shortcut,
    /// Double-tap the trigger to dictate hands-free until the next tap.
    pub hands_free_double_tap: bool,
    /// Trigger + Control starts command mode (edit selected text by voice).
    pub command_mode: bool,
    /// Presses shorter than this are ignored (accidental taps).
    pub min_press_ms: u32,
    /// Hard stop for one dictation.
    pub max_recording_secs: u32,
    pub input_device: Option<String>,
    pub sounds: bool,
    pub speech_model: String,
    /// "auto" or an ISO 639-1 code.
    pub language: String,
    /// A second shortcut that dictates in a language of its own.
    pub second_language: Option<SecondLanguage>,
    pub cleanup: CleanupLevel,
    pub llm: LlmProvider,
    pub styles: BTreeMap<Category, Style>,
    /// Bundle id → category, overriding the built-in mapping.
    pub app_categories: BTreeMap<String, Category>,
    pub insert: InsertMethod,
    pub restore_clipboard: bool,
    pub overlay: OverlayPosition,
    /// Show the words recognised so far in the recording indicator while
    /// speaking (display only; see `live`). Runs only where the device is
    /// fast enough.
    pub live_text: bool,
    pub history: bool,
    pub history_retention_days: u32,
    /// Opt-in: read the selected text of the focused app for command mode.
    pub context_from_selection: bool,
    /// Learning dictionary: after inserting, watch the focused field for a
    /// minute and propose a dictionary entry when a word is corrected. Only
    /// proposes; nothing is added without the person's consent.
    pub learn_from_corrections: bool,
    /// Opt-in: read the text before the caret in the focused field and use
    /// names and terms from it as spelling hints. Never stored.
    pub context_from_field: bool,
    pub launch_at_login: bool,
    /// "system" or one of [`UI_LANGUAGES`].
    pub ui_language: String,
    pub onboarding_done: bool,
    /// Desktop app: look for a signed update at most once a day. Checks on
    /// demand stay possible when this is off (unless the policy forbids them).
    pub update_check: bool,
    /// Where models are downloaded from (see [`crate::models::Source`]).
    pub model_source: crate::models::ModelSource,
    /// The base URL (https) of a model mirror, for `model_source: "custom"`.
    pub model_mirror_url: Option<String>,
    /// Keys of a newer version, kept as they are (see the module docs).
    #[serde(flatten)]
    pub unknown: BTreeMap<String, serde_json::Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Self::default_for(crate::gpu::available())
    }
}

impl Settings {
    /// The settings of a new installation, with or without a GPU.
    pub fn default_for(gpu: bool) -> Self {
        let styles = Category::ALL
            .iter()
            .map(|c| {
                let s = match c {
                    Category::Email | Category::Work => Style::Formal,
                    Category::Code => Style::Verbatim,
                    _ => Style::Casual,
                };
                (*c, s)
            })
            .collect();
        Self {
            version: SETTINGS_VERSION,
            trigger: Shortcut::default(),
            hands_free_double_tap: true,
            command_mode: true,
            min_press_ms: 300,
            max_recording_secs: 600,
            input_device: None,
            sounds: true,
            speech_model: crate::models::default_speech(gpu).into(),
            language: "auto".into(),
            second_language: None,
            // The clean-up model takes 7–15 s per dictation on the processor
            // alone (docs/research/2026-12-02-latency.md): without a GPU,
            // start with the rules and offer the model in Settings.
            cleanup: if gpu {
                CleanupLevel::Full
            } else {
                CleanupLevel::Light
            },
            llm: LlmProvider::default(),
            styles,
            app_categories: BTreeMap::new(),
            insert: InsertMethod::Paste,
            restore_clipboard: true,
            overlay: OverlayPosition::Top,
            live_text: true,
            history: true,
            history_retention_days: 30,
            context_from_selection: true,
            learn_from_corrections: true,
            context_from_field: false,
            launch_at_login: false,
            ui_language: "system".into(),
            onboarding_done: false,
            update_check: true,
            model_source: crate::models::ModelSource::default(),
            model_mirror_url: None,
            unknown: BTreeMap::new(),
        }
    }

    /// For keys a file does not have. serde asks for these on every read, so
    /// they must not start the graphics drivers; [`Settings::from_json`]
    /// asks only if one of the two keys that depend on the GPU is missing.
    fn file_defaults() -> Self {
        Self::default_for(crate::gpu::BUILT_IN)
    }

    fn fill_missing(&mut self, has: impl Fn(&str) -> bool, gpu: impl Fn() -> bool) {
        let (speech, cleanup) = (has("speech_model"), has("cleanup"));
        if speech && cleanup {
            return;
        }
        let d = Self::default_for(gpu());
        if !speech {
            self.speech_model = d.speech_model;
        }
        if !cleanup {
            self.cleanup = d.cleanup;
        }
    }

    /// Reads the settings file. A missing file gives the defaults. See
    /// [`Settings::from_json`] for unreadable values; a file that is not a
    /// JSON object at all is an error (after a backup copy).
    pub fn load() -> Result<Self> {
        let path = paths::settings_file()?;
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.into()),
        };
        let (mut s, dropped) = match Self::from_json(&bytes) {
            Ok(v) => v,
            Err(e) => {
                backup(&path, "unreadable");
                return Err(e).with_context(|| format!("read {}", path.display()));
            }
        };
        if !dropped.is_empty() {
            log::warn!(
                "settings: unreadable values replaced by defaults: {}",
                dropped.join(", ")
            );
            backup(&path, "unreadable");
        }
        if s.version < SETTINGS_VERSION {
            backup(&path, &format!("v{}", s.version));
        }
        s.migrate();
        Ok(s)
    }

    /// Parses a settings file leniently: every key whose value cannot be
    /// read (a value of a newer version, a typo in a hand-edited file) keeps
    /// its default, instead of the whole file falling back to defaults.
    /// Returns the settings and the keys that were dropped. Does not migrate.
    pub fn from_json(bytes: &[u8]) -> Result<(Self, Vec<String>)> {
        let value: serde_json::Value =
            serde_json::from_slice(bytes).context("settings are not valid JSON")?;
        let serde_json::Value::Object(map) = value else {
            anyhow::bail!("settings are not a JSON object");
        };
        if let Ok(mut s) = serde_json::from_value::<Self>(serde_json::Value::Object(map.clone())) {
            s.fill_missing(|k| map.contains_key(k), crate::gpu::available);
            return Ok((s, Vec::new()));
        }
        let mut good = serde_json::Map::new();
        let mut dropped = Vec::new();
        for (key, v) in map {
            let mut one = serde_json::Map::new();
            one.insert(key.clone(), v.clone());
            if serde_json::from_value::<Self>(serde_json::Value::Object(one)).is_ok() {
                good.insert(key, v);
            } else {
                dropped.push(key);
            }
        }
        let mut s: Self = serde_json::from_value(serde_json::Value::Object(good.clone()))
            .context("settings cannot be read")?;
        s.fill_missing(|k| good.contains_key(k), crate::gpu::available);
        Ok((s, dropped))
    }

    /// Upgrades values stored by older versions, once: the version written
    /// by [`Settings::save`] keeps a later choice (such as "bottom") as it is.
    /// A file of a newer version keeps its version number, so that its own
    /// migrations do not run a second time when that version reads it again.
    pub fn migrate(&mut self) {
        if self.version < 1 && self.overlay == OverlayPosition::Bottom {
            self.overlay = OverlayPosition::Top;
        }
        // A settings file from a Mac on Windows or Linux: there is no fn key.
        if self.trigger.check() == Err(crate::shortcut::Conflict::NoFnKey) {
            self.trigger = Shortcut::default();
        }
        if self
            .second_language
            .as_ref()
            .is_some_and(|s| s.trigger.check() == Err(crate::shortcut::Conflict::NoFnKey))
        {
            self.second_language = None;
        }
        self.version = self.version.max(SETTINGS_VERSION);
    }

    /// Keeps keys of a newer version that `self` lost on the way through a
    /// UI that does not know them.
    pub fn keep_unknown_from(&mut self, stored: &Settings) {
        for (k, v) in &stored.unknown {
            self.unknown.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }

    /// Atomic write (temp file + rename), owner-only permissions. Writes at
    /// least the current [`SETTINGS_VERSION`]: whatever is saved now was
    /// chosen with this version, whoever built the value.
    pub fn save(&self) -> Result<()> {
        paths::ensure_home()?;
        let path = paths::settings_file()?;
        let tmp = path.with_extension("json.tmp");
        let current = Self {
            version: self.version.max(SETTINGS_VERSION),
            ..self.clone()
        };
        std::fs::write(&tmp, serde_json::to_vec_pretty(&current)?)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
        }
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }

    pub fn style_for(&self, category: Category) -> Style {
        self.styles.get(&category).copied().unwrap_or_default()
    }

    /// The second language, if its shortcut can be used. A hand-edited file
    /// may hold one that [`Settings::validate`] would refuse: ignored.
    pub fn usable_second_language(&self) -> Option<&SecondLanguage> {
        self.second_language.as_ref().filter(|s| {
            s.trigger.check().is_ok()
                && !s.trigger.overlaps(&self.trigger)
                && (s.language == "auto" || crate::lang::is_known(&s.language))
        })
    }

    /// Checks values a UI or a hand-edited file could get wrong.
    pub fn validate(&self) -> Result<()> {
        anyhow::ensure!(
            self.ui_language == "system" || UI_LANGUAGES.contains(&self.ui_language.as_str()),
            "unknown UI language {}",
            self.ui_language
        );
        anyhow::ensure!(
            self.language == "auto" || crate::lang::is_known(&self.language),
            "unknown language {}",
            self.language
        );
        anyhow::ensure!(
            (50..=2000).contains(&self.min_press_ms),
            "min_press_ms out of range"
        );
        anyhow::ensure!(
            (10..=3600).contains(&self.max_recording_secs),
            "max_recording_secs out of range"
        );
        anyhow::ensure!(
            self.history_retention_days <= 3650,
            "retention out of range"
        );
        if let LlmProvider::LocalEndpoint { url, .. } = &self.llm {
            crate::llm::check_loopback(url)?;
        }
        if let Some(url) = &self.model_mirror_url {
            crate::models::check_mirror_url(url)?;
        }
        crate::models::Source::from_settings(self)?;
        self.trigger
            .check()
            .map_err(|c| anyhow::anyhow!("shortcut {}: {c}", self.trigger))?;
        if let Some(s) = &self.second_language {
            anyhow::ensure!(
                s.language == "auto" || crate::lang::is_known(&s.language),
                "unknown language {}",
                s.language
            );
            s.trigger
                .check()
                .map_err(|c| anyhow::anyhow!("shortcut {}: {c}", s.trigger))?;
            anyhow::ensure!(
                !s.trigger.overlaps(&self.trigger),
                "the shortcuts {} and {} overlap",
                self.trigger,
                s.trigger
            );
        }
        Ok(())
    }
}

/// Copies `path` to `<path>.bak-<tag>` (owner-only) unless that copy
/// exists already: the first copy is the one worth keeping.
fn backup(path: &std::path::Path, tag: &str) {
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".bak-{tag}"));
    let target = std::path::PathBuf::from(name);
    if target.exists() {
        return;
    }
    if let Err(e) = paths::copy_private(path, &target) {
        log::warn!("settings backup {}: {e}", target.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_numbers_survive_save_and_reload() {
        // Found by the settings_json fuzz target: without serde_json's
        // `float_roundtrip`, 1e-50 comes back as 9.999999999999999e-51.
        let (s, _) = Settings::from_json(br#"{"future_setting":1e-50}"#).unwrap();
        assert_eq!(s.unknown["future_setting"].as_f64(), Some(1e-50));
        let bytes = serde_json::to_vec(&s).unwrap();
        let (back, dropped) = Settings::from_json(&bytes).unwrap();
        assert!(dropped.is_empty());
        assert_eq!(back, s);
    }

    #[test]
    fn defaults_round_trip_and_validate() {
        let s = Settings::default();
        s.validate().unwrap();
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), s);
    }

    /// A saved choice stays, whatever graphics card is added or removed;
    /// only a key the file lacks follows the computer.
    #[test]
    fn saved_values_do_not_depend_on_the_graphics_card() {
        let (small, turbo) = (crate::models::SPEECH_CPU, crate::models::SPEECH_GPU);
        for (gpu, speech, cleanup) in [
            (true, turbo, CleanupLevel::Full),
            (false, small, CleanupLevel::Light),
        ] {
            let d = Settings::default_for(gpu);
            assert_eq!((d.speech_model.as_str(), d.cleanup), (speech, cleanup));
            let saved = Settings::default_for(!gpu);
            let mut s = saved.clone();
            s.fill_missing(|_| true, || panic!("complete: nobody asks the drivers"));
            assert_eq!(s, saved);
            s.fill_missing(|k| k != "cleanup", || gpu);
            assert_eq!(s.speech_model, saved.speech_model);
            assert_eq!(s.cleanup, cleanup);
            s.fill_missing(|_| false, || gpu);
            assert_eq!(s, d);
        }
        // Through the file, too.
        let file = serde_json::to_vec(&Settings::default_for(true)).unwrap();
        let (s, _) = Settings::from_json(&file).unwrap();
        assert_eq!(s, Settings::default_for(true));
        let (s, _) = Settings::from_json(b"{}").unwrap();
        assert_eq!(s.speech_model, Settings::default().speech_model);
    }

    #[test]
    fn the_second_language_is_checked() {
        let with = |trigger: &str, language: &str| Settings {
            trigger: "ctrl+shift+space".parse().unwrap(),
            second_language: Some(SecondLanguage {
                trigger: trigger.parse().unwrap(),
                language: language.into(),
            }),
            ..Settings::default()
        };
        let s = with("right-ctrl", "de");
        s.validate().unwrap();
        assert_eq!(s.usable_second_language(), s.second_language.as_ref());
        let json = serde_json::to_vec(&s).unwrap();
        assert_eq!(Settings::from_json(&json).unwrap(), (s, Vec::new()));
        for (trigger, language) in [
            ("right-ctrl", "klingon"),
            ("ctrl+shift+space", "de"),
            ("shift", "de"),
        ] {
            let s = with(trigger, language);
            assert!(s.validate().is_err(), "{trigger} {language}");
            assert_eq!(s.usable_second_language(), None);
        }
        // Half an entry is dropped, the rest of the file stays.
        let (s, dropped) =
            Settings::from_json(br#"{"language":"fr","second_language":{"language":"de"}}"#)
                .unwrap();
        assert_eq!((s.language.as_str(), s.second_language), ("fr", None));
        assert_eq!(dropped, ["second_language"]);
    }

    #[test]
    fn the_download_source_is_checked() {
        use crate::models::ModelSource;
        let with = |source, url: Option<&str>| Settings {
            model_source: source,
            model_mirror_url: url.map(String::from),
            ..Settings::default()
        };
        with(ModelSource::ModelScope, None).validate().unwrap();
        with(ModelSource::Custom, Some("https://models.corp.example"))
            .validate()
            .unwrap();
        // A remembered mirror address may stay while another source is used.
        with(
            ModelSource::HuggingFace,
            Some("https://models.corp.example"),
        )
        .validate()
        .unwrap();
        assert!(with(ModelSource::Custom, None).validate().is_err());
        assert!(
            with(ModelSource::Custom, Some("http://models.corp.example"))
                .validate()
                .is_err()
        );
        assert!(
            with(ModelSource::HuggingFace, Some("https://u:p@m.example"))
                .validate()
                .is_err()
        );
        // An unknown source in the file (a newer version) keeps the default.
        let (s, dropped) = Settings::from_json(br#"{"model_source":"elsewhere"}"#).unwrap();
        assert_eq!(s.model_source, ModelSource::HuggingFace);
        assert_eq!(dropped, vec!["model_source".to_string()]);
    }

    #[test]
    fn ui_language_must_be_known() {
        for code in UI_LANGUAGES.iter().chain(&["system"]) {
            let s = Settings {
                ui_language: code.to_string(),
                ..Settings::default()
            };
            s.validate().unwrap();
        }
        let s = Settings {
            ui_language: "../../etc".into(),
            ..Settings::default()
        };
        assert!(s.validate().is_err());
    }

    #[test]
    fn missing_fields_take_defaults() {
        let s: Settings = serde_json::from_str(r#"{"language":"de"}"#).unwrap();
        assert_eq!(s.language, "de");
        assert_eq!(s.trigger, Shortcut::default());
        assert_eq!(s.style_for(Category::Code), Style::Verbatim);
    }

    #[test]
    fn old_bottom_moves_to_the_notch_once() {
        // A file from before versions: "bottom" was the default.
        let mut s: Settings = serde_json::from_str(r#"{"overlay":"bottom"}"#).unwrap();
        assert_eq!(s.version, 0);
        s.migrate();
        assert_eq!(s.overlay, OverlayPosition::Top);
        assert_eq!(s.version, SETTINGS_VERSION);
        // Other old choices stay.
        let mut s: Settings = serde_json::from_str(r#"{"overlay":"hidden"}"#).unwrap();
        s.migrate();
        assert_eq!(s.overlay, OverlayPosition::Hidden);
        // "bottom" chosen after the move is kept.
        let mut s: Settings = serde_json::from_str(&format!(
            r#"{{"version":{SETTINGS_VERSION},"overlay":"bottom"}}"#
        ))
        .unwrap();
        s.migrate();
        assert_eq!(s.overlay, OverlayPosition::Bottom);
        // A value from the UI without a version is saved as current.
        let ui: Settings = serde_json::from_str(r#"{"overlay":"bottom"}"#).unwrap();
        let saved = Settings {
            version: SETTINGS_VERSION,
            ..ui
        };
        let mut back: Settings =
            serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
        back.migrate();
        assert_eq!(back.overlay, OverlayPosition::Bottom);
        assert_eq!(Settings::default().overlay, OverlayPosition::Top);
    }

    #[test]
    fn remote_endpoint_is_rejected() {
        let s = Settings {
            llm: LlmProvider::LocalEndpoint {
                url: "https://api.example.com/v1".into(),
                model: "x".into(),
            },
            ..Settings::default()
        };
        assert!(s.validate().is_err());
    }
}
