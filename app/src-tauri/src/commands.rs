//! Tauri commands: a thin JSON bridge to `sayglyph-core`. Every rule (policy,
//! validation, loopback-only endpoints) lives in the core, not here.
//!
//! A command without `async` runs on the main thread (macOS: the thread that
//! draws every window and the recording indicator). Commands that touch the
//! disk, the encrypted store, the keychain, audio devices or other processes
//! are `#[tauri::command(async)]` and run on Tauri's thread pool; only quick
//! reads of in-memory state stay on the main thread.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, State};

use sayglyph_core::engine::{Command, Mode};
use sayglyph_core::settings::{Category, LlmProvider, Settings, Style};
use sayglyph_core::shortcut::{self, Modifier, Shortcut};
use sayglyph_core::store::{
    DictionaryEntry, DictionarySuggestion, HistoryEntry, SnippetEntry, Stats,
};
use sayglyph_core::{audit, context, hotkey, lang, llm::Llm, models, paths, pipeline, secrets};

use crate::AppState;

type R<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub(crate) fn eff_view(e: &sayglyph_core::policy::Effective) -> Value {
    json!({
        "settings": e.settings,
        "locked": e.locked,
        "organization": e.organization,
        "audit_forced": e.audit_forced,
        "shortcut": shortcut_view(&e.settings.trigger),
        "second_shortcut": e.settings.second_language.as_ref().map(|s| shortcut_view(&s.trigger)),
    })
}

/// Everything the UI shows about a shortcut: key caps, the keys for command
/// mode, whether Space switches to hands-free, and a conflict, if any.
fn shortcut_view(s: &Shortcut) -> Value {
    let mut command = s.caps();
    command.push(
        s.command_modifier()
            .label(sayglyph_core::platform::CURRENT)
            .to_string(),
    );
    json!({
        "shortcut": s,
        "spec": s.spec(),
        "caps": s.caps(),
        "command_caps": command,
        "space_hands_free": s.space_switches_to_hands_free(),
        "uses_fn": s.modifiers.contains(&Modifier::Fn),
        "swallows_key": s.key.is_some(),
        "can_swallow": hotkey::can_swallow_keys(),
        "conflict": s.check().err(),
    })
}

#[tauri::command]
pub fn shortcut_presets() -> Vec<Value> {
    shortcut::presets().iter().map(shortcut_view).collect()
}

/// Whether two shortcuts get in each other's way (first and second language).
#[tauri::command]
pub fn shortcuts_overlap(first: Shortcut, second: Shortcut) -> bool {
    first.overlaps(&second)
}

/// Waits up to 10 s for the user to press a key combination. Returns its
/// view (with a conflict if it cannot be used), or null after Esc or timeout.
/// Nothing is saved.
#[tauri::command]
pub async fn record_shortcut() -> R<Option<Value>> {
    tauri::async_runtime::spawn_blocking(|| {
        hotkey::record_shortcut(std::time::Duration::from_secs(10))
    })
    .await
    .map_err(err)?
    .map(|o| o.as_ref().map(shortcut_view))
    .map_err(err)
}

/// Ends a running `record_shortcut` (which then returns null). For the
/// Cancel button: pressing a key would be recorded as the shortcut.
#[tauri::command]
pub fn cancel_record_shortcut() {
    hotkey::cancel_record_shortcut();
}

#[tauri::command]
pub fn app_info(state: State<AppState>) -> R<Value> {
    let eff = state.engine.shared.effective.read().unwrap().clone();
    Ok(json!({
        "version": sayglyph_core::VERSION,
        "organization": eff.organization,
        "policy_active": !state.engine.shared.policy.is_empty() || state.engine.shared.policy_error.is_some(),
        "policy_error": state.engine.shared.policy_error.as_deref(),
        // Values that cannot be used; each got its key's fallback.
        "policy_invalid_values": &state.engine.shared.policy.invalid,
        // Shown on Home: the notice at start comes before the window listens.
        "store_error": state.engine.shared.store_error.as_deref(),
        "data_folder": paths::home().map(|p| p.display().to_string()).unwrap_or_default(),
        "permissions": crate::permissions::current(),
        "platform": sayglyph_core::platform::CURRENT,
        "session": sayglyph_core::platform::session(),
        "phase": *state.engine.shared.phase.read().unwrap(),
    }))
}

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> R<Value> {
    Ok(eff_view(&state.engine.shared.effective.read().unwrap()))
}

