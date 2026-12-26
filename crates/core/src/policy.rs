//! Organisation policy from managed preferences (MDM configuration profile).
//!
//! macOS writes the payload of a profile for the domain `dev.sayglyph.app` to
//! `/Library/Managed Preferences/dev.sayglyph.app.plist` (machine) or
//! `/Library/Managed Preferences/<user>/dev.sayglyph.app.plist` (user). The
//! user's settings are overlaid with the policy; locked keys are shown as
//! "managed by your organisation" and cannot be changed in the app.
//! `SAYGLYPH_POLICY_FILE` points to another plist or JSON file. It is
//! honoured only by debug builds (tests) on every platform, so a user cannot
//! step around the organisation's policy by setting it.
//!
//! Windows: the registry key `Software\Policies\Sayglyph`, written by Group
//! Policy or Intune (ADMX template in `packaging/windows/`). Values under
//! HKEY_LOCAL_MACHINE win over HKEY_CURRENT_USER, value by value, as Group
//! Policy does. Booleans and numbers are DWORDs, strings REG_SZ, the model
//! list a REG_MULTI_SZ or a subkey `AllowedModels` with one value per model.
//!
//! Linux: `/etc/sayglyph/policy.json` with the same keys. The file and its
//! folder must belong to root and must not be writable by group or others;
//! otherwise any user could have written it, and it is refused.
//!
//! Errors are handled as browsers handle their enterprise policies. A source
//! that cannot be used as a whole (unreadable, untrusted, not JSON or plist,
//! a top level that is not an object) is a [`PolicyError`]: Sayglyph fails
//! closed, because it cannot know what the administrator meant. A single
//! value that cannot be used (wrong type, out of range, unknown choice) only
//! affects its own key: [`KEYS`] gives each key its fallback, the most
//! restrictive setting for keys that protect data or the network, and the
//! value is reported as an [`InvalidValue`] (`sayglyph policy`, `doctor`,
//! the app, the audit event `policy_value_invalid`). Unknown keys are only a
//! warning, so that a newer policy works on an older app.

use std::path::PathBuf;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::models::{ModelSource, Source};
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
    /// false: `sayglyph serve` refuses to start.
    pub allow_local_server: Option<bool>,
    /// Forces the clean-up level ("none", "light", "full").
    pub cleanup_level: Option<CleanupLevel>,
    /// Forces the recognition language ("auto" or ISO code).
    pub language: Option<String>,
    pub command_mode_enabled: Option<bool>,
    /// false: command mode never reads the selected text of other apps.
    pub context_from_selection: Option<bool>,
    /// false: no learning dictionary; the focused field is never read after
    /// inserting and no entries are proposed.
    pub learn_from_corrections: Option<bool>,
    /// false: the text near the caret is never read for hints.
    pub context_from_field: Option<bool>,
    /// The audit log (metadata only) is on by default; false switches it
    /// off, true marks it as required by the organisation.
    pub audit_log: Option<bool>,
    /// Organisation name shown in the app.
    pub organization: Option<String>,
    /// Apps in which dictation is refused: macOS bundle ids
    /// (`com.apple.Terminal`), Windows executables (`notepad.exe`) and
    /// Linux window classes (`WM_CLASS`, e.g. `org.gnome.terminal`). Exact
    /// match, case-insensitive; `.exe` may be left out.
    pub blocked_apps: Option<Vec<String>>,
    /// false: the app never looks for updates, neither automatically nor
    /// on demand (the organisation distributes updates itself); true: the
    /// automatic daily check is on and cannot be switched off.
    pub updates_enabled: Option<bool>,
    /// Where models are downloaded from: "huggingface", "modelscope" or
    /// "custom" (the mirror of `ModelMirrorUrl`). Locks the choice.
    pub model_source: Option<ModelSource>,
    /// The base URL (https) of the organisation's own model mirror, with the
    /// layout of Hugging Face. Without `ModelSource` it also selects the
    /// mirror as the source.
    pub model_mirror_url: Option<String>,
    /// Values of this policy that are set but cannot be used; each got the
    /// fallback of its key ([`KEYS`]). Not a policy key.
    #[serde(
        rename = "invalid_values",
        skip_serializing_if = "Vec::is_empty",
        skip_deserializing
    )]
    pub invalid: Vec<InvalidValue>,
    /// `BlockedApps` is set but cannot be read: Sayglyph cannot tell which
    /// apps are blocked, so dictation is refused in every app.
    #[serde(skip)]
    pub block_all_apps: bool,
    /// `HistoryEnabled` or `MaxHistoryRetentionDays` is set but cannot be
    /// used: no new history entries and no access to the history, but the
    /// stored entries are kept (not deleted, not pruned) until a valid policy
    /// decides. A valid `HistoryEnabled = false` deletes them instead.
    #[serde(skip)]
    pub history_suspended: bool,
    /// `ModelSource` or `ModelMirrorUrl` is set but cannot be used:
    /// Sayglyph cannot tell which host the organisation allows, so no model
    /// is downloaded at all.
    #[serde(skip)]
    pub downloads_blocked: bool,
}

/// What Sayglyph does instead of a policy value it cannot use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fallback {
    /// The most restrictive setting applies and is locked.
    Restrictive,
    /// The value is ignored; the user's own setting stays.
    Ignored,
    /// A list: its usable entries apply, the others are dropped.
    EntriesDropped,
}

/// A policy value that is set but cannot be used. Only its own key is
/// affected; the rest of the policy stays in force.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InvalidValue {
    /// The policy key (`HistoryEnabled` …).
    pub key: String,
    /// The file or registry key.
    pub source: String,
    /// Why it cannot be used, in English. It never quotes the value, so it
    /// may go to the audit log.
    pub reason: String,
    pub fallback: Fallback,
    /// What applies instead, in English.
    pub applied: String,
}

impl std::fmt::Display for InvalidValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} in {}: {}; {}",
            self.key, self.source, self.reason, self.applied
        )
    }
}

/// The type a policy key's value must have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueType {
    Bool,
    /// Whole days, 1 to 3650 (the range of the ADMX template and the setting).
    Days,
    /// A string that is not empty.
    Text,
    /// `none`, `light` or `full`.
    Cleanup,
    /// A list of strings that are not empty.
    List,
    /// `huggingface`, `modelscope` or `custom`.
    ModelSource,
    /// An `https://` URL ([`crate::models::check_mirror_url`]).
    HttpsUrl,
}

/// The fallback of a key whose value cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnInvalid {
    /// Restrictive: this boolean applies and is locked.
    Bool(bool),
    /// Restrictive: the list is empty (`AllowedModels`: no model may be
    /// chosen or downloaded).
    EmptyList,
    /// Restrictive: dictation is refused in every app (`BlockedApps`).
    BlockAllApps,
    /// Restrictive: no model is downloaded from any source
    /// ([`Policy::downloads_blocked`]); installed models keep working.
    BlockDownloads,
    /// Restrictive but not destructive: no new history entries and no
    /// access to the history; stored entries are kept, neither deleted nor
    /// pruned ([`Policy::history_suspended`]).
    SuspendHistory,
    /// The value is ignored; the user's own setting stays.
    Ignore,
}

/// One policy key with its type and its fallback.
#[derive(Debug, Clone, Copy)]
pub struct KeySpec {
    pub key: &'static str,
    pub ty: ValueType,
    pub on_invalid: OnInvalid,
    /// What the fallback does, in English (shown and reported).
    pub applied: &'static str,
}

