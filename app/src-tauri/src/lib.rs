//! Sayglyph desktop app: a menu bar (macOS) or tray (Windows, Linux) app over
//! `sayglyph-core`.
//!
//! The core engine does all the work; this layer owns the windows (main app
//! and the click-through recording overlay), the menu bar item, permissions
//! and the command bridge to the UI.

mod commands;
mod notch;
mod permissions;
mod tray_text;
mod updater;
mod watchdog;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sayglyph_core::engine::{self, Command, Event, Mode, Phase};
use sayglyph_core::settings::OverlayPosition;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

pub struct AppState {
    pub engine: engine::Handle,
    pub downloads: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

use notch::{OVERLAY_H, OVERLAY_W};

/// Notices the recording indicator shows (coral) and announces: the ones
/// about the dictation that was just tried. Keep in step with
/// `INDICATOR_NOTICES` in app/src/lib/notch/states.ts.
const INDICATOR_NOTICES: [&str; 6] = [
    "nothing_heard",
    "dictation_failed",
    "microphone",
    "not_ready",
    "still_loading",
    "app_blocked",
];

/// How long the indicator stays after the dictation ended: the pill shows
/// the result, then shrinks back into the notch (520 ms) before the window
/// goes. The pill's own timers (app/src/lib/notch/states.ts) are shorter.
const LINGER_CANCELLED_MS: u64 = 700;
const LINGER_DONE_MS: u64 = 2300;
const LINGER_ERROR_MS: u64 = 3500;

/// Outcome of the current dictation: 0 none, 1 done, 2 error.
static OUTCOME: AtomicU8 = AtomicU8::new(0);
/// Bumped by every show and every scheduled hide; a hide runs only if
/// nothing happened since it was scheduled.
static OVERLAY_GEN: AtomicU64 = AtomicU64::new(0);

pub fn run() {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("info,whisper_rs=warn"),
    )
    .init();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app)
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        // Endpoint, public key, signed version and no downgrades: tauri.conf.json.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updater::Updates::default())
        .setup(|app| {
            // SIGTERM (logout, shutdown, kill) and SIGINT take the normal exit
            // path, so the engine frees its GPU resources before exit.
            let quit = app.handle().clone();
            let _ = ctrlc::set_handler(move || quit.exit(0));
            // Main thread: learn which key types "v" before the first paste.
            sayglyph_core::insert::refresh_paste_key();
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            create_main(app.handle())?;
            create_overlay(app.handle())?;
            let handle = app.handle().clone();
            let engine = engine::spawn(
                engine::Options {
                    listen_keys: false,
                    live_text: true,
                    ..Default::default()
                },
                Arc::new(move |e| on_engine_event(&handle, e)),
            )?;
            app.manage(AppState {
                engine: engine.clone(),
                downloads: Mutex::new(HashMap::new()),
            });
            build_tray(app.handle())?;
            // Retries until Input Monitoring (macOS) or the portal (Wayland)
            // allows it, and restarts the listener if it ever stops.
            engine.keep_key_listener_running()?;
            let s = engine.settings();
            if !s.onboarding_done {
                show_main(app.handle());
            }
            sync_autostart(app.handle(), s.launch_at_login);
            updater::start(app.handle());
            // Debug and test-hooks builds: warn when the main thread blocks.
            watchdog::start(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main"
                && let tauri::WindowEvent::CloseRequested { api, .. } = event
            {
                // Closing keeps Sayglyph running in the menu bar.
                api.prevent_close();
                let _ = window.hide();
                #[cfg(target_os = "macos")]
                let _ = window
                    .app_handle()
                    .set_activation_policy(tauri::ActivationPolicy::Accessory);
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::get_settings,
            commands::save_settings,
            commands::list_models,
            commands::download_model,
            commands::cancel_download,
            commands::remove_model,
            commands::list_input_devices,
            commands::list_languages,
            commands::list_running_apps,
            commands::get_history,
            commands::delete_history,
            commands::clear_history,
            commands::export_history,
            commands::get_dictionary,
            commands::add_dictionary,
            commands::delete_dictionary,
            commands::get_dictionary_suggestions,
            commands::accept_dictionary_suggestion,
            commands::dismiss_dictionary_suggestion,
            commands::import_dictionary,
            commands::export_dictionary,
            commands::get_snippets,
            commands::save_snippet,
            commands::delete_snippet,
            commands::import_snippets,
            commands::export_snippets,
            commands::get_stats,
            commands::toggle_dictation,
            commands::cancel_dictation,
            commands::paste_last,
            commands::insert_raw,
            commands::copy_text,
            commands::clean_text,
            commands::transcribe_file,
            commands::open_permission,
            commands::get_audit,
            commands::open_data_folder,
            commands::reset_all,
            commands::show_main,
            commands::shortcut_presets,
            commands::shortcuts_overlap,
            commands::record_shortcut,
            commands::cancel_record_shortcut,
            updater::update_status,
            updater::check_update,
            updater::install_update,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Sayglyph")
        .run(|app, ev| {
            if let tauri::RunEvent::Exit = ev {
                // Free Metal resources before exit handlers run.
                if let Some(s) = app.try_state::<AppState>() {
                    s.engine.shutdown();
                }
            }
        });
}

fn create_main(app: &AppHandle) -> tauri::Result<()> {
    WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Sayglyph")
        .inner_size(1180.0, 780.0)
        .min_inner_size(920.0, 600.0)
        // ⌘/Ctrl with + − 0 scale the page (WCAG 1.4.4: text up to 200 %);
        // macOS and Linux need `core:webview:allow-set-webview-zoom`.
        .zoom_hotkeys_enabled(true)
        .visible(false)
        .build()?;
    Ok(())
}

/// The recording indicator: one fixed-size, transparent, click-through
/// window that never takes the focus (see `notch`).
fn create_overlay(app: &AppHandle) -> tauri::Result<()> {
    let w = WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("overlay.html".into()))
        .title("Sayglyph overlay")
        .inner_size(OVERLAY_W, OVERLAY_H)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .build()?;
    #[cfg(target_os = "linux")]
    overlay_window::realize(&w)?;
    w.set_ignore_cursor_events(true)?;
    #[cfg(target_os = "macos")]
    notch::configure(&w);
    Ok(())
}

pub fn show_main(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn navigate(app: &AppHandle, screen: &str) {
    show_main(app);
    let _ = app.emit_to("main", "navigate", screen.to_string());
}

/// Shows the indicator on the screen under the mouse pointer: hanging from
/// the notch (or top centre, or bottom, per settings) without taking focus.
/// Main thread only.
fn show_overlay(app: &AppHandle) {
    OVERLAY_GEN.fetch_add(1, Ordering::SeqCst);
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let pos = state.engine.settings().overlay;
    if pos == OverlayPosition::Hidden {
        return;
    }
    let Some(w) = app.get_webview_window("overlay") else {
        return;
    };
    // Language and shortcut for the labels; the overlay may not call commands.
    let view = commands::eff_view(&state.engine.shared.effective.read().unwrap());
    let _ = app.emit_to("overlay", "settings-changed", &view);
    #[cfg(target_os = "macos")]
    {
        let screen = notch::screen_under_cursor().unwrap_or_default();
        let (x, y, geometry) = notch::place(&screen, pos);
        let _ = app.emit_to("overlay", "overlay-geometry", geometry);
        notch::show_at(&w, x, y);
    }
    #[cfg(not(target_os = "macos"))]
    {
        if let Some((x, y, geometry)) = place_on_monitor(app, pos) {
            let _ = app.emit_to("overlay", "overlay-geometry", geometry);
            let _ = w.set_position(tauri::PhysicalPosition::new(x as i32, y as i32));
        }
        overlay_window::show(&w);
    }
}

/// Windows and Linux: the monitor under the pointer (else the primary one)
/// and the pill's place on it.
#[cfg(not(target_os = "macos"))]
fn place_on_monitor(app: &AppHandle, pos: OverlayPosition) -> Option<(f64, f64, notch::Geometry)> {
    let monitor = app
        .cursor_position()
        .ok()
        .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())?;
    let work = monitor.work_area();
    let rect = notch::PxRect {
        x: f64::from(work.position.x),
        y: f64::from(work.position.y),
        w: f64::from(work.size.width),
        h: f64::from(work.size.height),
    };
    Some(notch::place_pc(rect, monitor.scale_factor(), pos))
}

/// Shows and hides the indicator without ever taking the focus from the app
/// the user dictates into. Windows: `SW_SHOWNOACTIVATE` and topmost without
/// activation, directly on the window (the generic show may activate it).
#[cfg(windows)]
mod overlay_window {
    use tauri::WebviewWindow;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_TOPMOST, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SetWindowPos, ShowWindow,
    };

    fn hwnd(w: &WebviewWindow) -> Option<HWND> {
        w.hwnd().ok().map(|h| HWND(h.0))
    }

    pub fn show(w: &WebviewWindow) {
        let Some(h) = hwnd(w) else { return };
        unsafe {
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(
                h,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
            );
        }
    }

    pub fn hide(w: &WebviewWindow) {
        if let Some(h) = hwnd(w) {
            let _ = unsafe { ShowWindow(h, SW_HIDE) };
        }
    }

    /// Asks Narrator, NVDA and other UI Automation clients to read `text`:
    /// a notification event raised on the indicator window, the same way
    /// Windows' own background notices do. Main thread only.
    pub fn announce(w: &WebviewWindow, text: &str) {
        use windows::Win32::UI::Accessibility::{
            NotificationKind_ActionCompleted, NotificationProcessing_ImportantMostRecent,
            UiaHostProviderFromHwnd, UiaRaiseNotificationEvent,
        };
        use windows::core::BSTR;
        let Some(h) = hwnd(w) else { return };
        if text.is_empty() {
            return;
        }
        // SAFETY: a valid window handle of this process; the provider is a
        // COM object UI Automation creates for it and releases on drop.
        unsafe {
            if let Ok(provider) = UiaHostProviderFromHwnd(h) {
                let _ = UiaRaiseNotificationEvent(
                    &provider,
                    NotificationKind_ActionCompleted,
                    NotificationProcessing_ImportantMostRecent,
                    &BSTR::from(text),
                    &BSTR::from("sayglyph-result"),
                );
            }
        }
    }
}

/// Linux: the window is created unfocusable, so showing it keeps the focus.
#[cfg(not(any(target_os = "macos", windows)))]
mod overlay_window {
    use tauri::WebviewWindow;

    /// Gives the hidden window its GDK window. tao 0.38 unwraps that one when
    /// it makes a window ignore the pointer, and GTK creates it only on the
    /// first show: without this the app aborts at start
    /// (scripts/linux-start-check.sh).
    #[cfg(target_os = "linux")]
    pub fn realize(w: &WebviewWindow) -> tauri::Result<()> {
        use gtk::prelude::WidgetExt;
        w.gtk_window()?.realize();
        Ok(())
    }

    /// Clicks go through the indicator: said again on every show, in case
    /// the display server forgot it while the window was hidden.
    pub fn show(w: &WebviewWindow) {
        let _ = w.show();
        let _ = w.set_ignore_cursor_events(true);
    }

    pub fn hide(w: &WebviewWindow) {
        let _ = w.hide();
    }
}

/// Hides the indicator after `ms`, unless it was shown again meanwhile or
/// a dictation is running.
fn schedule_hide(app: &AppHandle, ms: u64) {
    let generation = OVERLAY_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(ms));
        let app2 = app.clone();
        let _ = app.run_on_main_thread(move || {
            if OVERLAY_GEN.load(Ordering::SeqCst) != generation {
                return;
            }
            let idle = app2.try_state::<AppState>().is_none_or(|s| {
                !matches!(
                    *s.engine.shared.phase.read().unwrap(),
                    Phase::Recording { .. } | Phase::Processing { .. }
                )
            });
            if idle {
                hide_overlay(&app2);
            }
        });
    });
}

