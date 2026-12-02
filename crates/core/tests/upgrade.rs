//! Upgrade from the files Sayglyph 0.2.0 wrote: the settings file and the
//! encrypted history database in `fixtures/v0.2.0/` were written by the 0.2.0
//! code itself (key: 32 bytes of 0x42, a test value). `fixtures/v0/` is a
//! settings file from before the file had a version.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use sayglyph_core::settings::{
    Category, CleanupLevel, LlmProvider, OverlayPosition, SETTINGS_VERSION, Settings, Style,
};
use sayglyph_core::store::{SCHEMA_VERSION, Store};

/// The tests set process-wide variables (data folder, database key).
static ENV: Mutex<()> = Mutex::new(());

fn fixtures(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// A data folder with copies of the fixtures, used as `SAYGLYPH_HOME`.
fn home_with(name: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for f in std::fs::read_dir(fixtures(name)).unwrap() {
        let f = f.unwrap().path();
        std::fs::copy(&f, dir.path().join(f.file_name().unwrap())).unwrap();
    }
    // SAFETY: the tests in this file hold `ENV` while they use the variables.
    unsafe {
        std::env::set_var("SAYGLYPH_HOME", dir.path());
        std::env::set_var("SAYGLYPH_DB_KEY", "42".repeat(32));
    }
    dir
}

#[test]
fn database_of_0_2_0_opens_with_all_data() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let home = home_with("v0.2.0");
    let store = Store::open_default().unwrap();
    assert_eq!(store.schema_version().unwrap(), SCHEMA_VERSION);

    let history = store.history(None, 100, 0).unwrap();
    assert_eq!(history.len(), 3);
    assert_eq!(
        history[0].final_text,
        "The Kubernetes upgrade ships Friday. 🚀"
    );
    assert_eq!(history[0].app_name, None);
    assert_eq!(history[2].raw_text, "ähm das release kommt am mittwoch");
    assert_eq!(history[2].app_name.as_deref(), Some("Mail"));
    assert_eq!(history[1].mode, "command");
    assert_eq!(
        store.last_dictation().unwrap().unwrap().final_text,
        history[0].final_text
    );

    let dict = store.dictionary().unwrap();
    assert_eq!(dict.len(), 2);
    assert_eq!(dict[0].term, "Kubernetes");
    assert_eq!(dict[0].heard_as.as_deref(), Some("cooper netties"));

    let snippets = store.snippets().unwrap();
    assert_eq!(snippets.len(), 2);
    assert_eq!(snippets[0].trigger, "my address");
    assert_eq!(snippets[0].expansion, "Example Street 1\n12345 Berlin");
    assert_eq!(snippets[1].uses, 1);

    let stats = store.stats().unwrap();
    assert_eq!(stats.total_words, 15);
    assert_eq!(stats.total_dictations, 2);
    assert_eq!(stats.apps[0].name, "Slack");

    // Tables added after 0.2.0 exist and work.
    assert!(store.suggestions().unwrap().is_empty());
    assert!(store.add_suggestion("Priya", "Pria").unwrap().is_some());

    // It stays writable and readable after the upgrade.
    store.add_dictionary("Ferris", None).unwrap();
    drop(store);
    assert_eq!(
        Store::open_default().unwrap().dictionary().unwrap().len(),
        3
    );
    // No schema change was needed from 0.2.0, so no backup was made.
    if SCHEMA_VERSION == 1 {
        assert!(!home.path().join("sayglyph.db.bak-v1").exists());
    } else {
        assert!(home.path().join("sayglyph.db.bak-v1").exists());
    }
}

#[test]
fn database_of_0_2_0_needs_its_key() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let home = home_with("v0.2.0");
    let err = Store::open(&home.path().join("sayglyph.db"), &[0x41; 32])
        .err()
        .unwrap();
    assert!(format!("{err:#}").contains("key"), "{err:#}");
}

