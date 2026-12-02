//! Organisation policy from managed preferences (MDM configuration profile).
//!
//! macOS writes the payload of a profile for the domain `dev.sayglyph.app` to
//! `/Library/Managed Preferences/dev.sayglyph.app.plist` (machine) or
//! `/Library/Managed Preferences/<user>/dev.sayglyph.app.plist` (user). The
//! user's settings are overlaid with the policy; locked keys are shown as
//! "managed by your organisation" and cannot be changed in the app.
//! `SAYGLYPH_POLICY_FILE` points to another plist or JSON file (tests, Linux).

use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::settings::{CleanupLevel, LlmProvider, Settings};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Policy {
    /// false: no dictation history is stored at all.
    pub history_enabled: Option<bool>,
    /// Upper limit for history retention in days.
    pub max_history_retention_days: Option<u32>,
    /// false: models cannot be downloaded from the app (pre-installed only).
    pub allow_model_download: Option<bool>,
    /// Only these model ids may be used and downloaded.
    pub allowed_models: Option<Vec<String>>,
    /// false: the OpenAI-compatible local endpoint provider is disabled.
    pub allow_local_endpoint: Option<bool>,
    /// Forces the clean-up level ("none", "light", "full").
    pub cleanup_level: Option<CleanupLevel>,
    /// Forces the recognition language ("auto" or ISO code).
    pub language: Option<String>,
    pub command_mode_enabled: Option<bool>,
    /// false: command mode never reads the selected text of other apps.
    pub context_from_selection: Option<bool>,
    /// The audit log (metadata only) is on by default; false switches it
    /// off, true marks it as required by the organisation.
    pub audit_log: Option<bool>,
    /// Organisation name shown in the app.
    pub organization: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Effective {
    pub settings: Settings,
    /// Settings keys the policy fixes.
    pub locked: Vec<&'static str>,
    pub organization: Option<String>,
    pub audit_forced: bool,
}

impl Policy {
    pub fn load() -> Result<Self> {
        for path in candidate_files() {
            if path.exists() {
                return Self::from_file(&path)
                    .with_context(|| format!("read policy {}", path.display()));
            }
        }
        Ok(Self::default())
    }

    pub fn from_file(path: &std::path::Path) -> Result<Self> {
        if path.extension().is_some_and(|e| e == "json") {
            Ok(serde_json::from_slice(&std::fs::read(path)?)?)
        } else {
            Ok(plist::from_file(path)?)
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn model_allowed(&self, id: &str) -> bool {
        self.allowed_models
            .as_ref()
            .is_none_or(|list| list.iter().any(|m| m == id))
    }

    /// Applies the policy on top of the user's settings.
    pub fn apply(&self, mut s: Settings) -> Effective {
        let mut locked = Vec::new();
        if let Some(v) = self.history_enabled {
            s.history = v;
            locked.push("history");
        }
        if let Some(max) = self.max_history_retention_days {
            if s.history_retention_days == 0 || s.history_retention_days > max {
                s.history_retention_days = max;
            }
            locked.push("history_retention_days");
        }
        if let Some(level) = self.cleanup_level {
            s.cleanup = level;
            locked.push("cleanup");
        }
        if let Some(lang) = &self.language {
            s.language = lang.clone();
            locked.push("language");
        }
        if let Some(v) = self.command_mode_enabled {
            s.command_mode = v;
            locked.push("command_mode");
        }
        if let Some(v) = self.context_from_selection {
            s.context_from_selection = v;
            locked.push("context_from_selection");
        }
        if self.allow_local_endpoint == Some(false) {
            if matches!(s.llm, LlmProvider::LocalEndpoint { .. }) {
                s.llm = LlmProvider::default();
            }
            locked.push("llm");
        }
        if let Some(allowed) = &self.allowed_models {
            if !allowed.contains(&s.speech_model)
                && let Some(first) = allowed.iter().find(|m| {
                    crate::models::find(m).is_ok_and(|m| m.kind == crate::models::Kind::Speech)
                })
            {
                s.speech_model = first.clone();
            }
            if let LlmProvider::Builtin { model } = &s.llm
                && !allowed.contains(model)
                && let Some(first) = allowed.iter().find(|m| {
                    crate::models::find(m).is_ok_and(|m| m.kind == crate::models::Kind::Language)
                })
            {
                s.llm = LlmProvider::Builtin {
                    model: first.clone(),
                };
            }
            locked.push("speech_model");
        }
        Effective {
            settings: s,
            locked,
            organization: self.organization.clone(),
            audit_forced: self.audit_log == Some(true),
        }
    }
}

fn candidate_files() -> Vec<PathBuf> {
    if let Some(p) = std::env::var_os("SAYGLYPH_POLICY_FILE").filter(|p| !p.is_empty()) {
        return vec![PathBuf::from(p)];
    }
    let mut v = Vec::new();
    let file = format!("{}.plist", crate::paths::BUNDLE_ID);
    if let Ok(user) = std::env::var("USER") {
        v.push(
            PathBuf::from("/Library/Managed Preferences")
                .join(user)
                .join(&file),
        );
    }
    v.push(PathBuf::from("/Library/Managed Preferences").join(file));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_overrides_and_locks() {
        let p: Policy = serde_json::from_str(
            r#"{"HistoryEnabled":false,"MaxHistoryRetentionDays":7,"CleanupLevel":"light","Language":"de","AllowLocalEndpoint":false}"#,
        )
        .unwrap();
        let user = Settings {
            history_retention_days: 90,
            llm: LlmProvider::LocalEndpoint {
                url: "http://127.0.0.1:11434/v1".into(),
                model: "x".into(),
            },
            ..Settings::default()
        };
        let e = p.apply(user);
        assert!(!e.settings.history);
        assert_eq!(e.settings.history_retention_days, 7);
        assert_eq!(e.settings.cleanup, CleanupLevel::Light);
        assert_eq!(e.settings.language, "de");
        assert_eq!(e.settings.llm, LlmProvider::default());
        assert!(e.locked.contains(&"history") && e.locked.contains(&"llm"));
    }

    #[test]
    fn reads_plist() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("p.plist");
        std::fs::write(
            &path,
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>HistoryEnabled</key><false/>
<key>AllowedModels</key><array><string>whisper-small</string></array>
<key>Organization</key><string>ACME</string>
</dict></plist>"#,
        )
        .unwrap();
        let p = Policy::from_file(&path).unwrap();
        assert_eq!(p.history_enabled, Some(false));
        assert_eq!(p.organization.as_deref(), Some("ACME"));
        let e = p.apply(Settings::default());
        assert_eq!(e.settings.speech_model, "whisper-small");
        assert!(p.model_allowed("whisper-small") && !p.model_allowed("whisper-base"));
    }

    #[test]
    fn empty_policy_changes_nothing() {
        let e = Policy::default().apply(Settings::default());
        assert!(e.locked.is_empty());
        assert_eq!(e.settings, Settings::default());
    }
}
