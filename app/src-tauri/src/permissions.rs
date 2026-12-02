//! macOS privacy permissions: state and how to ask for them.

use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Granted,
    Denied,
    Undetermined,
}

#[derive(Debug, Clone, Serialize)]
pub struct Permissions {
    pub microphone: State,
    pub accessibility: State,
    pub input_monitoring: State,
}

pub fn current() -> Permissions {
    Permissions {
        microphone: microphone(),
        accessibility: if sayglyph_core::context::accessibility_trusted() {
            State::Granted
        } else {
            State::Denied
        },
        input_monitoring: if sayglyph_core::context::input_monitoring_granted() {
            State::Granted
        } else {
            State::Denied
        },
    }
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

#[cfg(not(target_os = "macos"))]
fn microphone() -> State {
    State::Undetermined
}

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
pub fn request(kind: &str) -> anyhow::Result<()> {
    let state = current();
    let open_pane = match kind {
        "microphone" => {
            if state.microphone == State::Undetermined {
                // Opening the microphone once makes macOS show its prompt.
                let mut r = sayglyph_core::audio::Recorder::default();
                if r.start(None).is_ok() {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    r.cancel();
                }
                false
            } else {
                state.microphone != State::Granted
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
