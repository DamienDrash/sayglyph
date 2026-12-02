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
    "Secret Service (is a keyring such as GNOME Keyring or KWallet running?)"
};

use anyhow::{Context, Result, anyhow};

const SERVICE: &str = "Sayglyph";
const ACCOUNT: &str = "database-key";

pub fn database_key() -> Result<[u8; 32]> {
    if let Ok(k) = std::env::var("SAYGLYPH_DB_KEY") {
        return parse(&k);
    }
    let entry = keyring::Entry::new(SERVICE, ACCOUNT).map_err(|e| anyhow!("{STORE}: {e}"))?;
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
pub fn delete_database_key() -> Result<()> {
    let entry = keyring::Entry::new(SERVICE, ACCOUNT).map_err(|e| anyhow!("{STORE}: {e}"))?;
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
    fn parses_hex_keys() {
        let k = super::parse(&"ab".repeat(32)).unwrap();
        assert_eq!(k[0], 0xab);
        assert!(super::parse("zz").is_err());
        assert!(super::parse("abcd").is_err());
    }
}
