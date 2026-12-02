//! What the user is dictating into: the frontmost app, its category, the
//! selected text (command mode, opt-in) and whether a password field has
//! focus (secure input), in which case Sayglyph never inserts.

use serde::Serialize;

use crate::settings::{Category, Settings};

#[derive(Debug, Clone, Default, Serialize)]
pub struct AppInfo {
    pub bundle_id: Option<String>,
    pub name: Option<String>,
}

/// Built-in categories by bundle id (prefix match). Users override per app.
const KNOWN: &[(&str, Category)] = &[
    ("com.apple.mail", Category::Email),
    ("com.microsoft.Outlook", Category::Email),
    ("com.readdle.smartemail", Category::Email),
    ("com.superhuman", Category::Email),
    ("it.bloop.airmail", Category::Email),
    ("com.mimestream", Category::Email),
    ("org.mozilla.thunderbird", Category::Email),
    ("com.tinyspeck.slackmacgap", Category::Work),
    ("com.microsoft.teams", Category::Work),
    ("notion.id", Category::Work),
    ("com.linear", Category::Work),
    ("com.atlassian", Category::Work),
    ("com.microsoft.Word", Category::Work),
    ("com.microsoft.Powerpoint", Category::Work),
    ("com.microsoft.Excel", Category::Work),
    ("com.apple.iWork", Category::Work),
    ("com.google.Chrome", Category::Other),
    ("com.apple.MobileSMS", Category::Personal),
    ("net.whatsapp.WhatsApp", Category::Personal),
    ("WhatsApp", Category::Personal),
    ("ru.keepcoder.Telegram", Category::Personal),
    ("org.whispersystems.signal-desktop", Category::Personal),
    ("com.hnc.Discord", Category::Personal),
    ("com.facebook.archon", Category::Personal),
    ("com.apple.dt.Xcode", Category::Code),
    ("com.microsoft.VSCode", Category::Code),
    ("com.todesktop.230313mzl4w4u92", Category::Code),
    ("dev.zed.Zed", Category::Code),
    ("com.jetbrains", Category::Code),
    ("com.sublimetext", Category::Code),
    ("com.apple.Terminal", Category::Code),
    ("com.googlecode.iterm2", Category::Code),
    ("dev.warp.Warp", Category::Code),
    ("com.mitchellh.ghostty", Category::Code),
    ("net.kovidgoyal.kitty", Category::Code),
    ("io.alacritty", Category::Code),
    ("dev.sayglyph", Category::Other),
];

/// Windows executables and Linux window classes (`WM_CLASS`), which stand in
/// for the bundle id there. Exact match, case-insensitive.
const KNOWN_PC: &[(&str, Category)] = &[
    ("outlook.exe", Category::Email),
    ("olk.exe", Category::Email),
    ("thunderbird.exe", Category::Email),
    ("thunderbird", Category::Email),
    ("thunderbird-esr", Category::Email),
    ("evolution", Category::Email),
    ("geary", Category::Email),
    ("org.gnome.geary", Category::Email),
    ("slack.exe", Category::Work),
    ("slack", Category::Work),
    ("ms-teams.exe", Category::Work),
    ("teams.exe", Category::Work),
    ("teams-for-linux", Category::Work),
    ("notion.exe", Category::Work),
    ("winword.exe", Category::Work),
    ("powerpnt.exe", Category::Work),
    ("excel.exe", Category::Work),
    ("onenote.exe", Category::Work),
    ("libreoffice", Category::Work),
    ("soffice", Category::Work),
    ("whatsapp.exe", Category::Personal),
    ("whatsapp", Category::Personal),
    ("telegram.exe", Category::Personal),
    ("telegramdesktop", Category::Personal),
    ("signal.exe", Category::Personal),
    ("signal", Category::Personal),
    ("discord.exe", Category::Personal),
    ("discord", Category::Personal),
    ("code.exe", Category::Code),
    ("code", Category::Code),
    ("code - oss", Category::Code),
    ("vscodium", Category::Code),
    ("cursor.exe", Category::Code),
    ("cursor", Category::Code),
    ("zed.exe", Category::Code),
    ("zed", Category::Code),
    ("dev.zed.zed", Category::Code),
    ("sublime_text.exe", Category::Code),
    ("sublime_text", Category::Code),
    ("idea64.exe", Category::Code),
    ("pycharm64.exe", Category::Code),
    ("rustrover64.exe", Category::Code),
    ("webstorm64.exe", Category::Code),
    ("windowsterminal.exe", Category::Code),
    ("cmd.exe", Category::Code),
    ("powershell.exe", Category::Code),
    ("pwsh.exe", Category::Code),
    ("gnome-terminal", Category::Code),
    ("gnome-terminal-server", Category::Code),
    ("org.gnome.ptyxis", Category::Code),
    ("org.gnome.console", Category::Code),
    ("konsole", Category::Code),
    ("xterm", Category::Code),
    ("alacritty", Category::Code),
    ("kitty", Category::Code),
    ("wezterm", Category::Code),
    ("org.wezfurlong.wezterm", Category::Code),
    ("foot", Category::Code),
    ("ghostty", Category::Code),
    ("com.mitchellh.ghostty", Category::Code),
    ("tilix", Category::Code),
    ("sayglyph.exe", Category::Other),
    ("sayglyph", Category::Other),
];

