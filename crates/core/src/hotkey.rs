//! Global dictation shortcut.
//!
//! macOS: a Quartz event tap (below). Windows: a low-level keyboard hook
//! (`hotkey_win.rs`). Linux: XInput2 raw key events on X11, the
//! GlobalShortcuts portal on Wayland, evdev only when the user opts in
//! (`hotkey_linux.rs`). All of them translate native key codes to the Mac
//! codes the [`Tracker`] works with (see `keymap`).
//!
//! On macOS the tap needs "Input Monitoring". With "Accessibility" as well the tap is active
//! and swallows the shortcut's own key (so ⌥Space does not also type a space,
//! and fn+Space does not type one into the app); without it the tap is
//! listen-only. The tap evaluates modifier changes, the shortcut's key, Space
//! and Escape; it never looks at characters and never stores keys.
//!
//! The decisions are made by `Tracker`, a pure state machine, so they can be
//! tested without a keyboard.

use std::sync::Mutex;
#[cfg(target_os = "macos")]
use std::sync::atomic::AtomicPtr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;

use anyhow::{Result, anyhow};

use crate::shortcut::{KEY_ESCAPE, KEY_SPACE, Modifier, Shortcut};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyEvent {
    /// Shortcut pressed; `command` if the command-mode modifier was held,
    /// `second` if it was the shortcut of the second language.
    TriggerDown {
        command: bool,
        second: bool,
    },
    TriggerUp,
    /// Space while a modifier-only shortcut is held (hands-free chord).
    SpaceWhileHeld,
    Escape,
    /// Another key was pressed while a modifier-only shortcut was held: the
    /// user is using a system shortcut such as fn+↑, not dictating.
    Interrupted,
}

/// What the tap does with an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Swallow,
}

/// Decides which key events start and stop dictation.
#[derive(Debug, Default)]
pub struct Tracker {
    shortcut: Shortcut,
    /// The shortcut of the second language, if one is set.
    second: Option<Shortcut>,
    held: bool,
    /// The held shortcut is the second one (only meaningful while `held`).
    held_second: bool,
    recording: Option<Recording>,
}

#[derive(Debug)]
struct Recording {
    max: Vec<Modifier>,
    done: Sender<Option<Shortcut>>,
}

/// Held modifiers match the shortcut `s`, apart from the command-mode
/// modifier; returns whether command mode was requested.
fn matches(s: &Shortcut, pressed: &[Modifier]) -> Option<bool> {
    let want = &s.modifiers;
    if !want.iter().all(|m| pressed.contains(m)) {
        return None;
    }
    let cmd = s.command_modifier();
    let mut command = false;
    for m in pressed.iter().filter(|m| !want.contains(m)) {
        if m.kind() == cmd {
            command = true;
        } else {
            return None;
        }
    }
    Some(command)
}

impl Tracker {
    pub fn new(shortcut: Shortcut) -> Self {
        Self {
            shortcut,
            ..Self::default()
        }
    }

    pub fn set_shortcuts(&mut self, first: Shortcut, second: Option<Shortcut>) {
        self.shortcut = first;
        self.second = second;
        self.held = false;
        self.held_second = false;
    }

    /// The shortcut that is held (the first one if none is).
    fn active(&self) -> &Shortcut {
        match &self.second {
            Some(s) if self.held_second => s,
            _ => &self.shortcut,
        }
    }

    /// Starts holding the shortcut that `pressed` and `key` complete, if any.
    fn press(&mut self, pressed: &[Modifier], key: Option<u16>) -> Option<KeyEvent> {
        let (second, command) = [(false, Some(&self.shortcut)), (true, self.second.as_ref())]
            .into_iter()
            .filter_map(|(second, s)| Some((second, s.filter(|s| s.key == key)?)))
            .find_map(|(second, s)| Some((second, matches(s, pressed)?)))?;
        self.held = true;
        self.held_second = second;
        Some(KeyEvent::TriggerDown { command, second })
    }

    /// The next combination pressed is sent to `done` instead of acting as a
    /// trigger (`None` if Esc was pressed alone).
    pub fn record(&mut self, done: Sender<Option<Shortcut>>) {
        self.held = false;
        self.recording = Some(Recording {
            max: Vec::new(),
            done,
        });
    }

    pub fn cancel_recording(&mut self) {
        self.recording = None;
    }

