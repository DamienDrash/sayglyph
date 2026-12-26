//! The dictation shortcut: one to three keys, at least one of them a modifier.
//!
//! Either modifiers alone (fn, right ⌥, ⌃⌥ …), held to dictate, or modifiers
//! plus one key (⌃⌥Space, ⌥F5 …). Left and right modifiers are told apart.
//!
//! Rules (see `check`), from Apple's platform behaviour and what other
//! dictation apps accept:
//! - Esc, Return, Tab, Delete, Caps Lock and the arrow keys are never a trigger:
//!   they cancel, confirm or navigate.
//! - Shortcuts macOS reserves for itself (Spotlight, input sources, app
//!   switcher, screenshots, lock screen, the Globe-key shortcuts …) are refused;
//!   so are ⌘+key and ⌘⇧+key, which apps use for their menus.
//! - A key held with ⇧ alone types capitals; Shift alone and the left Command
//!   key alone are pressed all the time while typing. All three are refused.
//! - macOS 15 refuses system hotkeys whose only modifiers are ⌥ or ⌥⇧
//!   (RegisterEventHotKey). Sayglyph reads keys through its own event tap and
//!   is not affected, but swallows the key while it is the trigger, so ⌥+key
//!   never types a special character into the app.
//!
//! Windows and Linux (see `check_for`): there is no fn key, ⌘ is the Windows
//! or Super key and ⌥ is Alt. Key codes and flag bits stay the macOS ones on
//! every platform (the key listeners translate), so settings files move
//! between machines unchanged.
//! - Win or Super alone opens the Start menu or the overview; with a key it
//!   is reserved for the desktop. Both are refused.
//! - Ctrl with a letter, digit or punctuation (with or without ⇧) is what
//!   apps use for their commands, the counterpart of ⌘+key on the Mac.
//! - Alt alone opens the app menu on Windows and Alt+⇧ switches the input
//!   language; Ctrl+Alt+key types AltGr characters on many layouts.
//! - Desktop shortcuts are refused: Alt+F4, Alt+Space, Ctrl+Space (input
//!   method) on Windows; Alt+F1/F2/F4…, Ctrl+Alt+T, Ctrl+Alt+F1…F12 (virtual
//!   terminals) and the like on GNOME and KDE.
//! - The left Ctrl key alone is pressed all the time (Ctrl+C …), the way the
//!   left ⌘ key is on the Mac.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};

use crate::platform::{CURRENT, Os};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Modifier {
    Fn,
    LeftControl,
    RightControl,
    LeftOption,
    RightOption,
    LeftShift,
    RightShift,
    LeftCommand,
    RightCommand,
}

/// Which generic modifier a key belongs to (⌃, ⌥, ⇧, ⌘ or fn).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Control,
    Option,
    Shift,
    Command,
    Fn,
}

impl Kind {
    /// Generic flag bit in a CGEvent's flags.
    pub fn flag(self) -> u64 {
        match self {
            Kind::Shift => 0x0002_0000,
            Kind::Control => 0x0004_0000,
            Kind::Option => 0x0008_0000,
            Kind::Command => 0x0010_0000,
            Kind::Fn => 0x0080_0000,
        }
    }

    /// The name on the key caps of `os`: "⌃" on the Mac, "Ctrl" elsewhere.
    pub fn label(self, os: Os) -> &'static str {
        match (os, self) {
            (Os::Macos, k) => k.symbol(),
            (_, Kind::Control) => "Ctrl",
            (_, Kind::Option) => "Alt",
            (_, Kind::Shift) => "Shift",
            (Os::Windows, Kind::Command) => "Win",
            (_, Kind::Command) => "Super",
            (_, Kind::Fn) => "fn",
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Kind::Control => "⌃",
            Kind::Option => "⌥",
            Kind::Shift => "⇧",
            Kind::Command => "⌘",
            Kind::Fn => "fn",
        }
    }
}

impl Modifier {
    pub const ALL: [Modifier; 9] = [
        Modifier::Fn,
        Modifier::LeftControl,
        Modifier::RightControl,
        Modifier::LeftOption,
        Modifier::RightOption,
        Modifier::LeftShift,
        Modifier::RightShift,
        Modifier::LeftCommand,
        Modifier::RightCommand,
    ];

