//! The recording indicator window (`overlay`): where it goes and how it sits.
//!
//! The window has one fixed size; the pill grows and shrinks inside it, so
//! nothing is resized per frame. With the default position it hangs from the
//! top edge of the screen under the pointer, centred on the MacBook notch, so
//! the pill looks like the notch itself growing. Screens without a notch get
//! it at the top centre just below the menu bar; "bottom" keeps the old place
//! above the Dock.
//!
//! On macOS the window sits at the screen-saver level, above the menu bar and
//! above the notch overlays other apps draw (a lower level got covered),
//! joins every Space and full-screen apps, never becomes key and lets every
//! click through. State changes that matter after the fact (inserted, copied,
//! an error) are announced to VoiceOver from here, because an unfocused panel
//! is not read reliably.
//!
//! Windows and Linux have no notch: the pill sits at the top centre of the
//! monitor under the pointer, below panels that reserve the top edge (the
//! work area), always on top, never focused, click-through (`place_pc`).
//! On Wayland the compositor decides where windows go; the pill appears
//! wherever it puts it (usually the centre).

use sayglyph_core::settings::OverlayPosition;
use serde::Serialize;

/// Window size in points: room for the widest pill (long labels, the rim
/// light) and the droplet bud below it.
pub const OVERLAY_W: f64 = 560.0;
pub const OVERLAY_H: f64 = 120.0;

/// Head row height on screens without a notch (the ears hold the glyphs).
const HEAD_H: f64 = 32.0;
/// Width of the empty middle of the head row on screens without a notch.
const HEAD_GAP: f64 = 150.0;
/// Fallback notch width if the screen reports a notch but no side areas.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const NOTCH_W_FALLBACK: f64 = 200.0;

/// A rectangle in Cocoa screen coordinates (origin bottom left, points).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
impl Rect {
    fn max_x(&self) -> f64 {
        self.x + self.w
    }
    fn max_y(&self) -> f64 {
        self.y + self.h
    }
    fn mid_x(&self) -> f64 {
        self.x + self.w / 2.0
    }
    fn is_empty(&self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }
}

/// What the placement needs to know about one screen.
#[derive(Debug, Clone, Copy, Default)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub struct ScreenInfo {
    pub frame: Rect,
    pub visible: Rect,
    /// `safeAreaInsets.top`: the notch height, 0 without a notch.
    pub safe_top: f64,
    /// `auxiliaryTopLeftArea` and `auxiliaryTopRightArea`: the menu bar
    /// beside the notch (empty without a notch).
    pub aux_left: Rect,
    pub aux_right: Rect,
}

/// What the pill needs to draw itself; sent to the window as
/// `overlay-geometry`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Geometry {
    /// "notch": hangs from the top edge around the notch; "top": a floating
    /// pill below the menu bar; "bottom": a floating pill above the Dock.
    pub kind: &'static str,
    /// Width and height of the notch (or of the empty head row).
    pub notch_w: f64,
    pub notch_h: f64,
}

/// Top left corner of the window (Cocoa coordinates) and the geometry.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn place(screen: &ScreenInfo, pos: OverlayPosition) -> (f64, f64, Geometry) {
    let f = screen.frame;
    if pos == OverlayPosition::Bottom {
        let v = screen.visible;
        let g = Geometry {
            kind: "bottom",
            notch_w: HEAD_GAP,
            notch_h: HEAD_H,
        };
        return (v.mid_x() - OVERLAY_W / 2.0, v.y + 12.0 + OVERLAY_H, g);
    }
    if screen.safe_top > 0.0 {
        let (cx, w) = if !screen.aux_left.is_empty() && !screen.aux_right.is_empty() {
            let left = screen.aux_left.max_x();
            let right = screen.aux_right.x;
            ((left + right) / 2.0, (right - left).max(0.0))
        } else {
            (f.mid_x(), NOTCH_W_FALLBACK)
        };
        let g = Geometry {
            kind: "notch",
            notch_w: w,
            notch_h: screen.safe_top,
        };
        return (cx - OVERLAY_W / 2.0, f.max_y(), g);
    }
    // No notch: just below the menu bar (0 if it hides itself).
    let menu_bar = (f.max_y() - screen.visible.max_y()).clamp(0.0, 60.0);
    let g = Geometry {
        kind: "top",
        notch_w: HEAD_GAP,
        notch_h: HEAD_H,
    };
    (f.mid_x() - OVERLAY_W / 2.0, f.max_y() - menu_bar - 6.0, g)
}