    pub fn flags_changed(&mut self, flags: u64) -> (Option<KeyEvent>, Verdict) {
        let pressed = Modifier::pressed(flags);
        if let Some(rec) = &mut self.recording {
            for m in &pressed {
                if !rec.max.contains(m) {
                    rec.max.push(*m);
                }
            }
            if pressed.is_empty() && !rec.max.is_empty() {
                let rec = self.recording.take().unwrap();
                let _ = rec.done.send(Some(Shortcut::modifiers(rec.max)));
            }
            return (None, Verdict::Pass);
        }
        if !self.held {
            return (self.press(&pressed, None), Verdict::Pass);
        }
        let s = self.active();
        if s.key.is_none() && !s.modifiers.iter().all(|m| pressed.contains(m)) {
            self.held = false;
            return (Some(KeyEvent::TriggerUp), Verdict::Pass);
        }
        (None, Verdict::Pass)
    }

    pub fn key_down(&mut self, code: u16, flags: u64, repeat: bool) -> (Option<KeyEvent>, Verdict) {
        let pressed = Modifier::pressed(flags);
        if self.recording.is_some() {
            let rec = self.recording.take().unwrap();
            let result = (code != KEY_ESCAPE || !pressed.is_empty())
                .then(|| Shortcut::new(pressed, Some(code)));
            let _ = rec.done.send(result);
            return (None, Verdict::Swallow);
        }
        if self.held && self.active().key == Some(code) {
            return (None, Verdict::Swallow); // auto-repeat
        }
        if !self.held
            && !repeat
            && let Some(ev) = self.press(&pressed, Some(code))
        {
            return (Some(ev), Verdict::Swallow);
        }
        if code == KEY_ESCAPE {
            return (Some(KeyEvent::Escape), Verdict::Pass);
        }
        if self.held && self.active().key.is_none() {
            if code == KEY_SPACE {
                return (Some(KeyEvent::SpaceWhileHeld), Verdict::Swallow);
            }
            return (Some(KeyEvent::Interrupted), Verdict::Pass);
        }
        (None, Verdict::Pass)
    }

    pub fn key_up(&mut self, code: u16) -> (Option<KeyEvent>, Verdict) {
        if self.held && self.active().key == Some(code) {
            self.held = false;
            return (Some(KeyEvent::TriggerUp), Verdict::Swallow);
        }
        if code == KEY_SPACE && self.held && self.active().key.is_none() {
            return (None, Verdict::Swallow);
        }
        (None, Verdict::Pass)
    }
}

impl Tracker {
    /// The listener may have missed events (macOS turned the tap off after
    /// a timeout or during secure input, the system slept, the listener was
    /// restarted): ends a held shortcut whose keys are no longer down, so a
    /// lost release cannot leave a push-to-talk recording running or make
    /// the next press look like auto-repeat. `flags` are the current
    /// modifier flags, `key_down` tells whether a key code is down now.
    pub fn resync(&mut self, flags: u64, key_down: impl Fn(u16) -> bool) -> Option<KeyEvent> {
        if !self.held {
            return None;
        }
        let s = self.active();
        let still = match s.key {
            Some(k) => key_down(k),
            None => s
                .modifiers
                .iter()
                .all(|m| key_down(m.keycode()) || flags & m.kind().flag() != 0),
        };
        if still {
            return None;
        }
        self.held = false;
        Some(KeyEvent::TriggerUp)
    }
}

/// What the key listener supervisor does next (see
/// [`crate::engine::Handle::keep_key_listener_running`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Supervise {
    /// The listener runs: nothing to do.
    Wait,
    /// Not running yet (no permission so far): try to start it.
    Start,
    /// It ran and stopped (portal session closed, X connection lost, tap
    /// gone): release a shortcut that may still count as held, then start
    /// it again.
    Restart,
}

/// Decides from whether the listener ran at the last check and runs now.
pub fn supervise(was_running: bool, running: bool) -> Supervise {
    match (was_running, running) {
        (_, true) => Supervise::Wait,
        (false, false) => Supervise::Start,
        (true, false) => Supervise::Restart,
    }
}

/// Forgets a held shortcut after the listener stopped; returns the release
/// the engine missed, if any.
pub fn release_held() -> Option<KeyEvent> {
    with_tracker(|t| std::mem::take(&mut t.held).then_some(KeyEvent::TriggerUp))
}

/// What the macOS listener does with its event tap at a periodic check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) enum TapCheck {
    Keep,
    /// The system turned the tap off without telling the callback (seen
    /// after sleep and with secure input): turn it on again.
    Enable,
    /// The tap is gone (its port is invalid) or Accessibility was granted
    /// to a listen-only tap: build a new one.
    Rebuild,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn tap_check(valid: bool, enabled: bool, active: bool, trusted: bool) -> TapCheck {
    if !valid || (!active && trusted) {
        TapCheck::Rebuild
    } else if !enabled {
        TapCheck::Enable
    } else {
        TapCheck::Keep
    }
}