    pub fn kind(self) -> Kind {
        match self {
            Modifier::Fn => Kind::Fn,
            Modifier::LeftControl | Modifier::RightControl => Kind::Control,
            Modifier::LeftOption | Modifier::RightOption => Kind::Option,
            Modifier::LeftShift | Modifier::RightShift => Kind::Shift,
            Modifier::LeftCommand | Modifier::RightCommand => Kind::Command,
        }
    }

    /// Virtual key code of the modifier key itself.
    pub fn keycode(self) -> u16 {
        match self {
            Modifier::Fn => 63,
            Modifier::LeftControl => 59,
            Modifier::RightControl => 62,
            Modifier::LeftOption => 58,
            Modifier::RightOption => 61,
            Modifier::LeftShift => 56,
            Modifier::RightShift => 60,
            Modifier::LeftCommand => 55,
            Modifier::RightCommand => 54,
        }
    }

    /// Device-specific flag bit (NX_DEVICE…KEYMASK); fn has only the generic one.
    pub fn device_bit(self) -> u64 {
        match self {
            Modifier::Fn => 0x0080_0000,
            Modifier::LeftControl => 0x0000_0001,
            Modifier::RightControl => 0x0000_2000,
            Modifier::LeftShift => 0x0000_0002,
            Modifier::RightShift => 0x0000_0004,
            Modifier::LeftCommand => 0x0000_0008,
            Modifier::RightCommand => 0x0000_0010,
            Modifier::LeftOption => 0x0000_0020,
            Modifier::RightOption => 0x0000_0040,
        }
    }

    pub fn from_keycode(code: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.keycode() == code)
    }

    /// Modifiers held according to an event's flags.
    pub fn pressed(flags: u64) -> Vec<Modifier> {
        Self::ALL
            .into_iter()
            .filter(|m| flags & m.device_bit() != 0)
            .collect()
    }

    fn label(self, os: Os) -> String {
        match self {
            Modifier::Fn => "fn".into(),
            m if matches!(
                m,
                Modifier::RightControl
                    | Modifier::RightOption
                    | Modifier::RightShift
                    | Modifier::RightCommand
            ) =>
            {
                format!("right {}", m.kind().label(os))
            }
            m => m.kind().label(os).into(),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Modifier::Fn => "fn",
            Modifier::LeftControl => "ctrl",
            Modifier::RightControl => "right-ctrl",
            Modifier::LeftOption => "opt",
            Modifier::RightOption => "right-opt",
            Modifier::LeftShift => "shift",
            Modifier::RightShift => "right-shift",
            Modifier::LeftCommand => "cmd",
            Modifier::RightCommand => "right-cmd",
        }
    }
}

/// Key codes and names of the keys a shortcut may end with (ANSI layout).
const KEYS: &[(u16, &str)] = &[
    (0, "A"),
    (11, "B"),
    (8, "C"),
    (2, "D"),
    (14, "E"),
    (3, "F"),
    (5, "G"),
    (4, "H"),
    (34, "I"),
    (38, "J"),
    (40, "K"),
    (37, "L"),
    (46, "M"),
    (45, "N"),
    (31, "O"),
    (35, "P"),
    (12, "Q"),
    (15, "R"),
    (1, "S"),
    (17, "T"),
    (32, "U"),
    (9, "V"),
    (13, "W"),
    (7, "X"),
    (16, "Y"),
    (6, "Z"),
    (29, "0"),
    (18, "1"),
    (19, "2"),
    (20, "3"),
    (21, "4"),
    (23, "5"),
    (22, "6"),
    (26, "7"),
    (28, "8"),
    (25, "9"),
    (49, "Space"),
    (50, "`"),
    (27, "-"),
    (24, "="),
    (33, "["),
    (30, "]"),
    (42, "\\"),
    (41, ";"),
    (39, "'"),
    (43, ","),
    (47, "."),
    (44, "/"),
    (10, "§"),
    (122, "F1"),
    (120, "F2"),
    (99, "F3"),
    (118, "F4"),
    (96, "F5"),
    (97, "F6"),
    (98, "F7"),
    (100, "F8"),
    (101, "F9"),
    (109, "F10"),
    (103, "F11"),
    (111, "F12"),
    (105, "F13"),
    (107, "F14"),
    (113, "F15"),
    (106, "F16"),
    (64, "F17"),
    (79, "F18"),
    (80, "F19"),
    (90, "F20"),
    (53, "Esc"),
    (36, "Return"),
    (76, "Enter"),
    (48, "Tab"),
    (51, "Delete"),
    (117, "ForwardDelete"),
    (57, "CapsLock"),
    (123, "Left"),
    (124, "Right"),
    (125, "Down"),
    (126, "Up"),
    (115, "Home"),
    (119, "End"),
    (116, "PageUp"),
    (121, "PageDown"),
];

