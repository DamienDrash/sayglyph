//! Native key codes of Windows (virtual keys) and Linux (evdev; X11 adds 8)
//! translated to the macOS virtual key codes Sayglyph stores. The
//! shortcut, the tracker and the settings file only know the Mac codes, so a
//! settings file means the same keys on every platform.

/// (macOS virtual key, Windows virtual key, Linux evdev code).
const TABLE: &[(u16, u16, u16)] = &[
    // Modifiers (left and right told apart).
    (59, 0xA2, 29),  // left Ctrl
    (62, 0xA3, 97),  // right Ctrl
    (58, 0xA4, 56),  // left Alt / ⌥
    (61, 0xA5, 100), // right Alt / AltGr
    (56, 0xA0, 42),  // left Shift
    (60, 0xA1, 54),  // right Shift
    (55, 0x5B, 125), // left Win / Super / ⌘
    (54, 0x5C, 126), // right Win / Super
    // Letters.
    (0, 0x41, 30),
    (11, 0x42, 48),
    (8, 0x43, 46),
    (2, 0x44, 32),
    (14, 0x45, 18),
    (3, 0x46, 33),
    (5, 0x47, 34),
    (4, 0x48, 35),
    (34, 0x49, 23),
    (38, 0x4A, 36),
    (40, 0x4B, 37),
    (37, 0x4C, 38),
    (46, 0x4D, 50),
    (45, 0x4E, 49),
    (31, 0x4F, 24),
    (35, 0x50, 25),
    (12, 0x51, 16),
    (15, 0x52, 19),
    (1, 0x53, 31),
    (17, 0x54, 20),
    (32, 0x55, 22),
    (9, 0x56, 47),
    (13, 0x57, 17),
    (7, 0x58, 45),
    (16, 0x59, 21),
    (6, 0x5A, 44),
    // Digits.
    (29, 0x30, 11),
    (18, 0x31, 2),
    (19, 0x32, 3),
    (20, 0x33, 4),
    (21, 0x34, 5),
    (23, 0x35, 6),
    (22, 0x36, 7),
    (26, 0x37, 8),
    (28, 0x38, 9),
    (25, 0x39, 10),
    // Space and punctuation (US positions).
    (49, 0x20, 57),
    (50, 0xC0, 41),
    (27, 0xBD, 12),
    (24, 0xBB, 13),
    (33, 0xDB, 26),
    (30, 0xDD, 27),
    (42, 0xDC, 43),
    (41, 0xBA, 39),
    (39, 0xDE, 40),
    (43, 0xBC, 51),
    (47, 0xBE, 52),
    (44, 0xBF, 53),
    (10, 0xE2, 86), // ISO key left of Z / §
    // Function keys.
    (122, 0x70, 59),
    (120, 0x71, 60),
    (99, 0x72, 61),
    (118, 0x73, 62),
    (96, 0x74, 63),
    (97, 0x75, 64),
    (98, 0x76, 65),
    (100, 0x77, 66),
    (101, 0x78, 67),
    (109, 0x79, 68),
    (103, 0x7A, 87),
    (111, 0x7B, 88),
    (105, 0x7C, 183),
    (107, 0x7D, 184),
    (113, 0x7E, 185),
    (106, 0x7F, 186),
    (64, 0x80, 187),
    (79, 0x81, 188),
    (80, 0x82, 189),
    (90, 0x83, 190),
    // Editing and navigation.
    (53, 0x1B, 1),    // Esc
    (36, 0x0D, 28),   // Return
    (48, 0x09, 15),   // Tab
    (51, 0x08, 14),   // Backspace (Mac "Delete")
    (117, 0x2E, 111), // Delete (Mac "ForwardDelete")
    (57, 0x14, 58),   // Caps Lock
    (123, 0x25, 105),
    (124, 0x27, 106),
    (125, 0x28, 108),
    (126, 0x26, 103),
    (115, 0x24, 102),
    (119, 0x23, 107),
    (116, 0x21, 104),
    (121, 0x22, 109),
];

/// Keypad Enter: the Mac code; Windows sends VK_RETURN with the extended flag.
const MAC_ENTER: u16 = 76;
const EVDEV_KP_ENTER: u16 = 96;

/// Codes of keys without a Mac equivalent: still told apart from each other
/// (another key while a modifier-only shortcut is held), never stored.
const UNKNOWN_BASE: u16 = 0x1000;

/// Windows virtual key (as a low-level hook reports it) to the Mac code.
pub fn from_windows(vk: u32, extended: bool) -> u16 {
    let Ok(vk) = u16::try_from(vk) else {
        return UNKNOWN_BASE;
    };
    if vk == 0x0D && extended {
        return MAC_ENTER;
    }
    // Generic modifier codes (some drivers and remote sessions send them).
    let vk = match vk {
        0x10 => 0xA0,
        0x11 if extended => 0xA3,
        0x11 => 0xA2,
        0x12 if extended => 0xA5,
        0x12 => 0xA4,
        v => v,
    };
    TABLE
        .iter()
        .find(|(_, w, _)| *w == vk)
        .map_or(UNKNOWN_BASE + vk, |(m, _, _)| *m)
}

/// Linux evdev code to the Mac code.
pub fn from_evdev(code: u16) -> u16 {
    if code == EVDEV_KP_ENTER {
        return MAC_ENTER;
    }
    TABLE
        .iter()
        .find(|(_, _, e)| *e == code)
        .map_or(UNKNOWN_BASE.saturating_add(code), |(m, _, _)| *m)
}

/// Mac code to Windows virtual key (synthetic key presses, self-test).
pub fn to_windows(mac: u16) -> Option<u16> {
    if mac == MAC_ENTER {
        return Some(0x0D);
    }
    TABLE.iter().find(|(m, _, _)| *m == mac).map(|(_, w, _)| *w)
}

/// Mac code to Linux evdev code (X11 key code = evdev + 8).
pub fn to_evdev(mac: u16) -> Option<u16> {
    if mac == MAC_ENTER {
        return Some(EVDEV_KP_ENTER);
    }
    TABLE.iter().find(|(m, _, _)| *m == mac).map(|(_, _, e)| *e)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shortcut::{KEY_ESCAPE, KEY_SPACE, Modifier};

    #[test]
    fn round_trips() {
        for (m, w, e) in TABLE {
            assert_eq!(from_windows(u32::from(*w), false), *m, "vk {w:#x}");
            assert_eq!(from_evdev(*e), *m, "evdev {e}");
            assert_eq!(to_windows(*m), Some(*w));
            assert_eq!(to_evdev(*m), Some(*e));
        }
    }

    #[test]
    fn no_duplicates() {
        for (i, a) in TABLE.iter().enumerate() {
            for b in &TABLE[i + 1..] {
                assert!(a.0 != b.0 && a.1 != b.1 && a.2 != b.2, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn modifiers_and_special_keys() {
        assert_eq!(from_windows(0xA3, false), Modifier::RightControl.keycode());
        assert_eq!(from_evdev(97), Modifier::RightControl.keycode());
        assert_eq!(from_windows(0x11, true), Modifier::RightControl.keycode());
        assert_eq!(from_windows(0x20, false), KEY_SPACE);
        assert_eq!(from_evdev(1), KEY_ESCAPE);
        assert_eq!(from_windows(0x0D, true), MAC_ENTER);
        assert_eq!(from_windows(0x0D, false), 36);
        // Keys without a Mac counterpart (media keys …) stay distinct.
        assert_eq!(from_windows(0xAD, false), UNKNOWN_BASE + 0xAD);
        assert_ne!(from_evdev(113), from_evdev(114));
    }
}
