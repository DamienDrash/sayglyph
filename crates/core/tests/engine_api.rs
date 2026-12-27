//! The engine through its public interface, without models, microphone or
//! key listener: what it does when it cannot dictate (no speech model, an
//! unusable organisation policy, no store), settings with locked keys, and
//! commands that have nothing to do. Nothing here inserts text: the history
//! stays empty, so "paste last" and "insert raw" only report that there is
//! nothing yet.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sayglyph_core::engine::{self, Command, Event, Mode, Options, Phase};
use sayglyph_core::hotkey::KeyEvent;
use sayglyph_core::settings::Settings;

/// The tests set process-wide variables (data folder, key, policy file).
static ENV: Mutex<()> = Mutex::new(());

fn env(home: &Path, key: &str, policy: Option<&str>) {
    let file = home.join("policy.json");
    match policy {
        Some(p) => std::fs::write(&file, p).unwrap(),
        None => {
            let _ = std::fs::remove_file(&file);
        }
    }
    // SAFETY: every test holds `ENV` while it uses the variables.
    unsafe {
        std::env::set_var("SAYGLYPH_HOME", home);
        std::env::set_var("SAYGLYPH_DB_KEY", key);
        std::env::set_var("SAYGLYPH_POLICY_FILE", &file);
        std::env::remove_var("SAYGLYPH_TEST_AUDIO");
    }
}

type Events = Arc<Mutex<Vec<Event>>>;

fn start() -> (engine::Handle, Events) {
    let events: Events = Arc::default();
    let sink = Arc::clone(&events);
    let handle = engine::spawn(
        Options {
            listen_keys: false,
            audio_override: None,
            live_text: false,
        },
        Arc::new(move |e| sink.lock().unwrap().push(e)),
    )
    .unwrap();
    (handle, events)
}

/// Waits until an event matches; panics with all events after 10 s.
fn wait_for(events: &Events, what: &str, f: impl Fn(&Event) -> bool) -> Event {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(e) = events.lock().unwrap().iter().find(|e| f(e)) {
            return e.clone();
        }
        assert!(
            Instant::now() < deadline,
            "no {what}: {:?}",
            events.lock().unwrap()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn notice(events: &Events, code: &'static str) -> String {
    match wait_for(
        events,
        code,
        |e| matches!(e, Event::Notice { code: c, .. } if *c == code),
    ) {
        Event::Notice { message, .. } => message,
        _ => unreachable!(),
    }
}

fn unavailable(events: &Events) -> String {
    match wait_for(events, "unavailable", |e| {
        matches!(e, Event::Phase(Phase::Unavailable { .. }))
    }) {
        Event::Phase(Phase::Unavailable { message }) => message,
        _ => unreachable!(),
    }
}

#[test]
fn without_a_speech_model_nothing_starts() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let home = tempfile::tempdir().unwrap();
    env(home.path(), &"22".repeat(32), None);
    let (handle, events) = start();
    wait_for(&events, "loading", |e| {
        matches!(e, Event::Phase(Phase::Loading { .. }))
    });
    let message = unavailable(&events);
    assert!(!message.is_empty());

    // Holding the shortcut or a button: told why nothing happens.
    handle.send(Command::Key(KeyEvent::TriggerDown {
        command: false,
        second: false,
    }));
    assert!(!notice(&events, "not_ready").is_empty());
    events.lock().unwrap().clear();
    handle.send(Command::Toggle {
        mode: Mode::Command,
    });
    notice(&events, "not_ready");
    // Without a recording these change nothing.
    for c in [
        Command::Key(KeyEvent::TriggerUp),
        Command::Key(KeyEvent::SpaceWhileHeld),
        Command::Key(KeyEvent::Interrupted),
        Command::Key(KeyEvent::Escape),
        Command::Stop,
        Command::Cancel,
    ] {
        handle.send(c);
    }
    // Nothing dictated yet: nothing to paste or insert.
    events.lock().unwrap().clear();
    handle.send(Command::PasteLast);
    notice(&events, "nothing_dictated");
    events.lock().unwrap().clear();
    handle.send(Command::InsertRaw);
    notice(&events, "nothing_dictated");
    // Reloading tries again and ends up unavailable again.
    events.lock().unwrap().clear();
    handle.send(Command::ReloadModels);
    unavailable(&events);

    assert!(handle.shared.updates_allowed());
    assert_eq!(
        handle.with_store(|s| s.history_count()).unwrap(),
        0,
        "the store opened with the test key"
    );

    // Settings: validated, saved, applied and reloaded.
    let mut s = handle.settings();
    s.min_press_ms = 10;
    assert!(handle.update_settings(s).is_err(), "out of range");
    let mut s = handle.settings();
    s.max_recording_secs = 99;
    events.lock().unwrap().clear();
    let eff = handle.update_settings(s).unwrap();
    assert_eq!(eff.settings.max_recording_secs, 99);
    assert_eq!(handle.settings().max_recording_secs, 99);
    assert_eq!(Settings::load().unwrap().max_recording_secs, 99);
    unavailable(&events);

    handle.shutdown();
    let audit = std::fs::read_to_string(home.path().join("audit.jsonl")).unwrap();
    assert!(
        audit.contains("app_started") && audit.contains("settings_changed"),
        "{audit}"
    );
}

#[test]
fn an_unusable_policy_refuses_dictation_and_inserting() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let home = tempfile::tempdir().unwrap();
    env(home.path(), &"22".repeat(32), Some("{ not json"));
    let (handle, events) = start();
    let message = unavailable(&events);
    assert!(message.contains("policy"), "{message}");
    assert!(!handle.shared.updates_allowed());
    for c in [
        Command::Key(KeyEvent::TriggerDown {
            command: true,
            second: false,
        }),
        Command::PasteLast,
        Command::InsertRaw,
    ] {
        events.lock().unwrap().clear();
        handle.send(c);
        notice(&events, "policy_invalid");
    }
    handle.shutdown();
}