pub const KEY_SPACE: u16 = 49;
pub const KEY_ESCAPE: u16 = 53;

pub fn key_name(code: u16) -> String {
    KEYS.iter()
        .find(|(c, _)| *c == code)
        .map_or_else(|| format!("key {code}"), |(_, n)| (*n).to_string())
}

fn key_code(name: &str) -> Option<u16> {
    KEYS.iter()
        .find(|(_, n)| n.eq_ignore_ascii_case(name))
        .map(|(c, _)| *c)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shortcut {
    /// Sorted, without duplicates.
    pub modifiers: Vec<Modifier>,
    /// Virtual key code of the non-modifier key, if any.
    pub key: Option<u16>,
}

/// fn on the Mac; right Ctrl on Windows and Linux, which have no fn key.
impl Default for Shortcut {
    fn default() -> Self {
        Self::default_for(CURRENT)
    }
}

/// Accepts the current object form and the strings of earlier versions
/// ("fn", "right_option", "right_command", "right_control").
impl<'de> Deserialize<'de> for Shortcut {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Repr {
            Legacy(String),
            Full {
                modifiers: Vec<Modifier>,
                #[serde(default)]
                key: Option<u16>,
            },
        }
        Ok(match Repr::deserialize(d)? {
            Repr::Full { modifiers, key } => Shortcut::new(modifiers, key),
            Repr::Legacy(s) => match s.as_str() {
                "right_option" => Shortcut::modifiers([Modifier::RightOption]),
                "right_command" => Shortcut::modifiers([Modifier::RightCommand]),
                "right_control" => Shortcut::modifiers([Modifier::RightControl]),
                other => other.parse().unwrap_or_default(),
            },
        })
    }
}

impl Shortcut {
    pub fn new(modifiers: impl IntoIterator<Item = Modifier>, key: Option<u16>) -> Self {
        let mut modifiers: Vec<Modifier> = modifiers.into_iter().collect();
        modifiers.sort();
        modifiers.dedup();
        Self { modifiers, key }
    }

    pub fn modifiers(m: impl IntoIterator<Item = Modifier>) -> Self {
        Self::new(m, None)
    }

    pub fn default_for(os: Os) -> Self {
        match os {
            Os::Macos => Self::modifiers([Modifier::Fn]),
            Os::Windows | Os::Linux => Self::modifiers([Modifier::RightControl]),
        }
    }

    pub fn kinds(&self) -> Vec<Kind> {
        let mut k: Vec<Kind> = self.modifiers.iter().map(|m| m.kind()).collect();
        k.sort();
        k.dedup();
        k
    }

    fn has(&self, kinds: &[Kind]) -> bool {
        self.kinds() == {
            let mut k = kinds.to_vec();
            k.sort();
            k
        }
    }

    /// The modifier that, held together with the shortcut, starts command
    /// mode: ⌃, or ⌥ / ⇧ if the shortcut already uses ⌃.
    pub fn command_modifier(&self) -> Kind {
        self.command_modifier_for(CURRENT)
    }

    /// On Windows and Linux ⇧ comes before Alt: a lone Alt opens the app
    /// menu and Ctrl+Alt is AltGr on many layouts (right Ctrl → right Ctrl+⇧).
    pub fn command_modifier_for(&self, os: Os) -> Kind {
        let used = self.kinds();
        let order = match os {
            Os::Macos => [Kind::Control, Kind::Option, Kind::Shift],
            Os::Windows | Os::Linux => [Kind::Control, Kind::Shift, Kind::Option],
        };
        order
            .into_iter()
            .find(|k| !used.contains(k))
            .unwrap_or(Kind::Command)
    }

    /// Space while holding switches to hands-free, unless Space is the key.
    pub fn space_switches_to_hands_free(&self) -> bool {
        self.key.is_none()
    }

    /// Whether pressing one of the two shortcuts could also be, or pass
    /// through, the other one (command mode included).
    pub fn overlaps(&self, other: &Shortcut) -> bool {
        self.overlaps_for(other, CURRENT)
    }