/// Every policy key with the fallback for a value that cannot be used.
///
/// Keys that protect data, privacy or the network fall back to their most
/// restrictive setting, locked: an administrator who set the key wanted to
/// control it, and Sayglyph cannot tell in which direction, so it takes the
/// one that cannot leak or keep anything. Keys that only change comfort or
/// display (`CleanupLevel`, `Language`, `Organization`) are ignored instead;
/// the clean-up level does not decide where text goes (that is
/// `AllowLocalEndpoint` and `AllowedModels`), so a wrong one must not take
/// the clean-up away from the person.
///
/// - `UpdatesEnabled`: off. The key exists for organisations that control
///   updates themselves; a broken value most likely comes from one of them,
///   and switching the check on would contact the network against its will.
///   The report tells the administrator; security updates then come through
///   the organisation's own distribution, as with `false`.
/// - `HistoryEnabled` and `MaxHistoryRetentionDays`: restrictive but never
///   destructive. Nothing new is stored and the history cannot be read
///   (app, `sayglyph history`, MCP), but the stored entries are kept, not
///   deleted and not pruned, until a valid policy decides: a broken value
///   must not destroy data irreversibly. (A valid `HistoryEnabled = false`
///   still deletes the history.)
/// - `AllowedModels`: an empty list, so no model can be chosen or
///   downloaded; installed models that are already set keep working.
/// - `BlockedApps`: dictation is refused in every app, because Sayglyph
///   cannot tell which apps the list meant. Entries of a readable list that
///   are not usable are dropped and reported; a list without any usable
///   entry counts as unreadable.
/// - `AuditLog`: on and required.
/// - `ModelSource` and `ModelMirrorUrl`: no model downloads at all, from any
///   source. The keys decide which host is contacted; Sayglyph cannot tell
///   which one the organisation meant. `ModelSource = "custom"` without a
///   usable `ModelMirrorUrl` is reported for `ModelSource`.
pub const KEYS: &[KeySpec] = &[
    KeySpec {
        key: "HistoryEnabled",
        ty: ValueType::Bool,
        on_invalid: OnInvalid::SuspendHistory,
        applied: "history suspended: nothing new is stored, stored entries are kept but hidden (locked)",
    },
    KeySpec {
        key: "MaxHistoryRetentionDays",
        ty: ValueType::Days,
        on_invalid: OnInvalid::SuspendHistory,
        applied: "history suspended: nothing new is stored, stored entries are kept but hidden (locked)",
    },
    KeySpec {
        key: "AllowModelDownload",
        ty: ValueType::Bool,
        on_invalid: OnInvalid::Bool(false),
        applied: "model downloads off",
    },
    KeySpec {
        key: "AllowedModels",
        ty: ValueType::List,
        on_invalid: OnInvalid::EmptyList,
        applied: "no model may be chosen or downloaded",
    },
    KeySpec {
        key: "AllowLocalEndpoint",
        ty: ValueType::Bool,
        on_invalid: OnInvalid::Bool(false),
        applied: "local endpoint not allowed (locked)",
    },
    KeySpec {
        key: "AllowLocalServer",
        ty: ValueType::Bool,
        on_invalid: OnInvalid::Bool(false),
        applied: "local server not allowed",
    },
    KeySpec {
        key: "CleanupLevel",
        ty: ValueType::Cleanup,
        on_invalid: OnInvalid::Ignore,
        applied: "ignored, the user's clean-up level stays",
    },
    KeySpec {
        key: "Language",
        ty: ValueType::Text,
        on_invalid: OnInvalid::Ignore,
        applied: "ignored, the user's language stays",
    },
    KeySpec {
        key: "CommandModeEnabled",
        ty: ValueType::Bool,
        on_invalid: OnInvalid::Bool(false),
        applied: "command mode off (locked)",
    },
    KeySpec {
        key: "ContextFromSelection",
        ty: ValueType::Bool,
        on_invalid: OnInvalid::Bool(false),
        applied: "selected text never read (locked)",
    },
    KeySpec {
        key: "LearnFromCorrections",
        ty: ValueType::Bool,
        on_invalid: OnInvalid::Bool(false),
        applied: "learning dictionary off (locked)",
    },
    KeySpec {
        key: "ContextFromField",
        ty: ValueType::Bool,
        on_invalid: OnInvalid::Bool(false),
        applied: "text near the caret never read (locked)",
    },
    KeySpec {
        key: "AuditLog",
        ty: ValueType::Bool,
        on_invalid: OnInvalid::Bool(true),
        applied: "audit log on and required",
    },
    KeySpec {
        key: "Organization",
        ty: ValueType::Text,
        on_invalid: OnInvalid::Ignore,
        applied: "ignored, no organisation name shown",
    },
    KeySpec {
        key: "BlockedApps",
        ty: ValueType::List,
        on_invalid: OnInvalid::BlockAllApps,
        applied: "dictation refused in every app",
    },
    KeySpec {
        key: "UpdatesEnabled",
        ty: ValueType::Bool,
        on_invalid: OnInvalid::Bool(false),
        applied: "update checks off (locked)",
    },
    KeySpec {
        key: "ModelSource",
        ty: ValueType::ModelSource,
        on_invalid: OnInvalid::BlockDownloads,
        applied: "model downloads off, from every source (locked)",
    },
    KeySpec {
        key: "ModelMirrorUrl",
        ty: ValueType::HttpsUrl,
        on_invalid: OnInvalid::BlockDownloads,
        applied: "model downloads off, from every source (locked)",
    },
];

/// A policy value as its source delivers it, before it is checked.
#[derive(Debug, Clone, PartialEq)]
pub enum RawValue {
    Bool(bool),
    Int(i128),
    Text(String),
    List(Vec<RawValue>),
    /// Anything else, described for the report ("a dictionary" …).
    Other(&'static str),
}

impl RawValue {
    fn describe(&self) -> &'static str {
        match self {
            Self::Bool(_) => "a boolean",
            Self::Int(_) => "an integer",
            Self::Text(_) => "a string",
            Self::List(_) => "a list",
            Self::Other(d) => d,
        }
    }

    fn from_json(v: serde_json::Value) -> Self {
        use serde_json::Value;
        match v {
            Value::Bool(b) => Self::Bool(b),
            Value::Number(n) => match (n.as_i64(), n.as_u64()) {
                (Some(i), _) => Self::Int(i.into()),
                (_, Some(u)) => Self::Int(u.into()),
                _ => Self::Other("a decimal number"),
            },
            Value::String(s) => Self::Text(s),
            Value::Array(a) => Self::List(a.into_iter().map(Self::from_json).collect()),
            Value::Null => Self::Other("null"),
            Value::Object(_) => Self::Other("an object"),
        }
    }

    fn from_plist(v: plist::Value) -> Self {
        use plist::Value;
        match v {
            Value::Boolean(b) => Self::Bool(b),
            Value::Integer(i) => match (i.as_signed(), i.as_unsigned()) {
                (Some(i), _) => Self::Int(i.into()),
                (_, Some(u)) => Self::Int(u.into()),
                _ => Self::Other("an integer"),
            },
            Value::String(s) => Self::Text(s),
            Value::Array(a) => Self::List(a.into_iter().map(Self::from_plist).collect()),
            Value::Real(_) => Self::Other("a real number"),
            Value::Dictionary(_) => Self::Other("a dictionary"),
            Value::Data(_) => Self::Other("data"),
            Value::Date(_) => Self::Other("a date"),
            _ => Self::Other("a value of another plist type"),
        }
    }
}

/// A checked value.
enum Parsed {
    Bool(bool),
    Days(u32),
    Text(String),
    Cleanup(CleanupLevel),
    List(Vec<String>),
    Source(ModelSource),
}

