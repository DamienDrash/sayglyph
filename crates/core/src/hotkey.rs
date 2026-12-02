//! Global trigger key through a listen-only Quartz event tap.
//!
//! Needs "Input Monitoring". The tap reads modifier changes and the key codes
//! of Space and Escape only; it never looks at characters, stores keys or
//! changes events (listen-only).

use std::sync::atomic::{AtomicPtr, AtomicU8, Ordering};
use std::sync::mpsc::Sender;

use anyhow::{Result, anyhow};

use crate::settings::TriggerKey;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyEvent {
    /// Trigger pressed; `control` if Control was held (command mode).
    TriggerDown {
        control: bool,
    },
    TriggerUp,
    /// Space while the trigger is held (hands-free chord).
    SpaceWhileHeld,
    Escape,
}

static TRIGGER: AtomicU8 = AtomicU8::new(0);

pub fn set_trigger(key: TriggerKey) {
    TRIGGER.store(encode(key), Ordering::Relaxed);
}

fn encode(k: TriggerKey) -> u8 {
    match k {
        TriggerKey::Fn => 0,
        TriggerKey::RightOption => 1,
        TriggerKey::RightCommand => 2,
        TriggerKey::RightControl => 3,
    }
}

/// (virtual key code, device-specific flag bit) of a trigger.
fn trigger_codes(code: u8) -> (i64, u64) {
    match code {
        1 => (61, 0x40),        // right option, NX_DEVICERALTKEYMASK
        2 => (54, 0x10),        // right command, NX_DEVICERCMDKEYMASK
        3 => (62, 0x2000),      // right control, NX_DEVICERCTLKEYMASK
        _ => (63, 0x0080_0000), // fn, kCGEventFlagMaskSecondaryFn
    }
}

const KEY_SPACE: i64 = 49;
const KEY_ESCAPE: i64 = 53;
const FLAG_CONTROL: u64 = 0x0004_0000;

#[cfg(target_os = "macos")]
pub fn spawn_listener(tx: Sender<KeyEvent>) -> Result<()> {
    use core_foundation::base::TCFType;
    use core_foundation::runloop::{CFRunLoop, kCFRunLoopCommonModes};
    use core_graphics::event::{
        CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventType,
        CallbackResult, EventField,
    };
    use std::sync::atomic::AtomicBool;

    unsafe extern "C" {
        fn CGEventTapEnable(tap: *mut std::ffi::c_void, enable: bool);
    }
    static PORT: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());

    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
    std::thread::Builder::new()
        .name("sayglyph-keys".into())
        .spawn(move || {
            let held = AtomicBool::new(false);
            let tap = CGEventTap::new(
                CGEventTapLocation::Session,
                CGEventTapPlacement::HeadInsertEventTap,
                CGEventTapOptions::ListenOnly,
                vec![CGEventType::FlagsChanged, CGEventType::KeyDown],
                move |_proxy, etype, event| {
                    match etype {
                        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
                            let port = PORT.load(Ordering::Acquire);
                            if !port.is_null() {
                                unsafe { CGEventTapEnable(port, true) };
                            }
                        }
                        CGEventType::FlagsChanged => {
                            let code = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE);
                            let (want, bit) = trigger_codes(TRIGGER.load(Ordering::Relaxed));
                            if code == want {
                                let flags = event.get_flags().bits();
                                let down = flags & bit != 0;
                                if held.swap(down, Ordering::AcqRel) != down {
                                    let _ = tx.send(if down {
                                        KeyEvent::TriggerDown { control: flags & FLAG_CONTROL != 0 }
                                    } else {
                                        KeyEvent::TriggerUp
                                    });
                                }
                            }
                        }
                        CGEventType::KeyDown => {
                            let code = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE);
                            if code == KEY_ESCAPE {
                                let _ = tx.send(KeyEvent::Escape);
                            } else if code == KEY_SPACE && held.load(Ordering::Acquire) {
                                let _ = tx.send(KeyEvent::SpaceWhileHeld);
                            }
                        }
                        _ => {}
                    }
                    CallbackResult::Keep
                },
            );
            let tap = match tap {
                Ok(t) => t,
                Err(()) => {
                    let _ = ready_tx.send(Err(
                        "keyboard access refused: allow Sayglyph under System Settings → Privacy & Security → Input Monitoring".into(),
                    ));
                    return;
                }
            };
            PORT.store(tap.mach_port().as_concrete_TypeRef() as *mut _, Ordering::Release);
            let source = tap.mach_port().create_runloop_source(0).expect("run loop source");
            CFRunLoop::get_current().add_source(&source, unsafe { kCFRunLoopCommonModes });
            tap.enable();
            let _ = ready_tx.send(Ok(()));
            CFRunLoop::run_current();
        })?;
    ready_rx
        .recv()
        .map_err(|_| anyhow!("key listener ended"))?
        .map_err(|e| anyhow!(e))
}

#[cfg(not(target_os = "macos"))]
pub fn spawn_listener(_tx: Sender<KeyEvent>) -> Result<()> {
    Err(anyhow!("global trigger key is only implemented on macOS"))
}

/// Posts a synthetic trigger press or release (self-test and end-to-end tests).
#[cfg(target_os = "macos")]
pub fn post_trigger(key: TriggerKey, down: bool) -> Result<()> {
    use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation};
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
    let (code, bit) = trigger_codes(encode(key));
    let src = CGEventSource::new(CGEventSourceStateID::HIDSystemState)
        .map_err(|_| anyhow!("event source"))?;
    let ev = CGEvent::new_keyboard_event(src, code as u16, down).map_err(|_| anyhow!("event"))?;
    ev.set_type(core_graphics::event::CGEventType::FlagsChanged);
    let base = if key == TriggerKey::Fn {
        0
    } else {
        0x0008_0000 | 0x0010_0000 | 0x0004_0000
    };
    let flags = if down {
        let generic = match key {
            TriggerKey::Fn => 0,
            TriggerKey::RightOption => 0x0008_0000,
            TriggerKey::RightCommand => 0x0010_0000,
            TriggerKey::RightControl => 0x0004_0000,
        };
        bit | generic | 0x100
    } else {
        0x100 & !base
    };
    ev.set_flags(CGEventFlags::from_bits_retain(flags));
    ev.post(CGEventTapLocation::HID);
    Ok(())
}
