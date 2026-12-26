//! The app manifest makes every command require an explicit permission, so
//! only the main window (capability `main`) can call them. The overlay window
//! may only listen to events.

const COMMANDS: &[&str] = &[
    "app_info",
    "get_settings",
    "save_settings",
    "list_models",
    "download_model",
    "cancel_download",
    "remove_model",
    "list_input_devices",
    "list_languages",
    "list_running_apps",
    "get_history",
    "delete_history",
    "clear_history",
    "export_history",
    "get_dictionary",
    "add_dictionary",
    "delete_dictionary",
    "get_dictionary_suggestions",
    "accept_dictionary_suggestion",
    "dismiss_dictionary_suggestion",
    "import_dictionary",
    "export_dictionary",
    "get_snippets",
    "save_snippet",
    "delete_snippet",
    "import_snippets",
    "export_snippets",
    "get_stats",
    "toggle_dictation",
    "cancel_dictation",
    "paste_last",
    "insert_raw",
    "copy_text",
    "clean_text",
    "transcribe_file",
    "open_permission",
    "get_audit",
    "open_data_folder",
    "reset_all",
    "show_main",
    "shortcut_presets",
    "shortcuts_overlap",
    "record_shortcut",
    "cancel_record_shortcut",
    "update_status",
    "check_update",
    "install_update",
];

/// Stood in tauri.conf.json until the release signing key existed; the guard stays
/// (`sayglyph_core::update::PUBKEY_PLACEHOLDER`).
const PUBKEY_PLACEHOLDER: &str = "SAYGLYPH_UPDATER_PUBKEY_PLACEHOLDER";

fn main() {
    // A release build (SAYGLYPH_RELEASE=1, set by release.yml and
    // scripts/release-macos.sh) without the real updater key would ship an app
    // that can never update: stop here. Development builds run with updates off.
    println!("cargo:rerun-if-env-changed=SAYGLYPH_RELEASE");
    println!("cargo:rerun-if-changed=tauri.conf.json");
    let release = std::env::var("SAYGLYPH_RELEASE").is_ok_and(|v| v == "1");
    let conf = std::fs::read_to_string("tauri.conf.json").expect("read tauri.conf.json");
    if release && conf.contains(PUBKEY_PLACEHOLDER) {
        panic!(
            "SAYGLYPH_RELEASE=1 but tauri.conf.json still has the updater key placeholder; \
             put the release public key into plugins.updater.pubkey (docs/RELEASING.md)"
        );
    }
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("tauri build");
}
