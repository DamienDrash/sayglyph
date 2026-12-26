//! Linux key listeners. Which one runs (`SAYGLYPH_KEYS` overrides):
//!
//! - **X11**: XInput2 raw key events on the root window. They report every
//!   key press without taking anything away from the focused app. When the
//!   shortcut has a key (Ctrl+Shift+Space), that key is grabbed with
//!   `XGrabKey`, so it does not also reach the app.
//! - **Wayland**: the compositor gives no app the keyboard. Sayglyph binds two
//!   shortcuts through the xdg-desktop-portal GlobalShortcuts interface
//!   ("dictate" and "command"); the desktop asks the user once and owns the
//!   key combination. `Activated`/`Deactivated` give hold-to-talk. Esc and
//!   Space-while-held are not available there (cancel from the tray menu,
//!   double-tap for hands-free). GNOME 48+, KDE Plasma 5.27+, Hyprland.
//! - **evdev** (`SAYGLYPH_KEYS=evdev`, opt-in): reads `/dev/input/event*`
//!   directly, which works on any compositor but only for members of the
//!   `input` group, a group that can read every keystroke of the machine.
//!   Sayglyph never asks for root and never changes device permissions.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::Sender;

use anyhow::{Context, Result, anyhow, bail};

use super::{ACTIVE_TAP, KeyEvent, LISTENING, Translator, grab_swallows as swallows, with_tracker};
use crate::platform::{self, Session};
use crate::shortcut::{Kind, Shortcut};

/// Which backend is listening: 0 none, 1 X11, 2 portal, 3 evdev.
static BACKEND: AtomicU8 = AtomicU8::new(0);
/// The portal returned at least one bound shortcut.
static PORTAL_BOUND: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Backend {
    X11,
    Portal,
    Evdev,
}

fn choose() -> Result<Backend> {
    match std::env::var("SAYGLYPH_KEYS").ok().as_deref() {
        Some("x11") => return Ok(Backend::X11),
        Some("portal") => return Ok(Backend::Portal),
        Some("evdev") => return Ok(Backend::Evdev),
        Some("") | None => {}
        Some(other) => bail!("SAYGLYPH_KEYS={other}: use x11, portal or evdev"),
    }
    match platform::session() {
        Session::X11 => Ok(Backend::X11),
        Session::Wayland => Ok(Backend::Portal),
        _ => bail!("no graphical session (neither WAYLAND_DISPLAY nor DISPLAY is set)"),
    }
}

/// True when the shortcut is owned by the desktop (Wayland portal).
pub fn uses_portal() -> bool {
    BACKEND.load(Ordering::Acquire) == 2
        || (BACKEND.load(Ordering::Acquire) == 0 && choose().ok() == Some(Backend::Portal))
}

/// For the permissions screen: `None` when no portal is used, else whether
/// the desktop has bound the shortcuts.
pub fn portal_state() -> Option<bool> {
    uses_portal().then(|| PORTAL_BOUND.load(Ordering::Acquire))
}

fn forward(tx: &Sender<KeyEvent>, ev: Option<KeyEvent>) {
    if let Some(ev) = ev {
        let _ = tx.send(ev);
    }
}

pub fn spawn_listener(tx: Sender<KeyEvent>) -> Result<()> {
    if LISTENING.load(Ordering::Acquire) {
        return Ok(());
    }
    let backend = choose()?;
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
    std::thread::Builder::new()
        .name("sayglyph-keys".into())
        .spawn(move || {
            let r = match backend {
                Backend::X11 => x11::run(tx, &ready_tx),
                Backend::Portal => portal::run(tx, &ready_tx),
                Backend::Evdev => evdev::run(tx, &ready_tx),
            };
            LISTENING.store(false, Ordering::Release);
            BACKEND.store(0, Ordering::Release);
            if let Err(e) = r {
                // Ignored if the listener had started (the receiver is gone).
                let _ = ready_tx.send(Err(format!("{e:#}")));
                log::warn!("key listener stopped: {e:#}");
            }
        })?;
    ready_rx
        .recv()
        .map_err(|_| anyhow!("key listener ended"))?
        .map_err(|e| anyhow!(e))
}