#[tauri::command(async)]
pub fn save_settings(app: AppHandle, state: State<AppState>, settings: Settings) -> R<Value> {
    let login = settings.launch_at_login;
    let eff = state.engine.update_settings(settings).map_err(err)?;
    crate::sync_autostart(&app, login);
    let view = eff_view(&eff);
    let _ = app.emit("settings-changed", &view);
    crate::update_tray(&app); // language or shortcut may have changed
    Ok(view)
}

#[derive(Serialize)]
struct ModelView {
    #[serde(flatten)]
    info: models::ModelInfo,
    installed: bool,
    allowed: bool,
    downloading: bool,
    active: bool,
    /// This build can run it (Parakeet needs the `parakeet` feature).
    available: bool,
    /// A speech model that recognises the dictation language ("auto": true).
    language_ok: bool,
    /// For a speech model with a language list (Parakeet): the Whisper
    /// model that recognises the other languages, if one is installed.
    stand_in: Option<&'static str>,
    /// The chosen download source has a copy (ModelScope has none of
    /// Parakeet).
    on_source: bool,
}

// Not on the main thread: which model is recommended may ask the graphics drivers.
#[tauri::command(async)]
pub fn list_models(state: State<AppState>) -> R<Value> {
    let s = state.engine.settings();
    let policy = &state.engine.shared.policy;
    let downloads = state.downloads.lock().unwrap();
    let llm_model = match &s.llm {
        LlmProvider::Builtin { model } => Some(model.clone()),
        LlmProvider::LocalEndpoint { .. } => None,
    };
    let allowed = |m: &models::ModelInfo| policy.model_allowed(m.id);
    let source = models::Source::from_settings(&s).unwrap_or_default();
    let stand_in =
        sayglyph_core::speech::standby_whisper(models::installed, allowed).map(|w| w.name);
    // The likely dictation languages, for the model to recommend.
    let languages = if s.language == "auto" {
        let mut l = crate::tray_text::preferred_languages();
        if s.ui_language != "system" {
            l.push(s.ui_language.clone());
        }
        l
    } else {
        vec![s.language.clone()]
    };
    let parakeet = models::find(models::PARAKEET)
        .is_ok_and(|m| m.available() && allowed(m) && (models::installed(m) || source.has(m)));
    let speech =
        sayglyph_core::speech::recommended(sayglyph_core::gpu::available(), &languages, parakeet);
    let v: Vec<ModelView> = models::MODELS
        .iter()
        .map(|m| ModelView {
            available: m.available(),
            language_ok: s.language == "auto" || m.supports_language(&s.language),
            stand_in: if m.languages.is_empty() {
                None
            } else {
                stand_in
            },
            info: models::ModelInfo {
                recommended: if m.kind == models::Kind::Speech {
                    m.id == speech
                } else {
                    m.recommended
                },
                ..*m
            },
            installed: models::installed(m),
            allowed: policy.model_allowed(m.id),
            downloading: downloads.contains_key(m.id),
            on_source: source.has(m),
            active: match m.kind {
                models::Kind::Speech => s.speech_model == m.id,
                models::Kind::Language => llm_model.as_deref() == Some(m.id),
                models::Kind::Vad => models::installed(m),
            },
        })
        .collect();
    serde_json::to_value(v).map_err(err)
}

#[tauri::command]
pub fn download_model(app: AppHandle, state: State<AppState>, id: String) -> R<()> {
    let m = models::find(&id).map_err(err)?;
    if let Some(e) = &state.engine.shared.policy_error {
        return Err(e.to_string());
    }
    let policy = state.engine.shared.policy.clone();
    if policy.allow_model_download == Some(false) {
        return Err("Model downloads are disabled by your organisation.".into());
    }
    if !policy.downloads_allowed() {
        return Err("Model downloads are blocked: your organisation's policy sets the download source with a value that cannot be used.".into());
    }
    if !policy.model_allowed(m.id) {
        return Err("This model is not allowed by your organisation.".into());
    }
    // The effective settings: a source the policy sets is already in them.
    let source = models::Source::from_settings(&state.engine.settings()).map_err(err)?;
    if !source.has(m) {
        return Err(format!(
            "{} has no copy on {}. Switch the download source to Hugging Face to download it.",
            m.name,
            source.host()
        ));
    }
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut d = state.downloads.lock().unwrap();
        if d.contains_key(m.id) {
            return Ok(());
        }
        d.insert(m.id.to_string(), cancel.clone());
    }
    let engine = state.engine.clone();
    std::thread::Builder::new()
        .name(format!("download-{}", m.id))
        .spawn(move || {
            let mut last_emit = std::time::Instant::now();
            let result = models::download(m, &source, &cancel, |done, total| {
                if last_emit.elapsed().as_millis() > 150 || done == total {
                    last_emit = std::time::Instant::now();
                    let _ = app.emit("model-progress", json!({"id": m.id, "done": done, "total": total}));
                }
            });
            if let Some(s) = tauri::Manager::try_state::<AppState>(&app) {
                s.downloads.lock().unwrap().remove(m.id);
            }
            match &result {
                Ok(_) => {
                    audit::log(
                        "model_downloaded",
                        json!({"model": m.id, "sha256": m.sha256, "source": source.kind()}),
                    );
                    engine.send(Command::ReloadModels);
                }
                Err(e) => log::warn!("download {}: {e:#}", m.id),
            }
            let _ = app.emit(
                "model-done",
                json!({"id": m.id, "ok": result.is_ok(), "error": result.err().map(|e| format!("{e:#}"))}),
            );
        })
        .map_err(err)?;
    Ok(())
}

