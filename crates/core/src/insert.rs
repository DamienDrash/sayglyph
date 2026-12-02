//! Puts text into the focused app.
//!
//! Paste: the full clipboard (every item and type, not just text) is saved,
//! the text is written marked as transient and concealed so clipboard
//! managers skip it, ⌘V is posted, and the old clipboard is restored unless
//! something else changed it meanwhile. Type: synthetic key events.
//! Nothing is inserted while a password field has focus (secure input).
//!
//! Windows (`insert_win.rs`): every clipboard format held in memory is saved
//! and restored, the text is marked so clipboard history and cloud clipboard
//! skip it, and Ctrl+V is sent with `SendInput`. Linux (`insert_linux.rs`):
//! text and images are saved, the text carries the KDE password-manager hint
//! that clipboard managers honour, and Ctrl+V goes through XTest on X11 or,
//! on Wayland, through `wtype`, `ydotool` or the RemoteDesktop portal.

use std::sync::atomic::{AtomicU16, Ordering};
use std::thread::sleep;
use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use enigo::{Enigo, Keyboard, Settings as EnigoSettings};

use crate::settings::InsertMethod;

pub fn insert(text: &str, method: InsertMethod, restore_clipboard: bool) -> Result<()> {
    if text.is_empty() {
        return Ok(());
    }
    if let Some(sink) = test_sink() {
        return write_sink(&sink, text);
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

/// `SAYGLYPH_TEST_INSERT_SINK` (test hooks only, see [`crate::TEST_HOOKS`]):
/// a file that receives the text instead of the focused app and the
/// clipboard, so soak and end-to-end tests never type into other apps.
fn test_sink() -> Option<std::path::PathBuf> {
    crate::test_var("SAYGLYPH_TEST_INSERT_SINK").map(Into::into)
}

/// Replaces the sink file's content with `text` (owner-only on Unix).
fn write_sink(path: &std::path::Path, text: &str) -> Result<()> {
    use std::io::Write;
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(path)?.write_all(text.as_bytes())?;
    Ok(())
}

/// Smart spacing: the text with a space in front when it would otherwise
/// stick to the word before the caret ("jetzt." + "Wir" → "jetzt. Wir").
///
/// Reads the character before the caret through Accessibility (safe off the
/// main thread, unlike the Text Input Sources API). When it cannot be read
/// (no text field, a password field, an app without the attributes) the
/// text stays as it is.
pub fn with_smart_space(text: &str) -> std::borrow::Cow<'_, str> {
    if text.is_empty() {
        return text.into();
    }
    let before = crate::context::char_before_caret();
    if needs_leading_space(before, text) {
        format!(" {text}").into()
    } else {
        text.into()
    }
}

/// Pure decision of [`with_smart_space`]: `before` is the character before
/// the caret, `None` when unknown or at the start of the field.
///
/// A space is added only when the text starts with a letter or digit and the
/// character before is neither whitespace nor an opening bracket or quote.
/// Text that starts with punctuation (",", ".", ")" …) or whitespace never
/// gets one, and neither do scripts written without spaces (Chinese,
/// Japanese, Thai …).
pub fn needs_leading_space(before: Option<char>, text: &str) -> bool {
    let (Some(prev), Some(first)) = (before, text.chars().next()) else {
        return false;
    };
    if !first.is_alphanumeric() || prev.is_whitespace() || is_opening(prev) {
        return false;
    }
    !(is_spaceless_script(prev) || is_spaceless_script(first))
}

/// Opening brackets and quotes (and the Spanish inverted marks) after which
/// text follows directly. ASCII quotes count as opening: after a closing
/// one, a missing space is the safer mistake than a wrong one inside quotes.
fn is_opening(c: char) -> bool {
    matches!(
        c,
        '(' | '['
            | '{'
            | '<'
            | '"'
            | '\''
            | '`'
            | '„'
            | '“'
            | '‘'
            | '‚'
            | '«'
            | '‹'
            | '»'
            | '›'
            | '「'
            | '『'
            | '（'
            | '【'
            | '¿'
            | '¡'
            | '/'
            | '@'
            | '#'
    )
}

/// Scripts that do not separate words with spaces.
fn is_spaceless_script(c: char) -> bool {
    matches!(c as u32,
        0x0E00..=0x0EFF      // Thai, Lao
        | 0x1000..=0x109F    // Myanmar
        | 0x1780..=0x17FF    // Khmer
        | 0x0F00..=0x0FFF    // Tibetan
        | 0x3000..=0x30FF    // CJK punctuation, Hiragana, Katakana
        | 0x3400..=0x4DBF    // CJK extension A
        | 0x4E00..=0x9FFF    // CJK unified ideographs
        | 0xF900..=0xFAFF    // CJK compatibility ideographs
        | 0xFF00..=0xFFEF    // full-width forms
        | 0x20000..=0x3FFFF  // CJK extensions B and later
    )
}

fn enigo() -> Result<Enigo> {
    Enigo::new(&EnigoSettings::default()).map_err(|e| anyhow!("keyboard events: {e}"))
}

fn type_text(text: &str) -> Result<()> {
    #[cfg(target_os = "linux")]
    if crate::platform::session() == crate::platform::Session::Wayland {
        return clipboard::type_wayland(text);
    }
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

#[cfg(target_os = "macos")]
fn press_cmd_v() -> Result<()> {
    use enigo::{Direction, Key};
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

/// Windows and Linux: the same steps as on the Mac with the platform's
/// clipboard and Ctrl+V.
#[cfg(any(windows, target_os = "linux"))]
fn paste(text: &str, restore: bool) -> Result<()> {
    let saved = if restore { clipboard::snapshot() } else { None };
    let ours = clipboard::write_transient(text)?;
    sleep(Duration::from_millis(40));
    clipboard::press_paste()?;
    if let Some(saved) = saved {
        sleep(Duration::from_millis(350));
        if clipboard::unchanged_since(&ours) {
            clipboard::restore(&saved);
        }
    }
    Ok(())
}

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
fn paste(text: &str, _restore: bool) -> Result<()> {
    type_text(text)
}

/// Writes text to the clipboard (for "copy" actions and when no text field
/// has focus), marked transient so clipboard history tools skip it.
pub fn copy_to_clipboard(text: &str) {
    if let Some(sink) = test_sink() {
        let _ = write_sink(&sink, text);
        return;
    }
    #[cfg(target_os = "macos")]
    clipboard::write_transient(text);
    #[cfg(any(windows, target_os = "linux"))]
    if let Err(e) = clipboard::write_transient(text) {
        log::warn!("clipboard: {e:#}");
    }
    #[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
    let _ = text;
}

#[cfg(windows)]
#[path = "insert_win.rs"]
mod clipboard;

#[cfg(target_os = "linux")]
#[path = "insert_linux.rs"]
mod clipboard;

/// Wayland: whether Sayglyph can send Ctrl+V (wtype, or the RemoteDesktop
/// portal was allowed), and asking the desktop for it.
#[cfg(target_os = "linux")]
pub use clipboard::{request_wayland_input, wayland_input_granted};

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
    fn the_test_sink_holds_the_last_text_only() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("sink.txt");
        super::write_sink(&p, "first, longer text").unwrap();
        super::write_sink(&p, "second").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "second");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&p).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        assert!(super::write_sink(&dir.path().join("no/such/dir"), "x").is_err());
    }

    #[test]
    fn space_after_a_sentence_or_word() {
        use super::needs_leading_space as n;
        // The hand test of 2026-12-02: "jetzt." + "Wir" gave "jetzt.Wir".
        assert!(n(Some('.'), "Wir treffen uns."));
        assert!(n(Some('t'), "und dann"));
        assert!(n(Some('!'), "3 Punkte"));
        assert!(n(Some(','), "aber"));
        assert!(n(Some(')'), "Ende"));
        assert!(n(Some('”'), "and"));
        assert!(n(Some('я'), "Привет"));
        assert!(n(Some('.'), "Élan"));
    }

    #[test]
    fn no_space_where_it_does_not_belong() {
        use super::needs_leading_space as n;
        // Unknown, or at the start of the field.
        assert!(!n(None, "Hallo"));
        // Whitespace before the caret.
        for c in [' ', '\n', '\t', '\u{a0}'] {
            assert!(!n(Some(c), "Hallo"), "{c:?}");
        }
        // Opening brackets and quotes.
        for c in ['(', '[', '{', '"', '\'', '„', '“', '«', '¿', '¡', '「'] {
            assert!(!n(Some(c), "Hallo"), "{c:?}");
        }
        // The text starts with punctuation or whitespace: never a space before it.
        for t in [
            ", und", ". Weiter", "!", "?", ")", ":-)", " schon", "\nNeu", "…",
        ] {
            assert!(!n(Some('t'), t), "{t:?}");
        }
        // Empty text.
        assert!(!n(Some('t'), ""));
        // Scripts without spaces.
        assert!(!n(Some('。'), "我们"));
        assert!(!n(Some('好'), "我们"));
        assert!(!n(Some('a'), "我们"));
        assert!(!n(Some('ก'), "ครับ"));
        assert!(!n(Some('す'), "今日"));
    }

    #[test]
    fn paste_key_defaults_to_ansi_v() {
        assert_eq!(super::paste_keycode(), 9);
    }
}