fn hide_overlay(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("overlay") {
        #[cfg(target_os = "macos")]
        let _ = w.hide();
        #[cfg(not(target_os = "macos"))]
        overlay_window::hide(&w);
    }
}

/// Reads `text` to screen-reader users. Only results are announced, never
/// "listening": speech while the microphone is open would be dictated.
/// macOS: an announcement request to VoiceOver. Windows: a UI Automation
/// notification on the indicator window (Narrator, NVDA). Linux: the
/// indicator page has a live region (`Overlay.svelte`); AT-SPI has no
/// announcement an app can send without a focused accessible, see
/// docs/ACCESSIBILITY.md.
fn announce(app: &AppHandle, text: String) {
    #[cfg(target_os = "macos")]
    let _ = app.run_on_main_thread(move || notch::announce(&text));
    #[cfg(windows)]
    {
        let app2 = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(w) = app2.get_webview_window("overlay") {
                overlay_window::announce(&w, &text);
            }
        });
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    let _ = (app, text);
}

fn on_engine_event(app: &AppHandle, e: Event) {
    match &e {
        Event::Phase(p) => {
            let _ = app.emit("phase", p);
            let app2 = app.clone();
            let visible = matches!(p, Phase::Recording { .. } | Phase::Processing { .. });
            let recording = matches!(p, Phase::Recording { .. });
            if recording {
                OUTCOME.store(0, Ordering::SeqCst);
            }
            let _ = app.run_on_main_thread(move || {
                if recording {
                    // The layout may have changed since the last paste; the
                    // lookup must run here, on the main thread.
                    sayglyph_core::insert::refresh_paste_key();
                }
                if visible {
                    show_overlay(&app2);
                } else {
                    // The pill shows the result, then shrinks into the notch.
                    let linger = match OUTCOME.load(Ordering::SeqCst) {
                        1 => LINGER_DONE_MS,
                        2 => LINGER_ERROR_MS,
                        _ => LINGER_CANCELLED_MS,
                    };
                    schedule_hide(&app2, linger);
                }
                update_tray(&app2);
            });
        }
        Event::Level { level, seconds } => {
            let _ = app.emit_to(
                "overlay",
                "level",
                serde_json::json!({"level": level, "seconds": seconds}),
            );
            let _ = app.emit_to(
                "main",
                "level",
                serde_json::json!({"level": level, "seconds": seconds}),
            );
        }
        // Live text: the indicator only. Never announced (it would be read
        // aloud into the microphone) and never sent to the main window.
        Event::Partial { text } => {
            let _ = app.emit_to("overlay", "partial", text);
        }
        Event::Done(d) => {
            let _ = app.emit("done", d);
            OUTCOME.store(1, Ordering::SeqCst);
            let (lang, _) = tray_lang(app);
            let key = if d.inserted {
                "overlay.inserted"
            } else {
                "overlay.copied"
            };
            announce(app, tray_text::text(lang, key, &[]));
        }
        Event::Notice {
            level,
            code,
            message,
            detail,
        } => {
            let _ = app.emit(
                "notice",
                serde_json::json!({"level": level, "code": code, "message": message, "detail": detail}),
            );
            if INDICATOR_NOTICES.contains(code) {
                OUTCOME.store(2, Ordering::SeqCst);
                let (lang, key) = tray_lang(app);
                let text = if *code == "nothing_heard" {
                    tray_text::text(lang, "overlay.nothingHeard", &[])
                } else {
                    let detail = detail.as_deref().unwrap_or(message);
                    tray_text::text(
                        lang,
                        &format!("notice.{code}"),
                        &[("detail", detail), ("key", &key)],
                    )
                };
                announce(app, text);
                // Failures before a recording starts (microphone, not ready)
                // come without a phase change: show the pill for them too.
                let app2 = app.clone();
                let _ = app.run_on_main_thread(move || {
                    let live = app2.try_state::<AppState>().is_some_and(|s| {
                        matches!(
                            *s.engine.shared.phase.read().unwrap(),
                            Phase::Recording { .. } | Phase::Processing { .. }
                        )
                    });
                    if !live {
                        show_overlay(&app2);
                        schedule_hide(&app2, LINGER_ERROR_MS);
                    }
                });
            }
        }
    }
}

