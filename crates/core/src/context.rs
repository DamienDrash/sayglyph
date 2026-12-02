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

pub fn category_for(bundle_id: Option<&str>, settings: &Settings) -> Category {
    let Some(id) = bundle_id else {
        return Category::Other;
    };
    if let Some(c) = settings.app_categories.get(id) {
        return *c;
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

    pub fn input_monitoring_granted() -> bool {
        unsafe { CGPreflightListenEventAccess() }
    }

    pub fn request_input_monitoring() -> bool {
        unsafe { CGRequestListenEventAccess() }
    }

    pub fn secure_input_active() -> bool {
        unsafe { IsSecureEventInputEnabled() }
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

#[cfg(not(target_os = "macos"))]
mod other {
    use super::AppInfo;
    pub fn frontmost_app() -> AppInfo {
        AppInfo::default()
    }
    pub fn accessibility_trusted() -> bool {
        false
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
    pub fn selected_text() -> Option<String> {
        None
    }
    pub fn insert_via_accessibility(_: &str) -> bool {
        false
    }
}

#[cfg(not(target_os = "macos"))]
pub use other::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_by_bundle_id_and_override() {
        let mut s = Settings::default();
        assert_eq!(category_for(Some("com.apple.mail"), &s), Category::Email);
        assert_eq!(category_for(Some("com.jetbrains.intellij"), &s), Category::Code);
        assert_eq!(category_for(Some("com.example.unknown"), &s), Category::Other);
        assert_eq!(category_for(None, &s), Category::Other);
        s.app_categories.insert("com.apple.mail".into(), Category::Personal);
        assert_eq!(category_for(Some("com.apple.mail"), &s), Category::Personal);
    }
}