/// Windows: how often the low-level keyboard hook's thread wakes up to
/// check whether the hook should be installed again.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) const REHOOK_TICK: std::time::Duration = std::time::Duration::from_secs(15);
/// Windows removes a low-level hook without notice when it does not answer
/// in time (a busy or paging system): it is installed afresh this often.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) const REHOOK_EVERY: std::time::Duration = std::time::Duration::from_secs(300);

/// Windows: whether to install the keyboard hook again, given the wall-clock
/// time since the last tick (much longer than [`REHOOK_TICK`] means the
/// computer slept or hibernated) and since the hook was installed. Never
/// while the shortcut is held: the swap could lose its release.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn rehook_due(
    since_tick: std::time::Duration,
    since_install: std::time::Duration,
    held: bool,
) -> bool {
    !held && (since_tick >= REHOOK_TICK * 3 || since_install >= REHOOK_EVERY)
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn shortcut_held() -> bool {
    with_tracker(|t| t.held)
}

/// Native key events of Windows and Linux, already translated to Mac key
/// codes (`keymap`): keeps the held modifiers and pressed keys and turns
/// them into the flags and auto-repeat information the [`Tracker`] expects.
#[derive(Debug, Default)]
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) struct Translator {
    held: Vec<Modifier>,
    down: Vec<u16>,
}

#[cfg_attr(target_os = "macos", allow(dead_code))]
impl Translator {
    fn flags(&self) -> u64 {
        self.held
            .iter()
            .fold(0, |a, m| a | m.device_bit() | m.kind().flag())
    }

    /// One key press or release; returns what the tracker decided.
    pub(crate) fn key(
        &mut self,
        t: &mut Tracker,
        code: u16,
        down: bool,
    ) -> (Option<KeyEvent>, Verdict) {
        if let Some(m) = Modifier::from_keycode(code) {
            let was = self.held.contains(&m);
            if down && !was {
                self.held.push(m);
            } else if !down && was {
                self.held.retain(|h| *h != m);
            } else {
                return (None, Verdict::Pass); // auto-repeat of a modifier
            }
            return t.flags_changed(self.flags());
        }
        if down {
            let repeat = self.down.contains(&code);
            if !repeat {
                self.down.push(code);
            }
            t.key_down(code, self.flags(), repeat)
        } else {
            self.down.retain(|c| *c != code);
            t.key_up(code)
        }
    }
}

static TRACKER: Mutex<Option<Tracker>> = Mutex::new(None);
static LISTENING: AtomicBool = AtomicBool::new(false);
static ACTIVE_TAP: AtomicBool = AtomicBool::new(false);
/// Bumped on every shortcut change (the X11 listener grabs the new key).
static SHORTCUT_GEN: AtomicU64 = AtomicU64::new(0);

fn with_tracker<R>(f: impl FnOnce(&mut Tracker) -> R) -> R {
    let mut guard = TRACKER.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(Tracker::default))
}

/// Sets the dictation shortcut and the one of the second language.
pub fn set_shortcuts(first: Shortcut, second: Option<Shortcut>) {
    with_tracker(|t| t.set_shortcuts(first, second));
    SHORTCUT_GEN.fetch_add(1, Ordering::AcqRel);
}

/// The shortcuts the listener currently acts on.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn current_shortcuts() -> (Shortcut, Option<Shortcut>) {
    with_tracker(|t| (t.shortcut.clone(), t.second.clone()))
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn shortcut_generation() -> u64 {
    SHORTCUT_GEN.load(Ordering::Acquire)
}

/// Whether the shortcut's key is held back from the focused app on X11.
/// A shortcut without a key has nothing to hold back; with a key, every one
/// of the grabs (one per Caps Lock / Num Lock state) must have succeeded,
/// and there must have been grabs at all.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn grab_swallows(has_key: bool, grabs: &[bool]) -> bool {
    !has_key || (!grabs.is_empty() && grabs.iter().all(|ok| *ok))
}

/// True once the key listener runs.
pub fn listening() -> bool {
    LISTENING.load(Ordering::Acquire)
}

/// True if the tap can swallow keys (Accessibility granted when it started).
pub fn can_swallow_keys() -> bool {
    ACTIVE_TAP.load(Ordering::Acquire)
}