#[test]
fn locked_settings_keep_the_policy_value() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let home = tempfile::tempdir().unwrap();
    env(
        home.path(),
        &"22".repeat(32),
        Some(
            r#"{"HistoryEnabled": false, "CleanupLevel": "light", "Language": "de", "UpdatesEnabled": false}"#,
        ),
    );
    let (handle, events) = start();
    unavailable(&events);
    assert!(!handle.settings().history);
    assert!(!handle.shared.updates_allowed());
    let mut s = handle.settings();
    s.history = true;
    s.language = "fr".into();
    s.max_recording_secs = 120;
    let eff = handle.update_settings(s).unwrap();
    assert!(!eff.settings.history, "locked by the policy");
    assert_eq!(eff.settings.language, "de");
    assert_eq!(eff.settings.max_recording_secs, 120, "not locked");
    assert!(eff.locked.contains(&"history"));
    // The file keeps the user's own values of locked keys.
    let saved = Settings::load().unwrap();
    assert_ne!(saved.language, "fr");
    assert_eq!(saved.max_recording_secs, 120);
    handle.shutdown();
}

#[test]
fn a_store_that_cannot_be_opened_is_reported() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let home = tempfile::tempdir().unwrap();
    env(home.path(), &"22".repeat(32), None);
    let (handle, events) = start();
    unavailable(&events);
    handle.shutdown();
    // Another key for the same database.
    env(home.path(), &"33".repeat(32), None);
    let (handle, events) = start();
    let message = notice(&events, "store_unavailable");
    assert!(message.contains("unavailable"), "{message}");
    assert!(handle.with_store(|s| s.history_count()).is_err());
    events.lock().unwrap().clear();
    handle.send(Command::InsertRaw);
    notice(&events, "nothing_dictated");
    handle.shutdown();
}

#[test]
fn files_need_a_speech_model() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let home = tempfile::tempdir().unwrap();
    env(home.path(), &"22".repeat(32), None);
    let wav = home.path().join("a.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 16_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(&wav, spec).unwrap();
    for _ in 0..1600 {
        w.write_sample(0i16).unwrap();
    }
    w.finalize().unwrap();
    let s = Settings::default();
    let err = engine::transcribe_file(&wav, &s, true, None).unwrap_err();
    assert!(format!("{err:#}").contains(&s.speech_model), "{err:#}");
    // Not audio at all: the converter (or its absence) refuses it.
    let txt = home.path().join("notes.txt");
    std::fs::write(&txt, "not audio").unwrap();
    assert!(engine::transcribe_file(&txt, &s, false, None).is_err());
    assert!(engine::transcribe_file(&home.path().join("missing.wav"), &s, false, None).is_err());
}

/// Without a desktop session the key listener cannot start: the supervisor
/// keeps retrying quietly and ends when the engine is shut down. Only where
/// there is no display (CI), so no test listens to a real keyboard.
#[cfg(target_os = "linux")]
#[test]
fn the_key_listener_supervisor_retries_and_ends_with_the_engine() {
    if std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return;
    }
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let home = tempfile::tempdir().unwrap();
    env(home.path(), &"22".repeat(32), None);
    let (handle, events) = start();
    unavailable(&events);
    handle.keep_key_listener_running().unwrap();
    std::thread::sleep(Duration::from_millis(2500));
    assert!(!sayglyph_core::hotkey::listening());
    handle.shutdown();
    // The supervisor notices within one round and stops.
    std::thread::sleep(Duration::from_millis(2500));
}
