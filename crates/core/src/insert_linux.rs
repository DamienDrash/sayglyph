//! Linux clipboard and Ctrl+V.
//!
//! The clipboard goes through `arboard` (X11 selections; on Wayland the
//! data-control protocol where the compositor offers it, else XWayland). The
//! snapshot keeps text or an image; other formats (rich text, file lists) are
//! not restored. The dictated text carries `x-kde-passwordManagerHint`, which
//! Klipper, GPaste, CopyQ and others honour.
//!
//! The paste key: XTest on X11 (Ctrl+Shift+V in terminals). Wayland has no
//! general way for an app to type into another one; Sayglyph tries, in this
//! order, `wtype` (wlroots compositors such as Sway and Hyprland), `ydotool`
//! (needs its daemon running) and the RemoteDesktop portal (GNOME, KDE; the
//! desktop asks once). If none works, the text stays on the clipboard and the
//! app says so.

use std::process::{Command, Stdio};
use std::sync::Mutex;

use anyhow::{Context, Result, anyhow, bail};
use arboard::{Clipboard, ImageData, SetExtLinux};
use enigo::{Direction, Key, Keyboard};

use crate::platform::{self, Session};

pub enum Snapshot {
    Text(String),
    Image(ImageData<'static>),
}

/// On X11 the clipboard owner must stay alive to serve its content, so one
/// `Clipboard` lives for the whole process.
static CLIPBOARD: Mutex<Option<Clipboard>> = Mutex::new(None);

fn with_clipboard<T>(f: impl FnOnce(&mut Clipboard) -> Result<T>) -> Result<T> {
    let mut guard = CLIPBOARD.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = Some(Clipboard::new().map_err(|e| anyhow!("clipboard: {e}"))?);
    }
    f(guard.as_mut().expect("set above"))
}

pub fn snapshot() -> Option<Snapshot> {
    with_clipboard(|c| {
        if let Ok(t) = c.get_text() {
            return Ok(Some(Snapshot::Text(t)));
        }
        Ok(c.get_image().ok().map(Snapshot::Image))
    })
    .ok()
    .flatten()
}

pub fn restore(s: &Snapshot) {
    let r = with_clipboard(|c| {
        match s {
            Snapshot::Text(t) => c.set_text(t.as_str()),
            Snapshot::Image(i) => c.set_image(i.clone()),
        }
        .map_err(|e| anyhow!("{e}"))
    });
    if let Err(e) = r {
        log::debug!("restore clipboard: {e:#}");
    }
}

/// Writes the text with the clipboard-manager exclusion hint; returns the
/// text to compare against before restoring.
pub fn write_transient(text: &str) -> Result<String> {
    with_clipboard(|c| {
        c.set()
            .exclude_from_history()
            .text(text.to_owned())
            .map_err(|e| anyhow!("write clipboard: {e}"))
    })?;
    Ok(text.to_owned())
}

/// No change counter on Linux: the clipboard still holds our text.
pub fn unchanged_since(ours: &String) -> bool {
    with_clipboard(|c| Ok(c.get_text().ok().as_ref() == Some(ours))).unwrap_or(false)
}

/// Window classes of terminals, which paste with Ctrl+Shift+V.
const TERMINALS: &[&str] = &[
    "gnome-terminal",
    "org.gnome.terminal",
    "org.gnome.ptyxis",
    "org.gnome.console",
    "kgx",
    "konsole",
    "org.kde.konsole",
    "xterm",
    "uxterm",
    "alacritty",
    "kitty",
    "tilix",
    "terminator",
    "xfce4-terminal",
    "mate-terminal",
    "lxterminal",
    "qterminal",
    "wezterm",
    "org.wezfurlong.wezterm",
    "foot",
    "ghostty",
    "com.mitchellh.ghostty",
    "terminology",
    "urxvt",
    "st",
];

fn is_terminal(class: Option<&str>) -> bool {
    class.is_some_and(|c| TERMINALS.iter().any(|t| c.eq_ignore_ascii_case(t)))
}

/// evdev codes.
const KEY_LEFTCTRL: u16 = 29;
const KEY_LEFTSHIFT: u16 = 42;
const KEY_V: u16 = 47;