pub fn category_for(bundle_id: Option<&str>, settings: &Settings) -> Category {
    let Some(id) = bundle_id else {
        return Category::Other;
    };
    if let Some(c) = settings.app_categories.get(id) {
        return *c;
    }
    if let Some((_, c)) = KNOWN_PC.iter().find(|(n, _)| id.eq_ignore_ascii_case(n)) {
        return *c;
    }
    // JetBrains IDEs on Linux: "jetbrains-idea", "jetbrains-rustrover" …
    if id.starts_with("jetbrains-") {
        return Category::Code;
    }
    KNOWN
        .iter()
        .find(|(prefix, _)| id.starts_with(prefix))
        .map_or(Category::Other, |(_, c)| *c)
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::c_void;

    use core_foundation::base::{CFRelease, CFTypeRef, TCFType};
    use core_foundation::string::{CFString, CFStringRef};
    use objc2_app_kit::NSWorkspace;

    use super::AppInfo;

    type AXUIElementRef = *const c_void;

    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXIsProcessTrusted() -> bool;
        fn AXUIElementCreateSystemWide() -> AXUIElementRef;
        fn AXUIElementCopyAttributeValue(
            element: AXUIElementRef,
            attribute: CFStringRef,
            value: *mut CFTypeRef,
        ) -> i32;
        fn AXUIElementSetAttributeValue(
            element: AXUIElementRef,
            attribute: CFStringRef,
            value: CFTypeRef,
        ) -> i32;
        fn AXUIElementSetMessagingTimeout(element: AXUIElementRef, timeout: f32) -> i32;
        fn AXUIElementCopyParameterizedAttributeValue(
            element: AXUIElementRef,
            attribute: CFStringRef,
            parameter: CFTypeRef,
            value: *mut CFTypeRef,
        ) -> i32;
        fn AXValueCreate(the_type: u32, value_ptr: *const c_void) -> CFTypeRef;
        fn AXValueGetValue(value: CFTypeRef, the_type: u32, value_ptr: *mut c_void) -> bool;
    }

    /// `kAXValueCFRangeType`.
    const AX_VALUE_CF_RANGE: u32 = 4;

    /// `CFRange`: location and length in UTF-16 code units.
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct CfRange {
        location: isize,
        length: isize,
    }

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn IsSecureEventInputEnabled() -> bool;
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGPreflightListenEventAccess() -> bool;
        fn CGRequestListenEventAccess() -> bool;
    }

    pub fn frontmost_app() -> AppInfo {
        let ws = NSWorkspace::sharedWorkspace();
        match ws.frontmostApplication() {
            Some(app) => AppInfo {
                bundle_id: app.bundleIdentifier().map(|s| s.to_string()),
                name: app.localizedName().map(|s| s.to_string()),
            },
            None => AppInfo::default(),
        }
    }

    pub fn accessibility_trusted() -> bool {
        unsafe { AXIsProcessTrusted() }
    }

    /// Shows the system prompt that lists Sayglyph under Accessibility.
    pub fn request_accessibility() -> bool {
        use core_foundation::boolean::CFBoolean;
        use core_foundation::dictionary::CFDictionary;
        #[link(name = "ApplicationServices", kind = "framework")]
        unsafe extern "C" {
            fn AXIsProcessTrustedWithOptions(
                options: core_foundation::dictionary::CFDictionaryRef,
            ) -> bool;
        }
        let key = CFString::new("AXTrustedCheckOptionPrompt");
        let opts = CFDictionary::from_CFType_pairs(&[(
            key.as_CFType(),
            CFBoolean::true_value().as_CFType(),
        )]);
        unsafe { AXIsProcessTrustedWithOptions(opts.as_concrete_TypeRef()) }
    }

    /// Regular (Dock) apps that are running, for per-app styles.
    pub fn running_apps() -> Vec<AppInfo> {
        use objc2_app_kit::NSApplicationActivationPolicy;
        let ws = NSWorkspace::sharedWorkspace();
        let mut v: Vec<AppInfo> = ws
            .runningApplications()
            .iter()
            .filter(|a| a.activationPolicy() == NSApplicationActivationPolicy::Regular)
            .map(|a| AppInfo {
                bundle_id: a.bundleIdentifier().map(|s| s.to_string()),
                name: a.localizedName().map(|s| s.to_string()),
            })
            .filter(|a| a.bundle_id.is_some())
            .collect();
        v.sort_by_key(|a| a.name.clone().unwrap_or_default().to_lowercase());
        v.dedup_by(|a, b| a.bundle_id == b.bundle_id);
        v
    }

    pub fn input_monitoring_granted() -> bool {
        unsafe { CGPreflightListenEventAccess() }
    }

    pub fn request_input_monitoring() -> bool {
        unsafe { CGRequestListenEventAccess() }
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGSessionCopyCurrentDictionary() -> core_foundation::dictionary::CFDictionaryRef;
    }

    /// Process that currently holds secure keyboard input, if any.
    fn secure_input_pid() -> Option<i32> {
        use core_foundation::dictionary::CFDictionary;
        use core_foundation::number::CFNumber;
        let raw = unsafe { CGSessionCopyCurrentDictionary() };
        if raw.is_null() {
            return None;
        }
        let dict: CFDictionary<CFString, core_foundation::base::CFType> =
            unsafe { CFDictionary::wrap_under_create_rule(raw) };
        dict.find(CFString::new("kCGSSessionSecureInputPID"))
            .and_then(|v| v.downcast::<CFNumber>())
            .and_then(|n| n.to_i32())
    }

    /// True if the screen is locked (the login window owns the session).
    pub fn screen_locked() -> bool {
        use core_foundation::dictionary::CFDictionary;
        let raw = unsafe { CGSessionCopyCurrentDictionary() };
        if raw.is_null() {
            return true;
        }
        let dict: CFDictionary<CFString, core_foundation::base::CFType> =
            unsafe { CFDictionary::wrap_under_create_rule(raw) };
        dict.find(CFString::new("CGSSessionScreenIsLocked"))
            .and_then(|v| v.downcast::<core_foundation::boolean::CFBoolean>())
            .is_some_and(|b| b.into())
    }

    /// True when typing now would go into a password field: the focused
    /// element is a secure text field, the screen is locked, or secure input
    /// is held by the login window or the frontmost app.
    pub fn secure_input_active() -> bool {
        if screen_locked() {
            return true;
        }
        if let Some(el) = focused_element() {
            let sub = copy_attr(el, "AXSubrole");
            unsafe { CFRelease(el) };
            if let Some(v) = sub {
                let s = unsafe { CFString::wrap_under_create_rule(v as CFStringRef) };
                if s == CFString::from_static_string("AXSecureTextField") {
                    return true;
                }
            }
        }
        if !unsafe { IsSecureEventInputEnabled() } {
            return false;
        }
        let Some(pid) = secure_input_pid() else {
            return true;
        };
        let front = NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .map(|a| a.processIdentifier());
        front == Some(pid) || is_loginwindow(pid)
    }

    fn is_loginwindow(pid: i32) -> bool {
        std::process::Command::new("/bin/ps")
            .args(["-o", "comm=", "-p", &pid.to_string()])
            .output()
            .is_ok_and(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .trim()
                    .ends_with("/loginwindow")
            })
    }

    fn copy_attr(element: AXUIElementRef, name: &str) -> Option<CFTypeRef> {
        let attr = CFString::new(name);
        let mut value: CFTypeRef = std::ptr::null();
        let err = unsafe {
            AXUIElementCopyAttributeValue(element, attr.as_concrete_TypeRef(), &mut value)
        };
        (err == 0 && !value.is_null()).then_some(value)
    }

    fn focused_element() -> Option<AXUIElementRef> {
        if !accessibility_trusted() {
            return None;
        }
        let system = unsafe { AXUIElementCreateSystemWide() };
        unsafe { AXUIElementSetMessagingTimeout(system, 0.25) };
        let focused = copy_attr(system, "AXFocusedUIElement");
        unsafe { CFRelease(system) };
        focused
    }

    /// Selected text of the focused element, if the app exposes it.
    pub fn selected_text() -> Option<String> {
        let el = focused_element()?;
        let value = copy_attr(el, "AXSelectedText");
        unsafe { CFRelease(el) };
        let value = value?;
        let s = unsafe { CFString::wrap_under_create_rule(value as CFStringRef) };
        let text = s.to_string();
        (!text.is_empty()).then_some(text)
    }

    /// The character just before the caret (or before the selection) in the
    /// focused text element, for smart spacing. `None` at the start of the
    /// text, in a password field, and whenever the app does not tell.
    ///
    /// Accessibility only: these calls are safe on any thread (the engine
    /// worker calls this), unlike the Text Input Sources API.
    pub fn char_before_caret() -> Option<char> {
        let el = focused_element()?;
        let c = char_before_caret_of(el);
        unsafe { CFRelease(el) };
        c
    }

    fn char_before_caret_of(el: AXUIElementRef) -> Option<char> {
        if let Some(v) = copy_attr(el, "AXSubrole") {
            let s = unsafe { CFString::wrap_under_create_rule(v as CFStringRef) };
            if s == CFString::from_static_string("AXSecureTextField") {
                return None;
            }
        }
        let range = copy_attr(el, "AXSelectedTextRange")?;
        let mut r = CfRange::default();
        let ok = unsafe {
            AXValueGetValue(
                range,
                AX_VALUE_CF_RANGE,
                (&mut r as *mut CfRange).cast::<c_void>(),
            )
        };
        unsafe { CFRelease(range) };
        if !ok || r.location <= 0 {
            return None;
        }
        // Two UTF-16 units, so a character outside the BMP (a surrogate
        // pair) comes back whole; the last character is the one we want.
        let start = (r.location - 2).max(0);
        let want = CfRange {
            location: start,
            length: r.location - start,
        };
        if let Some(s) = string_for_range(el, want) {
            return s.chars().last();
        }
        // Fallback: the whole value, cut at the caret.
        let value = copy_attr(el, "AXValue")?;
        let cf = unsafe { core_foundation::base::CFType::wrap_under_create_rule(value) };
        let text = cf.downcast::<CFString>()?.to_string();
        let units: Vec<u16> = text.encode_utf16().take(r.location as usize).collect();
        if units.len() < r.location as usize {
            return None;
        }
        char::decode_utf16(units[start as usize..].iter().copied())
            .filter_map(Result::ok)
            .last()
    }

    fn string_for_range(el: AXUIElementRef, range: CfRange) -> Option<String> {
        let param = unsafe {
            AXValueCreate(
                AX_VALUE_CF_RANGE,
                (&range as *const CfRange).cast::<c_void>(),
            )
        };
        if param.is_null() {
            return None;
        }
        let attr = CFString::new("AXStringForRange");
        let mut value: CFTypeRef = std::ptr::null();
        let err = unsafe {
            AXUIElementCopyParameterizedAttributeValue(
                el,
                attr.as_concrete_TypeRef(),
                param,
                &mut value,
            )
        };
        unsafe { CFRelease(param) };
        if err != 0 || value.is_null() {
            return None;
        }
        let cf = unsafe { core_foundation::base::CFType::wrap_under_create_rule(value) };
        let s = cf.downcast::<CFString>()?.to_string();
        (!s.is_empty()).then_some(s)
    }

    /// Full text of the focused element (end-to-end tests read back what
    /// was inserted).
    pub fn focused_value() -> Option<String> {
        let el = focused_element()?;
        let value = copy_attr(el, "AXValue");
        unsafe { CFRelease(el) };
        let value = value?;
        let s = unsafe { CFString::wrap_under_create_rule(value as CFStringRef) };
        Some(s.to_string())
    }

    fn is_secure(el: AXUIElementRef) -> bool {
        copy_attr(el, "AXSubrole").is_some_and(|v| {
            let s = unsafe { CFString::wrap_under_create_rule(v as CFStringRef) };
            s == CFString::from_static_string("AXSecureTextField")
        })
    }

    fn string_attr(el: AXUIElementRef, name: &str) -> Option<String> {
        let value = copy_attr(el, name)?;
        let cf = unsafe { core_foundation::base::CFType::wrap_under_create_rule(value) };
        Some(cf.downcast::<CFString>()?.to_string())
    }

    fn number_attr(el: AXUIElementRef, name: &str) -> Option<i64> {
        let value = copy_attr(el, name)?;
        let cf = unsafe { core_foundation::base::CFType::wrap_under_create_rule(value) };
        cf.downcast::<core_foundation::number::CFNumber>()?.to_i64()
    }

    /// Text of the focused field for the learning dictionary: `None` for a
    /// password field, without a text value, or above `max_chars` (UTF-16
    /// units; checked before the text is copied).
    pub fn focused_text(max_chars: usize) -> Option<String> {
        let el = focused_element()?;
        let text = (|| {
            if is_secure(el) {
                return None;
            }
            if number_attr(el, "AXNumberOfCharacters").is_some_and(|n| n as usize > max_chars) {
                return None;
            }
            let text = string_attr(el, "AXValue")?;
            (text.encode_utf16().count() <= max_chars).then_some(text)
        })();
        unsafe { CFRelease(el) };
        text
    }

    /// Up to `max_chars` UTF-16 units before the caret (or the selection) in
    /// the focused field, for hints. `None` in a password field and when the
    /// app does not tell.
    pub fn text_before_caret(max_chars: usize) -> Option<String> {
        let el = focused_element()?;
        let text = (|| {
            if is_secure(el) {
                return None;
            }
            let range = copy_attr(el, "AXSelectedTextRange")?;
            let mut r = CfRange::default();
            let ok = unsafe {
                AXValueGetValue(
                    range,
                    AX_VALUE_CF_RANGE,
                    (&mut r as *mut CfRange).cast::<c_void>(),
                )
            };
            unsafe { CFRelease(range) };
            if !ok || r.location <= 0 {
                return None;
            }
            let start = (r.location - max_chars as isize).max(0);
            string_for_range(
                el,
                CfRange {
                    location: start,
                    length: r.location - start,
                },
            )
        })();
        unsafe { CFRelease(el) };
        text
    }

    /// Replaces the selection (or inserts at the caret) through
    /// Accessibility, without touching the clipboard. Returns false if the
    /// app does not support it.
    pub fn insert_via_accessibility(text: &str) -> bool {
        let Some(el) = focused_element() else {
            return false;
        };
        let attr = CFString::new("AXSelectedText");
        let value = CFString::new(text);
        let err = unsafe {
            AXUIElementSetAttributeValue(el, attr.as_concrete_TypeRef(), value.as_CFTypeRef())
        };
        unsafe { CFRelease(el) };
        err == 0
    }
}