/// Checks `raw` against `ty`. `Err` is the reason it cannot be used;
/// `Ok((value, Some(reason)))` a list with entries that were dropped.
fn check(ty: ValueType, raw: RawValue) -> std::result::Result<(Parsed, Option<String>), String> {
    let wrong =
        |expected: &str, raw: &RawValue| format!("expected {expected}, found {}", raw.describe());
    match (ty, raw) {
        (ValueType::Bool, RawValue::Bool(b)) => Ok((Parsed::Bool(b), None)),
        (ValueType::Bool, r) => Err(wrong("a boolean", &r)),
        (ValueType::Days, RawValue::Int(i)) => match u32::try_from(i) {
            Ok(d @ 1..=3650) => Ok((Parsed::Days(d), None)),
            _ => Err("out of range (1 to 3650 days)".into()),
        },
        (ValueType::Days, r) => Err(wrong("an integer", &r)),
        (ValueType::Text, RawValue::Text(s)) => match s.trim() {
            "" => Err("empty".into()),
            t => Ok((Parsed::Text(t.to_string()), None)),
        },
        (ValueType::Text, r) => Err(wrong("a string", &r)),
        (ValueType::Cleanup, RawValue::Text(s)) => match s.as_str() {
            "none" => Ok((Parsed::Cleanup(CleanupLevel::None), None)),
            "light" => Ok((Parsed::Cleanup(CleanupLevel::Light), None)),
            "full" => Ok((Parsed::Cleanup(CleanupLevel::Full), None)),
            _ => Err("unknown value (use none, light or full)".into()),
        },
        (ValueType::Cleanup, r) => Err(wrong("a string", &r)),
        (ValueType::ModelSource, RawValue::Text(s)) => match ModelSource::parse(s.trim()) {
            Some(v) => Ok((Parsed::Source(v), None)),
            None => Err("unknown value (use huggingface, modelscope or custom)".into()),
        },
        (ValueType::ModelSource, r) => Err(wrong("a string", &r)),
        (ValueType::HttpsUrl, RawValue::Text(s)) => match crate::models::check_mirror_url(&s) {
            Ok(u) => Ok((Parsed::Text(u), None)),
            Err(e) => Err(e.to_string()),
        },
        (ValueType::HttpsUrl, r) => Err(wrong("a string", &r)),
        (ValueType::List, RawValue::List(items)) => {
            let total = items.len();
            let good: Vec<String> = items
                .into_iter()
                .filter_map(|i| match i {
                    RawValue::Text(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
                    _ => None,
                })
                .collect();
            let bad = total - good.len();
            if bad == 0 {
                Ok((Parsed::List(good), None))
            } else if good.is_empty() {
                Err(format!(
                    "none of its {total} entries is usable (expected strings that are not empty)"
                ))
            } else {
                Ok((
                    Parsed::List(good),
                    Some(format!(
                        "{bad} of {total} entries are not usable (expected strings that are not empty)"
                    )),
                ))
            }
        }
        (ValueType::List, r) => Err(wrong("a list of strings", &r)),
    }
}

impl Policy {
    /// Stores a checked value in the field of `key`.
    fn set(&mut self, key: &str, v: Parsed) {
        match (key, v) {
            ("HistoryEnabled", Parsed::Bool(b)) => self.history_enabled = Some(b),
            ("MaxHistoryRetentionDays", Parsed::Days(d)) => {
                self.max_history_retention_days = Some(d)
            }
            ("AllowModelDownload", Parsed::Bool(b)) => self.allow_model_download = Some(b),
            ("AllowedModels", Parsed::List(l)) => self.allowed_models = Some(l),
            ("AllowLocalEndpoint", Parsed::Bool(b)) => self.allow_local_endpoint = Some(b),
            ("AllowLocalServer", Parsed::Bool(b)) => self.allow_local_server = Some(b),
            ("CleanupLevel", Parsed::Cleanup(c)) => self.cleanup_level = Some(c),
            ("Language", Parsed::Text(t)) => self.language = Some(t),
            ("CommandModeEnabled", Parsed::Bool(b)) => self.command_mode_enabled = Some(b),
            ("ContextFromSelection", Parsed::Bool(b)) => self.context_from_selection = Some(b),
            ("LearnFromCorrections", Parsed::Bool(b)) => self.learn_from_corrections = Some(b),
            ("ContextFromField", Parsed::Bool(b)) => self.context_from_field = Some(b),
            ("AuditLog", Parsed::Bool(b)) => self.audit_log = Some(b),
            ("Organization", Parsed::Text(t)) => self.organization = Some(t),
            ("BlockedApps", Parsed::List(l)) => self.blocked_apps = Some(l),
            ("UpdatesEnabled", Parsed::Bool(b)) => self.updates_enabled = Some(b),
            ("ModelSource", Parsed::Source(v)) => self.model_source = Some(v),
            ("ModelMirrorUrl", Parsed::Text(t)) => self.model_mirror_url = Some(t),
            _ => debug_assert!(false, "policy key {key} and its type do not match"),
        }
    }

    /// Applies the fallback of `spec` and reports the value.
    fn invalid_value(&mut self, spec: &KeySpec, source: &str, reason: String) {
        let fallback = match spec.on_invalid {
            OnInvalid::Bool(b) => {
                self.set(spec.key, Parsed::Bool(b));
                Fallback::Restrictive
            }
            OnInvalid::EmptyList => {
                self.set(spec.key, Parsed::List(Vec::new()));
                Fallback::Restrictive
            }
            OnInvalid::BlockAllApps => {
                self.set(spec.key, Parsed::List(Vec::new()));
                self.block_all_apps = true;
                Fallback::Restrictive
            }
            OnInvalid::SuspendHistory => {
                self.history_suspended = true;
                Fallback::Restrictive
            }
            OnInvalid::BlockDownloads => {
                self.downloads_blocked = true;
                Fallback::Restrictive
            }
            OnInvalid::Ignore => Fallback::Ignored,
        };
        self.invalid.push(InvalidValue {
            key: spec.key.to_string(),
            source: source.to_string(),
            reason,
            fallback,
            applied: spec.applied.to_string(),
        });
    }

    /// Builds the policy from the values of one source, key by key. Returns
    /// it with the keys it does not know (profiles' own `Payload…` keys are
    /// not counted).
    pub fn from_values(
        values: impl IntoIterator<Item = (String, RawValue)>,
        source: &str,
    ) -> (Self, Vec<String>) {
        Self::from_sourced_values(values.into_iter().map(|(k, v)| (k, v, source.to_string())))
    }

    /// As [`Policy::from_values`], with a source per value (the registry:
    /// HKLM or HKCU).
    fn from_sourced_values(
        values: impl IntoIterator<Item = (String, RawValue, String)>,
    ) -> (Self, Vec<String>) {
        let mut p = Self::default();
        let mut unknown = Vec::new();
        let mut sources = std::collections::HashMap::new();
        for (key, raw, source) in values {
            sources.insert(key.clone(), source.clone());
            let source = source.as_str();
            let Some(spec) = KEYS.iter().find(|s| s.key == key) else {
                if !key.starts_with("Payload") {
                    unknown.push(key);
                }
                continue;
            };
            match check(spec.ty, raw) {
                Ok((v, None)) => p.set(spec.key, v),
                Ok((v, Some(reason))) => {
                    p.set(spec.key, v);
                    p.invalid.push(InvalidValue {
                        key: spec.key.to_string(),
                        source: source.to_string(),
                        reason,
                        fallback: Fallback::EntriesDropped,
                        applied: "the usable entries apply".to_string(),
                    });
                }
                Err(reason) => p.invalid_value(spec, source, reason),
            }
        }
        // The mirror is chosen but its address is missing (or was invalid
        // and already reported): report the choice as well, unless the
        // address was the reported value.
        if p.model_source == Some(ModelSource::Custom)
            && p.model_mirror_url.is_none()
            && !p.downloads_blocked
            && let Some(spec) = KEYS.iter().find(|s| s.key == "ModelSource")
        {
            let source = sources.get("ModelSource").cloned().unwrap_or_default();
            p.invalid_value(
                spec,
                &source,
                "custom needs the mirror address in ModelMirrorUrl".into(),
            );
        }
        (p, unknown)
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Effective {
    pub settings: Settings,
    /// Settings keys the policy fixes.
    pub locked: Vec<&'static str>,
    pub organization: Option<String>,
    pub audit_forced: bool,
    /// The history is suspended by a policy value that cannot be used:
    /// `settings.history` is false, but the stored entries must be kept.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub history_suspended: bool,
}

/// Why a policy source that exists cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicyErrorKind {
    /// It cannot be read (permissions, I/O).
    Unreadable,
    /// Linux: its owner or permissions would let others than root write it.
    Untrusted,
    /// It is not valid JSON or plist, or its top level is not an object.
    /// (A single value that cannot be used is an [`InvalidValue`].)
    Malformed,
}

/// An organisation policy is installed but cannot be used. Sayglyph then
/// fails closed: no dictation, no MCP tool that changes data or processes
/// text, no model download and no update check, until it is fixed. With no
/// policy source at all, there simply is no policy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PolicyError {
    /// The file or registry key.
    pub source: String,
    pub kind: PolicyErrorKind,
    /// The technical cause, in English. May quote parts of the file, so it
    /// is shown to the person and the administrator but never written to
    /// the audit log.
    pub reason: String,
}

impl std::fmt::Display for PolicyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the organisation policy {} cannot be used ({}); dictation, model downloads and update checks are blocked until an administrator fixes it",
            self.source, self.reason
        )
    }
}

impl std::error::Error for PolicyError {}

impl PolicyError {
    fn new(source: impl Into<String>, kind: PolicyErrorKind, reason: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            kind,
            reason: reason.into(),
        }
    }
}

/// Loads the policy at the start of a program run. On an error it is
/// logged and written to the audit log as `policy_invalid` (source and
/// kind, never the contents), and an empty policy comes back together with
/// the error: the caller shows the settings as they are but must refuse
/// dictation, data-changing tools and network actions while the error is
/// set.
///
/// Each value that cannot be used is logged as a warning and written to the
/// audit log as `policy_value_invalid` (key, source and reason, never the
/// value); its key's fallback is already applied.
pub fn load_for_run() -> (Policy, Option<PolicyError>) {
    match Policy::load() {
        Ok(p) => {
            for v in &p.invalid {
                log::warn!("organisation policy: {v}");
                crate::audit::log(
                    "policy_value_invalid",
                    serde_json::json!({"key": v.key, "source": v.source, "reason": v.reason}),
                );
            }
            (p, None)
        }
        Err(e) => {
            log::error!("{e}");
            crate::audit::log(
                "policy_invalid",
                serde_json::json!({"source": e.source, "kind": e.kind}),
            );
            (Policy::default(), Some(e))
        }
    }
}

impl Policy {
    /// The policy in force: `Ok(Policy::default())` when no policy source
    /// exists, an error when one exists but cannot be read, parsed or
    /// trusted. Callers must fail closed on the error (see [`PolicyError`]).
    /// Single values that cannot be used are in [`Policy::invalid`], with
    /// their fallback applied.
    pub fn load() -> std::result::Result<Self, PolicyError> {
        #[cfg(windows)]
        if env_override().is_none() {
            return registry::load();
        }
        for path in candidate_files() {
            // `symlink_metadata`: a dangling link is a source that exists.
            if std::fs::symlink_metadata(&path).is_ok() {
                return Self::load_file(&path);
            }
        }
        Ok(Self::default())
    }

    /// Reads one policy file that exists, with the Linux ownership check.
    fn load_file(path: &std::path::Path) -> std::result::Result<Self, PolicyError> {
        #[cfg(target_os = "linux")]
        if env_override().is_none() {
            check_linux_file(path).map_err(|e| {
                let source = path.display().to_string();
                PolicyError::new(&source, PolicyErrorKind::Untrusted, format!("{e:#}"))
            })?;
        }
        Self::read_and_parse(path)
    }

    /// Reads and parses a policy file without the Linux ownership check
    /// (`load_file` does that check first).
    fn read_and_parse(path: &std::path::Path) -> std::result::Result<Self, PolicyError> {
        let source = path.display().to_string();
        let bytes = std::fs::read(path)
            .map_err(|e| PolicyError::new(&source, PolicyErrorKind::Unreadable, e.to_string()))?;
        Self::from_bytes(path, &bytes)
            .map_err(|e| PolicyError::new(&source, PolicyErrorKind::Malformed, format!("{e:#}")))
    }

    /// Whether dictation may be refused in some app (a list is set, or
    /// `BlockedApps` could not be read).
    pub fn blocks_apps(&self) -> bool {
        self.block_all_apps || self.blocked_apps.as_ref().is_some_and(|l| !l.is_empty())
    }

    pub fn from_file(path: &std::path::Path) -> Result<Self> {
        let bytes = std::fs::read(path)?;
        Self::from_bytes(path, &bytes)
    }

    /// Parses a policy file's content; `path` decides the format and names
    /// the file in the warning about unknown keys and in the invalid values.
    /// Unknown keys are only a warning (a newer policy on an older app) and
    /// a value that cannot be used gets its key's fallback; a file that does
    /// not parse at all is an error.
    fn from_bytes(path: &std::path::Path, bytes: &[u8]) -> Result<Self> {
        let source = path.display().to_string();
        let (policy, unknown) = if path.extension().is_some_and(|e| e == "json") {
            Self::from_json_at(bytes, &source)?
        } else {
            Self::from_plist_at(bytes, &source)?
        };
        if !unknown.is_empty() {
            log::warn!(
                "policy {}: unknown keys ignored: {}",
                path.display(),
                unknown.join(", ")
            );
        }
        Ok(policy)
    }