/// UI language and shortcut text for the menu-bar menu.
fn tray_lang(app: &AppHandle) -> (&'static str, String) {
    let Some(state) = app.try_state::<AppState>() else {
        return ("en", "fn".into());
    };
    let settings = state
        .engine
        .shared
        .effective
        .read()
        .unwrap()
        .settings
        .clone();
    let lang = tray_text::resolve(&settings.ui_language);
    (lang, tray_text::keys(lang, &settings.trigger.caps()))
}

fn phase_label(p: &Phase, lang: &str, key: &str) -> String {
    let t = |k: &str| tray_text::text(lang, k, &[("key", key)]);
    match p {
        Phase::Loading { what } => tray_text::text(lang, "tray.loading", &[("what", what)]),
        Phase::Idle => t("tray.ready"),
        Phase::Recording {
            hands_free: true, ..
        } => t("tray.listeningHandsFree"),
        Phase::Recording {
            mode: Mode::Command,
            ..
        } => t("tray.listeningCommand"),
        Phase::Recording { .. } => t("tray.listening"),
        Phase::Processing { .. } => t("tray.transcribing"),
        Phase::Unavailable { message } => {
            let reason = message.chars().take(60).collect::<String>();
            tray_text::text(lang, "tray.needsSetup", &[("reason", &reason)])
        }
    }
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let (lang, _) = tray_lang(app);
    let t = |k: &str| tray_text::text(lang, k, &[]);
    let status = MenuItem::with_id(app, "status", t("tray.status"), false, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", t("tray.startHandsFree"), true, None::<&str>)?;
    let paste = MenuItem::with_id(app, "paste_last", t("tray.pasteLast"), true, None::<&str>)?;
    let raw = MenuItem::with_id(app, "insert_raw", t("tray.insertRaw"), true, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", t("tray.open"), true, None::<&str>)?;
    let history = MenuItem::with_id(app, "history", t("tray.history"), true, None::<&str>)?;
    let updates = MenuItem::with_id(
        app,
        "check_updates",
        t("tray.checkUpdates"),
        true,
        None::<&str>,
    )?;
    let settings = MenuItem::with_id(
        app,
        "settings",
        t("tray.settings"),
        true,
        Some("CmdOrCtrl+,"),
    )?;
    let quit = MenuItem::with_id(app, "quit", t("tray.quit"), true, Some("CmdOrCtrl+Q"))?;
    let menu = Menu::with_items(
        app,
        &[
            &status,
            &PredefinedMenuItem::separator(app)?,
            &toggle,
            &paste,
            &raw,
            &PredefinedMenuItem::separator(app)?,
            &open,
            &history,
            &settings,
            &updates,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;
    // macOS: a template glyph the menu bar tints. Windows task bars and
    // Linux panels show icons as they are: the coloured app icon.
    #[cfg(target_os = "macos")]
    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))?;
    #[cfg(not(target_os = "macos"))]
    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/32x32.png"))?;
    TrayIconBuilder::with_id("main")
        // Tints the glyph on macOS only; elsewhere the same as `.icon(icon)`.
        .icon_templated(icon)
        .tooltip("Sayglyph")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, ev| match ev.id().as_ref() {
            "toggle" => send(
                app,
                Command::Toggle {
                    mode: Mode::Dictate,
                },
            ),
            "paste_last" => send(app, Command::PasteLast),
            "insert_raw" => send(app, Command::InsertRaw),
            "open" => navigate(app, "home"),
            "history" => navigate(app, "history"),
            "settings" => navigate(app, "settings"),
            "check_updates" => {
                // Shows Settings → Updates; looks unless an update already waits.
                navigate(app, "settings#updates");
                if updater::available_version(app).is_none() {
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move { updater::check(&app).await });
                }
            }
            "quit" => {
                if let Some(s) = app.try_state::<AppState>() {
                    s.engine.shutdown();
                }
                app.exit(0);
            }
            _ => {}
        })
        .build(app)?;
    app.manage(TrayItems {
        status,
        toggle,
        paste,
        raw,
        open,
        history,
        settings,
        updates,
        quit,
    });
    Ok(())
}

