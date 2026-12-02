//! Live end-to-end test on a real Mac: global trigger key → recording →
//! whisper.cpp → local clean-up model → paste into TextEdit → read back.
//!
//! Ignored by default. Needs the installed models, Accessibility and Input
//! Monitoring for the process running it, and TextEdit not running.
//! Run with `scripts/e2e-live.sh` (spoken test audio is made with `say`).

#![cfg(target_os = "macos")]

use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sayglyph_core::engine::{self, Event, Phase};
use sayglyph_core::hotkey::post_shortcut;
use sayglyph_core::settings::{Settings, Shortcut};

fn wait_for<T>(
    rx: &mpsc::Receiver<Event>,
    timeout: Duration,
    mut f: impl FnMut(&Event) -> Option<T>,
) -> Option<T> {
    let end = Instant::now() + timeout;
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        match rx.recv_timeout(left) {
            Ok(e) => {
                if let Some(v) = f(&e) {
                    return Some(v);
                }
            }
            Err(_) => return None,
        }
    }
    None
}

fn textedit_running() -> bool {
    Command::new("/usr/bin/pgrep")
        .args(["-x", "TextEdit"])
        .status()
        .is_ok_and(|s| s.success())
}

struct TextEdit(u32);

impl TextEdit {
    fn open(file: &PathBuf) -> Self {
        std::fs::write(file, "").unwrap();
        Command::new("/usr/bin/open")
            .args(["-F", "-a", "TextEdit"])
            .arg(file)
            .status()
            .unwrap();
        let start = Instant::now();
        loop {
            let out = Command::new("/usr/bin/pgrep")
                .args(["-x", "TextEdit"])
                .output()
                .unwrap();
            if let Some(pid) = String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .and_then(|l| l.trim().parse().ok())
            {
                std::thread::sleep(Duration::from_millis(1500));
                return Self(pid);
            }
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "TextEdit did not start"
            );
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    fn text(&self) -> String {
        sayglyph_core::context::focused_value().unwrap_or_default()
    }
}

impl Drop for TextEdit {
    fn drop(&mut self) {
        // Only the TextEdit this test started (it was not running before).
        let _ = Command::new("/bin/kill").arg(self.0.to_string()).status();
    }
}

/// Presses the shortcut. When the test pastes into its TextEdit document,
/// stops first if another app is in front (someone is using the Mac), so
/// nothing is ever pasted elsewhere.
fn press(key: &Shortcut, hold: Duration) {
    if !sayglyph_core::context::screen_locked() {
        let front = sayglyph_core::context::frontmost_app().bundle_id;
        assert_eq!(
            front.as_deref(),
            Some("com.apple.TextEdit"),
            "TextEdit is not in front; stopping so nothing is pasted into another app"
        );
    }
    post_shortcut(key, true).unwrap();
    std::thread::sleep(hold);
    post_shortcut(key, false).unwrap();
}

#[test]
#[ignore = "live test: run scripts/e2e-live.sh"]
fn dictation_end_to_end() {
    let audio = PathBuf::from(std::env::var("SAYGLYPH_E2E_AUDIO").expect("SAYGLYPH_E2E_AUDIO"));
    let home = PathBuf::from(std::env::var("SAYGLYPH_HOME").expect("SAYGLYPH_HOME"));
    assert!(
        !textedit_running(),
        "quit TextEdit before running the live test"
    );
    // Any shortcut spec, e.g. "fn", "right-opt", "ctrl+opt+space".
    let trigger: Shortcut = std::env::var("SAYGLYPH_E2E_TRIGGER")
        .unwrap_or_else(|_| "fn".into())
        .parse()
        .expect("SAYGLYPH_E2E_TRIGGER");
    Settings {
        trigger: trigger.clone(),
        onboarding_done: true,
        sounds: false,
        ..Settings::default()
    }
    .save()
    .unwrap();

    let (tx, rx) = mpsc::channel();
    let tx = Arc::new(Mutex::new(tx));
    let handle = engine::spawn(
        engine::Options {
            listen_keys: true,
            audio_override: Some(audio),
            live_text: false,
        },
        Arc::new(move |e| {
            let _ = tx.lock().unwrap().send(e);
        }),
    )
    .unwrap();
    assert!(
        wait_for(&rx, Duration::from_secs(120), |e| matches!(
            e,
            Event::Phase(Phase::Idle)
        )
        .then_some(()))
        .is_some(),
        "engine did not become ready"
    );
    // The clean-up model loads after the speech model; give it time.
    std::thread::sleep(Duration::from_secs(3));

    let locked = sayglyph_core::context::screen_locked();
    let doc = if locked {
        None
    } else {
        Some(TextEdit::open(&home.join("e2e-target.txt")))
    };
    let doc_text = |d: &Option<TextEdit>| d.as_ref().map(TextEdit::text).unwrap_or_default();
    sayglyph_core::insert::copy_to_clipboard("CLIPBOARD-BEFORE");

    // 1. Hold to talk.
    press(&trigger, Duration::from_millis(1200));
    let done = wait_for(&rx, Duration::from_secs(60), |e| match e {
        Event::Done(d) => Some(d.clone()),
        Event::Notice { message, .. } => {
            eprintln!("notice: {message}");
            None
        }
        _ => None,
    })
    .expect("no dictation result");
    std::thread::sleep(Duration::from_millis(800));
    let text = doc_text(&doc);
    eprintln!(
        "raw:      {}\ncleaned:  {}\nin app:   {text}\ntimings:  stt {} ms, llm {} ms",
        done.raw, done.text, done.stt_ms, done.llm_ms
    );
    assert!(
        done.text.contains("Mittwoch") && !done.text.contains("Dienstag"),
        "self-correction: {:?}",
        done.text
    );
    assert!(
        done.text.contains("Sayglyph"),
        "dictionary: {:?}",
        done.text
    );
    if locked {
        // Locked screen: the login window has focus. Inserting must be refused,
        // otherwise the text would go into the password field.
        assert!(!done.inserted, "must not type into the lock screen");
        eprintln!("screen locked: insertion correctly refused; skipping the TextEdit checks");
        let st = handle.with_store(|s| s.stats()).unwrap();
        assert!(st.total_words >= done.words as u64);
        assert_eq!(
            handle.with_store(|s| s.history(None, 10, 0)).unwrap().len(),
            1
        );
        handle.shutdown();
        return;
    }
    assert!(done.inserted, "text was not inserted");
    assert!(
        text.contains("Mittwoch"),
        "TextEdit should contain the corrected day: {text:?}"
    );
    assert!(
        !text.contains("Dienstag"),
        "self-correction should drop the first day: {text:?}"
    );
    assert!(
        !text.to_lowercase().contains("äh"),
        "fillers should be gone: {text:?}"
    );
    assert!(
        text.contains("Sayglyph"),
        "dictionary spelling should apply: {text:?}"
    );

    // 2. The previous clipboard is back.
    std::thread::sleep(Duration::from_millis(500));
    let clip = Command::new("/usr/bin/pbpaste").output().unwrap();
    assert_eq!(
        String::from_utf8_lossy(&clip.stdout),
        "CLIPBOARD-BEFORE",
        "clipboard restored"
    );

    // 3. A short tap does nothing.
    let before = doc_text(&doc);
    press(&trigger, Duration::from_millis(80));
    std::thread::sleep(Duration::from_millis(900));
    assert_eq!(doc_text(&doc), before, "an accidental tap must not insert");

    // 4. Double tap: hands-free until the next tap.
    press(&trigger, Duration::from_millis(80));
    std::thread::sleep(Duration::from_millis(120));
    press(&trigger, Duration::from_millis(80));
    let hands_free = wait_for(&rx, Duration::from_secs(3), |e| match e {
        Event::Phase(Phase::Recording {
            hands_free: true, ..
        }) => Some(()),
        _ => None,
    });
    assert!(
        hands_free.is_some(),
        "double tap should start hands-free mode"
    );
    std::thread::sleep(Duration::from_millis(1500));
    press(&trigger, Duration::from_millis(80));
    let second = wait_for(&rx, Duration::from_secs(60), |e| match e {
        Event::Done(d) => Some(d.clone()),
        _ => None,
    })
    .expect("hands-free dictation result");
    assert!(second.inserted);

    // 5. Statistics and history were written (encrypted store).
    let st = handle.with_store(|s| s.stats()).unwrap();
    assert!(st.total_words >= done.words as u64 + second.words as u64);
    let hist = handle.with_store(|s| s.history(None, 10, 0)).unwrap();
    assert_eq!(hist.len(), 2);
    handle.shutdown();
}
