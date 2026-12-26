//! Whether speech recognition and clean-up run on a graphics card.
//!
//! macOS always uses Metal, a build with the feature `cuda` always CUDA.
//! Windows and Linux packages (feature `vulkan`) decide on this computer,
//! once per run: the model host lists the Vulkan devices in a process of its
//! own ([`sayglyph_gpu`]), and only a card worth using is used. Without one,
//! or when anything about it fails, the processor computes with the
//! processor's defaults.
//!
//! `SAYGLYPH_GPU=off` keeps everything on the processor, `on` also accepts a
//! small card or the one in the processor.

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use sayglyph_gpu::{Device, Mode};

/// Every device this build runs on has a GPU: Metal, or CUDA where that is
/// compiled in.
pub const BUILT_IN: bool = cfg!(any(target_os = "macos", feature = "cuda"));

/// Whether the packages' runtime decision applies.
const VULKAN: bool = cfg!(all(
    feature = "vulkan",
    not(any(target_os = "macos", feature = "cuda"))
));

/// Listing starts the graphics drivers; a driver that takes longer than this
/// is not one to rely on.
const LIST_TIMEOUT: Duration = Duration::from_secs(10);

/// A card that ended the app this many times in a row while it was tried is
/// left alone until the driver or Sayglyph changes.
const MAX_CRASHES: u32 = 2;

/// Whether models run on a GPU here. The first call may take a moment (it
/// asks the graphics drivers).
pub fn available() -> bool {
    BUILT_IN || device().is_some()
}

/// The Vulkan device in use; `None` for the processor, Metal and CUDA.
pub fn device() -> Option<&'static Device> {
    static DEVICE: OnceLock<Option<Device>> = OnceLock::new();
    DEVICE
        .get_or_init(|| if VULKAN { find() } else { None })
        .as_ref()
}

/// What computes, in words (`sayglyph doctor`).
pub fn describe() -> String {
    match device() {
        Some(d) => format!("{} ({})", d.name, d.driver),
        None if cfg!(target_os = "macos") => "Metal".into(),
        None if BUILT_IN => "CUDA".into(),
        None => "processor".into(),
    }
}

fn find() -> Option<Device> {
    let mode = Mode::parse(
        std::env::var("SAYGLYPH_GPU").ok().as_deref(),
        crate::TEST_HOOKS,
    );
    if mode == Mode::Off {
        log::info!("graphics card: not used (SAYGLYPH_GPU)");
        return None;
    }
    let devices = match crate::llm::host_binary().and_then(|bin| list(&bin, LIST_TIMEOUT)) {
        Ok(d) => d,
        Err(e) => {
            log::warn!("graphics card: {e:#}; the processor computes");
            return None;
        }
    };
    let found = sayglyph_gpu::choose(&devices, mode).cloned();
    match &found {
        Some(d) => log::info!("graphics card: {} ({})", d.name, d.driver),
        None => log::info!(
            "graphics card: none to use among {} devices; the processor computes",
            devices.len()
        ),
    }
    let found = found?;
    if let Ok(file) = trial_file()
        && crashes(&file, &trial_key(&found)) >= MAX_CRASHES
    {
        log::warn!(
            "graphics card: {} ended Sayglyph before; the processor computes until the driver or Sayglyph is updated",
            found.name
        );
        return None;
    }
    Some(found)
}

/// Asks the model host for the devices.
fn list(bin: &Path, timeout: Duration) -> Result<Vec<Device>> {
    let mut cmd = Command::new(bin);
    cmd.arg("--gpu-devices")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    driver_env(&mut cmd);
    let mut child = cmd
        .spawn()
        .with_context(|| format!("start {}", bin.display()))?;
    let mut stdout = child.stdout.take().context("device list")?;
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        std::io::Read::read_to_string(&mut stdout, &mut text).map(|_| text)
    });
    let deadline = Instant::now() + timeout;
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            bail!("the graphics driver did not answer in time");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    if !status.success() {
        bail!("listing the devices failed ({status})");
    }
    let text = reader
        .join()
        .map_err(|_| anyhow::anyhow!("device list"))?
        .context("device list")?;
    sayglyph_gpu::parse_devices(text.trim()).map_err(anyhow::Error::msg)
}