pub fn press_paste() -> Result<()> {
    let terminal = is_terminal(crate::context::frontmost_app().bundle_id.as_deref());
    if platform::session() == Session::Wayland {
        return paste_wayland(terminal);
    }
    let mut e = super::enigo()?;
    // X11 key code of the V key (evdev + 8): Ctrl+V means that key in every
    // layout, also where it types a Cyrillic or Greek letter.
    let v = KEY_V + 8;
    let r = (|| {
        e.key(Key::Control, Direction::Press)?;
        if terminal {
            e.key(Key::Shift, Direction::Press)?;
        }
        e.raw(v, Direction::Click)?;
        if terminal {
            e.key(Key::Shift, Direction::Release)?;
        }
        e.key(Key::Control, Direction::Release)
    })();
    r.map_err(|err| anyhow!("send Ctrl+V: {err}"))
}

fn on_path(tool: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(tool).is_file()))
}

fn run(cmd: &mut Command) -> Result<()> {
    let out = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()?;
    if out.status.success() {
        Ok(())
    } else {
        bail!("{}", String::from_utf8_lossy(&out.stderr).trim())
    }
}

fn paste_wayland(terminal: bool) -> Result<()> {
    let mut errors = Vec::new();
    if on_path("wtype") {
        let mut c = Command::new("wtype");
        c.args(["-M", "ctrl"]);
        if terminal {
            c.args(["-M", "shift"]);
        }
        c.args(["-k", "v"]);
        if terminal {
            c.args(["-m", "shift"]);
        }
        c.args(["-m", "ctrl"]);
        match run(&mut c) {
            Ok(()) => return Ok(()),
            Err(e) => errors.push(format!("wtype: {e}")),
        }
    }
    if on_path("ydotool") {
        let mut keys = vec![format!("{KEY_LEFTCTRL}:1")];
        if terminal {
            keys.push(format!("{KEY_LEFTSHIFT}:1"));
        }
        keys.extend([format!("{KEY_V}:1"), format!("{KEY_V}:0")]);
        if terminal {
            keys.push(format!("{KEY_LEFTSHIFT}:0"));
        }
        keys.push(format!("{KEY_LEFTCTRL}:0"));
        match run(Command::new("ydotool").arg("key").args(&keys)) {
            Ok(()) => return Ok(()),
            Err(e) => errors.push(format!("ydotool: {e}")),
        }
    }
    let mut keys = vec![KEY_LEFTCTRL];
    if terminal {
        keys.push(KEY_LEFTSHIFT);
    }
    keys.push(KEY_V);
    match remote::press(&keys) {
        Ok(()) => Ok(()),
        Err(e) => {
            errors.push(format!("RemoteDesktop portal: {e:#}"));
            bail!("no way to send Ctrl+V on Wayland ({})", errors.join("; "))
        }
    }
}

/// The arguments for `wtype` to type text: `-` makes it read the text from
/// stdin. The dictated text never goes into the argument list, which every
/// local user can read in the process list (`ps`, `/proc/<pid>/cmdline`).
const WTYPE_STDIN_ARGS: &[&str] = &["-"];

/// Runs `cmd` with `input` on its stdin (not in its arguments).
fn run_with_stdin(cmd: &mut Command, input: &[u8]) -> Result<()> {
    use std::io::Write;
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let write = child
        .stdin
        .take()
        .context("stdin")
        .and_then(|mut stdin| stdin.write_all(input).map_err(Into::into));
    // stdin is closed here (dropped), so the tool sees the end of the text.
    let out = child.wait_with_output()?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr).trim())
    }
    write
}

/// Typing method on Wayland: only `wtype` can type arbitrary text. The text
/// goes through stdin, never through the command line.
pub fn type_wayland(text: &str) -> Result<()> {
    if !on_path("wtype") {
        bail!("typing on Wayland needs wtype; use the paste method instead");
    }
    run_with_stdin(
        Command::new("wtype").args(WTYPE_STDIN_ARGS),
        text.as_bytes(),
    )
    .context("wtype")
}

/// Asks the desktop for keyboard access now (the permissions screen), so the
/// first dictation does not wait for the dialog.
pub fn request_wayland_input() -> Result<()> {
    remote::press(&[])
}

pub fn wayland_input_granted() -> bool {
    on_path("wtype") || remote::granted()
}

/// The RemoteDesktop portal: one session for the whole process, keyboard
/// only. The restore token lets the desktop skip the dialog next time.
mod remote {
    use std::sync::atomic::{AtomicBool, Ordering};

