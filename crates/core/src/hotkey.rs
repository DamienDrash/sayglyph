//! Push-to-talk on the Fn (🌐) key via a listen-only Quartz event tap.
//!
//! Needs the "Input Monitoring" permission. The tap only observes modifier
//! changes; it never sees or stores typed characters.

use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use std::sync::mpsc::Sender;

use anyhow::{Result, anyhow};
use core_foundation::base::TCFType;
use core_foundation::runloop::{CFRunLoop, kCFRunLoopCommonModes};
use core_graphics::event::{
    CGEventField, CGEventFlags, CGEventTap, CGEventTapLocation, CGEventTapOptions,
    CGEventTapPlacement, CGEventType, CallbackResult, EventField,
};

/// Virtual key code of the Fn / Globe key (kVK_Function).
const FN_KEYCODE: i64 = 63;
const KEYCODE_FIELD: CGEventField = EventField::KEYBOARD_EVENT_KEYCODE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyEvent {
    Pressed,
    Released,
}

unsafe extern "C" {
    fn CGEventTapEnable(tap: *mut std::ffi::c_void, enable: bool);
}

/// Spawns a thread with its own run loop that reports Fn press/release.
/// Returns an error if the tap cannot be created (permission missing).
pub fn spawn_fn_listener(tx: Sender<HotkeyEvent>) -> Result<()> {
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
    std::thread::Builder::new()
        .name("sayglyph-hotkey".into())
        .spawn(move || {
            static PORT: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());
            let down = AtomicBool::new(false);
            let tap = CGEventTap::new(
                CGEventTapLocation::Session,
                CGEventTapPlacement::HeadInsertEventTap,
                CGEventTapOptions::ListenOnly,
                vec![CGEventType::FlagsChanged],
                move |_proxy, etype, event| {
                    match etype {
                        // macOS disables slow taps; switch it back on.
                        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
                            let port = PORT.load(Ordering::Acquire);
                            if !port.is_null() {
                                unsafe { CGEventTapEnable(port, true) };
                            }
                        }
                        CGEventType::FlagsChanged
                            if event.get_integer_value_field(KEYCODE_FIELD) == FN_KEYCODE =>
                        {
                            let pressed = event
                                .get_flags()
                                .contains(CGEventFlags::CGEventFlagSecondaryFn);
                            if down.swap(pressed, Ordering::AcqRel) != pressed {
                                let _ = tx.send(if pressed {
                                    HotkeyEvent::Pressed
                                } else {
                                    HotkeyEvent::Released
                                });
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
                        "event tap refused: allow Sayglyph under System Settings → Privacy & Security → Input Monitoring".into(),
                    ));
                    return;
                }
            };
            PORT.store(
                tap.mach_port().as_concrete_TypeRef() as *mut _,
                Ordering::Release,
            );
            let source = tap
                .mach_port()
                .create_runloop_source(0)
                .expect("run loop source");
            CFRunLoop::get_current().add_source(&source, unsafe { kCFRunLoopCommonModes });
            tap.enable();
            let _ = ready_tx.send(Ok(()));
            CFRunLoop::run_current();
        })?;
    ready_rx
        .recv()
        .map_err(|_| anyhow!("hotkey thread ended"))?
        .map_err(|e| anyhow!(e))
}