#[tauri::command]
pub fn cancel_download(state: State<AppState>, id: String) -> R<()> {
    if let Some(c) = state.downloads.lock().unwrap().get(&id) {
        c.store(true, Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command(async)]
pub fn remove_model(state: State<AppState>, id: String) -> R<()> {
    models::remove(models::find(&id).map_err(err)?).map_err(err)?;
    audit::log("model_removed", json!({"model": id}));
    state.engine.send(Command::ReloadModels);
    Ok(())
}

#[tauri::command(async)]
pub fn list_input_devices() -> Vec<String> {
    sayglyph_core::audio::input_devices()
}

#[tauri::command]
pub fn list_languages() -> Vec<Value> {
    lang::LANGUAGES
        .iter()
        .map(|(c, n)| json!({"code": c, "name": n}))
        .collect()
}

#[tauri::command]
pub fn list_running_apps(state: State<AppState>) -> Vec<Value> {
    let s = state.engine.settings();
    let mut apps: Vec<Value> = context::running_apps()
        .into_iter()
        .filter_map(|a| {
            let id = a.bundle_id?;
            if id.starts_with("dev.sayglyph") {
                return None;
            }
            Some(json!({
                "bundle_id": id,
                "name": a.name.unwrap_or_else(|| id.clone()),
                "category": context::category_for(Some(&id), &s),
                "overridden": s.app_categories.contains_key(&id),
            }))
        })
        .collect();
    // Apps with a stored override that are not running right now.
    for (id, cat) in &s.app_categories {
        if !apps.iter().any(|a| a["bundle_id"] == id.as_str()) {
            apps.push(json!({"bundle_id": id, "name": id, "category": cat, "overridden": true}));
        }
    }
    apps
}

/// A policy value about the history that cannot be used suspends it: the
/// stored entries are kept but neither shown nor changed.
fn history_suspended(state: &AppState) -> R<()> {
    if state.engine.shared.policy.history_suspended {
        return Err("The history is suspended by your organisation's policy.".into());
    }
    Ok(())
}

#[tauri::command(async)]
pub fn get_history(
    state: State<AppState>,
    search: Option<String>,
    limit: u32,
    offset: u32,
) -> R<Value> {
    if state.engine.shared.policy.history_suspended {
        // Hidden, not an error: the screen shows an empty history.
        return Ok(json!({"entries": [], "total": 0, "matches": 0}));
    }
    state
        .engine
        .with_store(|st| {
            let entries: Vec<HistoryEntry> =
                st.history(search.as_deref(), limit.min(500), offset)?;
            Ok(json!({
                "entries": entries,
                "total": st.history_count()?,
                "matches": st.history_matches(search.as_deref())?,
            }))
        })
        .map_err(err)
}

#[tauri::command(async)]
pub fn delete_history(state: State<AppState>, id: i64) -> R<()> {
    history_suspended(&state)?;
    state
        .engine
        .with_store(|st| st.delete_history(id).map(|_| ()))
        .map_err(err)
}

#[tauri::command(async)]
pub fn clear_history(state: State<AppState>) -> R<u64> {
    history_suspended(&state)?;
    let n = state
        .engine
        .with_store(|st| st.clear_history())
        .map_err(err)?;
    audit::log("history_cleared", json!({"entries": n}));
    Ok(n)
}

fn write_json(path: &str, v: &impl Serialize) -> R<()> {
    let p = PathBuf::from(path);
    std::fs::write(&p, serde_json::to_vec_pretty(v).map_err(err)?).map_err(err)
}

#[tauri::command(async)]
pub fn export_history(state: State<AppState>, path: String) -> R<usize> {
    history_suspended(&state)?;
    let rows = state
        .engine
        .with_store(|st| st.history(None, u32::MAX, 0))
        .map_err(err)?;
    write_json(&path, &rows)?;
    audit::log("history_exported", json!({"entries": rows.len()}));
    Ok(rows.len())
}

#[tauri::command(async)]
pub fn get_dictionary(state: State<AppState>) -> R<Vec<DictionaryEntry>> {
    state.engine.with_store(|st| st.dictionary()).map_err(err)
}

#[tauri::command(async)]
pub fn add_dictionary(state: State<AppState>, term: String, heard_as: Option<String>) -> R<i64> {
    state
        .engine
        .with_store(|st| st.add_dictionary(&term, heard_as.as_deref()))
        .map_err(err)
}

#[tauri::command(async)]
pub fn delete_dictionary(state: State<AppState>, id: i64) -> R<()> {
    state
        .engine
        .with_store(|st| st.delete_dictionary(id).map(|_| ()))
        .map_err(err)
}

/// Proposals of the learning dictionary, newest first.
#[tauri::command(async)]
pub fn get_dictionary_suggestions(state: State<AppState>) -> R<Vec<DictionarySuggestion>> {
    state.engine.with_store(|st| st.suggestions()).map_err(err)
}

/// Adds a proposal to the dictionary; returns the new entry's id.
#[tauri::command(async)]
pub fn accept_dictionary_suggestion(state: State<AppState>, id: i64) -> R<i64> {
    state
        .engine
        .with_store(|st| st.accept_suggestion(id))
        .map_err(err)?
        .ok_or_else(|| "this suggestion is no longer pending".to_string())
}

#[tauri::command(async)]
pub fn dismiss_dictionary_suggestion(state: State<AppState>, id: i64) -> R<()> {
    state
        .engine
        .with_store(|st| st.dismiss_suggestion(id).map(|_| ()))
        .map_err(err)
}

#[tauri::command(async)]
pub fn import_dictionary(state: State<AppState>, path: String) -> R<usize> {
    let text = std::fs::read_to_string(&path).map_err(err)?;
    state
        .engine
        .with_store(|st| {
            let mut n = 0;
            if let Ok(v) = serde_json::from_str::<Vec<Value>>(&text) {
                for e in v {
                    if let Some(t) = e["term"].as_str() {
                        st.add_dictionary(t, e["heard_as"].as_str())?;
                        n += 1;
                    }
                }
            } else {
                for line in text
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty() && !l.starts_with('#'))
                {
                    st.add_dictionary(line, None)?;
                    n += 1;
                }
            }
            Ok(n)
        })
        .map_err(err)
}

#[tauri::command(async)]
pub fn export_dictionary(state: State<AppState>, path: String) -> R<usize> {
    let rows = state.engine.with_store(|st| st.dictionary()).map_err(err)?;
    write_json(&path, &rows)?;
    Ok(rows.len())
}

#[tauri::command(async)]
pub fn get_snippets(state: State<AppState>) -> R<Vec<SnippetEntry>> {
    state.engine.with_store(|st| st.snippets()).map_err(err)
}

#[tauri::command(async)]
pub fn save_snippet(state: State<AppState>, trigger: String, expansion: String) -> R<i64> {
    state
        .engine
        .with_store(|st| st.upsert_snippet(&trigger, &expansion))
        .map_err(err)
}

#[tauri::command(async)]
pub fn delete_snippet(state: State<AppState>, id: i64) -> R<()> {
    state
        .engine
        .with_store(|st| st.delete_snippet(id).map(|_| ()))
        .map_err(err)
}

#[tauri::command(async)]
pub fn import_snippets(state: State<AppState>, path: String) -> R<usize> {
    let v: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(&path).map_err(err)?).map_err(err)?;
    state
        .engine
        .with_store(|st| {
            let mut n = 0;
            for e in v {
                if let (Some(c), Some(t)) = (e["trigger"].as_str(), e["expansion"].as_str()) {
                    st.upsert_snippet(c, t)?;
                    n += 1;
                }
            }
            Ok(n)
        })
        .map_err(err)
}