fn started(backend: u8, swallow: bool, ready: &Sender<Result<(), String>>) {
    BACKEND.store(backend, Ordering::Release);
    ACTIVE_TAP.store(swallow, Ordering::Release);
    LISTENING.store(true, Ordering::Release);
    let _ = ready.send(Ok(()));
}

mod x11 {
    use std::os::fd::AsRawFd;

    use x11rb::connection::Connection;
    use x11rb::protocol::Event;
    use x11rb::protocol::xinput::{self, ConnectionExt as _};
    use x11rb::protocol::xproto::{ConnectionExt as _, GrabMode, ModMask};

    use super::*;

    /// Modifier masks of a shortcut for `XGrabKey` (left and right are the
    /// same here; the tracker tells them apart).
    fn mask(s: &Shortcut) -> ModMask {
        s.kinds().iter().fold(ModMask::from(0u16), |m, k| {
            m | match k {
                Kind::Control => ModMask::CONTROL,
                Kind::Option => ModMask::M1,
                Kind::Shift => ModMask::SHIFT,
                Kind::Command => ModMask::M4,
                Kind::Fn => ModMask::from(0u16),
            }
        })
    }

    /// Every Caps Lock / Num Lock state.
    fn locks() -> [ModMask; 4] {
        [
            ModMask::from(0u16),
            ModMask::LOCK,
            ModMask::M2,
            ModMask::LOCK | ModMask::M2,
        ]
    }

    /// Releases the keys in `grabbed` and grabs those of the current
    /// shortcuts; returns whether every one of them is held back.
    fn grab_current(conn: &impl Connection, root: u32, grabbed: &mut Vec<(u8, ModMask)>) -> bool {
        for (key, m) in grabbed.drain(..) {
            for l in locks() {
                let _ = conn.ungrab_key(key, root, m | l);
            }
        }
        let _ = conn.flush();
        let (first, second) = super::super::current_shortcuts();
        let mut all = true;
        for s in std::iter::once(&first).chain(&second) {
            let (g, swallow) = grab(conn, root, s);
            grabbed.extend(g);
            all &= swallow;
        }
        all
    }

    /// Grabs the shortcut's key (with every Caps Lock / Num Lock state), so
    /// it does not also type into the app. Returns the grabbed (key, mask)
    /// and whether the key is held back (see [`swallows`]).
    fn grab(conn: &impl Connection, root: u32, s: &Shortcut) -> (Option<(u8, ModMask)>, bool) {
        let locks = locks();
        if s.key.is_none() {
            return (None, swallows(false, &[]));
        }
        let Some(key) = s
            .key
            .and_then(crate::keymap::to_evdev)
            .and_then(|code| u8::try_from(code + 8).ok())
        else {
            log::warn!("{s}: the key has no X11 key code; it also reaches the focused app");
            return (None, swallows(true, &[]));
        };
        let m = mask(s);
        let results: Vec<bool> = locks
            .iter()
            .map(|l| {
                conn.grab_key(false, root, m | *l, key, GrabMode::ASYNC, GrabMode::ASYNC)
                    .is_ok_and(|c| c.check().is_ok())
            })
            .collect();
        let ok = swallows(true, &results);
        if !ok {
            log::warn!(
                "another app has grabbed {}: it also reaches the focused app",
                s
            );
        }
        let _ = conn.flush();
        (Some((key, m)), ok)
    }