/// Waits for the next key combination the user presses (for the settings).
/// `Ok(None)`: Esc was pressed, or nothing within `timeout`.
pub fn record_shortcut(timeout: std::time::Duration) -> Result<Option<Shortcut>> {
    #[cfg(target_os = "linux")]
    if linux::uses_portal() {
        return Err(anyhow!(
            "on Wayland the desktop owns global shortcuts: change \"Dictate\" for Sayglyph in your system keyboard settings"
        ));
    }
    if !listening() {
        return Err(anyhow!(if cfg!(target_os = "macos") {
            "the key listener is not running: allow Sayglyph under System Settings → Privacy & Security → Input Monitoring"
        } else {
            "the key listener is not running"
        }));
    }
    let (tx, rx) = std::sync::mpsc::channel();
    with_tracker(|t| t.record(tx));
    let result = rx.recv_timeout(timeout).ok().flatten();
    with_tracker(|t| t.cancel_recording());
    Ok(result)
}

/// Ends a running [`record_shortcut`] at once; it returns `Ok(None)` (the
/// waiting side sees its channel closed). Without a recording, nothing
/// happens. For the Cancel button in the settings: a key press would be
/// recorded, so pointer and assistive-technology users need this way out.
pub fn cancel_record_shortcut() {
    with_tracker(|t| t.cancel_recording());
}

#[cfg(target_os = "macos")]
pub fn spawn_listener(tx: Sender<KeyEvent>) -> Result<()> {
    use core_foundation::base::TCFType;
    use core_foundation::runloop::{
        CFRunLoop, CFRunLoopRunResult, kCFRunLoopCommonModes, kCFRunLoopDefaultMode,
    };
    use core_graphics::event::{
        CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventType,
        CallbackResult, EventField,
    };

    unsafe extern "C" {
        fn CGEventTapEnable(tap: *mut std::ffi::c_void, enable: bool);
        fn CGEventTapIsEnabled(tap: *mut std::ffi::c_void) -> bool;
        fn CFMachPortIsValid(port: *mut std::ffi::c_void) -> u8;
        fn CGEventSourceFlagsState(state: i32) -> u64;
        fn CGEventSourceKeyState(state: i32, key: u16) -> bool;
    }
    static PORT: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());
    /// `kCGEventSourceStateHIDSystemState`: the keys as the hardware has them.
    const HID_STATE: i32 = 1;
    /// How often the tap is checked (turned off, gone, Accessibility granted).
    const CHECK_EVERY: std::time::Duration = std::time::Duration::from_secs(2);

    /// After the tap was off: release a shortcut that is no longer held.
    fn resync(tx: &Sender<KeyEvent>) {
        // SAFETY: plain queries of the current keyboard state.
        let flags = unsafe { CGEventSourceFlagsState(HID_STATE) };
        let ev =
            with_tracker(|t| t.resync(flags, |k| unsafe { CGEventSourceKeyState(HID_STATE, k) }));
        if let Some(ev) = ev {
            log::info!("key listener: released a shortcut whose release was missed");
            let _ = tx.send(ev);
        }
    }

    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
    std::thread::Builder::new()
        .name("sayglyph-keys".into())
        .spawn(move || {
            let make = |option: CGEventTapOptions, tx: Sender<KeyEvent>| {
                CGEventTap::new(
                    CGEventTapLocation::Session,
                    CGEventTapPlacement::HeadInsertEventTap,
                    option,
                    vec![CGEventType::FlagsChanged, CGEventType::KeyDown, CGEventType::KeyUp],
                    move |_proxy, etype, event| {
                        let code = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as u16;
                        let flags = event.get_flags().bits();
                        let (ev, verdict) = match etype {
                            CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
                                let port = PORT.load(Ordering::Acquire);
                                if !port.is_null() {
                                    unsafe { CGEventTapEnable(port, true) };
                                }
                                // Key releases may have been lost meanwhile.
                                resync(&tx);
                                (None, Verdict::Pass)
                            }
                            CGEventType::FlagsChanged => with_tracker(|t| t.flags_changed(flags)),
                            CGEventType::KeyDown => {
                                let repeat = event.get_integer_value_field(EventField::KEYBOARD_EVENT_AUTOREPEAT) != 0;
                                with_tracker(|t| t.key_down(code, flags, repeat))
                            }
                            CGEventType::KeyUp => with_tracker(|t| t.key_up(code)),
                            _ => (None, Verdict::Pass),
                        };
                        if let Some(ev) = ev {
                            let _ = tx.send(ev);
                        }
                        match verdict {
                            Verdict::Swallow => CallbackResult::Drop,
                            Verdict::Pass => CallbackResult::Keep,
                        }
                    },
                )
            };
            // An active tap needs Accessibility; fall back to listening only.
            // A listen-only tap is rebuilt as an active one as soon as
            // Accessibility is granted, so the shortcut's key stops reaching
            // the app without a restart.
            let mut ready = Some(ready_tx);
            loop {
                let (tap, active) = match make(CGEventTapOptions::Default, tx.clone()) {
                    Ok(t) => (t, true),
                    Err(()) => match make(CGEventTapOptions::ListenOnly, tx.clone()) {
                        Ok(t) => (t, false),
                        Err(()) => {
                            if let Some(r) = ready.take() {
                                let _ = r.send(Err(
                                    "keyboard access refused: allow Sayglyph under System Settings → Privacy & Security → Input Monitoring".into(),
                                ));
                            }
                            break;
                        }
                    },
                };
                ACTIVE_TAP.store(active, Ordering::Release);
                let port = tap.mach_port().as_concrete_TypeRef() as *mut std::ffi::c_void;
                PORT.store(port, Ordering::Release);
                let source = tap.mach_port().create_runloop_source(0).expect("run loop source");
                let run_loop = CFRunLoop::get_current();
                run_loop.add_source(&source, unsafe { kCFRunLoopCommonModes });
                tap.enable();
                LISTENING.store(true, Ordering::Release);
                if let Some(r) = ready.take() {
                    let _ = r.send(Ok(()));
                }
                // Runs until the tap has to be built again. Every few seconds
                // the tap is checked: macOS may turn it off without telling
                // the callback (after sleep, with secure input) or drop it.
                loop {
                    let r = CFRunLoop::run_in_mode(unsafe { kCFRunLoopDefaultMode }, CHECK_EVERY, false);
                    if matches!(r, CFRunLoopRunResult::Finished) {
                        std::thread::sleep(CHECK_EVERY);
                    }
                    // SAFETY: `port` belongs to `tap`, which lives until the end of this loop.
                    let (valid, enabled) = unsafe { (CFMachPortIsValid(port) != 0, CGEventTapIsEnabled(port)) };
                    let trusted = !active && crate::context::accessibility_trusted();
                    match tap_check(valid, enabled, active, trusted) {
                        TapCheck::Keep => {}
                        TapCheck::Enable => {
                            log::info!("key listener: the system turned the event tap off; on again");
                            unsafe { CGEventTapEnable(port, true) };
                            resync(&tx);
                        }
                        TapCheck::Rebuild => break,
                    }
                }
                if !active && crate::context::accessibility_trusted() {
                    log::info!("Accessibility granted: the key listener now keeps the shortcut's key");
                } else {
                    log::warn!("key listener: the event tap is gone; building a new one");
                    resync(&tx);
                }
                PORT.store(std::ptr::null_mut(), Ordering::Release);
                run_loop.remove_source(&source, unsafe { kCFRunLoopCommonModes });
                drop(tap);
            }
            LISTENING.store(false, Ordering::Release);
        })?;
    ready_rx
        .recv()
        .map_err(|_| anyhow!("key listener ended"))?
        .map_err(|e| anyhow!(e))
}

