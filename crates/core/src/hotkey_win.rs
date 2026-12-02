//! Windows: a low-level keyboard hook (`WH_KEYBOARD_LL`) on its own thread
//! with a message loop. Needs no permission. The hook sees only key codes,
//! never characters, and keeps nothing; it swallows the shortcut's own key
//! (so Ctrl+Shift+Space does not also reach the app) exactly like the macOS
//! event tap.
//!
//! Windows removes a low-level hook without notice when it does not answer
//! in time, and may drop it across sleep: the thread installs it afresh
//! after a sleep and every few minutes (never while the shortcut is held).
//!
//! Limits (Windows by design): keys typed into windows of elevated
//! ("Run as administrator") apps do not reach a hook of a normal process,
//! and nothing reaches it on the secure desktop (lock screen, UAC prompt,
//! Ctrl+Alt+Del).

use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Sender;

use anyhow::{Result, anyhow};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT,
    LLKHF_EXTENDED, LLKHF_INJECTED, MSG, SetTimer, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN, WM_TIMER,
};

use super::{
    ACTIVE_TAP, KeyEvent, LISTENING, REHOOK_TICK, Translator, Verdict, rehook_due, shortcut_held,
    with_tracker,
};

fn install() -> windows::core::Result<HHOOK> {
    let module = unsafe { GetModuleHandleW(None) }.ok();
    unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), module.map(Into::into), 0) }
}

static SINK: Mutex<Option<Sender<KeyEvent>>> = Mutex::new(None);
static STATE: Mutex<Option<Translator>> = Mutex::new(None);

/// Scan code of the left Ctrl press Windows fakes in front of AltGr.
const ALTGR_FAKE_CTRL: u32 = 0x21D;

unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: for HC_ACTION, lparam points to a KBDLLHOOKSTRUCT owned by
        // the system for the duration of the call.
        let k = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        // Synthetic input (our own Ctrl+V, other tools) is not the user.
        let injected = k.flags.0 & LLKHF_INJECTED.0 != 0;
        if !injected && k.scanCode != ALTGR_FAKE_CTRL {
            let down = matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            let extended = k.flags.0 & LLKHF_EXTENDED.0 != 0;
            let mac = crate::keymap::from_windows(k.vkCode, extended);
            let (ev, verdict) = {
                let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
                let tr = st.get_or_insert_with(Translator::default);
                with_tracker(|t| tr.key(t, mac, down))
            };
            if let Some(ev) = ev
                && let Some(tx) = SINK.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
            {
                let _ = tx.send(ev);
            }
            if verdict == Verdict::Swallow {
                return LRESULT(1);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

pub fn spawn_listener(tx: Sender<KeyEvent>) -> Result<()> {
    *SINK.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
    if LISTENING.load(Ordering::Acquire) {
        return Ok(());
    }
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
    std::thread::Builder::new()
        .name("sayglyph-keys".into())
        .spawn(move || {
            let mut hhook = match install() {
                Ok(h) => {
                    ACTIVE_TAP.store(true, Ordering::Release);
                    LISTENING.store(true, Ordering::Release);
                    let _ = ready_tx.send(Ok(()));
                    h
                }
                Err(e) => {
                    let _ = ready_tx.send(Err(format!("keyboard hook: {e}")));
                    return;
                }
            };
            // A thread timer: WM_TIMER arrives in this thread's queue.
            unsafe { SetTimer(None, 0, REHOOK_TICK.as_millis() as u32, None) };
            let mut last_tick = std::time::SystemTime::now();
            let mut installed = std::time::SystemTime::now();
            // The hook runs inside this thread's message loop.
            let mut msg = MSG::default();
            while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
                if msg.message == WM_TIMER {
                    let now = std::time::SystemTime::now();
                    let since =
                        |t: std::time::SystemTime| now.duration_since(t).unwrap_or_default();
                    if rehook_due(since(last_tick), since(installed), shortcut_held()) {
                        let _ = unsafe { UnhookWindowsHookEx(hhook) };
                        match install() {
                            Ok(h) => {
                                hhook = h;
                                installed = now;
                            }
                            Err(e) => {
                                // The supervisor starts the listener again.
                                log::warn!("keyboard hook could not be installed again: {e}");
                                break;
                            }
                        }
                    }
                    last_tick = now;
                    continue;
                }
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            LISTENING.store(false, Ordering::Release);
        })?;
    ready_rx
        .recv()
        .map_err(|_| anyhow!("key listener ended"))?
        .map_err(|e| anyhow!(e))
}