    pub fn overlaps_for(&self, other: &Shortcut, os: Os) -> bool {
        let within =
            |a: &Shortcut, b: &Shortcut| a.modifiers.iter().all(|m| b.modifiers.contains(m));
        match (self.key, other.key) {
            // Left and right modifiers count as the same: X11 cannot grab
            // a key for one side only.
            (Some(a), Some(b)) => {
                let with_command = |s: &Shortcut| {
                    let mut k = s.kinds();
                    k.push(s.command_modifier_for(os));
                    k.sort();
                    k
                };
                let (ka, kb) = (self.kinds(), other.kinds());
                let (ca, cb) = (with_command(self), with_command(other));
                a == b && (ka == kb || ca == kb || ka == cb || ca == cb)
            }
            // Modifiers alone start as soon as they are down, so they must
            // not be part of the other shortcut.
            (None, None) => within(self, other) || within(other, self),
            (None, Some(_)) => within(self, other),
            (Some(_), None) => within(other, self),
        }
    }

    /// Key caps for the UI, e.g. ["right ⌥"] or ["⌃", "⌥", "Space"].
    pub fn caps(&self) -> Vec<String> {
        self.caps_for(CURRENT)
    }

    /// Key caps as labelled on `os` (["right Ctrl"] on Windows and Linux).
    pub fn caps_for(&self, os: Os) -> Vec<String> {
        let mut caps: Vec<String> = self.modifiers.iter().map(|m| m.label(os)).collect();
        if let Some(k) = self.key {
            caps.push(key_name(k));
        }
        caps
    }

    /// Checks the shortcut against the rules in the module documentation.
    pub fn check(&self) -> Result<(), Conflict> {
        self.check_for(CURRENT)
    }

    /// The rules of `os` (the Mac rules are those of the first versions).
    pub fn check_for(&self, os: Os) -> Result<(), Conflict> {
        if os.is_pc() {
            return self.check_pc(os);
        }
        self.check_mac()
    }

    fn check_mac(&self) -> Result<(), Conflict> {
        use Kind::*;
        let n = self.modifiers.len() + usize::from(self.key.is_some());
        if self.modifiers.is_empty() {
            return Err(Conflict::NeedsModifier);
        }
        if n > 3 {
            return Err(Conflict::TooManyKeys);
        }
        let kinds = self.kinds();
        let Some(key) = self.key else {
            if kinds == [Shift] {
                return Err(Conflict::TypingKey);
            }
            if self.modifiers == [Modifier::LeftCommand] {
                return Err(Conflict::TypingKey);
            }
            return Ok(());
        };
        let name = key_name(key);
        if matches!(
            name.as_str(),
            "Esc"
                | "Return"
                | "Enter"
                | "Tab"
                | "Delete"
                | "ForwardDelete"
                | "CapsLock"
                | "Left"
                | "Right"
                | "Down"
                | "Up"
                | "Home"
                | "End"
                | "PageUp"
                | "PageDown"
        ) {
            return Err(Conflict::ReservedKey(name));
        }
        if kinds == [Shift] {
            return Err(Conflict::TypingKey);
        }
        let reserved: &[(&[Kind], &str, &str)] = &[
            (&[Command], "Space", "Spotlight"),
            (&[Command, Option], "Space", "Finder search"),
            (&[Control], "Space", "input source"),
            (&[Control, Option], "Space", "input source"),
            (&[Control, Command], "Space", "Character Viewer"),
            (&[Command], "Tab", "app switcher"),
            (&[Command], "`", "window switcher"),
            (&[Command, Shift], "3", "screenshot"),
            (&[Command, Shift], "4", "screenshot"),
            (&[Command, Shift], "5", "screenshot"),
            (&[Command, Shift], "6", "Touch Bar screenshot"),
            (&[Control, Command], "Q", "lock screen"),
            (&[Control, Command], "F", "full screen"),
            (&[Command, Option], "D", "show or hide the Dock"),
            (&[Command, Option], "Esc", "force quit"),
            (&[Fn], "E", "emoji and symbols"),
            (&[Fn], "F", "full screen"),
            (&[Fn], "A", "Dock"),
            (&[Fn], "C", "Control Center"),
            (&[Fn], "N", "Notification Center"),
            (&[Fn], "Q", "Quick Note"),
            (&[Fn], "D", "dictation"),
            (&[Fn], "H", "show desktop"),
            (&[Fn], "M", "minimise"),
        ];
        for (k, key_name, what) in reserved {
            if self.has(k) && name.eq_ignore_ascii_case(key_name) {
                return Err(Conflict::System((*what).into()));
            }
        }
        if self.has(&[Command]) || self.has(&[Command, Shift]) {
            return Err(Conflict::AppShortcut);
        }
        Ok(())
    }