/// A rectangle in physical pixels, origin top left (Tauri monitors).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub struct PxRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Windows and Linux: top left corner of the window in physical pixels and
/// the geometry. `work` is the monitor minus task bar and panels; `scale` the
/// monitor's scale factor (the window size is in logical points).
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn place_pc(work: PxRect, scale: f64, pos: OverlayPosition) -> (f64, f64, Geometry) {
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let x = work.x + (work.w - OVERLAY_W * scale) / 2.0;
    if pos == OverlayPosition::Bottom {
        let g = Geometry {
            kind: "bottom",
            notch_w: HEAD_GAP,
            notch_h: HEAD_H,
        };
        let y = work.y + work.h - (OVERLAY_H + 12.0) * scale;
        return (x.round(), y.round(), g);
    }
    let g = Geometry {
        kind: "top",
        notch_w: HEAD_GAP,
        notch_h: HEAD_H,
    };
    (x.round(), (work.y + 6.0 * scale).round(), g)
}

#[cfg(target_os = "macos")]
mod mac {
    use objc2::MainThreadMarker;
    use objc2::runtime::AnyObject;
    use objc2_app_kit::{
        NSAccessibilityAnnouncementKey, NSAccessibilityAnnouncementRequestedNotification,
        NSAccessibilityPostNotificationWithUserInfo, NSAccessibilityPriorityKey,
        NSAccessibilityPriorityLevel, NSApplication, NSEvent, NSScreen, NSScreenSaverWindowLevel,
        NSWindow, NSWindowCollectionBehavior,
    };
    use objc2_foundation::{NSDictionary, NSNumber, NSPoint, NSRect, NSSize, NSString};
    use tauri::WebviewWindow;

    use super::{OVERLAY_H, OVERLAY_W, Rect, ScreenInfo};

    fn rect(r: NSRect) -> Rect {
        Rect {
            x: r.origin.x,
            y: r.origin.y,
            w: r.size.width,
            h: r.size.height,
        }
    }

    fn ns_window(w: &WebviewWindow) -> Option<&NSWindow> {
        let ptr = w.ns_window().ok()?;
        // SAFETY: Tauri hands out the window's own NSWindow, alive as long as `w`.
        (!ptr.is_null()).then(|| unsafe { &*ptr.cast::<NSWindow>() })
    }

    /// The screen under the mouse pointer, else the main screen. Main thread only.
    pub fn screen_under_cursor() -> Option<ScreenInfo> {
        let mtm = MainThreadMarker::new()?;
        let p = NSEvent::mouseLocation();
        let screens = NSScreen::screens(mtm);
        let screen = screens
            .iter()
            .find(|s| {
                let f = s.frame();
                p.x >= f.origin.x
                    && p.x < f.origin.x + f.size.width
                    && p.y >= f.origin.y
                    && p.y < f.origin.y + f.size.height
            })
            .or_else(|| NSScreen::mainScreen(mtm))?;
        Some(ScreenInfo {
            frame: rect(screen.frame()),
            visible: rect(screen.visibleFrame()),
            safe_top: screen.safeAreaInsets().top,
            aux_left: rect(screen.auxiliaryTopLeftArea()),
            aux_right: rect(screen.auxiliaryTopRightArea()),
        })
    }

    /// Above the menu bar, on every Space and over full-screen apps, never
    /// key, click-through. Applied again before every show, since nothing
    /// else may reset it in between.
    pub fn configure(w: &WebviewWindow) {
        if MainThreadMarker::new().is_none() {
            return;
        }
        let Some(ns) = ns_window(w) else { return };
        ns.setLevel(NSScreenSaverWindowLevel);
        ns.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        ns.setIgnoresMouseEvents(true);
        ns.setHidesOnDeactivate(false);
        ns.setHasShadow(false);
    }

    /// Moves the window (fixed size) so its top left corner is at (x, y)
    /// and orders it in front without activating Sayglyph.
    pub fn show_at(w: &WebviewWindow, x: f64, y: f64) {
        if MainThreadMarker::new().is_none() {
            return;
        }
        configure(w);
        let Some(ns) = ns_window(w) else { return };
        let frame = NSRect::new(
            NSPoint::new(x.round(), (y - OVERLAY_H).round()),
            NSSize::new(OVERLAY_W, OVERLAY_H),
        );
        ns.setFrame_display(frame, true);
        ns.orderFrontRegardless();
    }

