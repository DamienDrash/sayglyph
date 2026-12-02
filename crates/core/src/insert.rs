//! Puts text into the focused app.
//!
//! Paste: the full clipboard (every item and type, not just text) is saved,
//! the text is written marked as transient and concealed so clipboard
//! managers skip it, ⌘V is posted, and the old clipboard is restored unless
//! something else changed it meanwhile. Type: synthetic key events.
//! Nothing is inserted while a password field has focus (secure input).

use std::sync::atomic::{AtomicU16, Ordering};
use std::thread::sleep;
use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use enigo::{Direction, Enigo, Key, Keyboard, Settings as EnigoSettings};

use crate::settings::InsertMethod;

pub fn insert(text: &str, method: InsertMethod, restore_clipboard: bool) -> Result<()> {
    if text.is_empty() {
        return Ok(());
    }
    if crate::context::screen_locked() {
        bail!("the screen is locked; nothing was inserted");
    }
    if crate::context::secure_input_active() {
        bail!("a password field has focus; nothing was inserted");
    }
    match method {
        InsertMethod::Type => type_text(text),
        InsertMethod::Paste => paste(text, restore_clipboard),
    }
}

fn enigo() -> Result<Enigo> {
    Enigo::new(&EnigoSettings::default()).map_err(|e| anyhow!("keyboard events: {e}"))
}

fn type_text(text: &str) -> Result<()> {
    enigo()?.text(text).map_err(|e| anyhow!("type text: {e}"))
}

/// Virtual key code of the key that types "v" with ⌘ held in the current
/// keyboard layout. `kVK_ANSI_V` (9) until [`refresh_paste_key`] ran.
static PASTE_KEYCODE: AtomicU16 = AtomicU16::new(9);

/// The key code ⌘V is posted with.
pub fn paste_keycode() -> u16 {
    PASTE_KEYCODE.load(Ordering::Relaxed)
}

/// Looks up which key types "v" in the current keyboard layout (Dvorak,
/// AZERTY …) and stores it for the next paste.
///
/// Must run on the main thread: the Text Input Sources API asserts the main
/// queue on macOS 27 and aborts the process otherwise. The dictation worker
/// therefore never looks the layout up itself, it only reads the stored code.
pub fn refresh_paste_key() {
    #[cfg(target_os = "macos")]
    if let Some(code) = layout::keycode_for('v') {
        PASTE_KEYCODE.store(code, Ordering::Relaxed);
    }
}

fn press_cmd_v() -> Result<()> {
    let mut e = enigo()?;
    // A raw key code: `Key::Unicode` would look the layout up on this
    // (non-main) thread, see `refresh_paste_key`.
    let v = Key::Other(u32::from(paste_keycode()));
    let r = (|| {
        e.key(Key::Meta, Direction::Press)?;
        e.key(v, Direction::Click)?;
        e.key(Key::Meta, Direction::Release)
    })();
    r.map_err(|err| anyhow!("post ⌘V: {err}"))
}

#[cfg(target_os = "macos")]
mod layout {
    use std::ffi::c_void;

    type CFTypeRef = *const c_void;

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        static kTISPropertyUnicodeKeyLayoutData: CFTypeRef;
        fn TISCopyCurrentKeyboardLayoutInputSource() -> CFTypeRef;
        fn TISCopyCurrentASCIICapableKeyboardLayoutInputSource() -> CFTypeRef;
        fn TISGetInputSourceProperty(source: CFTypeRef, key: CFTypeRef) -> CFTypeRef;
        fn LMGetKbdType() -> u8;
        fn UCKeyTranslate(
            layout: *const c_void,
            keycode: u16,
            action: u16,
            modifier_state: u32,
            keyboard_type: u32,
            options: u32,
            dead_key_state: *mut u32,
            max_len: usize,
            actual_len: *mut usize,
            chars: *mut u16,
        ) -> i32;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFDataGetBytePtr(data: CFTypeRef) -> *const u8;
        fn CFRelease(cf: CFTypeRef);
    }

    const KUC_KEY_ACTION_DISPLAY: u16 = 3;
    const KUC_KEY_TRANSLATE_NO_DEAD_KEYS: u32 = 1;
    /// `cmdKey >> 8`, the form UCKeyTranslate takes modifiers in.
    const CMD: u32 = 1;

    /// Main thread only (see `refresh_paste_key`).
    pub fn keycode_for(ch: char) -> Option<u16> {
        // An input method (Japanese, Chinese …) has no key layout data; its
        // ASCII-capable layout is the one ⌘ shortcuts use.
        unsafe {
            for copy in [
                TISCopyCurrentKeyboardLayoutInputSource as unsafe extern "C" fn() -> CFTypeRef,
                TISCopyCurrentASCIICapableKeyboardLayoutInputSource,
            ] {
                let source = copy();
                if source.is_null() {
                    continue;
                }
                let found = find(source, ch);
                CFRelease(source);
                if found.is_some() {
                    return found;
                }
            }
        }
        None
    }

    unsafe fn find(source: CFTypeRef, ch: char) -> Option<u16> {
        let data = unsafe { TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData) };
        if data.is_null() {
            return None;
        }
        let layout = unsafe { CFDataGetBytePtr(data) }.cast::<c_void>();
        let kbd = u32::from(unsafe { LMGetKbdType() });
        // With ⌘ first: layouts such as "Dvorak – QWERTY ⌘" switch to
        // QWERTY while ⌘ is held.
        for modifiers in [CMD, 0] {
            for code in 0u16..128 {
                let mut dead = 0u32;
                let mut len = 0usize;
                let mut buf = [0u16; 4];
                let status = unsafe {
                    UCKeyTranslate(
                        layout,
                        code,
                        KUC_KEY_ACTION_DISPLAY,
                        modifiers,
                        kbd,
                        KUC_KEY_TRANSLATE_NO_DEAD_KEYS,
                        &mut dead,
                        buf.len(),
                        &mut len,
                        buf.as_mut_ptr(),
                    )
                };
                if status == 0
                    && len == 1
                    && char::from_u32(u32::from(buf[0]))
                        .is_some_and(|c| c.eq_ignore_ascii_case(&ch))
                {
                    return Some(code);
                }
            }
        }
        None
    }
}

