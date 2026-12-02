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

use std::path::PathBuf;

use anyhow::Result;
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
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Effective {
    pub settings: Settings,
    /// Settings keys the policy fixes.
    pub locked: Vec<&'static str>,
    pub organization: Option<String>,
    pub audit_forced: bool,
}

/// Why a policy source that exists cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicyErrorKind {
    /// It cannot be read (permissions, I/O).
    Unreadable,
    /// Linux: its owner or permissions would let others than root write it.
    Untrusted,
    /// It is not valid JSON, plist or registry data, or a value is invalid.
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
pub fn load_for_run() -> (Policy, Option<PolicyError>) {
    match Policy::load() {
        Ok(p) => (p, None),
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

    pub fn from_file(path: &std::path::Path) -> Result<Self> {
        let bytes = std::fs::read(path)?;
        Self::from_bytes(path, &bytes)
    }

    /// Parses a policy file's content; `path` decides the format and names
    /// the file in the warning about unknown keys. Unknown keys are only a
    /// warning (a newer policy on an older app); everything else that does
    /// not parse is an error.
    fn from_bytes(path: &std::path::Path, bytes: &[u8]) -> Result<Self> {
        let (policy, unknown) = if path.extension().is_some_and(|e| e == "json") {
            Self::from_json(bytes)?
        } else {
            Self::from_plist(bytes)?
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
    pub fn from_json(bytes: &[u8]) -> Result<(Self, Vec<String>)> {
        let value: serde_json::Value = serde_json::from_slice(bytes)?;
        anyhow::ensure!(value.is_object(), "the policy must be a JSON object");
        let unknown = unknown_keys(value.as_object().map(|m| m.keys()));
        Ok((serde_json::from_value(value)?, unknown))
    }

    /// Parses a managed-preferences plist (XML or binary).
    pub fn from_plist(bytes: &[u8]) -> Result<(Self, Vec<String>)> {
        let value: plist::Value = plist::from_bytes(bytes)?;
        anyhow::ensure!(
            value.as_dictionary().is_some(),
            "the policy must be a dictionary"
        );
        let unknown = unknown_keys(value.as_dictionary().map(|d| d.keys()));
        Ok((plist::from_value(&value)?, unknown))
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Whether dictation is refused in the app with this identifier (bundle
    /// id, exe name or window class). With a block list in force, an app that
    /// cannot be identified (Wayland, a failed lookup) is refused as well:
    /// Sayglyph cannot tell that it is not one of the blocked apps.
    pub fn app_blocked(&self, app_id: Option<&str>) -> bool {
        let Some(list) = self.blocked_apps.as_ref().filter(|l| !l.is_empty()) else {
            return false;
        };
        let Some(id) = app_id.map(normalize_app_id).filter(|i| !i.is_empty()) else {
            return true;
        };
        list.iter().any(|b| normalize_app_id(b) == id)
    }

    /// Whether the app may look for and install updates at all.
    pub fn updates_allowed(&self) -> bool {
        self.updates_enabled != Some(false)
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

fn unknown_keys<'a>(keys: Option<impl Iterator<Item = &'a String>>) -> Vec<String> {
    let known = Policy::keys();
    keys.into_iter()
        .flatten()
        // Profiles may carry their own Payload… keys next to the policy.
        .filter(|k| !known.contains(k) && !k.starts_with("Payload"))
        .cloned()
        .collect()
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
    use super::Policy;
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
            "CleanupLevel" | "Language" | "Organization" => Kind::Sz,
            "AllowedModels" | "BlockedApps" => Kind::MultiSz,
            _ => Kind::Dword,
        }
    }

    /// Values that are set but cannot be used. `get` as for [`policy`];
    /// `present(name)` tells whether a value of that name exists with any
    /// type, so a value of the wrong type (a DWORD written as a string) is
    /// found instead of silently ignored.
    pub fn problems(
        get: &dyn Fn(&str, Kind) -> Option<Vec<u8>>,
        present: &dyn Fn(&str) -> bool,
    ) -> Vec<String> {
        let mut v = Vec::new();
        for name in Policy::keys() {
            let kind = kind_of(&name);
            match get(&name, kind) {
                None if present(&name) => {
                    v.push(format!("{name} has the wrong type (expected {kind:?})"))
                }
                Some(b) if kind == Kind::Dword && dword(&b).is_none() => {
                    v.push(format!("{name} is not a DWORD"))
                }
                _ => {}
            }
        }
        if let Some(level) = get("CleanupLevel", Kind::Sz).and_then(|b| sz(&b))
            && cleanup_level(&level).is_none()
        {
            v.push(format!("CleanupLevel {level:?}: use none, light or full"));
        }
        v
    }

    /// Builds the policy from a value lookup. `get(name, kind)` returns the
    /// raw bytes of a value (HKLM first, then HKCU); `get_list(name)` the
    /// values "1", "2", … of the subkey an ADMX `<list>` element writes.
    pub fn policy(
        get: &dyn Fn(&str, Kind) -> Option<Vec<u8>>,
        get_list: &dyn Fn(&str) -> Vec<Vec<u8>>,
    ) -> Policy {
        let boolean = |n: &str| get(n, Kind::Dword).and_then(|b| dword(&b)).map(|v| v != 0);
        let string = |n: &str| get(n, Kind::Sz).and_then(|b| sz(&b));
        let list = |n: &str| {
            if let Some(b) = get(n, Kind::MultiSz) {
                return Some(multi_sz(&b));
            }
            let v: Vec<String> = get_list(n).iter().filter_map(|b| sz(b)).collect();
            (!v.is_empty()).then_some(v)
        };
        Policy {
            history_enabled: boolean("HistoryEnabled"),
            max_history_retention_days: get("MaxHistoryRetentionDays", Kind::Dword)
                .and_then(|b| dword(&b)),
            allow_model_download: boolean("AllowModelDownload"),
            allowed_models: list("AllowedModels"),
            allow_local_endpoint: boolean("AllowLocalEndpoint"),
            cleanup_level: string("CleanupLevel").and_then(|s| cleanup_level(&s)),
            language: string("Language"),
            command_mode_enabled: boolean("CommandModeEnabled"),
            context_from_selection: boolean("ContextFromSelection"),
            learn_from_corrections: boolean("LearnFromCorrections"),
            context_from_field: boolean("ContextFromField"),
            audit_log: boolean("AuditLog"),
            organization: string("Organization"),
            blocked_apps: list("BlockedApps"),
            updates_enabled: boolean("UpdatesEnabled"),
        }
    }
}

#[cfg(windows)]
mod registry {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_ANY, RRF_RT_REG_DWORD,
        RRF_RT_REG_MULTI_SZ, RRF_RT_REG_SZ, RegGetValueW,
    };
    use windows::core::HSTRING;

    use super::registry_value::{self, Kind};
    use super::{Policy, PolicyError, PolicyErrorKind};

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

    /// HKLM first, then HKCU, value by value (as Group Policy does).
    fn get(name: &str, kind: Kind) -> Option<Vec<u8>> {
        let flags = match kind {
            Kind::Dword => RRF_RT_REG_DWORD.0,
            Kind::Sz => RRF_RT_REG_SZ.0,
            Kind::MultiSz => RRF_RT_REG_MULTI_SZ.0,
        };
        [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER]
            .into_iter()
            .find_map(|root| raw(root, KEY, name, flags))
    }

    /// ADMX `<list>` element: a subkey with values "1", "2", … (HKLM first).
    fn get_list(name: &str) -> Vec<Vec<u8>> {
        let sub = format!(r"{KEY}\{name}");
        for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
            let v: Vec<Vec<u8>> = (1..=64)
                .map_while(|i| raw(root, &sub, &i.to_string(), RRF_RT_REG_SZ.0))
                .collect();
            if v.iter().any(|b| registry_value::sz(b).is_some()) {
                return v;
            }
        }
        Vec::new()
    }

    /// A value of that name exists under HKLM or HKCU, with any type.
    fn present(name: &str) -> bool {
        [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER]
            .into_iter()
            .any(|root| raw(root, KEY, name, RRF_RT_ANY.0).is_some())
    }

    /// The policy, or an error naming the key when a value is set but cannot
    /// be used (fail closed, as for a malformed file).
    pub fn load() -> Result<Policy, PolicyError> {
        let problems = registry_value::problems(&get, &present);
        if !problems.is_empty() {
            return Err(PolicyError::new(
                format!(r"HKLM\{KEY} or HKCU\{KEY}"),
                PolicyErrorKind::Malformed,
                problems.join("; "),
            ));
        }
        Ok(registry_value::policy(&get, &get_list))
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
        // Malformed JSON, a value of the wrong type, the wrong top level.
        for (name, body) in [
            ("bad.json", "{\"HistoryEnabled\": false,"),
            ("type.json", "{\"HistoryEnabled\": \"no\"}"),
            ("array.json", "[]"),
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
    fn invalid_registry_values_are_found() {
        use registry_value::{Kind, problems};
        let dword = |v: u32| Some(v.to_le_bytes().to_vec());
        // All fine.
        let get = |n: &str, k: Kind| match (n, k) {
            ("HistoryEnabled", Kind::Dword) => dword(0),
            ("CleanupLevel", Kind::Sz) => Some(utf16le("light\0")),
            _ => None,
        };
        let present = |n: &str| matches!(n, "HistoryEnabled" | "CleanupLevel");
        assert!(problems(&get, &present).is_empty());
        // A DWORD written as a string, and an unknown clean-up level.
        let get = |n: &str, k: Kind| match (n, k) {
            ("CleanupLevel", Kind::Sz) => Some(utf16le("everything\0")),
            _ => None,
        };
        let present = |n: &str| matches!(n, "AuditLog" | "CleanupLevel");
        let p = problems(&get, &present);
        assert_eq!(p.len(), 2, "{p:?}");
        assert!(p[0].contains("AuditLog") && p[0].contains("wrong type"));
        assert!(p[1].contains("CleanupLevel"));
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
                ("AuditLog", Kind::Dword) => Some(vec![1, 0]), // too short: ignored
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
        assert_eq!(p.audit_log, None);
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