/// The environment of a host that uses the graphics card: empty except for
/// what the drivers need to be found and to keep their shader cache.
pub(crate) fn driver_env(cmd: &mut Command) {
    #[cfg(windows)]
    const KEEP: &[&str] = &[
        "SystemRoot",
        "SystemDrive",
        "ProgramData",
        "ProgramFiles",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
        "TEMP",
        "TMP",
    ];
    #[cfg(not(windows))]
    const KEEP: &[&str] = &[
        "HOME",
        "XDG_CACHE_HOME",
        "XDG_CONFIG_HOME",
        "XDG_CONFIG_DIRS",
        "XDG_DATA_HOME",
        "XDG_DATA_DIRS",
        "VK_DRIVER_FILES",
        "VK_ICD_FILENAMES",
    ];
    cmd.env_clear();
    for key in KEEP {
        if let Some(v) = std::env::var_os(key) {
            cmd.env(key, v);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: no console window for the helper of a GUI app.
        cmd.creation_flags(0x0800_0000);
    }
}

/// Runs `work`, the first use of the card in this process. Should it end the
/// process, the file left behind says so at the next start.
pub(crate) fn trial<T>(work: impl FnOnce() -> T) -> T {
    match (device(), trial_file()) {
        (Some(d), Ok(file)) => trial_in(&file, &trial_key(d), work),
        _ => work(),
    }
}

fn trial_in<T>(file: &Path, key: &str, work: impl FnOnce() -> T) -> T {
    let n = crashes(file, key) + 1;
    if let Err(e) = std::fs::write(file, format!("{n} {key}")) {
        log::warn!("{}: {e}", file.display());
    }
    let r = work();
    let _ = std::fs::remove_file(file);
    r
}

fn trial_file() -> Result<std::path::PathBuf> {
    crate::paths::ensure_home()?;
    Ok(crate::paths::home()?.join("gpu-trial"))
}

/// A new driver or a new Sayglyph gets a new chance.
fn trial_key(d: &Device) -> String {
    format!("{} {} {}", d.id(), d.driver_version, crate::VERSION)
}

/// How many trials with this key ended the process, one after the other.
fn crashes(file: &Path, key: &str) -> u32 {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    match text.split_once(' ') {
        Some((n, k)) if k == key => n.parse().unwrap_or(0),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_that_ends_the_app_twice_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("gpu-trial");
        assert_eq!(crashes(&file, "card 1"), 0);
        // A trial that works leaves nothing.
        assert_eq!(trial_in(&file, "card 1", || 7), 7);
        assert!(!file.exists());
        // One that never comes back: the file stays (here: copied out).
        let copy = dir.path().join("copy");
        for n in 1..=2 {
            trial_in(&file, "card 1", || std::fs::copy(&file, &copy).unwrap());
            std::fs::copy(&copy, &file).unwrap();
            assert_eq!(crashes(&file, "card 1"), n);
        }
        assert!(crashes(&file, "card 1") >= MAX_CRASHES);
        // Another driver version starts afresh.
        assert_eq!(crashes(&file, "card 2"), 0);
        std::fs::write(&file, "junk").unwrap();
        assert_eq!(crashes(&file, "card 1"), 0);
    }

    #[cfg(unix)]
    #[test]
    fn a_host_that_hangs_crashes_or_babbles_means_no_card() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let run = |name: &str, body: &str, timeout| {
            let bin = dir.path().join(name);
            std::fs::write(&bin, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
            // Another test thread may hold the new file open for a fork
            // (ETXTBSY on Linux); try again briefly.
            let mut r = list(&bin, timeout);
            for _ in 0..50 {
                match &r {
                    Err(e) if format!("{e:#}").contains("Text file busy") => {
                        std::thread::sleep(Duration::from_millis(20));
                        r = list(&bin, timeout);
                    }
                    _ => break,
                }
            }
            r
        };
        let long = Duration::from_secs(30);
        assert_eq!(run("none", "echo '[]'", long).unwrap(), Vec::new());
        assert!(run("babble", "echo hello", long).is_err());
        assert!(run("crash", "kill -SEGV $$", long).is_err());
        let started = Instant::now();
        let e = run("hang", "exec sleep 60", Duration::from_millis(200)).unwrap_err();
        assert!(e.to_string().contains("in time"), "{e}");
        assert!(started.elapsed() < Duration::from_secs(30));
        assert!(list(&dir.path().join("missing"), long).is_err());
    }

    #[test]
    fn without_the_feature_the_build_decides() {
        if !VULKAN {
            assert_eq!(device(), None);
            assert_eq!(available(), BUILT_IN);
        }
        assert!(!describe().is_empty());
    }
}