#[cfg(target_os = "macos")]
pub use mac::*;

/// Whether this platform can read the focused field's text (learning
/// dictionary, hints from the field): Accessibility on macOS, UI Automation
/// on Windows. Linux would need AT-SPI, which is not used.
pub const FIELD_READABLE: bool = cfg!(any(target_os = "macos", windows));

#[cfg(windows)]
#[path = "context_win.rs"]
mod win;
#[cfg(windows)]
pub use win::*;

#[cfg(target_os = "linux")]
#[path = "context_linux.rs"]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
mod other {
    use super::AppInfo;
    pub fn frontmost_app() -> AppInfo {
        AppInfo::default()
    }
    pub fn accessibility_trusted() -> bool {
        false
    }
    pub fn request_accessibility() -> bool {
        false
    }
    pub fn running_apps() -> Vec<AppInfo> {
        Vec::new()
    }
    pub fn input_monitoring_granted() -> bool {
        false
    }
    pub fn request_input_monitoring() -> bool {
        false
    }
    pub fn secure_input_active() -> bool {
        false
    }
    pub fn screen_locked() -> bool {
        false
    }
    pub fn selected_text() -> Option<String> {
        None
    }
    pub fn insert_via_accessibility(_: &str) -> bool {
        false
    }
    pub fn focused_value() -> Option<String> {
        None
    }
    pub fn char_before_caret() -> Option<char> {
        None
    }
    pub fn focused_text(_: usize) -> Option<String> {
        None
    }
    pub fn text_before_caret(_: usize) -> Option<String> {
        None
    }
}

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
pub use other::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_by_bundle_id_and_override() {
        let mut s = Settings::default();
        assert_eq!(category_for(Some("com.apple.mail"), &s), Category::Email);
        assert_eq!(
            category_for(Some("com.jetbrains.intellij"), &s),
            Category::Code
        );
        assert_eq!(
            category_for(Some("com.example.unknown"), &s),
            Category::Other
        );
        assert_eq!(category_for(None, &s), Category::Other);
        s.app_categories
            .insert("com.apple.mail".into(), Category::Personal);
        assert_eq!(category_for(Some("com.apple.mail"), &s), Category::Personal);
    }

    #[test]
    fn categories_of_windows_and_linux_apps() {
        let s = Settings::default();
        assert_eq!(category_for(Some("outlook.exe"), &s), Category::Email);
        assert_eq!(category_for(Some("Code.exe"), &s), Category::Code);
        assert_eq!(category_for(Some("slack"), &s), Category::Work);
        assert_eq!(category_for(Some("jetbrains-idea"), &s), Category::Code);
        assert_eq!(category_for(Some("firefox"), &s), Category::Other);
        // "code" is not a prefix rule: "codeblocks" stays unknown.
        assert_eq!(category_for(Some("codeblocks"), &s), Category::Other);
    }
}
