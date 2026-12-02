//! Rules for the automatic update check. The download, the signature check
//! and the installation are done by the Tauri updater plugin in the desktop
//! app; this module decides *whether* and *when* the app may ask, and keeps
//! the time of the last check.
//!
//! - The manifest comes from one fixed HTTPS address on GitHub; the request
//!   carries no identifier (no install id, no settings, no usage), only what
//!   every HTTPS request carries (IP address, a user agent with the version).
//! - Every artifact is signed with minisign; the public key is compiled into
//!   the app. The signature also covers the version it was signed for, so a
//!   tampered manifest cannot pass off an older release as a newer one.
//! - Only a version strictly newer than the running one is offered
//!   ([`is_newer`]); downgrades are refused.
//! - An organisation can switch the updater off (`UpdatesEnabled = false`),
//!   automatic checks are at most once a day ([`CHECK_INTERVAL_HOURS`]) and can
//!   be switched off by the user.

use std::path::PathBuf;

use anyhow::Result;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::paths;

/// The update manifest (`latest.json`) of the newest published release.
pub const ENDPOINT: &str =
    "https://github.com/DamienDrash/sayglyph/releases/latest/download/latest.json";

/// Stood in `tauri.conf.json` (`plugins.updater.pubkey`) until the release
/// key existed; the guards stay. With it, the app never checks for updates,
/// and every release build refuses to build (`app/src-tauri/build.rs`, `release.yml`,
/// `scripts/release-macos.sh`).
pub const PUBKEY_PLACEHOLDER: &str = "SAYGLYPH_UPDATER_PUBKEY_PLACEHOLDER";

/// Automatic checks run at most this often.
pub const CHECK_INTERVAL_HOURS: i64 = 24;

/// Why the updater cannot be used at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Blocked {
    /// The organisation switched updates off (`UpdatesEnabled = false`).
    Policy,
    /// A development build without the release public key.
    NotConfigured,
}

/// Whether this build carries a real public key.
pub fn configured(pubkey: &str) -> bool {
    let k = pubkey.trim();
    !k.is_empty() && !k.contains(PUBKEY_PLACEHOLDER)
}

/// Whether the updater may be used at all (automatic or on demand).
pub fn blocked(policy_allows: bool, pubkey: &str) -> Option<Blocked> {
    if !policy_allows {
        Some(Blocked::Policy)
    } else if !configured(pubkey) {
        Some(Blocked::NotConfigured)
    } else {
        None
    }
}

/// Whether an automatic check is due now: the updater is usable, automatic
/// checks are on (`auto`, the effective setting after the policy), and the
/// last check is at least [`CHECK_INTERVAL_HOURS`] ago. A last check in the
/// future (the clock was set back) counts as due, so a wrong clock cannot
/// stop checks for a long time.
pub fn should_check_now(
    blocked: Option<Blocked>,
    auto: bool,
    last: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> bool {
    if blocked.is_some() || !auto {
        return false;
    }
    match last {
        None => true,
        Some(t) if t > now => true,
        Some(t) => now - t >= Duration::hours(CHECK_INTERVAL_HOURS),
    }
}

/// [`should_check_now`] with the stored last check and the current time.
pub fn due(blocked: Option<Blocked>, auto: bool) -> bool {
    should_check_now(blocked, auto, State::load().last_check, Utc::now())
}

/// Whether `candidate` is strictly newer than `current` (semantic versions,
/// a leading `v` allowed). Anything that does not parse is not newer: an
/// update is offered only when it is certainly an upgrade.
pub fn is_newer(current: &str, candidate: &str) -> bool {
    let parse = |s: &str| semver::Version::parse(s.trim().trim_start_matches('v')).ok();
    match (parse(current), parse(candidate)) {
        (Some(cur), Some(new)) => new > cur,
        _ => false,
    }
}

/// What is remembered between runs: only the time of the last automatic
/// check, in `update.json` next to the settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub last_check: Option<DateTime<Utc>>,
}

fn state_file() -> Result<PathBuf> {
    Ok(paths::home()?.join("update.json"))
}

impl State {
    /// A missing or unreadable file is an empty state (the next check is due).
    pub fn load() -> Self {
        state_file()
            .ok()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    /// Remembers that a check starts now.
    pub fn record_now() -> Result<()> {
        Self {
            last_check: Some(Utc::now()),
        }
        .save()
    }

    /// Atomic write (temp file + rename), owner-only permissions.
    pub fn save(&self) -> Result<()> {
        paths::ensure_home()?;
        let path = state_file()?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
        }
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(h: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + h * 3600, 0).unwrap()
    }

    #[test]
    fn endpoint_is_https_on_github() {
        assert!(ENDPOINT.starts_with("https://github.com/"));
        assert!(ENDPOINT.ends_with("/latest.json"));
    }

    #[test]
    fn placeholder_key_is_not_configured() {
        assert!(!configured(PUBKEY_PLACEHOLDER));
        assert!(!configured(""));
        assert!(!configured("  "));
        assert!(configured(
            "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk="
        ));
        assert_eq!(
            blocked(true, PUBKEY_PLACEHOLDER),
            Some(Blocked::NotConfigured)
        );
        assert_eq!(blocked(false, "key"), Some(Blocked::Policy));
        assert_eq!(blocked(false, PUBKEY_PLACEHOLDER), Some(Blocked::Policy));
        assert_eq!(blocked(true, "key"), None);
    }

    #[test]
    fn checks_at_most_once_a_day() {
        let now = at(100);
        // Never checked: due.
        assert!(should_check_now(None, true, None, now));
        // Within the last day: not due.
        assert!(!should_check_now(None, true, Some(at(99)), now));
        assert!(!should_check_now(None, true, Some(at(77)), now));
        // A day or more ago: due.
        assert!(should_check_now(None, true, Some(at(76)), now));
        assert!(should_check_now(None, true, Some(at(1)), now));
        // Clock set back: due rather than silent for days.
        assert!(should_check_now(None, true, Some(at(500)), now));
    }

    #[test]
    fn no_automatic_check_when_off_or_blocked() {
        let now = at(100);
        assert!(!should_check_now(None, false, None, now));
        assert!(!should_check_now(Some(Blocked::Policy), true, None, now));
        assert!(!should_check_now(
            Some(Blocked::NotConfigured),
            true,
            None,
            now
        ));
    }

    #[test]
    fn only_newer_versions_are_upgrades() {
        assert!(is_newer("0.2.1", "0.3.0"));
        assert!(is_newer("0.9.9", "1.0.0"));
        assert!(is_newer("1.0.0-rc.1", "1.0.0"));
        assert!(is_newer("1.0.0", "v1.0.1"));
        // Same or older: never offered.
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(!is_newer("1.0.0", "0.9.9"));
        assert!(!is_newer("1.0.0", "1.0.0-rc.1"));
        // Garbage is never an upgrade.
        assert!(!is_newer("1.0.0", "latest"));
        assert!(!is_newer("1.0.0", ""));
        assert!(!is_newer("dev", "1.0.0"));
    }

    #[test]
    fn state_round_trips() {
        let s = State {
            last_check: Some(at(3)),
        };
        let back: State = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        assert_eq!(
            serde_json::from_str::<State>("{}").unwrap(),
            State::default()
        );
    }
}
