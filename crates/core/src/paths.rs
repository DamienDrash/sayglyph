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

/// Creates the base folder with owner-only permissions. Also sets the
/// process umask to 077, so every file Sayglyph creates afterwards (the
/// database with its WAL and SHM files, settings, audit log, exports) is
/// readable by the owner only.
pub fn ensure_home() -> Result<PathBuf> {
    #[cfg(unix)]
    unsafe {
        libc::umask(0o077);
    }
    let h = home()?;
    std::fs::create_dir_all(&h)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&h, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(h)
}

/// Copies `from` to a new file `to` that only the owner can read (0600 on
/// Unix; on Windows the file inherits the ACL of Sayglyph's own folder).
/// Fails if `to` exists, so a backup is never overwritten.
pub fn copy_private(from: &std::path::Path, to: &std::path::Path) -> Result<()> {
    let mut src = std::fs::File::open(from)?;
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut dst = opts.open(to)?;
    std::io::copy(&mut src, &mut dst)?;
    dst.sync_all()?;
    Ok(())
}