#[cfg(target_os = "macos")]
fn paste(text: &str, restore: bool) -> Result<()> {
    let saved = restore.then(clipboard::snapshot);
    let our_change = clipboard::write_transient(text);
    // Let the pasteboard server publish the change before the app reads it.
    sleep(Duration::from_millis(40));
    press_cmd_v()?;
    if let Some(saved) = saved {
        // Apps read the pasteboard asynchronously after ⌘V.
        sleep(Duration::from_millis(350));
        if clipboard::change_count() == our_change {
            clipboard::restore(&saved);
        }
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn paste(text: &str, _restore: bool) -> Result<()> {
    type_text(text)
}

/// Writes text to the clipboard (for "copy" actions and when no text field
/// has focus), marked transient so clipboard history tools skip it.
pub fn copy_to_clipboard(text: &str) {
    #[cfg(target_os = "macos")]
    clipboard::write_transient(text);
    #[cfg(not(target_os = "macos"))]
    let _ = text;
}

#[cfg(target_os = "macos")]
mod clipboard {
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_app_kit::{NSPasteboard, NSPasteboardItem, NSPasteboardWriting};
    use objc2_foundation::{NSArray, NSData, NSString};

    /// All items with all their representations.
    pub struct Snapshot(Vec<Vec<(Retained<NSString>, Retained<NSData>)>>);

    pub fn change_count() -> isize {
        NSPasteboard::generalPasteboard().changeCount()
    }

    pub fn snapshot() -> Snapshot {
        let pb = NSPasteboard::generalPasteboard();
        let mut items = Vec::new();
        if let Some(list) = pb.pasteboardItems() {
            for item in list.iter() {
                let mut reps = Vec::new();
                for t in item.types().iter() {
                    if let Some(data) = item.dataForType(&t) {
                        reps.push((t.clone(), data));
                    }
                }
                items.push(reps);
            }
        }
        Snapshot(items)
    }

    pub fn restore(s: &Snapshot) {
        let pb = NSPasteboard::generalPasteboard();
        pb.clearContents();
        if s.0.is_empty() {
            return;
        }
        let objects: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> =
            s.0.iter()
                .map(|reps| {
                    let item = NSPasteboardItem::new();
                    for (t, d) in reps {
                        item.setData_forType(d, t);
                    }
                    ProtocolObject::from_retained(item)
                })
                .collect();
        pb.writeObjects(&NSArray::from_retained_slice(&objects));
    }

    /// Writes text with the nspasteboard.org transient and concealed markers.
    /// Returns the change count after the write.
    pub fn write_transient(text: &str) -> isize {
        let pb = NSPasteboard::generalPasteboard();
        pb.clearContents();
        let item = NSPasteboardItem::new();
        item.setString_forType(
            &NSString::from_str(text),
            &NSString::from_str("public.utf8-plain-text"),
        );
        let empty = NSData::new();
        for marker in [
            "org.nspasteboard.TransientType",
            "org.nspasteboard.ConcealedType",
            "org.nspasteboard.AutoGeneratedType",
        ] {
            item.setData_forType(&empty, &NSString::from_str(marker));
        }
        let objects = [ProtocolObject::from_retained(item)];
        pb.writeObjects(&NSArray::from_retained_slice(&objects));
        pb.changeCount()
    }
}

#[cfg(test)]
mod tests {
    /// Regression guard for the macOS 27 crash of 2026-12-02: `Key::Unicode`
    /// makes enigo look the keyboard layout up on the calling thread, and
    /// the dictation worker is not the main thread.
    #[test]
    fn worker_never_looks_the_layout_up() {
        let src = include_str!("insert.rs");
        let needle = ["Key::", "Unicode("].concat();
        assert!(
            !src.lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .any(|l| l.contains(&needle)),
            "use a raw key code (Key::Other) instead"
        );
    }

    #[test]
    fn paste_key_defaults_to_ansi_v() {
        assert_eq!(super::paste_keycode(), 9);
    }
}
