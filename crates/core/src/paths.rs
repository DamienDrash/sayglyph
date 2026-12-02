//! Where Sayglyph keeps its files. `SAYGLYPH_HOME` overrides the base folder
//! (tests, portable installs); otherwise the platform data folder is used.

use std::path::PathBuf;

use anyhow::{Result, anyhow};

pub const BUNDLE_ID: &str = "dev.sayglyph.app";

pub fn home() -> Result<PathBuf> {
    if let Some(p) = std::env::var_os("SAYGLYPH_HOME").filter(|p| !p.is_empty()) {
        return Ok(PathBuf::from(p));
    }
    directories::ProjectDirs::from("dev", "Sayglyph", "Sayglyph")
        .map(|d| d.data_dir().to_path_buf())
        .ok_or_else(|| anyhow!("no home directory"))
}

pub fn models_dir() -> Result<PathBuf> {
    Ok(home()?.join("models"))
}

pub fn settings_file() -> Result<PathBuf> {
    Ok(home()?.join("settings.json"))
}

pub fn database_file() -> Result<PathBuf> {
    Ok(home()?.join("sayglyph.db"))
}

pub fn audit_file() -> Result<PathBuf> {
    Ok(home()?.join("audit.jsonl"))
}

/// Creates the base folder with owner-only permissions.
pub fn ensure_home() -> Result<PathBuf> {
    let h = home()?;
    std::fs::create_dir_all(&h)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&h, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(h)
}