    /// The policy keys, as an administrator writes them (`HistoryEnabled` …).
    pub fn keys() -> Vec<String> {
        match serde_json::to_value(Self::default()) {
            Ok(serde_json::Value::Object(m)) => m.keys().cloned().collect(),
            _ => Vec::new(),
        }
    }

    /// Parses `/etc/sayglyph/policy.json` (or a JSON test file). Returns the
    /// policy and the keys it does not know, which are ignored: a typo in a
    /// key name must be visible to the administrator, not silently dropped.
    /// Values that cannot be used are in [`Policy::invalid`].
    pub fn from_json(bytes: &[u8]) -> Result<(Self, Vec<String>)> {
        Self::from_json_at(bytes, "policy.json")
    }

    fn from_json_at(bytes: &[u8], source: &str) -> Result<(Self, Vec<String>)> {
        let value: serde_json::Value = serde_json::from_slice(bytes)?;
        let serde_json::Value::Object(map) = value else {
            anyhow::bail!("the policy must be a JSON object");
        };
        Ok(Self::from_values(
            map.into_iter().map(|(k, v)| (k, RawValue::from_json(v))),
            source,
        ))
    }

    /// Parses a managed-preferences plist (XML or binary).
    pub fn from_plist(bytes: &[u8]) -> Result<(Self, Vec<String>)> {
        Self::from_plist_at(bytes, "managed preferences")
    }

    fn from_plist_at(bytes: &[u8], source: &str) -> Result<(Self, Vec<String>)> {
        let value: plist::Value = plist::from_bytes(bytes)?;
        let plist::Value::Dictionary(dict) = value else {
            anyhow::bail!("the policy must be a dictionary");
        };
        Ok(Self::from_values(
            dict.into_iter().map(|(k, v)| (k, RawValue::from_plist(v))),
            source,
        ))
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Whether dictation is refused in the app with this identifier (bundle
    /// id, exe name or window class). With a block list in force, an app that
    /// cannot be identified (Wayland, a failed lookup) is refused as well:
    /// Sayglyph cannot tell that it is not one of the blocked apps. With a
    /// `BlockedApps` that cannot be read, every app is refused.
    pub fn app_blocked(&self, app_id: Option<&str>) -> bool {
        if self.block_all_apps {
            return true;
        }
        let Some(list) = self.blocked_apps.as_ref().filter(|l| !l.is_empty()) else {
            return false;
        };
        let Some(id) = app_id.map(normalize_app_id).filter(|i| !i.is_empty()) else {
            return true;
        };
        list.iter().any(|b| normalize_app_id(b) == id)
    }

    /// Whether models may be downloaded at all (`AllowModelDownload`, and
    /// no unusable `ModelSource` or `ModelMirrorUrl`).
    pub fn downloads_allowed(&self) -> bool {
        self.allow_model_download != Some(false) && !self.downloads_blocked
    }

    /// The download source the organisation sets, if it sets one:
    /// `ModelSource`, or the mirror of `ModelMirrorUrl` alone.
    pub fn forced_source(&self) -> Option<Source> {
        match (self.model_source, &self.model_mirror_url) {
            (Some(ModelSource::Custom), Some(u)) | (None, Some(u)) => {
                Some(Source::Mirror(u.clone()))
            }
            (Some(ModelSource::Custom), None) => None,
            (Some(kind), _) => Source::new(kind, None).ok(),
            (None, None) => None,
        }
    }

    /// Refuses a download the policy does not allow: downloads switched off
    /// or blocked, or a source other than the one the policy sets.
    pub fn check_download(&self, source: &Source) -> Result<()> {
        if self.allow_model_download == Some(false) {
            anyhow::bail!("model downloads are disabled by your organisation");
        }
        if self.downloads_blocked {
            anyhow::bail!(
                "model downloads are blocked: the organisation policy sets the download source with a value that cannot be used (see sayglyph policy)"
            );
        }
        if let Some(forced) = self.forced_source()
            && forced != *source
        {
            anyhow::bail!(
                "your organisation sets the download source to {}; other sources are not allowed",
                forced.host()
            );
        }
        Ok(())
    }

    /// Whether the app may look for and install updates at all.
    pub fn updates_allowed(&self) -> bool {
        self.updates_enabled != Some(false)
    }

    /// Whether `sayglyph serve` may run.
    pub fn local_server_allowed(&self) -> bool {
        self.allow_local_server != Some(false)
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
            // A second shortcut would get around the organisation's language.
            s.second_language = None;
            locked.push("second_language");
        }
        if let Some(v) = self.command_mode_enabled {
            s.command_mode = v;
            locked.push("command_mode");
        }
        if let Some(v) = self.context_from_selection {
            s.context_from_selection = v;
            locked.push("context_from_selection");
        }
        if let Some(v) = self.learn_from_corrections {
            s.learn_from_corrections = v;
            locked.push("learn_from_corrections");
        }
        if let Some(v) = self.context_from_field {
            s.context_from_field = v;
            locked.push("context_from_field");
        }
        if let Some(v) = self.updates_enabled {
            s.update_check = v;
            locked.push("update_check");
        }
        if let Some(forced) = self.forced_source() {
            s.model_source = forced.kind();
            if let Source::Mirror(u) = forced {
                s.model_mirror_url = Some(u);
            }
            locked.push("model_source");
            locked.push("model_mirror_url");
        } else if self.downloads_blocked {
            locked.push("model_source");
            locked.push("model_mirror_url");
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
        if self.history_suspended {
            s.history = false;
            for k in ["history", "history_retention_days"] {
                if !locked.contains(&k) {
                    locked.push(k);
                }
            }
        }
        Effective {
            settings: s,
            locked,
            organization: self.organization.clone(),
            audit_forced: self.audit_log == Some(true),
            history_suspended: self.history_suspended,
        }
    }
}

/// Lower case, trimmed, without a trailing `.exe`.
fn normalize_app_id(id: &str) -> String {
    let id = id.trim().to_lowercase();
    id.strip_suffix(".exe").map(str::to_string).unwrap_or(id)
}

/// `SAYGLYPH_POLICY_FILE`: only in debug builds (tests), on every platform.
/// A release build ignores it, so a user cannot replace the organisation's
/// policy with a file of their own.
fn env_override() -> Option<PathBuf> {
    if !cfg!(debug_assertions) {
        return None;
    }
    std::env::var_os("SAYGLYPH_POLICY_FILE")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
}

fn candidate_files() -> Vec<PathBuf> {
    if let Some(p) = env_override() {
        return vec![p];
    }
    if !cfg!(target_os = "macos") {
        return vec![PathBuf::from(LINUX_POLICY)];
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

/// The machine policy on Linux.
pub const LINUX_POLICY: &str = "/etc/sayglyph/policy.json";

/// A policy file and its folder must be owned by root and writable by no one
/// else (`uid`, `mode` as `stat` reports them).
pub fn trusted_owner_and_mode(uid: u32, mode: u32) -> bool {
    uid == 0 && mode & 0o022 == 0
}

#[cfg(target_os = "linux")]
fn check_linux_file(path: &std::path::Path) -> Result<()> {
    use anyhow::Context;
    use std::os::unix::fs::MetadataExt;
    for p in [Some(path), path.parent()].into_iter().flatten() {
        let m = std::fs::metadata(p).with_context(|| p.display().to_string())?;
        anyhow::ensure!(
            trusted_owner_and_mode(m.uid(), m.mode()),
            "{} must belong to root and must not be writable by group or others (chown root:root, chmod 644 or 755)",
            p.display()
        );
    }
    Ok(())
}

/// Turning raw Windows registry values into a policy. Pure functions over
/// bytes, so that they are tested and fuzzed on every platform; the
/// Windows-only reader below supplies the bytes.
pub mod registry_value {
    use super::{Policy, RawValue, ValueType};
    use crate::settings::CleanupLevel;

    /// The registry types the policy uses.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Kind {
        Dword,
        Sz,
        MultiSz,
    }

    /// Little-endian UTF-16 code units; an odd trailing byte is ignored.
    pub fn utf16(bytes: &[u8]) -> Vec<u16> {
        bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect()
    }

    pub fn dword(bytes: &[u8]) -> Option<u32> {
        Some(u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?))
    }

    /// REG_SZ: trailing NULs and white space removed; empty is no value.
    pub fn sz(bytes: &[u8]) -> Option<String> {
        let s = String::from_utf16_lossy(&utf16(bytes));
        let s = s.trim_end_matches('\0').trim().to_string();
        (!s.is_empty()).then_some(s)
    }

    /// REG_MULTI_SZ: NUL-separated strings, empty ones dropped.
    pub fn multi_sz(bytes: &[u8]) -> Vec<String> {
        String::from_utf16_lossy(&utf16(bytes))
            .split('\0')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(String::from)
            .collect()
    }

    pub fn cleanup_level(s: &str) -> Option<CleanupLevel> {
        match s {
            "none" => Some(CleanupLevel::None),
            "light" => Some(CleanupLevel::Light),
            "full" => Some(CleanupLevel::Full),
            _ => None,
        }
    }

    /// The registry type each policy value must have. The lists
    /// (`AllowedModels`, `BlockedApps`) may also be a subkey.
    pub fn kind_of(name: &str) -> Kind {
        match name {
            "CleanupLevel" | "Language" | "Organization" | "ModelSource" | "ModelMirrorUrl" => {
                Kind::Sz
            }
            "AllowedModels" | "BlockedApps" => Kind::MultiSz,
            _ => Kind::Dword,
        }
    }

    /// `(hive, name, kind)` → the raw bytes of a value of that type.
    pub type GetValue<'a> = dyn Fn(Hive, &str, Kind) -> Option<Vec<u8>> + 'a;
    /// `(hive, name)` → the values "1", "2", … of an ADMX `<list>` subkey.
    pub type GetList<'a> = dyn Fn(Hive, &str) -> Vec<Vec<u8>> + 'a;
    /// `(hive, name)` → a value of that name exists, with any type.
    pub type Present<'a> = dyn Fn(Hive, &str) -> bool + 'a;

    /// The two registry hives a policy is read from.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Hive {
        /// HKEY_LOCAL_MACHINE: the machine policy, wins value by value.
        Machine,
        /// HKEY_CURRENT_USER: used only for keys the machine policy does not
        /// set.
        User,
    }

    impl Hive {
        pub fn prefix(self) -> &'static str {
            match self {
                Hive::Machine => "HKLM",
                Hive::User => "HKCU",
            }
        }
    }