    /// Windows and Linux.
    fn check_pc(&self, os: Os) -> Result<(), Conflict> {
        use Kind::*;
        if self.modifiers.contains(&Modifier::Fn) {
            return Err(Conflict::NoFnKey);
        }
        let n = self.modifiers.len() + usize::from(self.key.is_some());
        if self.modifiers.is_empty() {
            return Err(Conflict::NeedsModifier);
        }
        if n > 3 {
            return Err(Conflict::TooManyKeys);
        }
        let kinds = self.kinds();
        let desktop = |what: &str| Err(Conflict::System(what.into()));
        let Some(key) = self.key else {
            if kinds == [Shift] || self.modifiers == [Modifier::LeftControl] {
                return Err(Conflict::TypingKey);
            }
            if kinds == [Command] {
                return desktop(if os == Os::Windows {
                    "Start menu"
                } else {
                    "activities overview"
                });
            }
            if os == Os::Windows && kinds == [Option] {
                return desktop("app menu");
            }
            if self.has(&[Option, Shift]) {
                return desktop("input language");
            }
            return Ok(());
        };
        let name = key_name(key);
        if is_reserved_key(&name) {
            return Err(Conflict::ReservedKey(name));
        }
        if kinds == [Shift] {
            return Err(Conflict::TypingKey);
        }
        if kinds.contains(&Command) {
            return desktop(if os == Os::Windows {
                "Windows key shortcuts"
            } else {
                "Super key shortcuts"
            });
        }
        let fkey = name.len() > 1 && name.starts_with('F') && name[1..].parse::<u8>().is_ok();
        let printable = name.chars().count() == 1;
        let common: &[(&[Kind], &str, &str)] = &[
            (&[Option], "F4", "close window"),
            (&[Option], "Space", "window menu"),
            (&[Control], "Space", "input method"),
            (&[Option], "`", "window switcher"),
        ];
        let linux: &[(&[Kind], &str, &str)] = &[
            (&[Option], "F1", "applications menu"),
            (&[Option], "F2", "run command"),
            (&[Option], "F3", "search"),
            (&[Option], "F7", "move window"),
            (&[Option], "F8", "resize window"),
            (&[Option], "F10", "maximise window"),
            (&[Control, Option], "T", "terminal"),
            (&[Control, Option], "L", "lock screen"),
            (&[Control, Option], "D", "show desktop"),
            (&[Control, Option], "Space", "input source"),
        ];
        let extra: &[(&[Kind], &str, &str)] = if os == Os::Linux { linux } else { &[] };
        for (k, key_name, what) in common.iter().chain(extra) {
            if self.has(k) && name.eq_ignore_ascii_case(key_name) {
                return desktop(what);
            }
        }
        if os == Os::Linux && self.has(&[Control, Option]) && fkey {
            return desktop("virtual terminal");
        }
        if os == Os::Windows && self.has(&[Control, Option]) && printable {
            return desktop("AltGr characters");
        }
        if (self.has(&[Control]) || self.has(&[Control, Shift])) && printable {
            return Err(Conflict::AppShortcut);
        }
        Ok(())
    }
}

/// Keys that cancel, confirm or navigate.
fn is_reserved_key(name: &str) -> bool {
    matches!(
        name,
        "Esc"
            | "Return"
            | "Enter"
            | "Tab"
            | "Delete"
            | "ForwardDelete"
            | "CapsLock"
            | "Left"
            | "Right"
            | "Down"
            | "Up"
            | "Home"
            | "End"
            | "PageUp"
            | "PageDown"
    )
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum Conflict {
    NeedsModifier,
    TooManyKeys,
    /// Esc, Return, Tab, arrows …: they cancel, confirm or navigate.
    ReservedKey(String),
    /// Used by macOS itself (name of the function).
    System(String),
    /// ⌘+key: apps use these for their menus.
    AppShortcut,
    /// Shift alone, ⇧+key or left ⌘ alone: pressed all the time while typing.
    TypingKey,
    /// fn on Windows or Linux: the key exists only in the keyboard itself.
    NoFnKey,
}

impl fmt::Display for Conflict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let pc = CURRENT.is_pc();
        match self {
            Conflict::NeedsModifier if pc => write!(f, "a shortcut needs Ctrl, Alt, Shift or Win"),
            Conflict::NeedsModifier => write!(f, "a shortcut needs fn, ⌃, ⌥, ⇧ or ⌘"),
            Conflict::TooManyKeys => write!(f, "a shortcut has at most three keys"),
            Conflict::ReservedKey(k) => write!(f, "{k} cannot be part of the shortcut"),
            Conflict::System(what) => write!(f, "{} uses this shortcut ({what})", CURRENT.name()),
            Conflict::AppShortcut if pc => write!(f, "apps use Ctrl shortcuts for their commands"),
            Conflict::AppShortcut => write!(f, "apps use ⌘ shortcuts for their menus"),
            Conflict::TypingKey => write!(f, "this key is pressed all the time while typing"),
            Conflict::NoFnKey => write!(f, "fn is handled by the keyboard itself here"),
        }
    }
}