#[tauri::command(async)]
pub fn export_snippets(state: State<AppState>, path: String) -> R<usize> {
    let rows = state.engine.with_store(|st| st.snippets()).map_err(err)?;
    write_json(&path, &rows)?;
    Ok(rows.len())
}

#[tauri::command(async)]
pub fn get_stats(state: State<AppState>) -> R<Stats> {
    state.engine.with_store(|st| st.stats()).map_err(err)
}

#[tauri::command]
pub fn toggle_dictation(state: State<AppState>, mode: Mode) {
    state.engine.send(Command::Toggle { mode });
}

#[tauri::command]
pub fn cancel_dictation(state: State<AppState>) {
    state.engine.send(Command::Cancel);
}

#[tauri::command]
pub fn paste_last(state: State<AppState>) {
    state.engine.send(Command::PasteLast);
}

/// Inserts the last dictation without clean-up (replaces the selection).
#[tauri::command]
pub fn insert_raw(state: State<AppState>) {
    state.engine.send(Command::InsertRaw);
}

#[tauri::command]
pub fn copy_text(text: String) {
    sayglyph_core::insert::copy_to_clipboard(&text);
}

#[tauri::command]
pub async fn clean_text(state: State<'_, AppState>, text: String, style: Style) -> R<Value> {
    let s = state.engine.settings();
    let (dict, snippets) = state
        .engine
        .with_store(|st| Ok((st.dictionary()?, st.snippets()?)))
        .unwrap_or_default();
    tauri::async_runtime::spawn_blocking(move || {
        let mut llm = Llm::default();
        let provider = s.llm.clone();
        let out = pipeline::clean(
            &pipeline::Input {
                raw: &text,
                level: s.cleanup,
                style,
                category: Category::Other,
                language: None,
                app_name: None,
                dictionary: &dict,
                snippets: &snippets,
                context_terms: &[],
            },
            &mut |m| llm.complete(&provider, m, 2048),
        );
        json!({"text": out.text, "usedModel": out.used_llm, "llmMs": out.llm_ms, "fallback": out.fallback})
    })
    .await
    .map_err(err)
}