    /// Asks VoiceOver (and other assistive apps) to read `text`. Main thread only.
    pub fn announce(text: &str) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        if text.is_empty() {
            return;
        }
        let app = NSApplication::sharedApplication(mtm);
        let message = NSString::from_str(text);
        let priority = NSNumber::numberWithInteger(NSAccessibilityPriorityLevel::High.0);
        // SAFETY: AppKit's constant keys and notification name; the
        // dictionary holds an NSString and an NSNumber as documented.
        unsafe {
            let info = NSDictionary::<NSString, AnyObject>::from_slices(
                &[NSAccessibilityAnnouncementKey, NSAccessibilityPriorityKey],
                &[&**message as &AnyObject, &**priority as &AnyObject],
            );
            NSAccessibilityPostNotificationWithUserInfo(
                &app,
                NSAccessibilityAnnouncementRequestedNotification,
                Some(&info),
            );
        }
    }
}

#[cfg(target_os = "macos")]
pub use mac::{announce, configure, screen_under_cursor, show_at};

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect { x, y, w, h }
    }

    /// 14" MacBook Pro: 1512×982 points, a 185 pt wide, 32 pt high notch.
    fn notched() -> ScreenInfo {
        ScreenInfo {
            frame: r(0.0, 0.0, 1512.0, 982.0),
            visible: r(0.0, 70.0, 1512.0, 880.0),
            safe_top: 32.0,
            aux_left: r(0.0, 950.0, 663.5, 32.0),
            aux_right: r(848.5, 950.0, 663.5, 32.0),
        }
    }

    #[test]
    fn hangs_from_the_notch() {
        let (x, y, g) = place(&notched(), OverlayPosition::Top);
        assert_eq!(g.kind, "notch");
        assert_eq!(g.notch_w, 185.0);
        assert_eq!(g.notch_h, 32.0);
        assert_eq!(x + OVERLAY_W / 2.0, 756.0, "centred on the notch");
        assert_eq!(y, 982.0, "top edge of the screen");
    }

    #[test]
    fn notch_on_a_second_screen_to_the_left() {
        let mut s = notched();
        for rect in [
            &mut s.frame,
            &mut s.visible,
            &mut s.aux_left,
            &mut s.aux_right,
        ] {
            rect.x -= 1512.0;
            rect.y += 200.0;
        }
        let (x, y, g) = place(&s, OverlayPosition::Top);
        assert_eq!(g.kind, "notch");
        assert_eq!(x + OVERLAY_W / 2.0, 756.0 - 1512.0);
        assert_eq!(y, 1182.0);
    }

    #[test]
    fn without_a_notch_below_the_menu_bar() {
        let s = ScreenInfo {
            frame: r(1512.0, 0.0, 2560.0, 1440.0),
            visible: r(1512.0, 0.0, 2560.0, 1415.0),
            ..Default::default()
        };
        let (x, y, g) = place(&s, OverlayPosition::Top);
        assert_eq!(g.kind, "top");
        assert_eq!(x + OVERLAY_W / 2.0, 1512.0 + 1280.0);
        assert_eq!(y, 1440.0 - 25.0 - 6.0);
    }

    #[test]
    fn pc_top_centre_of_the_work_area() {
        // 1920×1080 at 150 %, a 48 px task bar at the bottom.
        let work = PxRect {
            x: 0.0,
            y: 0.0,
            w: 1920.0,
            h: 1032.0,
        };
        let (x, y, g) = place_pc(work, 1.5, OverlayPosition::Top);
        assert_eq!(g.kind, "top");
        assert_eq!(x + OVERLAY_W * 1.5 / 2.0, 960.0);
        assert_eq!(y, 9.0);
        let (_, y, g) = place_pc(work, 1.5, OverlayPosition::Bottom);
        assert_eq!(g.kind, "bottom");
        assert_eq!(y + OVERLAY_H * 1.5, 1032.0 - 18.0);
        // A second monitor to the left, with a top panel (GNOME).
        let work = PxRect {
            x: -2560.0,
            y: 32.0,
            w: 2560.0,
            h: 1408.0,
        };
        let (x, y, _) = place_pc(work, 1.0, OverlayPosition::Top);
        assert_eq!(x + OVERLAY_W / 2.0, -1280.0);
        assert_eq!(y, 38.0);
    }

    #[test]
    fn bottom_stays_above_the_dock() {
        let (x, y, g) = place(&notched(), OverlayPosition::Bottom);
        assert_eq!(g.kind, "bottom");
        assert_eq!(x + OVERLAY_W / 2.0, 756.0);
        assert_eq!(y - OVERLAY_H, 70.0 + 12.0);
    }
}
