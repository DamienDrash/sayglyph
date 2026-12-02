//! User settings, stored as JSON next to the database. Unknown or missing
//! fields fall back to defaults, so old files keep working after upgrades.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::paths;
pub use crate::shortcut::Shortcut;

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
/// default) becomes "top" once.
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
#[serde(default)]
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
    pub cleanup: CleanupLevel,
    pub llm: LlmProvider,
    pub styles: BTreeMap<Category, Style>,
    /// Bundle id → category, overriding the built-in mapping.
    pub app_categories: BTreeMap<String, Category>,
    pub insert: InsertMethod,
    pub restore_clipboard: bool,
    pub overlay: OverlayPosition,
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
}

impl Default for Settings {
    fn default() -> Self {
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
            speech_model: crate::models::DEFAULT_SPEECH.into(),
            language: "auto".into(),
            cleanup: CleanupLevel::Full,
            llm: LlmProvider::default(),
            styles,
            app_categories: BTreeMap::new(),
            insert: InsertMethod::Paste,
            restore_clipboard: true,
            overlay: OverlayPosition::Top,
            history: true,
            history_retention_days: 30,
            context_from_selection: true,
            learn_from_corrections: true,
            context_from_field: false,
            launch_at_login: false,
            ui_language: "system".into(),
            onboarding_done: false,
            update_check: true,
        }
    }
}

impl Settings {
    pub fn load() -> Result<Self> {
        let path = paths::settings_file()?;
        match std::fs::read(&path) {
            Ok(bytes) => {
                let mut s: Self = serde_json::from_slice(&bytes)
                    .with_context(|| format!("read {}", path.display()))?;
                s.migrate();
                Ok(s)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    /// Upgrades values stored by older versions, once: the version written
    /// by [`Settings::save`] keeps a later choice (such as "bottom") as it is.
    pub fn migrate(&mut self) {
        if self.version < 1 && self.overlay == OverlayPosition::Bottom {
            self.overlay = OverlayPosition::Top;
        }
        // A settings file from a Mac on Windows or Linux: there is no fn key.
        if self.trigger.check() == Err(crate::shortcut::Conflict::NoFnKey) {
            self.trigger = Shortcut::default();
        }
        self.version = SETTINGS_VERSION;
    }

    /// Atomic write (temp file + rename), owner-only permissions. Always
    /// writes the current [`SETTINGS_VERSION`]: whatever is saved now was
    /// chosen with this version, whoever built the value.
    pub fn save(&self) -> Result<()> {
        paths::ensure_home()?;
        let path = paths::settings_file()?;
        let tmp = path.with_extension("json.tmp");
        let current = Self {
            version: SETTINGS_VERSION,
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
        self.trigger
            .check()
            .map_err(|c| anyhow::anyhow!("shortcut {}: {c}", self.trigger))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_round_trip_and_validate() {
        let s = Settings::default();
        s.validate().unwrap();
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), s);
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
