//! Privacy permissions: state and how to ask for them.
//!
//! macOS: microphone, Input Monitoring and Accessibility, as before.
//! Windows: only the microphone ("Let desktop apps access your microphone");
//! the keyboard hook and UI Automation need no permission.
//! Linux: nothing on X11. On Wayland the desktop asks for the global
//! shortcut (GlobalShortcuts portal) and, unless `wtype` is installed, for
//! keyboard input (RemoteDesktop portal) to send Ctrl+V.

use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Granted,
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    Denied,
    #[cfg_attr(windows, allow(dead_code))]
    Undetermined,
}

/// Only the permissions the platform has are serialised; the UI lists
/// exactly those.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Permissions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub microphone: Option<State>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accessibility: Option<State>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_monitoring: Option<State>,
    /// Wayland: the desktop bound the dictation shortcuts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub global_shortcut: Option<State>,
    /// Wayland: Sayglyph may send Ctrl+V (wtype, or the portal allowed it).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_emulation: Option<State>,
}

#[cfg_attr(target_os = "linux", allow(dead_code))]
fn granted(b: bool) -> State {
    if b { State::Granted } else { State::Denied }
}

#[cfg(target_os = "macos")]
pub fn current() -> Permissions {
    Permissions {
        microphone: Some(microphone()),
        accessibility: Some(granted(sayglyph_core::context::accessibility_trusted())),
        input_monitoring: Some(granted(sayglyph_core::context::input_monitoring_granted())),
        ..Default::default()
    }
}

#[cfg(windows)]
pub fn current() -> Permissions {
    Permissions {
        microphone: Some(match sayglyph_core::context::microphone_consent() {
            Some(allowed) => granted(allowed),
            None => State::Granted,
        }),
        ..Default::default()
    }
}

#[cfg(target_os = "linux")]
pub fn current() -> Permissions {
    use sayglyph_core::platform::{Session, session};
    if session() != Session::Wayland {
        return Permissions::default();
    }
    let undetermined = |b: bool| {
        if b {
            State::Granted
        } else {
            State::Undetermined
        }
    };
    Permissions {
        global_shortcut: sayglyph_core::hotkey::portal_state().map(undetermined),
        input_emulation: Some(undetermined(sayglyph_core::insert::wayland_input_granted())),
        ..Default::default()
    }
}

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
pub fn current() -> Permissions {
    Permissions::default()
}

#[cfg(target_os = "macos")]
fn microphone() -> State {
    use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
    let Some(media) = (unsafe { AVMediaTypeAudio }) else {
        return State::Undetermined;
    };
    let status = unsafe { AVCaptureDevice::authorizationStatusForMediaType(media) };
    match status {
        AVAuthorizationStatus::Authorized => State::Granted,
        AVAuthorizationStatus::NotDetermined => State::Undetermined,
        _ => State::Denied,
    }
}

#[cfg(target_os = "macos")]
fn pane(kind: &str) -> &'static str {
    match kind {
        "microphone" => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone"
        }
        "accessibility" => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        }
        _ => "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent",
    }
}

/// Asks macOS for the permission; when it was already refused (macOS asks
/// only once) the matching System Settings pane is opened instead.
#[cfg(target_os = "macos")]
pub fn request(kind: &str) -> anyhow::Result<()> {
    let state = current();
    let open_pane = match kind {
        "microphone" => {
            if state.microphone == Some(State::Undetermined) {
                // Opening the microphone once makes macOS show its prompt.
                let mut r = sayglyph_core::audio::Recorder::default();
                if r.start(None).is_ok() {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    r.cancel();
                }
                false
            } else {
                state.microphone != Some(State::Granted)
            }
        }
        "accessibility" => !sayglyph_core::context::request_accessibility(),
        "input_monitoring" => !sayglyph_core::context::request_input_monitoring(),
        other => anyhow::bail!("unknown permission {other}"),
    };
    if open_pane {
        std::process::Command::new("/usr/bin/open")
            .arg(pane(kind))
            .status()?;
    }
    Ok(())
}

/// Windows: desktop apps get no prompt; the privacy page has the switch.
#[cfg(windows)]
pub fn request(kind: &str) -> anyhow::Result<()> {
    match kind {
        "microphone" => {
            tauri_plugin_opener::open_url("ms-settings:privacy-microphone", None::<&str>)?;
            Ok(())
        }
        other => anyhow::bail!("unknown permission {other}"),
    }
}

/// Linux (Wayland): the desktop shows its own dialog; the call waits for the
/// user, so it runs off the main thread.
#[cfg(target_os = "linux")]
pub fn request(kind: &str) -> anyhow::Result<()> {
    let job: fn() -> anyhow::Result<()> = match kind {
        "global_shortcut" => sayglyph_core::hotkey::configure_portal_shortcuts,
        "input_emulation" => sayglyph_core::insert::request_wayland_input,
        other => anyhow::bail!("unknown permission {other}"),
    };
    std::thread::spawn(move || {
        if let Err(e) = job() {
            log::warn!("permission request: {e:#}");
        }
    });
    Ok(())
}

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
pub fn request(kind: &str) -> anyhow::Result<()> {
    anyhow::bail!("unknown permission {kind}")
}
