//! Linux: the focused app from the window manager on X11 (`_NET_ACTIVE_WINDOW`
//! and its `WM_CLASS`, which stands in for the bundle id), the lock state
//! from systemd-logind (`LockedHint`), the selected text from the primary
//! selection.
//!
//! Not available: the text of the focused field (learning dictionary, hints
//! from the field), which would need AT-SPI.
//!
//! Not available either: Wayland does not tell other apps which window has the
//! focus, so per-app styles fall back to "other" there. Password fields are
//! not detected on Linux (AT-SPI exposes them only for some toolkits);
//! Sayglyph therefore never types with the "type" method into a locked
//! session, and on X11 a screen locker that grabs the keyboard also receives
//! nothing, because logind reports the lock first.

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt as _, Window};

use super::AppInfo;
use crate::platform::{self, Session};

fn atom(conn: &impl Connection, name: &str) -> Option<Atom> {
    conn.intern_atom(false, name.as_bytes())
        .ok()?
        .reply()
        .ok()
        .map(|r| r.atom)
}

/// `WM_CLASS` of a window: (instance, class).
fn wm_class(conn: &impl Connection, w: Window) -> Option<(String, String)> {
    let r = conn
        .get_property(false, w, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256)
        .ok()?
        .reply()
        .ok()?;
    let mut parts = r.value.split(|b| *b == 0).filter(|p| !p.is_empty());
    let instance = String::from_utf8_lossy(parts.next()?).into_owned();
    let class = parts.next().map_or_else(
        || instance.clone(),
        |c| String::from_utf8_lossy(c).into_owned(),
    );
    Some((instance, class))
}

fn windows_property(conn: &impl Connection, root: Window, name: &str) -> Vec<Window> {
    let Some(prop) = atom(conn, name) else {
        return Vec::new();
    };
    conn.get_property(false, root, prop, AtomEnum::WINDOW, 0, 4096)
        .ok()
        .and_then(|c| c.reply().ok())
        .and_then(|r| r.value32().map(|v| v.collect()))
        .unwrap_or_default()
}

fn info(conn: &impl Connection, w: Window) -> Option<AppInfo> {
    let (_, class) = wm_class(conn, w)?;
    Some(AppInfo {
        bundle_id: Some(class.to_lowercase()),
        name: Some(class),
    })
}

fn x11() -> Option<(x11rb::rust_connection::RustConnection, Window)> {
    if platform::session() != Session::X11 {
        return None;
    }
    let (conn, screen) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots[screen].root;
    Some((conn, root))
}

pub fn frontmost_app() -> AppInfo {
    let Some((conn, root)) = x11() else {
        return AppInfo::default();
    };
    windows_property(&conn, root, "_NET_ACTIVE_WINDOW")
        .first()
        .filter(|w| **w != 0)
        .and_then(|w| info(&conn, *w))
        .unwrap_or_default()
}

/// No permission system for these on Linux.
pub fn accessibility_trusted() -> bool {
    true
}
pub fn request_accessibility() -> bool {
    true
}
pub fn input_monitoring_granted() -> bool {
    true
}
pub fn request_input_monitoring() -> bool {
    true
}

pub fn running_apps() -> Vec<AppInfo> {
    let Some((conn, root)) = x11() else {
        return Vec::new();
    };
    let mut v: Vec<AppInfo> = windows_property(&conn, root, "_NET_CLIENT_LIST")
        .into_iter()
        .filter_map(|w| info(&conn, w))
        .collect();
    v.sort_by_key(|a| a.name.clone().unwrap_or_default().to_lowercase());
    v.dedup_by(|a, b| a.bundle_id == b.bundle_id);
    v
}

/// systemd-logind's `LockedHint` of this session (GNOME, KDE, most others
/// set it). Unknown counts as unlocked: without logind there is no reliable
/// signal.
pub fn screen_locked() -> bool {
    std::process::Command::new("loginctl")
        .args(["show-session", "auto", "-p", "LockedHint", "--value"])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .is_ok_and(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "yes")
}

pub fn secure_input_active() -> bool {
    screen_locked()
}

/// The text selected in the focused app: the primary selection, which X11
/// and most Wayland desktops (wlr data-control, GNOME, KDE) keep for the
/// current selection. Read only in command mode, never stored.
pub fn selected_text() -> Option<String> {
    use arboard::{GetExtLinux, LinuxClipboardKind};
    if platform::session() == Session::None {
        return None;
    }
    let text = arboard::Clipboard::new()
        .ok()?
        .get()
        .clipboard(LinuxClipboardKind::Primary)
        .text()
        .ok()?;
    (!text.trim().is_empty()).then_some(text)
}

pub fn char_before_caret() -> Option<char> {
    None
}

pub fn insert_via_accessibility(_: &str) -> bool {
    false
}

pub fn focused_value() -> Option<String> {
    None
}

/// Not available on Linux: reading other apps' fields needs AT-SPI, which
/// only some toolkits expose and which does not mark every password field.
/// The learning dictionary and hints from the field are off here.
pub fn focused_text(_: usize) -> Option<String> {
    None
}

pub fn text_before_caret(_: usize) -> Option<String> {
    None
}
