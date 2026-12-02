//! Windows: a low-level keyboard hook (`WH_KEYBOARD_LL`) on its own thread
//! with a message loop. Needs no permission. The hook sees only key codes,
//! never characters, and keeps nothing; it swallows the shortcut's own key
//! (so Ctrl+Shift+Space does not also reach the app) exactly like the macOS
//! event tap.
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
    CallNextHookEx, DispatchMessageW, GetMessageW, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_EXTENDED,
    LLKHF_INJECTED, MSG, SetWindowsHookExW, TranslateMessage, WH_KEYBOARD_LL, WM_KEYDOWN,
    WM_SYSKEYDOWN,
};

use super::{ACTIVE_TAP, KeyEvent, LISTENING, Translator, Verdict, with_tracker};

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
            let module = unsafe { GetModuleHandleW(None) }.ok();
            let hhook =
                unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), module.map(Into::into), 0) };
            match hhook {
                Ok(_) => {
                    ACTIVE_TAP.store(true, Ordering::Release);
                    LISTENING.store(true, Ordering::Release);
                    let _ = ready_tx.send(Ok(()));
                }
                Err(e) => {
                    let _ = ready_tx.send(Err(format!("keyboard hook: {e}")));
                    return;
                }
            }
            // The hook runs inside this thread's message loop.
            let mut msg = MSG::default();
            while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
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