impl std::error::Error for Conflict {}

/// "fn", "right ⌥", "⌃ ⌥ Space".
impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.caps().join(" "))
    }
}

/// Parses "fn", "right-opt", "ctrl+shift+space", "opt+f5" (case-insensitive).
impl std::str::FromStr for Shortcut {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut modifiers = Vec::new();
        let mut key = None;
        for part in s.split(['+', ' ']).filter(|p| !p.is_empty()) {
            let p = part.to_lowercase().replace('_', "-");
            let m = match p.as_str() {
                "fn" | "globe" => Some(Modifier::Fn),
                "ctrl" | "control" | "left-ctrl" | "⌃" => Some(Modifier::LeftControl),
                "right-ctrl" | "right-control" => Some(Modifier::RightControl),
                "opt" | "option" | "alt" | "left-opt" | "⌥" => Some(Modifier::LeftOption),
                "right-opt" | "right-option" | "right-alt" => Some(Modifier::RightOption),
                "shift" | "left-shift" | "⇧" => Some(Modifier::LeftShift),
                "right-shift" => Some(Modifier::RightShift),
                "cmd" | "command" | "left-cmd" | "⌘" | "win" | "super" | "meta" | "left-win"
                | "left-super" => Some(Modifier::LeftCommand),
                "right-cmd" | "right-command" | "right-win" | "right-super" => {
                    Some(Modifier::RightCommand)
                }
                _ => None,
            };
            match m {
                Some(m) => modifiers.push(m),
                None if key.is_none() => {
                    key = Some(key_code(part).ok_or_else(|| format!("unknown key {part:?}"))?);
                }
                None => return Err("a shortcut has at most one key besides the modifiers".into()),
            }
        }
        Ok(Shortcut::new(modifiers, key))
    }
}

impl Shortcut {
    /// Machine-readable form accepted by `FromStr`, e.g. "ctrl+shift+space".
    pub fn spec(&self) -> String {
        let mut parts: Vec<String> = self
            .modifiers
            .iter()
            .map(|m| m.name().to_string())
            .collect();
        if let Some(k) = self.key {
            parts.push(key_name(k).to_lowercase());
        }
        parts.join("+")
    }
}

/// Ready-made choices for the settings.
pub fn presets() -> Vec<Shortcut> {
    presets_for(CURRENT)
}