    /// Builds the policy from a value lookup, key by key, as Group Policy
    /// does: a key set under HKLM (with any type) is taken from there, even
    /// when its value cannot be used; HKCU is only read for keys HKLM does
    /// not set.
    ///
    /// `get(hive, name, kind)` returns the raw bytes of a value of that
    /// type; `get_list(hive, name)` the values "1", "2", … of the subkey an
    /// ADMX `<list>` element writes; `present(hive, name)` tells whether a
    /// value of that name exists with any type, so that a value of the
    /// wrong type (a DWORD written as a string) is reported and gets its
    /// key's fallback instead of being silently ignored. `key` is the
    /// registry path below the hive, for the report.
    pub fn load(
        get: &GetValue<'_>,
        get_list: &GetList<'_>,
        present: &Present<'_>,
        key: &str,
    ) -> Policy {
        let mut values = Vec::new();
        for spec in super::KEYS {
            let name = spec.key;
            let kind = kind_of(name);
            for hive in [Hive::Machine, Hive::User] {
                let Some(raw) = read(hive, spec.ty, name, kind, get, get_list, present) else {
                    continue;
                };
                values.push((name.to_string(), raw, format!(r"{}\{key}", hive.prefix())));
                break;
            }
        }
        Policy::from_sourced_values(values).0
    }

    /// The value of `name` in one hive; `None` when the hive does not set it.
    fn read(
        hive: Hive,
        ty: ValueType,
        name: &str,
        kind: Kind,
        get: &GetValue<'_>,
        get_list: &GetList<'_>,
        present: &Present<'_>,
    ) -> Option<RawValue> {
        let value = match (kind, get(hive, name, kind)) {
            (Kind::Dword, Some(b)) => Some(match (dword(&b), ty) {
                (Some(v), ValueType::Bool) => RawValue::Bool(v != 0),
                (Some(v), _) => RawValue::Int(v.into()),
                (None, _) => RawValue::Other("a DWORD shorter than 4 bytes"),
            }),
            // An empty REG_SZ counts as set but empty (reported for the
            // key); Group Policy writes none for an unconfigured policy.
            (Kind::Sz, Some(b)) => Some(RawValue::Text(sz(&b).unwrap_or_default())),
            (Kind::MultiSz, Some(b)) => Some(list(multi_sz(&b))),
            _ => None,
        };
        if value.is_some() {
            return value;
        }
        if present(hive, name) {
            return Some(RawValue::Other(match kind {
                Kind::Dword => "a value of another registry type (expected REG_DWORD)",
                Kind::Sz => "a value of another registry type (expected REG_SZ)",
                Kind::MultiSz => "a value of another registry type (expected REG_MULTI_SZ)",
            }));
        }
        if kind == Kind::MultiSz {
            let items = get_list(hive, name);
            if !items.is_empty() {
                return Some(list(items.iter().filter_map(|b| sz(b)).collect()));
            }
        }
        None
    }

    fn list(items: Vec<String>) -> RawValue {
        RawValue::List(items.into_iter().map(RawValue::Text).collect())
    }

    /// As [`load`], with all values in one hive (HKLM) and no value of the
    /// wrong type.
    pub fn policy(
        get: &dyn Fn(&str, Kind) -> Option<Vec<u8>>,
        get_list: &dyn Fn(&str) -> Vec<Vec<u8>>,
    ) -> Policy {
        load(
            &|h, n, k| (h == Hive::Machine).then(|| get(n, k)).flatten(),
            &|h, n| {
                if h == Hive::Machine {
                    get_list(n)
                } else {
                    Vec::new()
                }
            },
            &|_, _| false,
            "registry",
        )
    }
}

