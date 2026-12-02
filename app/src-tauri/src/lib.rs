//! Sayglyph desktop app: a menu bar app over `sayglyph-core`.
//!
//! The core engine does all the work; this layer owns the windows (main app
//! and the click-through recording overlay), the menu bar item, permissions
//! and the command bridge to the UI.

mod commands;
mod permissions;

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sayglyph_core::engine::{self, Command, Event, Mode, Phase};
use sayglyph_core::settings::OverlayPosition;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};

pub struct AppState {
    pub engine: engine::Handle,
    pub downloads: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

const OVERLAY_W: f64 = 260.0;
const OVERLAY_H: f64 = 64.0;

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
        .setup(|app| {
            // SIGTERM (logout, shutdown, kill) and SIGINT take the normal exit
            // path, so the engine frees its GPU resources before exit.
            let quit = app.handle().clone();
            let _ = ctrlc::set_handler(move || quit.exit(0));
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            create_main(app.handle())?;
            create_overlay(app.handle())?;
            let handle = app.handle().clone();
            let engine = engine::spawn(
                engine::Options {
                    listen_keys: false,
                    ..Default::default()
                },
                Arc::new(move |e| on_engine_event(&handle, e)),
            )?;
            app.manage(AppState {
                engine: engine.clone(),
                downloads: Mutex::new(HashMap::new()),
            });
            build_tray(app.handle())?;
            start_key_listener_with_retry(engine.clone());
            let s = engine.settings();
            if !s.onboarding_done {
                show_main(app.handle());
            }
            sync_autostart(app.handle(), s.launch_at_login);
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
            commands::copy_text,
            commands::clean_text,
            commands::transcribe_file,
            commands::open_permission,
            commands::get_audit,
            commands::open_data_folder,
            commands::reset_all,
            commands::show_main,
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
        .visible(false)
        .build()?;
    Ok(())
}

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
    w.set_ignore_cursor_events(true)?;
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

/// Places the overlay at the bottom or top centre of the screen under the
/// mouse pointer, then shows it without taking focus.
fn show_overlay(app: &AppHandle) {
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
    let monitor = app
        .cursor_position()
        .ok()
        .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    if let Some(m) = monitor {
        let area = m.work_area();
        let scale = m.scale_factor();
        let (ow, oh) = ((OVERLAY_W * scale) as i32, (OVERLAY_H * scale) as i32);
        let x = area.position.x + (area.size.width as i32 - ow) / 2;
        let margin = (18.0 * scale) as i32;
        let y = match pos {
            OverlayPosition::Top => area.position.y + margin,
            _ => area.position.y + area.size.height as i32 - oh - margin,
        };
        let _ = w.set_position(PhysicalPosition::new(x, y));
    }
    let _ = w.show();
}

fn hide_overlay(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("overlay") {
        let _ = w.hide();
    }
}

fn on_engine_event(app: &AppHandle, e: Event) {
    match &e {
        Event::Phase(p) => {
            let _ = app.emit("phase", p);
            let app2 = app.clone();
            let visible = matches!(p, Phase::Recording { .. } | Phase::Processing { .. });
            let _ = app.run_on_main_thread(move || {
                if visible {
                    show_overlay(&app2);
                } else {
                    // Short delay so the overlay can show the result state.
                    let app3 = app2.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(350));
                        let app4 = app3.clone();
                        let _ = app3.run_on_main_thread(move || {
                            let still_idle = app4.try_state::<AppState>().is_none_or(|s| {
                                !matches!(
                                    *s.engine.shared.phase.read().unwrap(),
                                    Phase::Recording { .. } | Phase::Processing { .. }
                                )
                            });
                            if still_idle {
                                hide_overlay(&app4);
                            }
                        });
                    });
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
        Event::Done(d) => {
            let _ = app.emit("done", d);
        }
        Event::Notice { level, message } => {
            let _ = app.emit(
                "notice",
                serde_json::json!({"level": level, "message": message}),
            );
        }
    }
}

fn phase_label(p: &Phase) -> String {
    match p {
        Phase::Loading { what } => format!("Loading {what} …"),
        Phase::Idle => "Ready – hold fn to dictate".into(),
        Phase::Recording {
            hands_free: true, ..
        } => "Listening (hands-free) …".into(),
        Phase::Recording {
            mode: Mode::Command,
            ..
        } => "Listening for a command …".into(),
        Phase::Recording { .. } => "Listening …".into(),
        Phase::Processing { .. } => "Transcribing …".into(),
        Phase::Unavailable { message } => format!(
            "Needs setup: {}",
            message.chars().take(60).collect::<String>()
        ),
    }
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let status = MenuItem::with_id(app, "status", "Loading …", false, None::<&str>)?;
    let toggle = MenuItem::with_id(
        app,
        "toggle",
        "Start hands-free dictation",
        true,
        None::<&str>,
    )?;
    let paste = MenuItem::with_id(
        app,
        "paste_last",
        "Paste last dictation",
        true,
        None::<&str>,
    )?;
    let open = MenuItem::with_id(app, "open", "Open Sayglyph", true, None::<&str>)?;
    let history = MenuItem::with_id(app, "history", "History", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings …", true, Some("CmdOrCtrl+,"))?;
    let quit = MenuItem::with_id(app, "quit", "Quit Sayglyph", true, Some("CmdOrCtrl+Q"))?;
    let menu = Menu::with_items(
        app,
        &[
            &status,
            &PredefinedMenuItem::separator(app)?,
            &toggle,
            &paste,
            &PredefinedMenuItem::separator(app)?,
            &open,
            &history,
            &settings,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;
    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))?;
    TrayIconBuilder::with_id("main")
        .icon(icon)
        .icon_as_template(true)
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
            "open" => navigate(app, "home"),
            "history" => navigate(app, "history"),
            "settings" => navigate(app, "settings"),
            "quit" => {
                if let Some(s) = app.try_state::<AppState>() {
                    s.engine.shutdown();
                }
                app.exit(0);
            }
            _ => {}
        })
        .build(app)?;
    app.manage(TrayItems { status, toggle });
    Ok(())
}

struct TrayItems {
    status: MenuItem<tauri::Wry>,
    toggle: MenuItem<tauri::Wry>,
}

fn update_tray(app: &AppHandle) {
    let (Some(items), Some(state)) = (app.try_state::<TrayItems>(), app.try_state::<AppState>())
    else {
        return;
    };
    let phase = state.engine.shared.phase.read().unwrap().clone();
    let _ = items.status.set_text(phase_label(&phase));
    let recording = matches!(phase, Phase::Recording { .. });
    let _ = items.toggle.set_text(if recording {
        "Stop dictation"
    } else {
        "Start hands-free dictation"
    });
    let _ = items
        .toggle
        .set_enabled(matches!(phase, Phase::Idle | Phase::Recording { .. }));
}

fn send(app: &AppHandle, c: Command) {
    if let Some(s) = app.try_state::<AppState>() {
        s.engine.send(c);
    }
}

/// The key listener needs Input Monitoring; retry until it is granted.
fn start_key_listener_with_retry(engine: engine::Handle) {
    std::thread::Builder::new()
        .name("sayglyph-key-retry".into())
        .spawn(move || {
            let mut warned = false;
            loop {
                match engine.start_key_listener() {
                    Ok(()) => {
                        log::info!("trigger key listener running");
                        return;
                    }
                    Err(e) => {
                        if !warned {
                            log::warn!("{e:#}");
                            warned = true;
                        }
                        std::thread::sleep(Duration::from_secs(2));
                    }
                }
            }
        })
        .expect("spawn key retry thread");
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
