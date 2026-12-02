//! Which desktop Sayglyph runs on, for the few rules and labels that differ
//! (shortcut names and reserved shortcuts, permissions, paste key).

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Os {
    Macos,
    Windows,
    Linux,
}

/// The platform this binary was built for.
pub const CURRENT: Os = if cfg!(target_os = "macos") {
    Os::Macos
} else if cfg!(windows) {
    Os::Windows
} else {
    Os::Linux
};

impl Os {
    pub fn name(self) -> &'static str {
        match self {
            Os::Macos => "macOS",
            Os::Windows => "Windows",
            Os::Linux => "Linux",
        }
    }

    /// Windows and Linux: no fn key, Ctrl instead of ⌘ for app shortcuts.
    pub fn is_pc(self) -> bool {
        self != Os::Macos
    }
}

/// The Linux display server of this session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Session {
    /// macOS or Windows.
    Native,
    X11,
    Wayland,
    /// Linux without a graphical session (SSH, CI).
    None,
}

pub fn session() -> Session {
    if CURRENT != Os::Linux {
        return Session::Native;
    }
    session_from(
        std::env::var("XDG_SESSION_TYPE").ok().as_deref(),
        std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()),
        std::env::var_os("DISPLAY").is_some_and(|v| !v.is_empty()),
    )
}

/// Pure decision of [`session`]: a Wayland socket wins over XWayland's
/// `DISPLAY`, because XWayland only sees keys typed into X11 windows.
pub fn session_from(session_type: Option<&str>, wayland: bool, x11: bool) -> Session {
    match session_type {
        Some("wayland") => return Session::Wayland,
        Some("x11") if x11 => return Session::X11,
        _ => {}
    }
    if wayland {
        Session::Wayland
    } else if x11 {
        Session::X11
    } else {
        Session::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wayland_wins_over_xwayland() {
        assert_eq!(session_from(Some("wayland"), true, true), Session::Wayland);
        assert_eq!(session_from(None, true, true), Session::Wayland);
        assert_eq!(session_from(Some("x11"), false, true), Session::X11);
        assert_eq!(session_from(Some("tty"), false, false), Session::None);
        assert_eq!(session_from(Some("x11"), false, false), Session::None);
        assert_eq!(session_from(None, false, true), Session::X11);
    }

    #[test]
    fn names_and_keyboard_kind() {
        assert_eq!(
            [Os::Macos, Os::Windows, Os::Linux].map(Os::name),
            ["macOS", "Windows", "Linux"]
        );
        assert!(!Os::Macos.is_pc());
        assert!(Os::Windows.is_pc() && Os::Linux.is_pc());
        // macOS and Windows have one native session; Linux reports what it finds.
        let s = session();
        assert_eq!(s == Session::Native, CURRENT != Os::Linux);
    }
}