    use ashpd::desktop::remote_desktop::{
        DeviceType, KeyState, NotifyKeyboardKeycodeOptions, RemoteDesktop, SelectDevicesOptions,
        StartOptions,
    };
    use ashpd::desktop::{CreateSessionOptions, PersistMode, Session};

    use super::*;

    struct Active {
        proxy: RemoteDesktop,
        session: Session<RemoteDesktop>,
    }

    static SESSION: Mutex<Option<Active>> = Mutex::new(None);
    static GRANTED: AtomicBool = AtomicBool::new(false);

    pub fn granted() -> bool {
        GRANTED.load(Ordering::Acquire)
    }

    fn token_file() -> Option<std::path::PathBuf> {
        crate::paths::home()
            .ok()
            .map(|h| h.join("portal-remote-desktop.token"))
    }

    async fn start() -> Result<Active> {
        let proxy = RemoteDesktop::new()
            .await
            .context("the desktop offers no RemoteDesktop portal")?;
        let session = proxy
            .create_session(CreateSessionOptions::default())
            .await?;
        let token = token_file().and_then(|f| std::fs::read_to_string(f).ok());
        proxy
            .select_devices(
                &session,
                SelectDevicesOptions::default()
                    .set_devices(ashpd::enumflags2::BitFlags::from(DeviceType::Keyboard))
                    .set_persist_mode(PersistMode::ExplicitlyRevoked)
                    .set_restore_token(token.as_deref()),
            )
            .await?
            .response()?;
        let started = proxy
            .start(&session, None, StartOptions::default())
            .await?
            .response()
            .context("keyboard access was not allowed")?;
        if let (Some(t), Some(f)) = (started.restore_token(), token_file()) {
            let _ = crate::paths::ensure_home();
            let _ = std::fs::write(f, t);
        }
        Ok(Active { proxy, session })
    }

    pub fn press(keys: &[u16]) -> Result<()> {
        let mut guard = SESSION.lock().unwrap_or_else(|e| e.into_inner());
        async_io::block_on(async {
            if guard.is_none() {
                *guard = Some(start().await?);
                GRANTED.store(true, Ordering::Release);
            }
            let a = guard.as_ref().expect("set above");
            let r: Result<()> = async {
                for k in keys {
                    a.proxy
                        .notify_keyboard_keycode(
                            &a.session,
                            i32::from(*k),
                            KeyState::Pressed,
                            NotifyKeyboardKeycodeOptions::default(),
                        )
                        .await?;
                }
                for k in keys.iter().rev() {
                    a.proxy
                        .notify_keyboard_keycode(
                            &a.session,
                            i32::from(*k),
                            KeyState::Released,
                            NotifyKeyboardKeycodeOptions::default(),
                        )
                        .await?;
                }
                Ok(())
            }
            .await;
            if r.is_err() {
                // The session was closed (revoked, desktop restarted).
                *guard = None;
                GRANTED.store(false, Ordering::Release);
            }
            r
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_text_never_goes_into_argv() {
        // Only the stdin placeholder, no "--" followed by text.
        assert_eq!(WTYPE_STDIN_ARGS, &["-"]);
        // `cat` stands in for wtype: the text arrives on stdin unchanged,
        // also with newlines, quotes and non-ASCII letters.
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out");
        let text = "secret: Grüße\n\"-k\" --x";
        let mut c = Command::new("sh");
        c.arg("-c").arg("cat > \"$1\"").arg("sh").arg(&out);
        run_with_stdin(&mut c, text.as_bytes()).unwrap();
        assert_eq!(std::fs::read_to_string(&out).unwrap(), text);
        assert!(!c.get_args().any(|a| a.to_string_lossy().contains("secret")));
        // A failing tool reports its stderr.
        let err = run_with_stdin(
            Command::new("sh").args(["-c", "echo nope >&2; exit 3"]),
            b"x",
        )
        .unwrap_err();
        assert!(err.to_string().contains("nope"));
    }

    #[test]
    fn terminals_paste_with_shift() {
        assert!(super::is_terminal(Some("Gnome-terminal")));
        assert!(super::is_terminal(Some("kitty")));
        assert!(!super::is_terminal(Some("firefox")));
        assert!(!super::is_terminal(None));
    }
}