    pub fn run(tx: Sender<KeyEvent>, ready: &Sender<Result<(), String>>) -> Result<()> {
        let (conn, screen) = x11rb::connect(None).context("connect to the X server")?;
        let root = conn.setup().roots[screen].root;
        conn.xinput_xi_query_version(2, 0)?
            .reply()
            .context("the X server has no XInput 2")?;
        conn.xinput_xi_select_events(
            root,
            &[xinput::EventMask {
                deviceid: xinput::Device::ALL_MASTER.into(),
                mask: vec![
                    xinput::XIEventMask::RAW_KEY_PRESS | xinput::XIEventMask::RAW_KEY_RELEASE,
                ],
            }],
        )?
        .check()
        .context("select raw key events")?;
        conn.flush()?;
        let mut generation = super::super::shortcut_generation();
        let mut grabbed = Vec::new();
        let swallow = grab_current(&conn, root, &mut grabbed);
        // The grab's result, not a constant: a failed XGrabKey means the
        // key also reaches the focused app.
        started(1, swallow, ready);
        let mut tr = Translator::default();
        let fd = conn.stream().as_raw_fd();
        loop {
            while let Some(ev) = conn.poll_for_event()? {
                let (code, down) = match ev {
                    Event::XinputRawKeyPress(e) => (e.detail, true),
                    Event::XinputRawKeyRelease(e) => (e.detail, false),
                    _ => continue,
                };
                let Some(evdev) = code.checked_sub(8).and_then(|c| u16::try_from(c).ok()) else {
                    continue;
                };
                let mac = crate::keymap::from_evdev(evdev);
                let (ev, _verdict) = with_tracker(|t| tr.key(t, mac, down));
                forward(&tx, ev);
            }
            let now = super::super::shortcut_generation();
            if now != generation {
                generation = now;
                let swallow = grab_current(&conn, root, &mut grabbed);
                ACTIVE_TAP.store(swallow, Ordering::Release);
            }
            let mut pfd = libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: one valid pollfd for the duration of the call.
            unsafe { libc::poll(&mut pfd, 1, 250) };
        }
    }
}

mod portal {
    use ashpd::desktop::CreateSessionOptions;
    use ashpd::desktop::global_shortcuts::{BindShortcutsOptions, GlobalShortcuts, NewShortcut};
    use futures_util::StreamExt;

    use super::*;

    pub(super) const DICTATE: &str = "dictate";
    pub(super) const COMMAND: &str = "command";
    pub(super) const SECOND: &str = "dictate-second-language";

    /// The shortcut in the notation of the XDG "shortcuts" specification
    /// ("CTRL+SHIFT+space"); a modifier-only shortcut cannot be bound by
    /// most desktops, so it falls back to Ctrl+Shift+Space.
    pub fn trigger(s: &Shortcut, extra: Option<Kind>) -> String {
        let fallback: Shortcut = "ctrl+shift+space".parse().expect("valid");
        let s = if s.key.is_some() { s } else { &fallback };
        let mut kinds = s.kinds();
        if let Some(k) = extra
            && !kinds.contains(&k)
        {
            kinds.push(k);
            kinds.sort();
        }
        let mut parts: Vec<String> = kinds
            .iter()
            .filter_map(|k| match k {
                Kind::Control => Some("CTRL"),
                Kind::Option => Some("ALT"),
                Kind::Shift => Some("SHIFT"),
                Kind::Command => Some("LOGO"),
                Kind::Fn => None,
            })
            .map(str::to_string)
            .collect();
        let key = crate::shortcut::key_name(s.key.unwrap_or(crate::shortcut::KEY_SPACE));
        parts.push(match key.as_str() {
            "Space" => "space".into(),
            k if k.len() == 1 => k.to_lowercase(),
            k => k.to_string(),
        });
        parts.join("+")
    }

    pub fn run(tx: Sender<KeyEvent>, ready: &Sender<Result<(), String>>) -> Result<()> {
        async_io::block_on(listen(tx, ready))
    }