pub fn presets_for(os: Os) -> Vec<Shortcut> {
    if os.is_pc() {
        return vec![
            Shortcut::modifiers([Modifier::RightControl]),
            Shortcut::modifiers([Modifier::LeftControl, Modifier::LeftOption]),
            Shortcut::new(
                [Modifier::LeftControl, Modifier::LeftShift],
                Some(KEY_SPACE),
            ),
        ];
    }
    vec![
        Shortcut::modifiers([Modifier::Fn]),
        Shortcut::modifiers([Modifier::RightOption]),
        Shortcut::modifiers([Modifier::RightCommand]),
        Shortcut::modifiers([Modifier::RightControl]),
        Shortcut::modifiers([Modifier::LeftControl, Modifier::LeftOption]),
        Shortcut::new(
            [Modifier::LeftControl, Modifier::LeftShift],
            Some(KEY_SPACE),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sc(s: &str) -> Shortcut {
        s.parse().unwrap()
    }

    #[test]
    fn overlapping_shortcuts_are_found() {
        for (a, b, os, want) in [
            ("fn", "fn", Os::Macos, true),
            ("fn", "right-opt", Os::Macos, false),
            // fn+⌃ would already be command mode, and fn starts first.
            ("fn", "fn+ctrl", Os::Macos, true),
            ("fn", "fn+f5", Os::Macos, true),
            ("right-ctrl", "ctrl+shift+space", Os::Linux, false),
            ("ctrl+opt", "ctrl+opt+f5", Os::Windows, true),
            (
                "ctrl+shift+space",
                "right-ctrl+shift+space",
                Os::Linux,
                true,
            ),
            // ⌃⇧Space with ⌥ is its command mode, and the other way round.
            ("ctrl+shift+space", "ctrl+opt+space", Os::Macos, true),
            ("ctrl+shift+space", "ctrl+shift+f5", Os::Macos, false),
        ] {
            assert_eq!(sc(a).overlaps_for(&sc(b), os), want, "{a} / {b}");
            assert_eq!(sc(b).overlaps_for(&sc(a), os), want, "{b} / {a}");
        }
    }

    #[test]
    fn legacy_settings_still_load() {
        for (json, want) in [
            ("\"fn\"", "fn"),
            ("\"right_option\"", "right-opt"),
            ("\"right_command\"", "right-cmd"),
            ("\"right_control\"", "right-ctrl"),
        ] {
            let s: Shortcut = serde_json::from_str(json).unwrap();
            assert_eq!(s.spec(), want);
        }
        let s: Shortcut =
            serde_json::from_str(r#"{"modifiers":["left_option","left_control"],"key":49}"#)
                .unwrap();
        assert_eq!(s.spec(), "ctrl+opt+space");
        assert_eq!(
            serde_json::from_str::<Shortcut>(&serde_json::to_string(&s).unwrap()).unwrap(),
            s
        );
    }

    #[test]
    fn parse_and_display() {
        assert_eq!(
            sc("Ctrl+Opt+Space").caps_for(Os::Macos),
            ["⌃", "⌥", "Space"]
        );
        assert_eq!(sc("right-opt").caps_for(Os::Macos), ["right ⌥"]);
        assert_eq!(sc("right-ctrl").caps_for(Os::Windows), ["right Ctrl"]);
        assert_eq!(
            sc("ctrl+cmd+space").caps_for(Os::Linux),
            ["Ctrl", "Super", "Space"]
        );
        assert_eq!(sc("alt+win").caps_for(Os::Windows), ["Alt", "Win"]);
        assert_eq!(sc("opt+f5").spec(), "opt+f5");
        assert!("ctrl+a+b".parse::<Shortcut>().is_err());
        assert!("ctrl+banana".parse::<Shortcut>().is_err());
    }

    #[test]
    fn allowed_shortcuts() {
        for s in [
            "fn",
            "right-opt",
            "right-cmd",
            "right-ctrl",
            "ctrl+opt",
            "ctrl+shift+space",
            "opt+f5",
            "fn+shift",
            "ctrl+shift+d",
            "opt+space",
        ] {
            assert_eq!(sc(s).check_for(Os::Macos), Ok(()), "{s}");
        }
        for p in presets_for(Os::Macos) {
            assert_eq!(p.check_for(Os::Macos), Ok(()), "{p}");
        }
    }

    #[test]
    fn refused_shortcuts() {
        let cases = [
            ("space", Conflict::NeedsModifier),
            ("ctrl+opt+cmd+space", Conflict::TooManyKeys),
            ("ctrl+esc", Conflict::ReservedKey("Esc".into())),
            ("fn+up", Conflict::ReservedKey("Up".into())),
            ("ctrl+tab", Conflict::ReservedKey("Tab".into())),
            ("cmd+space", Conflict::System("Spotlight".into())),
            ("ctrl+space", Conflict::System("input source".into())),
            ("ctrl+opt+space", Conflict::System("input source".into())),
            ("cmd+shift+4", Conflict::System("screenshot".into())),
            ("ctrl+cmd+q", Conflict::System("lock screen".into())),
            ("fn+e", Conflict::System("emoji and symbols".into())),
            ("fn+f", Conflict::System("full screen".into())),
            ("cmd+k", Conflict::AppShortcut),
            ("right-cmd+shift+k", Conflict::AppShortcut),
            ("shift", Conflict::TypingKey),
            ("shift+right-shift", Conflict::TypingKey),
            ("shift+a", Conflict::TypingKey),
            ("cmd", Conflict::TypingKey),
        ];
        for (s, want) in cases {
            assert_eq!(sc(s).check_for(Os::Macos), Err(want), "{s}");
        }
    }

    #[test]
    fn pc_defaults_and_presets() {
        for os in [Os::Windows, Os::Linux] {
            assert_eq!(Shortcut::default_for(os).spec(), "right-ctrl");
            for p in presets_for(os) {
                assert_eq!(p.check_for(os), Ok(()), "{os:?} {}", p.spec());
            }
            // right Ctrl: command mode with ⇧, not Alt (menus, AltGr).
            assert_eq!(
                Shortcut::default_for(os).command_modifier_for(os),
                Kind::Shift
            );
        }
        assert_eq!(Shortcut::default_for(Os::Macos).spec(), "fn");
    }

    #[test]
    fn pc_allowed_shortcuts() {
        for os in [Os::Windows, Os::Linux] {
            for s in [
                "right-ctrl",
                "ctrl+opt",
                "right-alt+right-ctrl",
                "ctrl+shift+space",
                "opt+f5",
                "ctrl+f9",
                "ctrl+shift+f12",
            ] {
                assert_eq!(sc(s).check_for(os), Ok(()), "{os:?} {s}");
            }
        }
        // Ctrl+Alt+F-key switches the virtual terminal only on Linux.
        assert_eq!(sc("ctrl+opt+f5").check_for(Os::Windows), Ok(()));
        // Alt alone is fine on Linux, opens the menu on Windows.
        assert_eq!(sc("right-opt").check_for(Os::Linux), Ok(()));
    }

    #[test]
    fn pc_refused_shortcuts() {
        let sys = |w: &str| Conflict::System(w.into());
        let win = [
            ("fn", Conflict::NoFnKey),
            ("fn+ctrl", Conflict::NoFnKey),
            ("ctrl", Conflict::TypingKey),
            ("shift", Conflict::TypingKey),
            ("cmd", sys("Start menu")),
            ("right-cmd", sys("Start menu")),
            ("right-opt", sys("app menu")),
            ("opt+shift", sys("input language")),
            ("cmd+l", sys("Windows key shortcuts")),
            ("ctrl+cmd+d", sys("Windows key shortcuts")),
            ("opt+f4", sys("close window")),
            ("opt+space", sys("window menu")),
            ("ctrl+space", sys("input method")),
            ("ctrl+opt+q", sys("AltGr characters")),
            ("ctrl+c", Conflict::AppShortcut),
            ("ctrl+shift+s", Conflict::AppShortcut),
            ("ctrl+opt+delete", Conflict::ReservedKey("Delete".into())),
            ("ctrl+shift+esc", Conflict::ReservedKey("Esc".into())),
            ("opt+tab", Conflict::ReservedKey("Tab".into())),
            ("space", Conflict::NeedsModifier),
        ];
        for (s, want) in win {
            assert_eq!(sc(s).check_for(Os::Windows), Err(want), "{s}");
        }
        let linux = [
            ("fn", Conflict::NoFnKey),
            ("cmd", sys("activities overview")),
            ("cmd+a", sys("Super key shortcuts")),
            ("opt+f2", sys("run command")),
            ("ctrl+opt+t", sys("terminal")),
            ("ctrl+opt+l", sys("lock screen")),
            ("ctrl+opt+f3", sys("virtual terminal")),
            ("ctrl+opt+space", sys("input source")),
            ("ctrl+v", Conflict::AppShortcut),
        ];
        for (s, want) in linux {
            assert_eq!(sc(s).check_for(Os::Linux), Err(want), "{s}");
        }
    }

    #[test]
    fn command_mode_modifier_avoids_the_shortcut() {
        let mac = Os::Macos;
        assert_eq!(sc("fn").command_modifier_for(mac), Kind::Control);
        assert_eq!(sc("ctrl+opt").command_modifier_for(mac), Kind::Shift);
        assert_eq!(sc("right-ctrl").command_modifier_for(mac), Kind::Option);
        assert_eq!(
            sc("right-ctrl").command_modifier_for(Os::Linux),
            Kind::Shift
        );
        assert_eq!(
            sc("ctrl+shift+space").command_modifier_for(Os::Windows),
            Kind::Option
        );
        assert!(!sc("ctrl+opt+space").space_switches_to_hands_free());
    }

    #[test]
    fn pressed_modifiers_from_flags() {
        // right option + left control, with their generic bits
        let flags = 0x40 | 0x1 | Kind::Option.flag() | Kind::Control.flag();
        assert_eq!(
            Modifier::pressed(flags),
            [Modifier::LeftControl, Modifier::RightOption]
        );
    }
}