#[cfg(windows)]
mod registry {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_ANY, RRF_RT_REG_DWORD,
        RRF_RT_REG_MULTI_SZ, RRF_RT_REG_SZ, RegGetValueW,
    };
    use windows::core::HSTRING;

    use super::registry_value::{self, Hive, Kind};
    use super::{Policy, PolicyError};

    const KEY: &str = r"Software\Policies\Sayglyph";

    fn raw(root: HKEY, key: &str, name: &str, flags: u32) -> Option<Vec<u8>> {
        let (k, n) = (HSTRING::from(key), HSTRING::from(name));
        let mut size = 0u32;
        let flags = windows::Win32::System::Registry::REG_ROUTINE_FLAGS(flags);
        unsafe { RegGetValueW(root, &k, &n, flags, None, None, Some(&mut size)) }
            .ok()
            .ok()?;
        let mut buf = vec![0u8; size as usize];
        unsafe {
            RegGetValueW(
                root,
                &k,
                &n,
                flags,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut size),
            )
        }
        .ok()
        .ok()?;
        buf.truncate(size as usize);
        Some(buf)
    }

    fn root(hive: Hive) -> HKEY {
        match hive {
            Hive::Machine => HKEY_LOCAL_MACHINE,
            Hive::User => HKEY_CURRENT_USER,
        }
    }

    fn get(hive: Hive, name: &str, kind: Kind) -> Option<Vec<u8>> {
        let flags = match kind {
            Kind::Dword => RRF_RT_REG_DWORD.0,
            Kind::Sz => RRF_RT_REG_SZ.0,
            Kind::MultiSz => RRF_RT_REG_MULTI_SZ.0,
        };
        raw(root(hive), KEY, name, flags)
    }

    /// ADMX `<list>` element: a subkey with values "1", "2", ….
    fn get_list(hive: Hive, name: &str) -> Vec<Vec<u8>> {
        let sub = format!(r"{KEY}\{name}");
        (1..=64)
            .map_while(|i| raw(root(hive), &sub, &i.to_string(), RRF_RT_REG_SZ.0))
            .collect()
    }

    /// A value of that name exists in the hive, with any type.
    fn present(hive: Hive, name: &str) -> bool {
        raw(root(hive), KEY, name, RRF_RT_ANY.0).is_some()
    }

    /// The policy, HKLM over HKCU key by key. A value that is set but cannot
    /// be used gets its key's fallback and is reported in
    /// [`Policy::invalid`]; reading the registry itself does not fail.
    pub fn load() -> Result<Policy, PolicyError> {
        Ok(registry_value::load(&get, &get_list, &present, KEY))
    }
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
    fn a_policy_that_cannot_be_used_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        // The temporary files belong to the test user, so this test skips the Linux ownership
        // check (`a_linux_policy_not_owned_by_root_is_untrusted` covers it).
        // Malformed JSON or plist, the wrong top level.
        for (name, body) in [
            ("bad.json", "{\"HistoryEnabled\": false,"),
            ("array.json", "[]"),
            ("string.json", "\"HistoryEnabled\""),
            (
                "array.plist",
                "<plist><array><string>x</string></array></plist>",
            ),
            ("empty.json", ""),
            ("bad.plist", "<plist><dict><key>HistoryEnabled</key>"),
        ] {
            let path = dir.path().join(name);
            std::fs::write(&path, body).unwrap();
            let e = Policy::read_and_parse(&path).unwrap_err();
            assert_eq!(e.kind, PolicyErrorKind::Malformed, "{name}");
            assert_eq!(e.source, path.display().to_string());
            assert!(e.to_string().contains(&e.source), "{e}");
        }
        // Exists but cannot be read (a folder in its place).
        let folder = dir.path().join("folder.json");
        std::fs::create_dir(&folder).unwrap();
        assert_eq!(
            Policy::read_and_parse(&folder).unwrap_err().kind,
            PolicyErrorKind::Unreadable
        );
        // Unknown keys stay a warning: a newer policy on an older app.
        let newer = dir.path().join("newer.json");
        std::fs::write(&newer, r#"{"HistoryEnabled":false,"SomeFutureKey":1}"#).unwrap();
        assert_eq!(
            Policy::read_and_parse(&newer).unwrap().history_enabled,
            Some(false)
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_linux_policy_not_owned_by_root_is_untrusted() {
        // Tests do not run as root, so a file they write is never trusted.
        if unsafe { libc::geteuid() } == 0 {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("policy.json");
        std::fs::write(&path, r#"{"HistoryEnabled":false}"#).unwrap();
        assert_eq!(
            Policy::load_file(&path).unwrap_err().kind,
            PolicyErrorKind::Untrusted
        );
    }

    #[test]
    fn invalid_registry_values_get_their_fallback() {
        use registry_value::{Hive, Kind, load};
        let dword = |v: u32| Some(v.to_le_bytes().to_vec());
        let none = |_: Hive, _: &str| Vec::new();
        // All fine.
        let get = |h: Hive, n: &str, k: Kind| match (h, n, k) {
            (Hive::Machine, "HistoryEnabled", Kind::Dword) => dword(0),
            (Hive::User, "CleanupLevel", Kind::Sz) => Some(utf16le("light\0")),
            _ => None,
        };
        let present = |h: Hive, n: &str| {
            matches!(
                (h, n),
                (Hive::Machine, "HistoryEnabled") | (Hive::User, "CleanupLevel")
            )
        };
        let p = load(&get, &none, &present, "K");
        assert!(p.invalid.is_empty());
        assert_eq!(p.history_enabled, Some(false));
        assert_eq!(p.cleanup_level, Some(CleanupLevel::Light));
        // A DWORD written as a string, an unknown clean-up level, a list as
        // REG_SZ, a retention of 0 and a DWORD that is too short.
        let get = |h: Hive, n: &str, k: Kind| match (h, n, k) {
            (Hive::Machine, "CleanupLevel", Kind::Sz) => Some(utf16le("everything\0")),
            (Hive::Machine, "MaxHistoryRetentionDays", Kind::Dword) => dword(0),
            (Hive::Machine, "UpdatesEnabled", Kind::Dword) => Some(vec![1, 0]),
            (Hive::Machine, "AllowLocalEndpoint", Kind::Dword) => dword(1),
            _ => None,
        };
        let present = |h: Hive, n: &str| {
            h == Hive::Machine
                && matches!(
                    n,
                    "AuditLog"
                        | "CleanupLevel"
                        | "BlockedApps"
                        | "MaxHistoryRetentionDays"
                        | "UpdatesEnabled"
                        | "AllowLocalEndpoint"
                )
        };
        let p = load(&get, &none, &present, r"Software\Policies\Sayglyph");
        let keys: Vec<&str> = p.invalid.iter().map(|v| v.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "MaxHistoryRetentionDays",
                "CleanupLevel",
                "AuditLog",
                "BlockedApps",
                "UpdatesEnabled"
            ]
        );
        assert!(
            p.invalid
                .iter()
                .all(|v| v.source == r"HKLM\Software\Policies\Sayglyph")
        );
        assert!(
            p.invalid[2].reason.contains("REG_DWORD"),
            "{:?}",
            p.invalid[2]
        );
        // The valid value stays, the others got their fallback.
        assert_eq!(p.allow_local_endpoint, Some(true));
        assert!(p.history_suspended);
        assert_eq!(p.max_history_retention_days, None);
        assert_eq!(p.cleanup_level, None);
        assert_eq!(p.audit_log, Some(true));
        assert!(p.block_all_apps && p.app_blocked(Some("notepad.exe")));
        assert_eq!(p.updates_enabled, Some(false));
        // The reason never quotes the value.
        assert!(p.invalid.iter().all(|v| !v.reason.contains("everything")));
    }

    /// HKLM wins key by key: an invalid machine value gets its fallback even
    /// when HKCU has a valid one; HKCU counts only where HKLM sets nothing.
    #[test]
    fn machine_policy_wins_even_when_invalid() {
        use registry_value::{Hive, Kind, load};
        let dword = |v: u32| Some(v.to_le_bytes().to_vec());
        let get = |h: Hive, n: &str, k: Kind| match (h, n, k) {
            // HKLM: wrong type (present below, no DWORD); HKCU: valid true.
            (Hive::User, "UpdatesEnabled", Kind::Dword) => dword(1),
            // HKLM valid, HKCU different: HKLM.
            (Hive::Machine, "AuditLog", Kind::Dword) => dword(0),
            (Hive::User, "AuditLog", Kind::Dword) => dword(1),
            // Only HKCU.
            (Hive::User, "Language", Kind::Sz) => Some(utf16le("de\0")),
            // HKLM list as a subkey, HKCU as REG_MULTI_SZ: HKLM.
            (Hive::User, "BlockedApps", Kind::MultiSz) => Some(utf16le("cmd.exe\0\0")),
            _ => None,
        };
        let get_list = |h: Hive, n: &str| match (h, n) {
            (Hive::Machine, "BlockedApps") => vec![utf16le("notepad.exe\0")],
            _ => Vec::new(),
        };
        let present = |h: Hive, n: &str| {
            matches!(
                (h, n),
                (Hive::Machine, "UpdatesEnabled" | "AuditLog")
                    | (
                        Hive::User,
                        "UpdatesEnabled" | "AuditLog" | "Language" | "BlockedApps"
                    )
            )
        };
        let p = load(&get, &get_list, &present, "K");
        assert_eq!(p.updates_enabled, Some(false));
        assert_eq!(p.invalid.len(), 1, "{:?}", p.invalid);
        assert_eq!(p.invalid[0].key, "UpdatesEnabled");
        assert_eq!(p.invalid[0].source, r"HKLM\K");
        assert_eq!(p.audit_log, Some(false));
        assert_eq!(p.language.as_deref(), Some("de"));
        assert_eq!(p.blocked_apps, Some(vec!["notepad.exe".to_string()]));
    }

    /// Every key has a fallback, and the table and the policy agree.
    #[test]
    fn every_key_has_a_fallback() {
        let mut table: Vec<String> = KEYS.iter().map(|k| k.key.to_string()).collect();
        table.sort();
        let mut keys = Policy::keys();
        keys.sort();
        assert_eq!(table, keys);
        // Keys that protect data or the network are restrictive.
        for k in KEYS {
            let restrictive = !matches!(k.on_invalid, OnInvalid::Ignore);
            let cosmetic = matches!(k.key, "CleanupLevel" | "Language" | "Organization");
            assert_eq!(restrictive, !cosmetic, "{}", k.key);
        }
    }

    /// The value of the wrong type for each key, the same in JSON, plist and
    /// the registry: the expected fallback, reported with key and source.
    #[test]
    fn a_value_of_the_wrong_type_gets_its_fallback_in_every_source() {
        use registry_value::{Hive, Kind};
        for spec in KEYS {
            // Another key that is valid and must stay in force.
            let other = if spec.key == "Language" {
                "Organization"
            } else {
                "Language"
            };
            // A dictionary/object never fits; the registry gets a value of
            // another type.
            let (json, _) = Policy::from_json_at(
                format!(r#"{{"{}": {{"x": 1}}, "{other}": "de"}}"#, spec.key).as_bytes(),
                "json",
            )
            .unwrap();
            let (plist, _) = Policy::from_plist_at(
                format!(
                    "<plist><dict><key>{}</key><dict/><key>{other}</key><string>de</string></dict></plist>",
                    spec.key
                )
                .as_bytes(),
                "plist",
            )
            .unwrap();
            let get = |h: Hive, n: &str, k: Kind| {
                (h == Hive::Machine && n == other && k == Kind::Sz).then(|| utf16le("de\0"))
            };
            let present = |h: Hive, n: &str| h == Hive::Machine && (n == spec.key || n == other);
            let reg = registry_value::load(&get, &|_, _| Vec::new(), &present, "reg");
            for (p, source) in [(json, "json"), (plist, "plist"), (reg, r"HKLM\reg")] {
                let what = format!("{} in {source}", spec.key);
                assert_eq!(p.invalid.len(), 1, "{what}: {:?}", p.invalid);
                let v = &p.invalid[0];
                assert_eq!((v.key.as_str(), v.source.as_str()), (spec.key, source));
                assert_eq!(v.applied, spec.applied);
                let expected = match spec.on_invalid {
                    OnInvalid::Ignore => Fallback::Ignored,
                    _ => Fallback::Restrictive,
                };
                assert_eq!(v.fallback, expected, "{what}");
                // Exactly the fallback, and the other key stays in force.
                let mut want = Policy::default();
                want.set(other, Parsed::Text("de".into()));
                want.invalid_value(spec, source, String::new());
                want.invalid.clear();
                let mut got = p.clone();
                got.invalid.clear();
                assert_eq!(got, want, "{what}");
            }
        }
    }

    #[test]
    fn restrictive_fallbacks_lock_the_settings() {
        let (p, _) = Policy::from_json(
            br#"{"HistoryEnabled":"no","MaxHistoryRetentionDays":-5,"AllowLocalEndpoint":1,
                "CommandModeEnabled":null,"ContextFromSelection":"false","LearnFromCorrections":0,
                "ContextFromField":[],"AuditLog":"yes","UpdatesEnabled":"true",
                "AllowModelDownload":2,"AllowedModels":"whisper-small","CleanupLevel":"maximal",
                "Language":"","Organization":42}"#,
        )
        .unwrap();
        assert_eq!(p.invalid.len(), 14, "{:?}", p.invalid);
        let user = Settings {
            history: true,
            history_retention_days: 90,
            command_mode: true,
            context_from_selection: true,
            learn_from_corrections: true,
            context_from_field: true,
            update_check: true,
            cleanup: CleanupLevel::Light,
            language: "fr".into(),
            llm: LlmProvider::LocalEndpoint {
                url: "http://127.0.0.1:11434/v1".into(),
                model: "x".into(),
            },
            ..Settings::default()
        };
        let e = p.apply(user);
        let s = &e.settings;
        // History: off for new entries, but suspended, not deleted; the
        // retention is not cut.
        assert!(!s.history && e.history_suspended && p.history_suspended);
        assert_eq!(s.history_retention_days, 90);
        assert!(!s.command_mode && !s.context_from_selection);
        assert!(!s.learn_from_corrections && !s.context_from_field && !s.update_check);
        assert_eq!(s.llm, LlmProvider::default());
        assert!(e.audit_forced);
        assert!(!p.updates_allowed());
        assert!(!p.model_allowed("whisper-small"));
        assert_eq!(p.allow_model_download, Some(false));
        // Ignored: the user's clean-up level and language stay unlocked.
        assert_eq!(s.cleanup, CleanupLevel::Light);
        assert_eq!(s.language, "fr");
        assert!(!e.locked.contains(&"cleanup") && !e.locked.contains(&"language"));
        assert_eq!(e.organization, None);
        for k in ["history", "history_retention_days", "update_check", "llm"] {
            assert!(e.locked.contains(&k), "{k}");
        }
        // Reasons name the type, never the value.
        let audit = serde_json::to_string(&p.invalid).unwrap();
        assert!(
            !audit.contains("maximal") && !audit.contains("whisper-small"),
            "{audit}"
        );
    }

    #[test]
    fn retention_must_be_in_range() {
        for (v, ok) in [
            ("0", false),
            ("1", true),
            ("3650", true),
            ("3651", false),
            ("1.5", false),
            ("99999999999", false),
        ] {
            let (p, _) =
                Policy::from_json(format!(r#"{{"MaxHistoryRetentionDays":{v}}}"#).as_bytes())
                    .unwrap();
            assert_eq!(p.invalid.is_empty(), ok, "{v}");
            assert_eq!(p.history_suspended, !ok, "{v}");
            if !ok {
                // Suspended, not pruned to some made-up limit.
                assert_eq!(p.max_history_retention_days, None, "{v}");
                let e = p.apply(Settings::default());
                assert!(!e.settings.history && e.history_suspended, "{v}");
                assert_eq!(
                    e.settings.history_retention_days,
                    Settings::default().history_retention_days
                );
            }
        }
    }

    #[test]
    fn blocked_apps_with_some_invalid_entries_keep_the_valid_ones() {
        let (p, _) =
            Policy::from_json(br#"{"BlockedApps":["notepad.exe", 3, "", null, "cmd.exe"]}"#)
                .unwrap();
        assert_eq!(
            p.blocked_apps,
            Some(vec!["notepad.exe".to_string(), "cmd.exe".to_string()])
        );
        assert!(!p.block_all_apps);
        assert_eq!(p.invalid.len(), 1);
        assert_eq!(p.invalid[0].fallback, Fallback::EntriesDropped);
        assert!(
            p.invalid[0].reason.contains("3 of 5"),
            "{}",
            p.invalid[0].reason
        );
        assert!(p.app_blocked(Some("notepad")) && !p.app_blocked(Some("mail")));
        // No usable entry: as unreadable, every app is refused.
        let (p, _) = Policy::from_json(br#"{"BlockedApps":[1, ""]}"#).unwrap();
        assert!(p.block_all_apps && p.blocks_apps() && p.app_blocked(Some("mail")));
        assert_eq!(p.invalid[0].fallback, Fallback::Restrictive);
        // Not a list at all (plist).
        let (p, _) = Policy::from_plist(
            br#"<plist><dict><key>BlockedApps</key><string>com.apple.Terminal</string></dict></plist>"#,
        )
        .unwrap();
        assert!(p.block_all_apps && p.app_blocked(Some("com.apple.mail")));
        // An empty list is valid and blocks nothing.
        let (p, _) = Policy::from_json(br#"{"BlockedApps":[]}"#).unwrap();
        assert!(p.invalid.is_empty() && !p.blocks_apps() && !p.app_blocked(None));
        // Models: the usable ones stay.
        let (p, _) =
            Policy::from_json(br#"{"AllowedModels":["whisper-small", {"id": 1}]}"#).unwrap();
        assert!(p.model_allowed("whisper-small") && !p.model_allowed("whisper-base"));
    }

    #[test]
    fn invalid_values_name_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("p.json");
        std::fs::write(
            &path,
            r#"{"HistoryEnabled":"secret-value","Organization":"ACME"}"#,
        )
        .unwrap();
        let p = Policy::from_file(&path).unwrap();
        assert_eq!(p.organization.as_deref(), Some("ACME"));
        assert_eq!(p.invalid.len(), 1);
        assert_eq!(p.invalid[0].source, path.display().to_string());
        assert!(!p.invalid[0].reason.contains("secret"));
        assert!(!p.is_empty());
        // The report is part of the JSON output, not a policy key.
        let v = serde_json::to_value(&p).unwrap();
        assert_eq!(v["invalid_values"][0]["key"], "HistoryEnabled");
        assert_eq!(v["invalid_values"][0]["fallback"], "restrictive");
        assert!(!Policy::keys().contains(&"invalid_values".to_string()));
    }

    #[test]
    fn linux_policy_must_be_root_only() {
        assert!(trusted_owner_and_mode(0, 0o100644));
        assert!(trusted_owner_and_mode(0, 0o40755));
        assert!(!trusted_owner_and_mode(1000, 0o100644));
        assert!(!trusted_owner_and_mode(0, 0o100664));
        assert!(!trusted_owner_and_mode(0, 0o100666));
        assert!(!trusted_owner_and_mode(0, 0o40777));
    }

    #[test]
    fn blocked_apps_match_ids_of_every_platform() {
        let p: Policy = serde_json::from_str(
            r#"{"BlockedApps":["com.apple.Terminal","Notepad.exe","keepassxc","org.gnome.Terminal"]}"#,
        )
        .unwrap();
        assert!(p.app_blocked(Some("com.apple.terminal")));
        assert!(p.app_blocked(Some("notepad.exe")));
        assert!(p.app_blocked(Some("KeePassXC.exe")));
        assert!(p.app_blocked(Some("org.gnome.terminal")));
        assert!(!p.app_blocked(Some("com.apple.Terminal2")));
        assert!(!p.app_blocked(Some("com.apple.mail")));
        // An app that cannot be identified is refused while a list is set.
        assert!(p.app_blocked(None));
        assert!(p.app_blocked(Some("  ")));
        // No list, or an empty one: nothing is blocked.
        assert!(!Policy::default().app_blocked(None));
        let empty = Policy {
            blocked_apps: Some(vec![]),
            ..Policy::default()
        };
        assert!(!empty.app_blocked(Some("notepad.exe")) && !empty.app_blocked(None));
    }

    #[test]
    fn blocked_apps_from_plist() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("p.plist");
        std::fs::write(
            &path,
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>BlockedApps</key><array><string>com.apple.Terminal</string></array>
</dict></plist>"#,
        )
        .unwrap();
        let p = Policy::from_file(&path).unwrap();
        assert_eq!(p.blocked_apps, Some(vec!["com.apple.Terminal".to_string()]));
        assert!(!p.is_empty());
        // Blocking apps fixes no setting.
        assert!(p.apply(Settings::default()).locked.is_empty());
    }

    #[test]
    fn field_reading_can_be_switched_off() {
        let p: Policy =
            serde_json::from_str(r#"{"LearnFromCorrections":false,"ContextFromField":false}"#)
                .unwrap();
        let user = Settings {
            learn_from_corrections: true,
            context_from_field: true,
            ..Settings::default()
        };
        let e = p.apply(user);
        assert!(!e.settings.learn_from_corrections && !e.settings.context_from_field);
        assert!(e.locked.contains(&"learn_from_corrections"));
        assert!(e.locked.contains(&"context_from_field"));
    }

    #[test]
    fn updates_can_be_switched_off_or_forced_on() {
        let off: Policy = serde_json::from_str(r#"{"UpdatesEnabled":false}"#).unwrap();
        assert!(!off.updates_allowed());
        let e = off.apply(Settings::default());
        assert!(!e.settings.update_check);
        assert_eq!(e.locked, vec!["update_check"]);

        let on: Policy = serde_json::from_str(r#"{"UpdatesEnabled":true}"#).unwrap();
        assert!(on.updates_allowed());
        let user = Settings {
            update_check: false,
            ..Settings::default()
        };
        let e = on.apply(user);
        assert!(e.settings.update_check);
        assert_eq!(e.locked, vec!["update_check"]);

        // No key: the user decides, updates are allowed.
        assert!(Policy::default().updates_allowed());
        let user = Settings {
            update_check: false,
            ..Settings::default()
        };
        assert!(!Policy::default().apply(user).settings.update_check);
    }

    #[test]
    fn updates_enabled_from_plist() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("p.plist");
        std::fs::write(
            &path,
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>LearnFromCorrections</key><false/>
<key>ContextFromField</key><true/>
<key>UpdatesEnabled</key><false/>
</dict></plist>"#,
        )
        .unwrap();
        let p = Policy::from_file(&path).unwrap();
        assert_eq!(p.learn_from_corrections, Some(false));
        assert_eq!(p.context_from_field, Some(true));
        assert_eq!(p.updates_enabled, Some(false));
        assert!(!p.is_empty() && !p.updates_allowed());
    }

    #[test]
    fn the_download_source_can_be_set_and_locked() {
        use crate::models::{ModelSource, Source};
        let ms: Policy = Policy::from_json(br#"{"ModelSource":"modelscope"}"#)
            .unwrap()
            .0;
        assert_eq!(ms.forced_source(), Some(Source::ModelScope));
        assert!(ms.downloads_allowed());
        ms.check_download(&Source::ModelScope).unwrap();
        let err = ms.check_download(&Source::HuggingFace).unwrap_err();
        assert!(err.to_string().contains("modelscope.cn"), "{err}");
        let e = ms.apply(Settings::default());
        assert_eq!(e.settings.model_source, ModelSource::ModelScope);
        assert_eq!(e.locked, vec!["model_source", "model_mirror_url"]);

        // A mirror address alone chooses the mirror; a trailing / goes.
        let mirror = Policy::from_json(br#"{"ModelMirrorUrl":"https://models.example.com/hf/"}"#)
            .unwrap()
            .0;
        let want = Source::Mirror("https://models.example.com/hf".into());
        assert_eq!(mirror.forced_source(), Some(want.clone()));
        mirror.check_download(&want).unwrap();
        assert!(mirror.check_download(&Source::HuggingFace).is_err());
        let e = mirror.apply(Settings::default());
        assert_eq!(e.settings.model_source, ModelSource::Custom);
        assert_eq!(
            e.settings.model_mirror_url.as_deref(),
            Some("https://models.example.com/hf")
        );
        e.settings.validate().unwrap();

        // An explicit source wins over a mirror address.
        let hf = Policy::from_json(
            br#"{"ModelSource":"huggingface","ModelMirrorUrl":"https://m.example.com"}"#,
        )
        .unwrap()
        .0;
        assert_eq!(hf.forced_source(), Some(Source::HuggingFace));

        // No key: any source.
        Policy::default()
            .check_download(&Source::ModelScope)
            .unwrap();
        assert_eq!(Policy::default().forced_source(), None);
    }

    #[test]
    fn an_unusable_download_source_blocks_every_download() {
        use crate::models::Source;
        for (json, key) in [
            (r#"{"ModelSource":"baidu"}"#, "ModelSource"),
            (r#"{"ModelSource":true}"#, "ModelSource"),
            (
                r#"{"ModelMirrorUrl":"http://mirror.example.com"}"#,
                "ModelMirrorUrl",
            ),
            (
                r#"{"ModelMirrorUrl":"https://user:secret@mirror.example.com"}"#,
                "ModelMirrorUrl",
            ),
            (
                r#"{"ModelMirrorUrl":"ftp://mirror.example.com"}"#,
                "ModelMirrorUrl",
            ),
            (r#"{"ModelSource":"custom"}"#, "ModelSource"),
            (
                r#"{"ModelSource":"custom","ModelMirrorUrl":"https://m.example.com/?a=1"}"#,
                "ModelMirrorUrl",
            ),
        ] {
            let p = Policy::from_json(json.as_bytes()).unwrap().0;
            assert!(p.downloads_blocked && !p.downloads_allowed(), "{json}");
            assert_eq!(p.invalid.len(), 1, "{json}: {:?}", p.invalid);
            assert_eq!(p.invalid[0].key, key, "{json}");
            assert_eq!(p.invalid[0].fallback, Fallback::Restrictive);
            for s in [
                Source::HuggingFace,
                Source::ModelScope,
                Source::Mirror("https://m.example.com".into()),
            ] {
                let err = p.check_download(&s).unwrap_err();
                assert!(err.to_string().contains("cannot be used"), "{err}");
            }
            let e = p.apply(Settings::default());
            assert!(e.locked.contains(&"model_source"), "{json}");
            // Reasons never quote the value (they go to the audit log).
            let audit = serde_json::to_string(&p.invalid).unwrap();
            assert!(
                !audit.contains("secret") && !audit.contains("baidu") && !audit.contains("example"),
                "{audit}"
            );
        }
    }

    #[test]
    fn the_download_source_from_the_registry_and_plist() {
        use crate::models::Source;
        use registry_value::Kind;
        assert_eq!(registry_value::kind_of("ModelSource"), Kind::Sz);
        assert_eq!(registry_value::kind_of("ModelMirrorUrl"), Kind::Sz);
        let get = |n: &str, k: Kind| match (n, k) {
            ("ModelSource", Kind::Sz) => Some(utf16le("custom\0")),
            ("ModelMirrorUrl", Kind::Sz) => Some(utf16le("https://models.corp.example\0")),
            _ => None,
        };
        let p = registry_value::policy(&get, &|_| Vec::new());
        assert!(p.invalid.is_empty(), "{:?}", p.invalid);
        assert_eq!(
            p.forced_source(),
            Some(Source::Mirror("https://models.corp.example".into()))
        );
        let (p, unknown) = Policy::from_plist(
            br#"<plist version="1.0"><dict><key>ModelSource</key><string>modelscope</string></dict></plist>"#,
        )
        .unwrap();
        assert!(unknown.is_empty());
        assert_eq!(p.forced_source(), Some(Source::ModelScope));
    }

    #[test]
    fn empty_policy_changes_nothing() {
        let e = Policy::default().apply(Settings::default());
        assert!(e.locked.is_empty());
        assert_eq!(e.settings, Settings::default());
    }

    fn utf16le(s: &str) -> Vec<u8> {
        s.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    #[test]
    fn registry_values_become_a_policy() {
        use registry_value::{Kind, policy};
        let get = |name: &str, kind: Kind| -> Option<Vec<u8>> {
            match (name, kind) {
                ("HistoryEnabled", Kind::Dword) => Some(0u32.to_le_bytes().to_vec()),
                ("MaxHistoryRetentionDays", Kind::Dword) => Some(14u32.to_le_bytes().to_vec()),
                ("AuditLog", Kind::Dword) => Some(vec![1, 0]), // too short: invalid
                ("CleanupLevel", Kind::Sz) => Some(utf16le("light\0")),
                ("Language", Kind::Sz) => Some(utf16le("  \0")), // empty: ignored
                ("Organization", Kind::Sz) => Some(utf16le("ACME GmbH\0")),
                ("BlockedApps", Kind::MultiSz) => Some(utf16le("notepad.exe\0\0cmd.exe\0\0")),
                _ => None,
            }
        };
        let get_list = |name: &str| -> Vec<Vec<u8>> {
            match name {
                "AllowedModels" => vec![utf16le("whisper-small\0"), utf16le("\0")],
                _ => Vec::new(),
            }
        };
        let p = policy(&get, &get_list);
        assert_eq!(p.history_enabled, Some(false));
        assert_eq!(p.max_history_retention_days, Some(14));
        // A DWORD that is too short gets the fallback: audit log on.
        assert_eq!(p.audit_log, Some(true));
        // An empty REG_SZ is reported (Language is then ignored).
        let keys: Vec<&str> = p.invalid.iter().map(|v| v.key.as_str()).collect();
        assert_eq!(keys, ["Language", "AuditLog"]);
        assert_eq!(p.cleanup_level, Some(CleanupLevel::Light));
        assert_eq!(p.language, None);
        assert_eq!(p.organization.as_deref(), Some("ACME GmbH"));
        assert_eq!(
            p.blocked_apps,
            Some(vec!["notepad.exe".to_string(), "cmd.exe".to_string()])
        );
        assert_eq!(p.allowed_models, Some(vec!["whisper-small".to_string()]));
        assert_eq!(registry_value::cleanup_level("FULL"), None);
        assert_eq!(registry_value::utf16(&[0x41, 0, 0x42]), vec![0x41]);
    }

    #[test]
    fn unknown_keys_are_reported() {
        let (p, unknown) =
            Policy::from_json(br#"{"HistoryEnabled":false,"HistoryEnable":true,"auditLog":false}"#)
                .unwrap();
        assert_eq!(p.history_enabled, Some(false));
        assert_eq!(
            unknown,
            vec!["HistoryEnable".to_string(), "auditLog".to_string()]
        );
        let (_, unknown) = Policy::from_plist(
            br#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>PayloadUUID</key><string>x</string><key>Langauge</key><string>de</string></dict></plist>"#,
        )
        .unwrap();
        assert_eq!(unknown, vec!["Langauge".to_string()]);
    }

    /// The Group Policy template, the sample configuration profile and the
    /// Linux example offer exactly the keys the app reads.
    #[test]
    fn packaging_templates_match_the_policy_keys() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap();
        let mut keys = Policy::keys();
        keys.sort();
        let between = |text: &str, open: &str, close: &str| -> Vec<String> {
            let mut v: Vec<String> = text
                .split(open)
                .skip(1)
                .filter_map(|rest| rest.split(close).next())
                .map(String::from)
                .collect();
            v.sort();
            v.dedup();
            v
        };
        let admx = between(
            &read("packaging/windows/Sayglyph.admx"),
            "<policy name=\"",
            "\"",
        );
        assert_eq!(admx, keys, "packaging/windows/Sayglyph.admx");
        let adml = read("packaging/windows/en-US/Sayglyph.adml");
        for k in &keys {
            assert!(adml.contains(&format!("id=\"{k}\"")), "ADML string {k}");
            assert!(adml.contains(&format!("id=\"{k}_Help\"")), "ADML help {k}");
        }
        let profile =
            plist::Value::from_file(root.join("packaging/mdm/Sayglyph-policy.mobileconfig"))
                .unwrap();
        let content = profile.as_dictionary().unwrap()["PayloadContent"]
            .as_array()
            .unwrap();
        let mut mdm: Vec<String> = content
            .iter()
            .flat_map(|p| p.as_dictionary().unwrap().keys().cloned())
            .filter(|k| !k.starts_with("Payload"))
            .collect();
        mdm.sort();
        assert_eq!(mdm, keys, "packaging/mdm/Sayglyph-policy.mobileconfig");
        let linux = read("packaging/linux/policy.example.json");
        let (_, unknown) = Policy::from_json(linux.as_bytes()).unwrap();
        assert!(unknown.is_empty(), "{unknown:?}");
        let mut lk: Vec<String> =
            serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&linux)
                .unwrap()
                .keys()
                .cloned()
                .collect();
        lk.sort();
        assert_eq!(lk, keys, "packaging/linux/policy.example.json");
    }
}