    async fn listen(tx: Sender<KeyEvent>, ready: &Sender<Result<(), String>>) -> Result<()> {
        if let Ok(id) = crate::paths::BUNDLE_ID.parse() {
            // Unsandboxed apps tell the portal who they are (xdg-desktop-portal
            // 1.19+); older portals do not know the call, which is fine.
            if let Err(e) = ashpd::register_host_app(id).await {
                log::debug!("portal host registration: {e}");
            }
        }
        let gs = GlobalShortcuts::new()
            .await
            .context("the desktop offers no GlobalShortcuts portal")?;
        let session = gs
            .create_session(CreateSessionOptions::default())
            .await
            .context("global shortcuts session")?;
        let (s, second) = super::super::current_shortcuts();
        let mut shortcuts = vec![
            NewShortcut::new(DICTATE, "Dictate (hold to talk)")
                .preferred_trigger(trigger(&s, None).as_str()),
            NewShortcut::new(COMMAND, "Dictation command mode (hold)")
                .preferred_trigger(trigger(&s, Some(s.command_modifier())).as_str()),
        ];
        if let Some(s2) = &second {
            let n = NewShortcut::new(SECOND, "Dictate in the second language (hold to talk)");
            // Modifiers alone cannot be bound, and the first shortcut may
            // already have the replacement: the user picks the keys then.
            shortcuts.push(match s2.key {
                Some(_) => n.preferred_trigger(trigger(s2, None).as_str()),
                None => n,
            });
        }
        let mut check = async_io::Timer::interval(std::time::Duration::from_secs(1)).fuse();
        let mut activated = gs.receive_activated().await?.fuse();
        let mut deactivated = gs.receive_deactivated().await?.fuse();
        started(2, true, ready);
        // The desktop asks the user now (first time only); bound shortcuts
        // come back with the trigger the user chose.
        match gs
            .bind_shortcuts(&session, &shortcuts, None, BindShortcutsOptions::default())
            .await
            .and_then(|r| r.response())
        {
            Ok(bound) => {
                for b in bound.shortcuts() {
                    log::info!("portal shortcut {}: {}", b.id(), b.trigger_description());
                }
                PORTAL_BOUND.store(!bound.shortcuts().is_empty(), Ordering::Release);
            }
            Err(e) => log::warn!("the desktop did not bind the shortcuts: {e}"),
        }
        let mut held = false;
        loop {
            futures_util::select! {
                a = activated.next() => {
                    let Some(a) = a else { break };
                    if !held {
                        held = true;
                        let command = a.shortcut_id() == COMMAND;
                        let second = a.shortcut_id() == SECOND;
                        forward(&tx, Some(KeyEvent::TriggerDown { command, second }));
                    }
                }
                d = deactivated.next() => {
                    if d.is_none() { break }
                    if held {
                        held = false;
                        forward(&tx, Some(KeyEvent::TriggerUp));
                    }
                }
                _ = check.next() => {
                    // A session binds its shortcuts once. When the second
                    // language is switched on or off, this one ends and the
                    // supervisor opens a new one.
                    if !held && super::super::current_shortcuts().1.is_some() != second.is_some() {
                        bail!("the second shortcut was switched on or off");
                    }
                }
            }
        }
        // Keep the session object alive until the streams end.
        drop(session);
        bail!("the GlobalShortcuts portal closed the session")
    }

    /// Opens the desktop's dialog to change the bound shortcuts (portal
    /// version 2 and later).
    pub fn configure() -> Result<()> {
        async_io::block_on(async {
            let gs = GlobalShortcuts::new().await?;
            let session = gs.create_session(CreateSessionOptions::default()).await?;
            gs.configure_shortcuts(&session, None, Default::default())
                .await?;
            Ok(())
        })
    }
}

/// Opens the desktop's dialog for the dictation shortcuts (Wayland).
pub fn configure_portal_shortcuts() -> Result<()> {
    portal::configure()
}

mod evdev {
    use std::fs::File;
    use std::io::Read;
    use std::os::fd::AsRawFd;

    use super::*;

    /// `struct input_event` on 64-bit Linux: timeval (16 bytes), type, code,
    /// value.
    const EVENT_SIZE: usize = 24;
    const EV_KEY: u16 = 1;