#[cfg(windows)]
#[path = "hotkey_win.rs"]
mod win;
#[cfg(windows)]
pub use win::spawn_listener;

#[cfg(target_os = "linux")]
#[path = "hotkey_linux.rs"]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{configure_portal_shortcuts, portal_state, spawn_listener};

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
pub fn spawn_listener(_tx: Sender<KeyEvent>) -> Result<()> {
    Err(anyhow!("no global key listener on this platform"))
}

/// Posts a synthetic press or release of a shortcut (self-test and live tests).
#[cfg(target_os = "macos")]
pub fn post_shortcut(s: &Shortcut, down: bool) -> Result<()> {
    use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation, CGEventType};
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
    let post = |code: u16, key_down: bool, flags: u64, flags_changed: bool| -> Result<()> {
        let src = CGEventSource::new(CGEventSourceStateID::HIDSystemState)
            .map_err(|_| anyhow!("event source"))?;
        let ev = CGEvent::new_keyboard_event(src, code, key_down).map_err(|_| anyhow!("event"))?;
        if flags_changed {
            ev.set_type(CGEventType::FlagsChanged);
        }
        ev.set_flags(CGEventFlags::from_bits_retain(flags | 0x100));
        ev.post(CGEventTapLocation::HID);
        std::thread::sleep(std::time::Duration::from_millis(15));
        Ok(())
    };
    let bits = |ms: &[Modifier]| {
        ms.iter()
            .fold(0u64, |acc, m| acc | m.device_bit() | m.kind().flag())
    };
    let mods = &s.modifiers;
    if down {
        for i in 0..mods.len() {
            post(mods[i].keycode(), true, bits(&mods[..=i]), true)?;
        }
        if let Some(k) = s.key {
            post(k, true, bits(mods), false)?;
        }
    } else {
        if let Some(k) = s.key {
            post(k, false, bits(mods), false)?;
        }
        for i in (0..mods.len()).rev() {
            post(mods[i].keycode(), false, bits(&mods[..i]), true)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shortcut::Kind;

    #[test]
    fn x11_grab_result_is_combined() {
        assert!(grab_swallows(true, &[true, true, true, true]));
        // One failed XGrabKey (another app holds that state): not swallowed.
        assert!(!grab_swallows(true, &[true, false, true, true]));
        assert!(!grab_swallows(true, &[false, true, true, true]));
        assert!(!grab_swallows(true, &[true, true, true, false]));
        // A key that could not be grabbed at all.
        assert!(!grab_swallows(true, &[]));
        // Modifier-only shortcut: nothing to hold back.
        assert!(grab_swallows(false, &[]));
    }

    fn flags(ms: &[Modifier]) -> u64 {
        ms.iter()
            .fold(0, |a, m| a | m.device_bit() | m.kind().flag())
    }

    #[test]
    fn resync_releases_a_shortcut_whose_release_was_missed() {
        // Modifier-only: fn was released while the tap was off.
        let mut t = Tracker::new("fn".parse().unwrap());
        assert_eq!(t.resync(0, |_| false), None, "nothing held");
        t.flags_changed(flags(&[Modifier::Fn]));
        assert_eq!(
            t.resync(flags(&[Modifier::Fn]), |_| false),
            None,
            "still held"
        );
        assert_eq!(
            t.resync(0, |k| k == Modifier::Fn.keycode()),
            None,
            "key still down"
        );
        assert_eq!(t.resync(0, |_| false), Some(KeyEvent::TriggerUp));
        assert_eq!(t.resync(0, |_| false), None, "released once");
        // The next press starts a dictation again.
        assert_eq!(
            t.flags_changed(flags(&[Modifier::Fn])).0,
            Some(KeyEvent::TriggerDown {
                command: false,
                second: false
            })
        );

        // With a key: without the resync, the next press would count as
        // auto-repeat and be swallowed.
        let mut t = Tracker::new("ctrl+shift+space".parse().unwrap());
        let mods = flags(&[Modifier::LeftControl, Modifier::LeftShift]);
        assert!(matches!(
            t.key_down(KEY_SPACE, mods, false).0,
            Some(KeyEvent::TriggerDown { .. })
        ));
        assert_eq!(t.resync(mods, |k| k == KEY_SPACE), None);
        assert_eq!(t.resync(mods, |_| false), Some(KeyEvent::TriggerUp));
        assert!(matches!(
            t.key_down(KEY_SPACE, mods, false).0,
            Some(KeyEvent::TriggerDown { .. })
        ));
    }

    #[test]
    fn supervisor_restarts_a_listener_that_stopped() {
        assert_eq!(supervise(false, false), Supervise::Start);
        assert_eq!(supervise(false, true), Supervise::Wait);
        assert_eq!(supervise(true, true), Supervise::Wait);
        assert_eq!(supervise(true, false), Supervise::Restart);
    }

    #[test]
    fn windows_hook_is_renewed_after_sleep_and_periodically() {
        use std::time::Duration as D;
        assert!(!rehook_due(REHOOK_TICK, D::from_secs(30), false));
        // The tick came much later than planned: the computer slept.
        assert!(rehook_due(D::from_secs(600), D::from_secs(30), false));
        assert!(rehook_due(REHOOK_TICK, REHOOK_EVERY, false));
        // Not while the shortcut is held.
        assert!(!rehook_due(D::from_secs(600), REHOOK_EVERY, true));
    }

    #[test]
    fn tap_checks() {
        assert_eq!(tap_check(true, true, true, false), TapCheck::Keep);
        assert_eq!(tap_check(true, false, true, false), TapCheck::Enable);
        assert_eq!(tap_check(false, false, true, false), TapCheck::Rebuild);
        assert_eq!(tap_check(false, true, true, true), TapCheck::Rebuild);
        // Listen-only until Accessibility is granted, then rebuilt active.
        assert_eq!(tap_check(true, true, false, false), TapCheck::Keep);
        assert_eq!(tap_check(true, true, false, true), TapCheck::Rebuild);
        assert_eq!(tap_check(true, false, false, false), TapCheck::Enable);
    }

    #[test]
    fn fn_hold_and_release() {
        let mut t = Tracker::new("fn".parse().unwrap());
        assert_eq!(
            t.flags_changed(flags(&[Modifier::Fn])).0,
            Some(KeyEvent::TriggerDown {
                command: false,
                second: false
            })
        );
        assert_eq!(t.flags_changed(0).0, Some(KeyEvent::TriggerUp));
    }

    #[test]
    fn command_mode_with_control() {
        let mut t = Tracker::new("fn".parse().unwrap());
        let f = flags(&[Modifier::Fn, Modifier::LeftControl]);
        assert_eq!(
            t.flags_changed(f).0,
            Some(KeyEvent::TriggerDown {
                command: true,
                second: false
            })
        );
    }

    #[test]
    fn other_modifiers_do_not_trigger() {
        let mut t = Tracker::new("right-opt".parse().unwrap());
        assert_eq!(t.flags_changed(flags(&[Modifier::LeftOption])).0, None);
        assert_eq!(
            t.flags_changed(flags(&[Modifier::RightOption, Modifier::LeftCommand]))
                .0,
            None
        );
    }

    #[test]
    fn two_modifiers_need_both() {
        let mut t = Tracker::new("ctrl+opt".parse().unwrap());
        assert_eq!(t.flags_changed(flags(&[Modifier::LeftControl])).0, None);
        let both = flags(&[Modifier::LeftControl, Modifier::LeftOption]);
        assert_eq!(
            t.flags_changed(both).0,
            Some(KeyEvent::TriggerDown {
                command: false,
                second: false
            })
        );
        assert_eq!(
            t.flags_changed(flags(&[Modifier::LeftOption])).0,
            Some(KeyEvent::TriggerUp)
        );
    }

    #[test]
    fn space_switches_to_hands_free_and_is_swallowed() {
        let mut t = Tracker::new("fn".parse().unwrap());
        t.flags_changed(flags(&[Modifier::Fn]));
        assert_eq!(
            t.key_down(KEY_SPACE, flags(&[Modifier::Fn]), false),
            (Some(KeyEvent::SpaceWhileHeld), Verdict::Swallow)
        );
        assert_eq!(t.key_up(KEY_SPACE).1, Verdict::Swallow);
    }

    #[test]
    fn other_key_while_holding_fn_interrupts() {
        let mut t = Tracker::new("fn".parse().unwrap());
        t.flags_changed(flags(&[Modifier::Fn]));
        // fn+↑ (page up) is a system shortcut: dictation is dropped, the key passes.
        assert_eq!(
            t.key_down(126, flags(&[Modifier::Fn]), false),
            (Some(KeyEvent::Interrupted), Verdict::Pass)
        );
    }

    #[test]
    fn key_shortcut_is_swallowed_including_repeat() {
        let mut t = Tracker::new("ctrl+shift+space".parse().unwrap());
        let f = flags(&[Modifier::LeftControl, Modifier::LeftShift]);
        assert_eq!(t.flags_changed(f).0, None);
        assert_eq!(
            t.key_down(KEY_SPACE, f, false),
            (
                Some(KeyEvent::TriggerDown {
                    command: false,
                    second: false
                }),
                Verdict::Swallow
            )
        );
        assert_eq!(t.key_down(KEY_SPACE, f, true), (None, Verdict::Swallow));
        assert_eq!(
            t.key_up(KEY_SPACE),
            (Some(KeyEvent::TriggerUp), Verdict::Swallow)
        );
        // Space without the modifiers is just a space.
        assert_eq!(t.key_down(KEY_SPACE, 0, false), (None, Verdict::Pass));
        // With the command-mode modifier (⌥ here, since ⌃ is taken).
        let fc = f | flags(&[Modifier::LeftOption]);
        assert_eq!(
            t.key_down(KEY_SPACE, fc, false).0,
            Some(KeyEvent::TriggerDown {
                command: true,
                second: false
            })
        );
        assert_eq!(
            "ctrl+shift+space"
                .parse::<Shortcut>()
                .unwrap()
                .command_modifier(),
            Kind::Option
        );
    }

    #[test]
    fn the_second_shortcut_reports_itself() {
        let mut t = Tracker::default();
        t.set_shortcuts(
            "right-cmd".parse().unwrap(),
            Some("right-opt".parse().unwrap()),
        );
        let (first, second) = (
            flags(&[Modifier::RightCommand]),
            flags(&[Modifier::RightOption]),
        );
        let down = |command, second| Some(KeyEvent::TriggerDown { command, second });
        assert_eq!(t.flags_changed(second).0, down(false, true));
        // The other shortcut does nothing while one is held; the release
        // counts for the one that is held.
        assert_eq!(t.flags_changed(first | second).0, None);
        assert_eq!(t.resync(second, |_| false), None);
        assert_eq!(
            t.key_down(KEY_SPACE, second, false).0,
            Some(KeyEvent::SpaceWhileHeld)
        );
        assert_eq!(t.flags_changed(0).0, Some(KeyEvent::TriggerUp));
        assert_eq!(t.flags_changed(first).0, down(false, false));
        assert_eq!(t.flags_changed(0).0, Some(KeyEvent::TriggerUp));
        // Command mode works with both.
        let ctrl = flags(&[Modifier::LeftControl]);
        assert_eq!(t.flags_changed(second | ctrl).0, down(true, true));
    }

    #[test]
    fn a_second_shortcut_with_a_key_next_to_one_without() {
        let mut t = Tracker::default();
        t.set_shortcuts(
            "right-ctrl".parse().unwrap(),
            Some("ctrl+shift+space".parse().unwrap()),
        );
        let f = flags(&[Modifier::LeftControl, Modifier::LeftShift]);
        assert_eq!(t.flags_changed(f).0, None);
        assert_eq!(
            t.key_down(KEY_SPACE, f, false),
            (
                Some(KeyEvent::TriggerDown {
                    command: false,
                    second: true
                }),
                Verdict::Swallow
            )
        );
        assert_eq!(t.key_down(KEY_SPACE, f, true), (None, Verdict::Swallow));
        // Letting go of a modifier first does not end it; the key does.
        assert_eq!(t.flags_changed(0).0, None);
        assert_eq!(
            t.key_up(KEY_SPACE),
            (Some(KeyEvent::TriggerUp), Verdict::Swallow)
        );
        // Without the second shortcut its keys are ordinary again.
        t.set_shortcuts("right-ctrl".parse().unwrap(), None);
        assert_eq!(t.key_down(KEY_SPACE, f, false), (None, Verdict::Pass));
    }

    #[test]
    fn translator_tracks_modifiers_and_repeat() {
        let mut t = Tracker::new("right-ctrl".parse().unwrap());
        let mut tr = Translator::default();
        let rc = Modifier::RightControl.keycode();
        assert_eq!(
            tr.key(&mut t, rc, true).0,
            Some(KeyEvent::TriggerDown {
                command: false,
                second: false
            })
        );
        // Windows repeats the held modifier: nothing happens.
        assert_eq!(tr.key(&mut t, rc, true), (None, Verdict::Pass));
        assert_eq!(tr.key(&mut t, rc, false).0, Some(KeyEvent::TriggerUp));

        // Command mode: right Ctrl + ⇧ on Windows and Linux.
        let mut t = Tracker::new("ctrl+shift+space".parse().unwrap());
        let mut tr = Translator::default();
        tr.key(&mut t, Modifier::LeftControl.keycode(), true);
        tr.key(&mut t, Modifier::LeftShift.keycode(), true);
        assert_eq!(
            tr.key(&mut t, KEY_SPACE, true),
            (
                Some(KeyEvent::TriggerDown {
                    command: false,
                    second: false
                }),
                Verdict::Swallow
            )
        );
        // Key repeat of Space is swallowed and does not trigger again.
        assert_eq!(tr.key(&mut t, KEY_SPACE, true), (None, Verdict::Swallow));
        assert_eq!(
            tr.key(&mut t, KEY_SPACE, false),
            (Some(KeyEvent::TriggerUp), Verdict::Swallow)
        );
    }

    #[test]
    fn escape_cancels_and_passes() {
        let mut t = Tracker::new("fn".parse().unwrap());
        assert_eq!(
            t.key_down(KEY_ESCAPE, 0, false),
            (Some(KeyEvent::Escape), Verdict::Pass)
        );
    }

    #[test]
    fn cancelling_a_recording_ends_the_wait_with_nothing() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut t = Tracker::new(Shortcut::default());
        t.record(tx);
        t.cancel_recording();
        // The sender is gone: the waiting side returns at once, without a shortcut.
        assert!(matches!(
            rx.recv_timeout(std::time::Duration::from_secs(1)),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
        ));
        // Keys pressed afterwards act normally again and record nothing.
        assert_eq!(t.flags_changed(0), (None, Verdict::Pass));
    }

    #[test]
    fn recording_captures_modifier_only_and_key_combos() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut t = Tracker::new(Shortcut::default());
        t.record(tx.clone());
        t.flags_changed(flags(&[Modifier::LeftControl]));
        // While recording, the trigger does not fire.
        assert_eq!(
            t.flags_changed(flags(&[Modifier::LeftControl, Modifier::RightOption]))
                .0,
            None
        );
        t.flags_changed(flags(&[Modifier::RightOption]));
        t.flags_changed(0);
        assert_eq!(rx.recv().unwrap().unwrap().spec(), "ctrl+right-opt");

        t.record(tx.clone());
        assert_eq!(
            t.key_down(96, flags(&[Modifier::LeftOption]), false).1,
            Verdict::Swallow
        );
        assert_eq!(rx.recv().unwrap().unwrap().spec(), "opt+f5");

        t.record(tx);
        t.key_down(KEY_ESCAPE, 0, false);
        assert_eq!(rx.recv().unwrap(), None);
    }
}