#[test]
fn settings_of_0_2_0_keep_every_choice() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let home = home_with("v0.2.0");
    let s = Settings::load().unwrap();
    assert_eq!(s.version, SETTINGS_VERSION);
    assert_eq!(s.trigger.spec(), "ctrl+shift+space");
    assert_eq!(s.language, "de");
    // Chosen after the indicator moved to the notch: stays at the bottom.
    assert_eq!(s.overlay, OverlayPosition::Bottom);
    assert_eq!(s.cleanup, CleanupLevel::Light);
    assert_eq!(
        s.llm,
        LlmProvider::LocalEndpoint {
            url: "http://127.0.0.1:11434/v1".into(),
            model: "qwen3:4b".into()
        }
    );
    assert_eq!(s.style_for(Category::Personal), Style::VeryCasual);
    assert_eq!(
        s.app_categories.get("com.example.chat"),
        Some(&Category::Personal)
    );
    assert_eq!(s.history_retention_days, 90);
    assert_eq!(s.ui_language, "de");
    assert!(s.onboarding_done && !s.sounds);
    s.validate().unwrap();
    assert!(s.unknown.is_empty());

    // Saved again, it reads back the same.
    s.save().unwrap();
    assert_eq!(Settings::load().unwrap(), s);
    let names: Vec<_> = std::fs::read_dir(home.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.contains(".bak"))
        .collect();
    assert!(names.is_empty(), "no backup needed: {names:?}");
}

#[test]
fn settings_without_a_version_are_migrated_after_a_backup() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let home = home_with("v0");
    let original = std::fs::read(home.path().join("settings.json")).unwrap();
    let s = Settings::load().unwrap();
    assert_eq!(s.version, SETTINGS_VERSION);
    assert_eq!(
        s.overlay,
        OverlayPosition::Top,
        "old default moves to the notch"
    );
    assert_eq!(s.language, "en");
    assert_eq!(s.history_retention_days, 14);
    assert_eq!(
        s.app_categories.get("com.apple.Terminal"),
        Some(&Category::Code)
    );
    if cfg!(target_os = "macos") {
        assert_eq!(s.trigger.spec(), "right-opt");
    }
    let backup = home.path().join("settings.json.bak-v0");
    assert_eq!(std::fs::read(&backup).unwrap(), original);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = backup.metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    s.save().unwrap();
    // The migration ran once: "bottom" chosen now stays.
    let mut again = Settings::load().unwrap();
    again.overlay = OverlayPosition::Bottom;
    again.save().unwrap();
    assert_eq!(Settings::load().unwrap().overlay, OverlayPosition::Bottom);
    assert_eq!(std::fs::read(&backup).unwrap(), original, "backup kept");
}

#[test]
fn settings_of_a_newer_version_lose_nothing() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let home = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("SAYGLYPH_HOME", home.path()) };
    let newer = format!(
        r#"{{"version": {}, "language": "fr", "cleanup": "extreme",
            "future_option": {{"a": [1, 2]}}, "min_press_ms": "soon"}}"#,
        SETTINGS_VERSION + 1
    );
    std::fs::write(home.path().join("settings.json"), &newer).unwrap();
    let s = Settings::load().unwrap();
    // Readable values stay, unreadable ones take their default.
    assert_eq!(s.language, "fr");
    assert_eq!(s.cleanup, Settings::default().cleanup);
    assert_eq!(s.min_press_ms, Settings::default().min_press_ms);
    assert_eq!(s.version, SETTINGS_VERSION + 1, "the newer version is kept");
    assert_eq!(
        s.unknown.get("future_option"),
        Some(&serde_json::json!({"a": [1, 2]}))
    );
    // The file as it was is kept before anything overwrites it.
    assert_eq!(
        std::fs::read_to_string(home.path().join("settings.json.bak-unreadable")).unwrap(),
        newer
    );
    s.save().unwrap();
    let back: serde_json::Value =
        serde_json::from_slice(&std::fs::read(home.path().join("settings.json")).unwrap()).unwrap();
    assert_eq!(back["future_option"], serde_json::json!({"a": [1, 2]}));
    assert_eq!(back["version"], SETTINGS_VERSION + 1);
}

#[test]
fn unreadable_settings_are_backed_up_before_defaults() {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let home = tempfile::tempdir().unwrap();
    unsafe { std::env::set_var("SAYGLYPH_HOME", home.path()) };
    std::fs::write(home.path().join("settings.json"), b"{ not json").unwrap();
    assert!(Settings::load().is_err());
    assert_eq!(
        std::fs::read(home.path().join("settings.json.bak-unreadable")).unwrap(),
        b"{ not json"
    );
}