    fn keyboards() -> Result<Vec<File>> {
        let mut found = Vec::new();
        let mut denied = false;
        for entry in std::fs::read_dir("/dev/input").context("/dev/input")? {
            let path = entry?.path();
            let is_event = path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("event"));
            if !is_event {
                continue;
            }
            // Only devices that report letter keys count as keyboards.
            let name = path.file_name().unwrap_or_default().to_owned();
            let caps = std::path::Path::new("/sys/class/input")
                .join(&name)
                .join("device/capabilities/key");
            let is_keyboard = std::fs::read_to_string(caps).is_ok_and(|c| {
                // The last word holds key codes 0–63; KEY_A (30) … KEY_Z.
                c.split_whitespace()
                    .last()
                    .and_then(|w| u64::from_str_radix(w, 16).ok())
                    .is_some_and(|bits| bits & (1 << 30) != 0 && bits & (1 << 44) != 0)
            });
            if !is_keyboard {
                continue;
            }
            match File::open(&path) {
                Ok(f) => found.push(f),
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => denied = true,
                Err(e) => log::debug!("{}: {e}", path.display()),
            }
        }
        if found.is_empty() {
            if denied {
                bail!(
                    "SAYGLYPH_KEYS=evdev needs membership in the \"input\" group (which can read every keystroke); Sayglyph never asks for root"
                );
            }
            bail!("no keyboard found under /dev/input");
        }
        Ok(found)
    }

    pub fn run(tx: Sender<KeyEvent>, ready: &Sender<Result<(), String>>) -> Result<()> {
        let mut devices = keyboards()?;
        started(3, false, ready);
        let mut tr = Translator::default();
        let mut buf = [0u8; EVENT_SIZE * 32];
        loop {
            let mut fds: Vec<libc::pollfd> = devices
                .iter()
                .map(|f| libc::pollfd {
                    fd: f.as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                })
                .collect();
            // SAFETY: `fds` is a valid array of `fds.len()` pollfd structs.
            let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, -1) };
            if n < 0 {
                continue;
            }
            let mut gone = Vec::new();
            for (i, pfd) in fds.iter().enumerate() {
                if pfd.revents & (libc::POLLERR | libc::POLLHUP) != 0 {
                    gone.push(i);
                    continue;
                }
                if pfd.revents & libc::POLLIN == 0 {
                    continue;
                }
                let Ok(len) = devices[i].read(&mut buf) else {
                    gone.push(i);
                    continue;
                };
                for ev in buf[..len].as_chunks::<EVENT_SIZE>().0 {
                    let kind = u16::from_ne_bytes([ev[16], ev[17]]);
                    let code = u16::from_ne_bytes([ev[18], ev[19]]);
                    let value = i32::from_ne_bytes([ev[20], ev[21], ev[22], ev[23]]);
                    if kind != EV_KEY {
                        continue;
                    }
                    // 0 release, 1 press, 2 auto-repeat.
                    let mac = crate::keymap::from_evdev(code);
                    let (ev, _) = with_tracker(|t| tr.key(t, mac, value != 0));
                    forward(&tx, ev);
                }
            }
            for i in gone.into_iter().rev() {
                devices.remove(i);
            }
            if devices.is_empty() {
                bail!("every keyboard disappeared");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::portal::trigger;
    use crate::shortcut::{Kind, Shortcut};

    #[test]
    fn portal_triggers() {
        let s: Shortcut = "ctrl+shift+space".parse().unwrap();
        assert_eq!(trigger(&s, None), "CTRL+SHIFT+space");
        assert_eq!(trigger(&s, Some(Kind::Option)), "CTRL+ALT+SHIFT+space");
        let s: Shortcut = "opt+f5".parse().unwrap();
        assert_eq!(trigger(&s, None), "ALT+F5");
        // Modifier-only shortcuts cannot be bound: the portal gets a default.
        let s: Shortcut = "right-ctrl".parse().unwrap();
        assert_eq!(trigger(&s, None), "CTRL+SHIFT+space");
        let s: Shortcut = "ctrl+cmd+d".parse().unwrap();
        assert_eq!(trigger(&s, None), "CTRL+LOGO+d");
    }
}
