//! Windows: the foreground app (its executable name stands in for the
//! bundle id), the locked or secure desktop, and the focused element through
//! UI Automation: password fields (`IsPassword`), the selected text, the
//! character before the caret and the text of the focused field (learning
//! dictionary, hints from the field).

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS, GetUserObjectInformationW,
    OpenInputDesktop, UOI_NAME,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomation2, IUIAutomationTextPattern, IUIAutomationTextRange,
    IUIAutomationValuePattern, TextPatternRangeEndpoint_End, TextPatternRangeEndpoint_Start,
    TextUnit_Character, UIA_TextPatternId, UIA_ValuePatternId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GWL_EXSTYLE, GetForegroundWindow, GetWindow, GetWindowLongW,
    GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible, WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, Interface, PWSTR};

use super::AppInfo;

fn exe_of_window(hwnd: HWND) -> Option<String> {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid == 0 {
        return None;
    }
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
    };
    let _ = unsafe { windows::Win32::Foundation::CloseHandle(process) };
    ok.ok()?;
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    std::path::Path::new(&path)
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
}

fn app_info(exe: String) -> AppInfo {
    let stem = exe.strip_suffix(".exe").unwrap_or(&exe);
    let mut name: Vec<char> = stem.chars().collect();
    if let Some(c) = name.first_mut() {
        *c = c.to_ascii_uppercase();
    }
    AppInfo {
        name: Some(name.into_iter().collect()),
        bundle_id: Some(exe),
    }
}

pub fn frontmost_app() -> AppInfo {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_invalid() {
        return AppInfo::default();
    }
    exe_of_window(hwnd).map(app_info).unwrap_or_default()
}

/// Windows needs no permission for the keyboard hook or for UI Automation.
pub fn accessibility_trusted() -> bool {
    true
}
pub fn request_accessibility() -> bool {
    true
}
pub fn input_monitoring_granted() -> bool {
    true
}
pub fn request_input_monitoring() -> bool {
    true
}