#[tauri::command]
pub async fn transcribe_file(state: State<'_, AppState>, path: String) -> R<Value> {
    let s = state.engine.settings();
    let engine = state.engine.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Read up front: holding the store while the model loads and runs
        // would block dictation and every screen that reads the store.
        let (dictionary, snippets) = engine
            .with_store(|st| Ok((st.dictionary()?, st.snippets()?)))
            .unwrap_or_default();
        sayglyph_core::engine::transcribe_file_with(
            std::path::Path::new(&path),
            &s,
            true,
            &dictionary,
            &snippets,
        )
        .map(|(text, raw, language)| json!({"text": text, "raw": raw, "language": language}))
        .map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(err)?
}

#[tauri::command(async)]
pub fn open_permission(kind: String) -> R<()> {
    crate::permissions::request(&kind).map_err(err)
}

#[tauri::command(async)]
pub fn get_audit(limit: usize) -> Vec<Value> {
    audit::tail(limit.min(1000))
}

#[tauri::command(async)]
pub fn open_data_folder() -> R<()> {
    let dir = paths::ensure_home().map_err(err)?;
    #[cfg(target_os = "macos")]
    std::process::Command::new("/usr/bin/open")
        .arg(dir)
        .status()
        .map_err(err)?;
    #[cfg(not(target_os = "macos"))]
    tauri_plugin_opener::open_path(dir, None::<&str>).map_err(err)?;
    Ok(())
}

#[tauri::command(async)]
pub fn reset_all(state: State<AppState>) -> R<()> {
    {
        let mut guard = state.engine.shared.store.lock().unwrap();
        *guard = None;
    }
    let db = paths::database_file().map_err(err)?;
    for suffix in ["", "-wal", "-shm"] {
        let p = PathBuf::from(format!("{}{suffix}", db.display()));
        if p.exists() {
            std::fs::remove_file(&p).map_err(err)?;
        }
    }
    secrets::delete_database_key().map_err(err)?;
    if let Ok(p) = paths::settings_file() {
        let _ = std::fs::remove_file(p);
    }
    audit::log("reset", json!({}));
    // Fresh empty store with a new key, default settings.
    let store = sayglyph_core::store::Store::open_default().map_err(err)?;
    *state.engine.shared.store.lock().unwrap() = Some(store);
    state
        .engine
        .update_settings(Settings::default())
        .map_err(err)?;
    Ok(())
}

#[tauri::command]
pub fn show_main(app: AppHandle) {
    crate::show_main(&app);
}
