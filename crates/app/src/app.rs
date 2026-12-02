//! Menu bar app: status icon, Fn push-to-talk, worker thread for the pipeline.

use std::sync::mpsc;
use std::time::Instant;

use anyhow::Result;
use sayglyph_core::{audio::Recorder, hotkey, insert};
use tao::event::{Event, StartCause};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::Config;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Loading,
    Idle,
    Recording,
    Transcribing,
    Error,
}

#[derive(Debug)]
enum UserEvent {
    State(State, Option<String>),
    Menu(MenuEvent),
}

pub fn run(cfg: Config) -> Result<()> {
    let mut event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    event_loop.set_activation_policy(ActivationPolicy::Accessory);
    let proxy = event_loop.create_proxy();

    let menu_proxy = proxy.clone();
    let menu_proxy = std::sync::Mutex::new(menu_proxy);
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e| {
        let _ = menu_proxy.lock().unwrap().send_event(UserEvent::Menu(e));
    })));

    let status_item = MenuItem::new("Loading model …", false, None);
    let quit_item = MenuItem::new("Quit Sayglyph", true, None);
    let menu = Menu::new();
    menu.append_items(&[
        &status_item,
        &PredefinedMenuItem::separator(),
        &MenuItem::new("Hold Fn (🌐) to dictate", false, None),
        &PredefinedMenuItem::separator(),
        &quit_item,
    ])?;

    let worker_cfg = cfg.clone();
    let worker_proxy = proxy.clone();
    std::thread::Builder::new()
        .name("sayglyph-worker".into())
        .spawn(move || worker(worker_cfg, worker_proxy))?;

    let mut tray: Option<TrayIcon> = None;
    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::NewEvents(StartCause::Init) => {
                tray = TrayIconBuilder::new()
                    .with_menu(Box::new(menu.clone()))
                    .with_icon_templated(icon(State::Loading))
                    .with_tooltip("Sayglyph")
                    .build()
                    .map_err(|e| log::error!("tray icon: {e}"))
                    .ok();
            }
            Event::UserEvent(UserEvent::State(state, detail)) => {
                let label = match state {
                    State::Loading => "Loading model …".to_string(),
                    State::Idle => "Ready".to_string(),
                    State::Recording => "Listening …".to_string(),
                    State::Transcribing => "Transcribing …".to_string(),
                    State::Error => format!("Error: {}", detail.as_deref().unwrap_or("unknown")),
                };
                status_item.set_text(label);
                if let Some(t) = &tray {
                    let _ = if state == State::Recording {
                        t.set_icon(Some(icon(state)))
                    } else {
                        t.set_icon_templated(Some(icon(state)))
                    };
                }
            }
            Event::UserEvent(UserEvent::Menu(e)) if e.id == quit_item.id() => {
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

fn worker(cfg: Config, proxy: EventLoopProxy<UserEvent>) {
    let send = |s, d: Option<String>| {
        let _ = proxy.send_event(UserEvent::State(s, d));
    };
    let fail = |e: anyhow::Error| {
        log::error!("{e:#}");
        let _ = proxy.send_event(UserEvent::State(State::Error, Some(format!("{e}"))));
    };

    let transcriber = match cfg.load_transcriber() {
        Ok(t) => t,
        Err(e) => return fail(e),
    };
    let (tx, rx) = mpsc::channel();
    if let Err(e) = hotkey::spawn_fn_listener(tx) {
        return fail(e);
    }
    send(State::Idle, None);

    let mut recorder = Recorder::default();
    for ev in rx {
        match ev {
            hotkey::HotkeyEvent::Pressed => match recorder.start() {
                Ok(()) => send(State::Recording, None),
                Err(e) => fail(e),
            },
            hotkey::HotkeyEvent::Released if recorder.is_recording() => {
                let samples = recorder.stop();
                send(State::Transcribing, None);
                let started = Instant::now();
                match transcriber
                    .transcribe(&samples, &cfg.stt)
                    .and_then(|text| insert::paste(&text).map(|()| text))
                {
                    Ok(text) => {
                        log::info!(
                            "{:.1} s audio → {} chars in {} ms",
                            samples.len() as f32 / 16_000.0,
                            text.chars().count(),
                            started.elapsed().as_millis()
                        );
                        send(State::Idle, None);
                    }
                    Err(e) => fail(e),
                }
            }
            hotkey::HotkeyEvent::Released => {}
        }
    }
}

/// 22×22 status icon drawn in code: ring when idle, filled dot while
/// recording (red), smaller dot while working.
fn icon(state: State) -> Icon {
    const N: u32 = 22;
    let mut rgba = vec![0u8; (N * N * 4) as usize];
    let c = (N as f32 - 1.0) / 2.0;
    let (fill, color): (fn(f32) -> bool, [u8; 3]) = match state {
        State::Recording => (|d| d <= 8.0, [230, 50, 50]),
        State::Transcribing | State::Loading => {
            (|d| d <= 4.5 || (7.0..=8.5).contains(&d), [0, 0, 0])
        }
        State::Error => (|d| (6.5..=8.5).contains(&d) || d <= 2.0, [0, 0, 0]),
        State::Idle => (|d| (6.5..=8.5).contains(&d) || d <= 3.0, [0, 0, 0]),
    };
    for y in 0..N {
        for x in 0..N {
            let d = ((x as f32 - c).powi(2) + (y as f32 - c).powi(2)).sqrt();
            if fill(d) {
                let i = ((y * N + x) * 4) as usize;
                rgba[i..i + 3].copy_from_slice(&color);
                rgba[i + 3] = 255;
            }
        }
    }
    Icon::from_rgba(rgba, N, N).expect("valid icon")
}