struct TrayItems {
    status: MenuItem<tauri::Wry>,
    toggle: MenuItem<tauri::Wry>,
    paste: MenuItem<tauri::Wry>,
    raw: MenuItem<tauri::Wry>,
    open: MenuItem<tauri::Wry>,
    history: MenuItem<tauri::Wry>,
    settings: MenuItem<tauri::Wry>,
    updates: MenuItem<tauri::Wry>,
    quit: MenuItem<tauri::Wry>,
}

pub(crate) fn update_tray(app: &AppHandle) {
    let (Some(items), Some(state)) = (app.try_state::<TrayItems>(), app.try_state::<AppState>())
    else {
        return;
    };
    let phase = state.engine.shared.phase.read().unwrap().clone();
    let (lang, key) = tray_lang(app);
    let t = |k: &str| tray_text::text(lang, k, &[]);
    let status = match &state.engine.shared.policy_error {
        // Fail closed: name the file, the Home banner gives the reason.
        Some(e) => tray_text::text(lang, "tray.policyInvalid", &[("file", &e.source)]),
        None => phase_label(&phase, lang, &key),
    };
    // The tooltip is the tray icon's accessible name on Windows and Linux
    // (and its help text on macOS): it carries the state, not only the name.
    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_tooltip(Some(format!("Sayglyph – {status}")));
    }
    let _ = items.status.set_text(status);
    let recording = matches!(phase, Phase::Recording { .. });
    let _ = items.toggle.set_text(if recording {
        t("tray.stop")
    } else {
        t("tray.startHandsFree")
    });
    // The language may have changed since the menu was built.
    let _ = items.paste.set_text(t("tray.pasteLast"));
    let _ = items.raw.set_text(t("tray.insertRaw"));
    let _ = items.open.set_text(t("tray.open"));
    let _ = items.history.set_text(t("tray.history"));
    let _ = items.settings.set_text(t("tray.settings"));
    let _ = items
        .updates
        .set_text(match updater::available_version(app) {
            Some(v) => tray_text::text(lang, "tray.updateAvailable", &[("version", &v)]),
            None => t("tray.checkUpdates"),
        });
    let _ = items.quit.set_text(t("tray.quit"));
    let _ = items
        .toggle
        .set_enabled(matches!(phase, Phase::Idle | Phase::Recording { .. }));
}

fn send(app: &AppHandle, c: Command) {
    if let Some(s) = app.try_state::<AppState>() {
        s.engine.send(c);
    }
}

pub fn sync_autostart(app: &AppHandle, enabled: bool) {
    use tauri_plugin_autostart::ManagerExt;
    let al = app.autolaunch();
    let is = al.is_enabled().unwrap_or(false);
    let r = match (enabled, is) {
        (true, false) => al.enable(),
        (false, true) => al.disable(),
        _ => Ok(()),
    };
    if let Err(e) = r {
        log::warn!("launch at login: {e}");
    }
}
