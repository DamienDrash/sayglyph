//! Local audit log: one JSON object per line, never any dictated text.
//! Meant for SIEM collection in managed deployments (e.g. a Fluent Bit or
//! Splunk forwarder tailing the file). Rotates at 5 MB, keeps one old file.

use std::fs::OpenOptions;
use std::io::Write;

use chrono::Utc;
use serde_json::{Value, json};

const MAX_BYTES: u64 = 5 * 1024 * 1024;

pub fn log(event: &str, fields: Value) {
    if let Err(e) = write(event, fields) {
        log::warn!("audit log: {e}");
    }
}

fn write(event: &str, fields: Value) -> anyhow::Result<()> {
    // The audit log is on unless the organisation policy switches it off.
    if crate::policy::Policy::load().is_ok_and(|p| p.audit_log == Some(false)) {
        return Ok(());
    }
    crate::paths::ensure_home()?;
    let path = crate::paths::audit_file()?;
    if path.metadata().is_ok_and(|m| m.len() > MAX_BYTES) {
        std::fs::rename(&path, path.with_extension("jsonl.1"))?;
    }
    let mut line = json!({
        "ts": Utc::now().to_rfc3339(),
        "event": event,
        "version": env!("CARGO_PKG_VERSION"),
    });
    if let (Some(obj), Value::Object(extra)) = (line.as_object_mut(), fields) {
        obj.extend(extra);
    }
    let mut f = OpenOptions::new().create(true).append(true).open(&path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    writeln!(f, "{line}")?;
    Ok(())
}

/// The last `n` audit lines, newest last.
pub fn tail(n: usize) -> Vec<Value> {
    let Ok(path) = crate::paths::audit_file() else {
        return Vec::new();
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..]
        .iter()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}
