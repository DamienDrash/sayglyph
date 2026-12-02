//! Signed automatic updates (Tauri updater plugin, minisign).
//!
//! The rules (when to check, what counts as newer, policy, placeholder key)
//! live in `sayglyph_core::update`; this module runs them. Everything happens
//! in Rust: the webview gets three commands (status, check, install) and no
//! updater permission of the plugin itself, so it can neither choose a
//! download address nor skip the user's confirmation.
//!
//! - Automatic: a background thread looks once an hour whether a check is
//!   due (at most one a day) and, if a newer version exists, offers it in the
//!   tray menu and in Settings. Nothing is downloaded without the user.
//! - On demand: tray menu *Check for updates …* and Settings → Updates.
//! - Install: download, signature check against the compiled-in public key
//!   (including the signed version), install, restart.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sayglyph_core::update::{self, Blocked};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Error as UpdaterError, Update, UpdaterExt};

use crate::AppState;

/// First automatic look after start, then once an hour.
const FIRST_LOOK: Duration = Duration::from_secs(90);
const LOOK_EVERY: Duration = Duration::from_secs(3600);

#[derive(Debug, Clone, Default, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Status {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available {
        version: String,
        notes: Option<String>,
        date: Option<String>,
    },
    Downloading {
        received: u64,
        total: Option<u64>,
    },
    Installing,
    /// This installation is updated by its installer or package manager
    /// (MSI, deb, rpm, a development build): there is no artifact for it.
    Unsupported,
    Failed {
        message: String,
    },
}

#[derive(Default)]
pub struct Updates {
    status: Mutex<Status>,
    pending: Mutex<Option<Update>>,
    busy: AtomicBool,
}

/// Runs `f` with the busy flag set; refuses a second check or install
/// meanwhile.
struct Busy<'a>(&'a AtomicBool);

