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
    "record_shortcut",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("tauri build");
}