/// Apps with a normal top-level window, for per-app styles.
pub fn running_apps() -> Vec<AppInfo> {
    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` is the address of the Vec passed below, alive for
        // the duration of EnumWindows.
        let list = unsafe { &mut *(data.0 as *mut Vec<HWND>) };
        let visible = unsafe { IsWindowVisible(hwnd) }.as_bool();
        let owned = unsafe { GetWindow(hwnd, GW_OWNER) }.is_ok_and(|o| !o.is_invalid());
        let tool = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32 & WS_EX_TOOLWINDOW.0 != 0;
        let titled = unsafe { GetWindowTextLengthW(hwnd) } > 0;
        if visible && !owned && !tool && titled {
            list.push(hwnd);
        }
        true.into()
    }
    let mut windows: Vec<HWND> = Vec::new();
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut windows as *mut Vec<HWND> as isize)) };
    let mut v: Vec<AppInfo> = windows
        .into_iter()
        .filter_map(exe_of_window)
        .filter(|e| e != "explorer.exe" && e != "applicationframehost.exe")
        .map(app_info)
        .collect();
    v.sort_by_key(|a| a.name.clone().unwrap_or_default().to_lowercase());
    v.dedup_by(|a, b| a.bundle_id == b.bundle_id);
    v
}

/// True while the lock screen, the sign-in screen, a UAC prompt or the
/// Ctrl+Alt+Del screen has the input: the input desktop is then not the
/// user's "Default" desktop, or cannot even be opened.
pub fn screen_locked() -> bool {
    let Ok(desk) =
        (unsafe { OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) })
    else {
        return true;
    };
    let mut buf = [0u16; 64];
    let mut needed = 0u32;
    let ok = unsafe {
        GetUserObjectInformationW(
            windows::Win32::Foundation::HANDLE(desk.0),
            UOI_NAME,
            Some(buf.as_mut_ptr().cast()),
            (buf.len() * 2) as u32,
            Some(&mut needed),
        )
    };
    let _ = unsafe { CloseDesktop(desk) };
    if ok.is_err() {
        return true;
    }
    let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    !String::from_utf16_lossy(&buf[..len]).eq_ignore_ascii_case("Default")
}

thread_local! {
    /// UI Automation for this thread (COM is initialised once per thread).
    static UIA: Option<IUIAutomation> = unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let uia: Option<IUIAutomation> =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok();
        // A hung app must not stall the dictation: 250 ms, like the Mac.
        if let Some(u2) = uia.as_ref().and_then(|u| u.cast::<IUIAutomation2>().ok()) {
            let _ = u2.SetConnectionTimeout(250);
            let _ = u2.SetTransactionTimeout(250);
        }
        uia
    };
}

fn with_focused<T>(
    f: impl FnOnce(&windows::Win32::UI::Accessibility::IUIAutomationElement) -> Option<T>,
) -> Option<T> {
    UIA.with(|u| {
        let uia = u.as_ref()?;
        let el = unsafe { uia.GetFocusedElement() }.ok()?;
        f(&el)
    })
}

/// True when typing now would go into a password field, or the screen is
/// locked.
pub fn secure_input_active() -> bool {
    if screen_locked() {
        return true;
    }
    with_focused(|el| unsafe { el.CurrentIsPassword() }.ok().map(|b| b.as_bool())).unwrap_or(false)
}

fn selection() -> Option<IUIAutomationTextRange> {
    with_focused(|el| {
        if unsafe { el.CurrentIsPassword() }.is_ok_and(|b| b.as_bool()) {
            return None;
        }
        let pattern: IUIAutomationTextPattern =
            unsafe { el.GetCurrentPatternAs(UIA_TextPatternId) }.ok()?;
        let ranges = unsafe { pattern.GetSelection() }.ok()?;
        if unsafe { ranges.Length() }.ok()? < 1 {
            return None;
        }
        unsafe { ranges.GetElement(0) }.ok()
    })
}

pub fn selected_text() -> Option<String> {
    let range = selection()?;
    let text = unsafe { range.GetText(-1) }.ok()?.to_string();
    (!text.is_empty()).then_some(text)
}

/// The character before the caret (start of the selection), for smart
/// spacing. `None` at the start of the text or when the app does not tell.
pub fn char_before_caret() -> Option<char> {
    let sel = selection()?;
    let r = unsafe { sel.Clone() }.ok()?;
    unsafe {
        r.MoveEndpointByRange(
            TextPatternRangeEndpoint_End,
            &sel,
            TextPatternRangeEndpoint_Start,
        )
    }
    .ok()?;
    let moved =
        unsafe { r.MoveEndpointByUnit(TextPatternRangeEndpoint_Start, TextUnit_Character, -1) }
            .ok()?;
    if moved == 0 {
        return None;
    }
    unsafe { r.GetText(4) }.ok()?.to_string().chars().last()
}

pub fn insert_via_accessibility(_: &str) -> bool {
    false
}

pub fn focused_value() -> Option<String> {
    None
}

/// Text of the focused field for the learning dictionary: `None` for a
/// password field, without text, or above `max_chars`. Text pattern first
/// (rich edits, browsers), value pattern for simple edit controls.
pub fn focused_text(max_chars: usize) -> Option<String> {
    let limit = i32::try_from(max_chars.saturating_add(1)).unwrap_or(i32::MAX);
    with_focused(|el| {
        // Unknown counts as a password field.
        let password = unsafe { el.CurrentIsPassword() }.ok();
        if password.is_none_or(|b| b.as_bool()) {
            return None;
        }
        let text = unsafe { el.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) }
            .ok()
            .and_then(|p| unsafe { p.DocumentRange() }.ok())
            .and_then(|r| unsafe { r.GetText(limit) }.ok())
            .map(|b| b.to_string())
            .or_else(|| {
                unsafe { el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) }
                    .ok()
                    .and_then(|p| unsafe { p.CurrentValue() }.ok())
                    .map(|b| b.to_string())
            })?;
        (text.encode_utf16().count() <= max_chars).then_some(text)
    })
}

/// Up to `max_chars` characters before the caret (start of the selection)
/// in the focused field, for hints. `None` in a password field.
pub fn text_before_caret(max_chars: usize) -> Option<String> {
    let sel = selection()?;
    let r = unsafe { sel.Clone() }.ok()?;
    unsafe {
        r.MoveEndpointByRange(
            TextPatternRangeEndpoint_End,
            &sel,
            TextPatternRangeEndpoint_Start,
        )
    }
    .ok()?;
    let count = i32::try_from(max_chars).unwrap_or(i32::MAX);
    let moved =
        unsafe { r.MoveEndpointByUnit(TextPatternRangeEndpoint_Start, TextUnit_Character, -count) }
            .ok()?;
    if moved == 0 {
        return None;
    }
    let text = unsafe { r.GetText(count) }.ok()?.to_string();
    (!text.is_empty()).then_some(text)
}

/// "Let desktop apps access your microphone" and the switches above it:
/// `Some(false)` when Windows blocks the microphone for the device, the user
/// or desktop apps, `None` when the settings are not there (older Windows).
pub fn microphone_consent() -> Option<bool> {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW,
    };
    use windows::core::HSTRING;

    const BASE: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";
    let read = |root: HKEY, key: &str| -> Option<String> {
        let (k, n) = (HSTRING::from(key), HSTRING::from("Value"));
        let mut buf = [0u16; 32];
        let mut size = (buf.len() * 2) as u32;
        unsafe {
            RegGetValueW(
                root,
                &k,
                &n,
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut size),
            )
        }
        .ok()
        .ok()?;
        let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]))
    };
    let non_packaged = format!(r"{BASE}\NonPackaged");
    let mut known = false;
    for (root, key) in [
        (HKEY_LOCAL_MACHINE, BASE),
        (HKEY_CURRENT_USER, BASE),
        (HKEY_CURRENT_USER, non_packaged.as_str()),
    ] {
        if let Some(v) = read(root, key) {
            known = true;
            if v.eq_ignore_ascii_case("Deny") {
                return Some(false);
            }
        }
    }
    known.then_some(true)
}