impl<'a> Busy<'a> {
    fn take(flag: &'a AtomicBool) -> Option<Self> {
        flag.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| Self(flag))
    }
}

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// The public key compiled in from `tauri.conf.json`.
fn pubkey(app: &AppHandle) -> String {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|v| v.get("pubkey"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn blocked(app: &AppHandle) -> Option<Blocked> {
    let allowed = app
        .try_state::<AppState>()
        .is_some_and(|s| s.engine.shared.policy.updates_allowed());
    update::blocked(allowed, &pubkey(app))
}

/// The automatic check as the policy leaves it, and whether it is locked.
fn auto(app: &AppHandle) -> (bool, bool) {
    app.try_state::<AppState>().map_or((false, false), |s| {
        let e = s.engine.shared.effective.read().unwrap();
        (e.settings.update_check, e.locked.contains(&"update_check"))
    })
}

pub fn view(app: &AppHandle) -> Value {
    let (auto, locked) = auto(app);
    let status = app
        .try_state::<Updates>()
        .map(|u| u.status.lock().unwrap().clone())
        .unwrap_or_default();
    json!({
        "status": status,
        "blocked": blocked(app),
        "auto": auto,
        "locked": locked,
        "last_check": update::State::load().last_check,
        "current": sayglyph_core::VERSION,
    })
}

fn set(app: &AppHandle, status: Status) {
    if let Some(u) = app.try_state::<Updates>() {
        *u.status.lock().unwrap() = status;
    }
    let _ = app.emit_to("main", "update-status", view(app));
    crate::update_tray(app);
}

/// Version of an update that waits for the user, for the tray menu.
pub fn available_version(app: &AppHandle) -> Option<String> {
    match &*app.try_state::<Updates>()?.status.lock().unwrap() {
        Status::Available { version, .. } => Some(version.clone()),
        _ => None,
    }
}

/// Starts the hourly look for a due automatic check.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::Builder::new()
        .name("sayglyph-updates".into())
        .spawn(move || {
            std::thread::sleep(FIRST_LOOK);
            loop {
                if update::due(blocked(&app), auto(&app).0) {
                    tauri::async_runtime::block_on(check(&app));
                }
                std::thread::sleep(LOOK_EVERY);
            }
        })
        .expect("spawn update thread");
}

/// Looks for an update. Records the time (automatic and on demand alike),
/// so the next automatic check is a day later.
pub async fn check(app: &AppHandle) {
    if blocked(app).is_some() {
        set(app, Status::Idle);
        return;
    }
    let Some(updates) = app.try_state::<Updates>() else {
        return;
    };
    let Some(_busy) = Busy::take(&updates.busy) else {
        return;
    };
    set(app, Status::Checking);
    if let Err(e) = update::State::record_now() {
        log::warn!("update state: {e:#}");
    }
    let quit = app.clone();
    let checked = match app
        .updater_builder()
        .timeout(Duration::from_secs(60))
        // Windows: the installer replaces the app; free the engine first.
        .on_before_exit(move || {
            if let Some(s) = quit.try_state::<AppState>() {
                s.engine.shutdown();
            }
        })
        .build()
    {
        Ok(u) => u.check().await,
        Err(e) => Err(e),
    };
    let status = match checked {
        Ok(Some(u)) if update::is_newer(&u.current_version, &u.version) => {
            let status = Status::Available {
                version: u.version.clone(),
                notes: u.body.clone(),
                date: u
                    .raw_json
                    .get("pub_date")
                    .and_then(Value::as_str)
                    .map(String::from),
            };
            log::info!("update {} available", u.version);
            *updates.pending.lock().unwrap() = Some(u);
            status
        }
        // Not newer (the plugin already refuses that): never a downgrade.
        Ok(_) => {
            *updates.pending.lock().unwrap() = None;
            Status::UpToDate
        }
        Err(UpdaterError::TargetsNotFound(_) | UpdaterError::TargetNotFound(_)) => {
            Status::Unsupported
        }
        Err(e) => {
            log::warn!("update check: {e}");
            Status::Failed {
                message: e.to_string(),
            }
        }
    };
    set(app, status);
}

/// Downloads, verifies and installs the update the user confirmed, then
/// restarts. On Windows the installer ends the app itself.
async fn install(app: &AppHandle) -> Result<(), String> {
    if let Some(b) = blocked(app) {
        return Err(format!("updates are not available: {b:?}"));
    }
    let updates = app.try_state::<Updates>().ok_or("not ready")?;
    let _busy = Busy::take(&updates.busy).ok_or("an update check or install is running")?;
    let update = updates
        .pending
        .lock()
        .unwrap()
        .clone()
        .ok_or("no update to install; check again")?;
    if !update::is_newer(&update.current_version, &update.version) {
        return Err("refusing a version that is not newer".into());
    }
    let (from, to) = (update.current_version.clone(), update.version.clone());
    set(
        app,
        Status::Downloading {
            received: 0,
            total: None,
        },
    );
    let mut received = 0u64;
    let mut shown = 0u64;
    let progress = app.clone();
    let finished = app.clone();
    let result = update
        .download_and_install(
            |chunk, total| {
                received += chunk as u64;
                // About every 256 KiB, not per chunk.
                if received - shown >= 256 * 1024 || total == Some(received) {
                    shown = received;
                    set(&progress, Status::Downloading { received, total });
                }
            },
            move || set(&finished, Status::Installing),
        )
        .await;
    match result {
        Ok(()) => {
            sayglyph_core::audit::log("update_installed", json!({"from": from, "to": to}));
            log::info!("update {to} installed; restarting");
            if let Some(s) = app.try_state::<AppState>() {
                s.engine.shutdown();
            }
            app.restart();
        }
        Err(e) => {
            let message = e.to_string();
            log::warn!("update install: {message}");
            set(
                app,
                Status::Failed {
                    message: message.clone(),
                },
            );
            Err(message)
        }
    }
}

#[tauri::command]
pub fn update_status(app: AppHandle) -> Value {
    view(&app)
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Value {
    check(&app).await;
    view(&app)
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    install(&app).await
}
