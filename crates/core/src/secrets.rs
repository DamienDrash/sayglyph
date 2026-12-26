//! The database key lives in the system credential store, never in a file:
//! the macOS Keychain, the Windows Credential Manager (DPAPI-protected, per
//! user) or the Secret Service on Linux (GNOME Keyring, KWallet, KeePassXC),
//! all through the `keyring` crate. Headless use and tests can set
//! `SAYGLYPH_DB_KEY` (64 hex characters).

/// What the store is called in messages.
const STORE: &str = if cfg!(target_os = "macos") {
    "keychain"
} else if cfg!(windows) {
    "Credential Manager"
} else {
    "Secret Service"
};

use anyhow::{Context, Result, anyhow};

const SERVICE: &str = "Sayglyph";
const ACCOUNT: &str = "database-key";

/// The key from `SAYGLYPH_DB_KEY`, if set. Then the credential store is not
/// used at all: the key is neither read from it nor stored in it.
fn key_from_env() -> Option<String> {
    std::env::var("SAYGLYPH_DB_KEY").ok()
}

/// Whether the database key lives in the credential store (and only then
/// may [`delete_database_key`] remove the entry there).
fn uses_credential_store(env_key: Option<&str>) -> bool {
    env_key.is_none()
}

/// The entry of the database key. Without a credential store the reason is
/// said in words a user can act on; the store's own error follows it.
fn entry() -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, ACCOUNT).map_err(|e| match e {
        keyring::Error::NoDefaultStore => {
            let cause = keyring::Entry::store_status().as_ref().err();
            anyhow!(no_store(
                cfg!(target_os = "linux"),
                cause.map(ToString::to_string).as_deref()
            ))
        }
        e => anyhow!("{STORE}: {e}"),
    })
}

/// Why there is no place for the database key.
fn no_store(linux: bool, cause: Option<&str>) -> String {
    let mut text = if linux {
        "no Secret Service is running, so the database key has no safe place. Start GNOME \
         Keyring, KWallet or KeePassXC (with its Secret Service switched on), then restart \
         Sayglyph"
            .to_string()
    } else {
        format!("the {STORE} cannot be used")
    };
    if let Some(c) = cause {
        text.push_str(&format!(" ({c})"));
    }
    text
}

pub fn database_key() -> Result<[u8; 32]> {
    if let Some(k) = key_from_env() {
        return parse(&k);
    }
    let entry = entry()?;
    match entry.get_password() {
        Ok(k) => parse(&k),
        Err(keyring::Error::NoEntry) => {
            let mut key = [0u8; 32];
            getrandom::fill(&mut key).map_err(|e| anyhow!("random: {e}"))?;
            entry
                .set_password(&hex::encode(key))
                .map_err(|e| anyhow!("store key in {STORE}: {e}"))?;
            Ok(key)
        }
        Err(e) => Err(anyhow!("read key from {STORE}: {e}")),
    }
}

/// Deletes the key; the database becomes unreadable (crypto-shredding).
///
/// With `SAYGLYPH_DB_KEY` set the key never came from the credential store,
/// so nothing is deleted there: the entry belongs to the installation that
/// uses it, and a headless run or a test in a throwaway `SAYGLYPH_HOME` must
/// not shred the person's own database.
pub fn delete_database_key() -> Result<()> {
    if !uses_credential_store(key_from_env().as_deref()) {
        return Ok(());
    }
    let entry = entry()?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(anyhow!("delete key: {e}")),
    }
}

fn parse(s: &str) -> Result<[u8; 32]> {
    let v = hex::decode(s.trim()).context("database key must be hex")?;
    v.try_into()
        .map_err(|_| anyhow!("database key must be 32 bytes"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_key_from_the_environment_leaves_the_credential_store_alone() {
        assert!(super::uses_credential_store(None));
        assert!(!super::uses_credential_store(Some(&"ab".repeat(32))));
        // Even an unusable value: database_key() fails on it, and reset must
        // still not delete the entry of another installation.
        assert!(!super::uses_credential_store(Some("")));
    }

    /// Seen in the AppImage catalogue's test, which has no keyring: the
    /// message was "No default store has been set".
    #[test]
    fn a_missing_secret_service_is_named_with_what_to_do() {
        let m = super::no_store(true, Some("no D-Bus session"));
        assert!(m.contains("no Secret Service is running"), "{m}");
        assert!(m.contains("GNOME Keyring, KWallet or KeePassXC"), "{m}");
        assert!(m.contains("restart Sayglyph"), "{m}");
        assert!(m.ends_with("(no D-Bus session)"), "{m}");
        assert!(!super::no_store(false, None).contains("Secret Service is running"));
    }

    #[test]
    fn parses_hex_keys() {
        let k = super::parse(&"ab".repeat(32)).unwrap();
        assert_eq!(k[0], 0xab);
        assert!(super::parse("zz").is_err());
        assert!(super::parse("abcd").is_err());
    }
}
