//! The dictation engine: one thread that owns the microphone, the models and
//! the state machine, driven by key events and UI commands, reporting
//! through a callback. The app, the CLI and the MCP server all use it.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::audio::Recorder;
use crate::context::{self, AppInfo};
use crate::hotkey::KeyEvent;
use crate::learn::{self, Correction, Step};
use crate::live::Live;
use crate::llm::Llm;
use crate::pipeline;
use crate::policy::{Effective, Policy, PolicyError};
use crate::settings::{CleanupLevel, Settings};
use crate::sounds::{self, Cue};
use crate::store::{HistoryEntry, Store};
use crate::stt::{self, Transcriber};
use crate::{audit, hints, insert, prompt, text};

/// Second press within this time after a short tap starts hands-free mode.
const DOUBLE_TAP: Duration = Duration::from_millis(400);
const LEVEL_EVERY: Duration = Duration::from_millis(50);
const LLM_IDLE_UNLOAD: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Dictate,
    Command,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum Phase {
    Loading {
        what: String,
    },
    Idle,
    Recording {
        mode: Mode,
        hands_free: bool,
    },
    Processing {
        mode: Mode,
    },
    /// Models missing, permission missing, … The app shows `message`.
    Unavailable {
        message: String,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct Done {
    pub history_id: Option<i64>,
    pub mode: Mode,
    pub text: String,
    pub raw: String,
    pub inserted: bool,
    pub app: Option<String>,
    pub words: u32,
    pub audio_ms: u32,
    pub stt_ms: u32,
    pub llm_ms: u32,
    pub fallback: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    Phase(Phase),
    Level {
        level: f32,
        seconds: f32,
    },
    Done(Done),
    /// Live text: the last words recognised so far while recording. Display
    /// only, never inserted, never announced to screen readers.
    Partial {
        text: String,
    },
    /// `code` names the case for translation (UI key `notice.<code>`);
    /// `message` is the English text, `detail` the technical cause, if any.
    Notice {
        level: NoticeLevel,
        code: &'static str,
        message: String,
        detail: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeLevel {
    Info,
    Warning,
    Error,
}

#[derive(Debug)]
pub enum Command {
    Key(KeyEvent),
    /// Start (or stop, if running) hands-free dictation from a button or tool.
    Toggle {
        mode: Mode,
    },
    Stop,
    Cancel,
    PasteLast,
    /// Insert the last dictation's raw transcript (no clean-up) at the
    /// cursor, replacing the selection if there is one.
    InsertRaw,
    ReloadSettings,
    ReloadModels,
    Shutdown,
}

pub type Callback = Arc<dyn Fn(Event) + Send + Sync>;

/// The text would have gone to an app the organisation blocks.
#[derive(Debug)]
struct AppBlocked;

impl std::fmt::Display for AppBlocked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("dictation is not allowed in this app")
    }
}

impl std::error::Error for AppBlocked {}

/// Shared state the UI reads directly.
#[derive(Clone)]
pub struct Shared {
    pub effective: Arc<RwLock<Effective>>,
    pub policy: Arc<Policy>,
    /// Set when an organisation policy is installed but cannot be used: the
    /// engine then refuses dictation and inserting text, and the app refuses
    /// model downloads and update checks (fail closed).
    pub policy_error: Option<Arc<PolicyError>>,
    pub store: Arc<Mutex<Option<Store>>>,
    /// Why there is no store (no keyring for the database key, for example):
    /// history, dictionary and snippets are off, dictation works.
    pub store_error: Option<Arc<String>>,
    pub phase: Arc<RwLock<Phase>>,
}

impl Shared {
    /// Whether the app may look for updates: the policy allows it and is
    /// usable (an unusable policy blocks every network action).
    pub fn updates_allowed(&self) -> bool {
        self.policy_error.is_none() && self.policy.updates_allowed()
    }
}

#[derive(Clone)]
pub struct Handle {
    tx: Sender<Command>,
    pub shared: Shared,
    worker: Arc<Mutex<Option<std::thread::JoinHandle<()>>>>,
}

impl Handle {
    pub fn send(&self, c: Command) {
        let _ = self.tx.send(c);
    }

    /// Stops the engine and waits until models are unloaded. Call before the
    /// process exits: Metal resources must be freed before exit handlers run.
    pub fn shutdown(&self) {
        let _ = self.tx.send(Command::Shutdown);
        if let Some(j) = self.worker.lock().unwrap().take() {
            let _ = j.join();
        }
    }

    pub fn settings(&self) -> Settings {
        self.shared.effective.read().unwrap().settings.clone()
    }

    /// Validates, applies the policy, saves and reloads.
    pub fn update_settings(&self, new: Settings) -> Result<Effective> {
        new.validate()?;
        let locked = self.shared.effective.read().unwrap().locked.clone();
        let current = Settings::load().unwrap_or_default();
        // Locked keys keep the user's own stored value; the policy decides.
        let mut new = new;
        new.keep_unknown_from(&current);
        let merged = merge_unlocked(current, new, &locked);
        merged.save()?;
        let eff = self.shared.policy.apply(merged);
        *self.shared.effective.write().unwrap() = eff.clone();
        audit::log("settings_changed", json!({}));
        self.send(Command::ReloadSettings);
        Ok(eff)
    }

    /// Starts the global key listener. Fails until Input Monitoring is
    /// granted; the app retries.
    pub fn start_key_listener(&self) -> Result<()> {
        let (ktx, krx) = mpsc::channel();
        crate::hotkey::spawn_listener(ktx)?;
        let fwd = self.tx.clone();
        std::thread::Builder::new()
            .name("sayglyph-key-forward".into())
            .spawn(move || {
                for k in krx {
                    if fwd.send(Command::Key(k)).is_err() {
                        break;
                    }
                }
            })?;
        Ok(())
    }

    /// Starts the key listener and keeps it running for the life of the
    /// process: retries every two seconds until it can start (Input
    /// Monitoring on macOS, the desktop's GlobalShortcuts portal on
    /// Wayland), and starts it again when it stops (the portal closed its
    /// session, the X server connection broke, the event tap could not be
    /// rebuilt). A shortcut held while it stopped counts as released, so a
    /// push-to-talk recording does not run on until its time limit.
    pub fn keep_key_listener_running(&self) -> Result<()> {
        let engine = self.clone();
        std::thread::Builder::new()
            .name("sayglyph-key-supervisor".into())
            .spawn(move || {
                let mut was_running = false;
                let mut warned = false;
                loop {
                    let running = crate::hotkey::listening();
                    match crate::hotkey::supervise(was_running, running) {
                        crate::hotkey::Supervise::Wait => {}
                        step => {
                            if step == crate::hotkey::Supervise::Restart {
                                log::warn!("the key listener stopped; starting it again");
                                if let Some(k) = crate::hotkey::release_held() {
                                    engine.send(Command::Key(k));
                                }
                            }
                            match engine.start_key_listener() {
                                Ok(()) => {
                                    log::info!("trigger key listener running");
                                    warned = false;
                                }
                                Err(e) if !warned => {
                                    log::warn!("{e:#}");
                                    warned = true;
                                }
                                Err(_) => {}
                            }
                        }
                    }
                    was_running = crate::hotkey::listening();
                    if engine.worker.lock().unwrap().is_none() {
                        break; // the engine was shut down
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
            })?;
        Ok(())
    }

    pub fn with_store<T>(&self, f: impl FnOnce(&Store) -> Result<T>) -> Result<T> {
        let guard = self.shared.store.lock().unwrap();
        let store = guard
            .as_ref()
            .ok_or_else(|| anyhow!("the encrypted store is not available"))?;
        f(store)
    }
}

fn merge_unlocked(current: Settings, mut new: Settings, locked: &[&str]) -> Settings {
    for key in locked {
        match *key {
            "history" => new.history = current.history,
            "history_retention_days" => new.history_retention_days = current.history_retention_days,
            "cleanup" => new.cleanup = current.cleanup,
            "language" => new.language = current.language.clone(),
            "second_language" => new.second_language = current.second_language.clone(),
            "command_mode" => new.command_mode = current.command_mode,
            "context_from_selection" => new.context_from_selection = current.context_from_selection,
            "learn_from_corrections" => new.learn_from_corrections = current.learn_from_corrections,
            "context_from_field" => new.context_from_field = current.context_from_field,
            "llm" => new.llm = current.llm.clone(),
            "speech_model" => new.speech_model = current.speech_model.clone(),
            "model_source" => new.model_source = current.model_source,
            "model_mirror_url" => new.model_mirror_url = current.model_mirror_url.clone(),
            _ => {}
        }
    }
    new
}

pub struct Options {
    /// Listen to the global trigger key (false for the CLI and tests).
    pub listen_keys: bool,
    /// Use this WAV file instead of the microphone (end-to-end tests).
    pub audio_override: Option<PathBuf>,
    /// Someone sees `Event::Partial` (the app's recording indicator): run
    /// live-text passes when the setting allows. Off for the CLI.
    pub live_text: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            listen_keys: true,
            audio_override: crate::test_var("SAYGLYPH_TEST_AUDIO").map(PathBuf::from),
            live_text: false,
        }
    }
}

/// Tells the key listener which shortcuts to act on.
fn set_shortcuts(s: &Settings) {
    let second = s.usable_second_language().map(|l| l.trigger.clone());
    crate::hotkey::set_shortcuts(s.trigger.clone(), second);
}

/// The language of a dictation started with the first or second shortcut;
/// `None` detects it.
fn dictation_language(s: &Settings, second: bool) -> Option<String> {
    let language = match s.usable_second_language() {
        Some(l) if second => &l.language,
        _ => &s.language,
    };
    (language != "auto").then(|| language.clone())
}

pub fn spawn(options: Options, callback: Callback) -> Result<Handle> {
    if crate::TEST_HOOKS && !cfg!(debug_assertions) {
        log::warn!("built with test hooks: not for release");
    }
    let (policy, policy_error) = crate::policy::load_for_run();
    let settings = Settings::load().unwrap_or_else(|e| {
        log::error!("settings: {e:#}");
        Settings::default()
    });
    let effective = policy.apply(settings);
    set_shortcuts(&effective.settings);
    let mut store_error = None;
    let store = match Store::open_default() {
        Ok(s) => Some(s),
        Err(e) => {
            log::error!("store: {e:#}");
            callback(Event::Notice {
                level: NoticeLevel::Error,
                code: "store_unavailable",
                message: format!("History, dictionary and snippets are unavailable: {e}"),
                detail: Some(format!("{e:#}")),
            });
            store_error = Some(Arc::new(format!("{e:#}")));
            None
        }
    };
    let shared = Shared {
        effective: Arc::new(RwLock::new(effective)),
        policy: Arc::new(policy),
        policy_error: policy_error.map(Arc::new),
        store: Arc::new(Mutex::new(store)),
        store_error,
        phase: Arc::new(RwLock::new(Phase::Loading {
            what: "speech model".into(),
        })),
    };
    let (tx, rx) = mpsc::channel();
    let listen_keys = options.listen_keys;
    let mut handle = Handle {
        tx,
        shared: shared.clone(),
        worker: Arc::new(Mutex::new(None)),
    };
    if listen_keys && let Err(e) = handle.start_key_listener() {
        callback(Event::Notice {
            level: NoticeLevel::Error,
            code: "key_listener",
            message: e.to_string(),
            detail: Some(format!("{e:#}")),
        });
    }
    let mut worker = Worker::new(shared, options, callback);
    let join = std::thread::Builder::new()
        .name("sayglyph-engine".into())
        .spawn(move || worker.run(rx))?;
    handle.worker = Arc::new(Mutex::new(Some(join)));
    audit::log(
        "app_started",
        json!({"policy": !handle.shared.policy.is_empty() || handle.shared.policy_error.is_some()}),
    );
    Ok(handle)
}

struct Recording {
    mode: Mode,
    hands_free: bool,
    started: Instant,
    /// Set after a short tap: waiting whether a second tap follows.
    tap_released: Option<Instant>,
    app: AppInfo,
    /// The language of this dictation; `None` detects it.
    language: Option<String>,
    /// Names and terms near the caret, read when the recording started
    /// (hints from the field, opt-in). In memory only.
    context_terms: Vec<String>,
}

struct Worker {
    shared: Shared,
    options: Options,
    cb: Callback,
    recorder: Recorder,
    transcriber: Option<Arc<Transcriber>>,
    live: Live,
    llm: Llm,
    rec: Option<Recording>,
    last_text: Option<String>,
    /// Raw transcript of the last dictation (not command mode), kept in
    /// memory so it works with the history switched off.
    last_raw: Option<String>,
    /// The last dictation, watched for a correction (learning dictionary).
    watch: Option<learn::Watch>,
}

impl Worker {
    fn new(shared: Shared, options: Options, cb: Callback) -> Self {
        Self {
            shared,
            options,
            cb,
            recorder: Recorder::default(),
            transcriber: None,
            live: Live::default(),
            llm: Llm::default(),
            rec: None,
            last_text: None,
            last_raw: None,
            watch: None,
        }
    }

    fn settings(&self) -> Settings {
        self.shared.effective.read().unwrap().settings.clone()
    }

    fn phase(&self, p: Phase) {
        *self.shared.phase.write().unwrap() = p.clone();
        (self.cb)(Event::Phase(p));
    }

    fn notice(&self, level: NoticeLevel, code: &'static str, message: impl Into<String>) {
        self.notice_with(level, code, message, None);
    }

    fn notice_with(
        &self,
        level: NoticeLevel,
        code: &'static str,
        message: impl Into<String>,
        detail: Option<String>,
    ) {
        (self.cb)(Event::Notice {
            level,
            code,
            message: message.into(),
            detail,
        });
    }

    fn load_models(&mut self) {
        if let Some(e) = &self.shared.policy_error {
            // Fail closed: no model is loaded, so nothing can be dictated,
            // and the history is left as it is.
            let message = e.to_string();
            self.transcriber = None;
            self.llm.unload();
            self.phase(Phase::Unavailable { message });
            return;
        }
        let s = self.settings();
        let policy = Arc::clone(&self.shared.policy);
        let allowed = |m: &crate::models::ModelInfo| policy.model_allowed(m.id);
        // Parakeet with a language it does not know, or a Whisper model
        // installed since: the plan changes, and the models are loaded anew.
        let plan = crate::speech::plan_two(
            &s.speech_model,
            &s.language,
            s.usable_second_language().map(|l| l.language.as_str()),
            crate::models::installed,
            allowed,
        );
        let needs = match (&self.transcriber, &plan) {
            (Some(t), Ok(p)) => !t.serves(&s.speech_model, p),
            _ => true,
        };
        if needs {
            self.phase(Phase::Loading {
                what: "speech model".into(),
            });
            self.live.shutdown();
            self.live.reset_device();
            self.transcriber = None;
            match plan.and_then(|p| Transcriber::load_plan(&s.speech_model, p)) {
                Ok(t) => self.transcriber = Some(Arc::new(t)),
                Err(e) => {
                    self.phase(Phase::Unavailable {
                        message: format!("{e:#}"),
                    });
                    return;
                }
            }
        }
        if s.cleanup == CleanupLevel::Full {
            self.llm.unload();
            // A built-in model that is not installed yet (first set-up, still
            // downloading) is no fault: the Models screen shows it, and
            // clean-up uses the rules until it is there.
            let missing = matches!(&s.llm, crate::settings::LlmProvider::Builtin { model }
                if crate::models::find(model).is_ok_and(|m| !crate::models::installed(m)));
            if missing {
                log::info!("clean-up model not installed yet; using rules");
            } else if let Err(e) = self.llm.warm_up(&s.llm) {
                self.notice_with(
                    NoticeLevel::Warning,
                    "cleanup_unavailable",
                    format!("Clean-up model unavailable, using rules only: {e:#}"),
                    Some(format!("{e:#}")),
                );
            }
        } else {
            self.llm.unload();
        }
        if let Some(store) = self.shared.store.lock().unwrap().as_ref() {
            let days = if s.history {
                s.history_retention_days
            } else {
                0
            };
            // A valid policy or the user switched the history off: delete
            // it. A policy value that cannot be used only suspends it: the
            // entries are kept until a valid policy decides.
            if !s.history && !self.shared.policy.history_suspended {
                let _ = store.clear_history();
            } else if days > 0 {
                let _ = store.purge_older_than(days);
            }
        }
        self.phase(Phase::Idle);
    }

    fn run(&mut self, rx: Receiver<Command>) {
        self.load_models();
        let mut last_level = Instant::now();
        let mut last_purge = Instant::now();
        let mut last_watch = Instant::now();
        loop {
            let timeout = if self.rec.is_some() {
                LEVEL_EVERY
            } else if self.watch.is_some() {
                learn::POLL_EVERY
            } else {
                Duration::from_secs(30)
            };
            match rx.recv_timeout(timeout) {
                Ok(Command::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(cmd) => self.handle(cmd),
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.tick();
            self.live_tick();
            if self.rec.is_some() && last_level.elapsed() >= LEVEL_EVERY {
                last_level = Instant::now();
                (self.cb)(Event::Level {
                    level: self.recorder.level.get(),
                    seconds: self.recorder.seconds(),
                });
            }
            if self.rec.is_none()
                && self.watch.is_some()
                && last_watch.elapsed() >= learn::POLL_EVERY
            {
                last_watch = Instant::now();
                self.poll_watch();
            }
            if self.rec.is_none() {
                self.llm.unload_if_idle(LLM_IDLE_UNLOAD);
                if last_purge.elapsed() > Duration::from_secs(3600) {
                    last_purge = Instant::now();
                    let s = self.settings();
                    if s.history
                        && s.history_retention_days > 0
                        && let Some(store) = self.shared.store.lock().unwrap().as_ref()
                    {
                        let _ = store.purge_older_than(s.history_retention_days);
                    }
                }
            }
        }
        self.recorder.cancel();
        self.live.shutdown();
        self.llm.unload();
        self.transcriber = None;
    }

    fn ready(&self) -> bool {
        self.transcriber.is_some() && matches!(*self.shared.phase.read().unwrap(), Phase::Idle)
    }

    fn handle(&mut self, cmd: Command) {
        let s = self.settings();
        match cmd {
            Command::Key(KeyEvent::TriggerDown { command, second }) => {
                if let Some(rec) = &mut self.rec {
                    if rec.tap_released.take().is_some() {
                        // Second tap: hands-free until the next tap.
                        rec.hands_free = true;
                        let mode = rec.mode;
                        self.phase(Phase::Recording {
                            mode,
                            hands_free: true,
                        });
                    } else if rec.hands_free {
                        self.finish();
                    }
                    return;
                }
                let mode = if command && s.command_mode {
                    Mode::Command
                } else {
                    Mode::Dictate
                };
                self.start(mode, false, dictation_language(&s, second));
            }
            Command::Key(KeyEvent::TriggerUp) => {
                let Some(rec) = &mut self.rec else { return };
                if rec.hands_free {
                    return;
                }
                if rec.started.elapsed() < Duration::from_millis(s.min_press_ms as u64) {
                    if s.hands_free_double_tap {
                        rec.tap_released = Some(Instant::now());
                    } else {
                        self.cancel(false);
                    }
                    return;
                }
                self.finish();
            }
            Command::Key(KeyEvent::SpaceWhileHeld) => {
                if let Some(rec) = &mut self.rec
                    && !rec.hands_free
                {
                    rec.hands_free = true;
                    let mode = rec.mode;
                    self.phase(Phase::Recording {
                        mode,
                        hands_free: true,
                    });
                }
            }
            Command::Key(KeyEvent::Interrupted) => {
                // The shortcut key was used for a system shortcut (fn+↑ …):
                // drop the recording quietly.
                if self.rec.as_ref().is_some_and(|r| !r.hands_free) {
                    self.cancel(false);
                }
            }
            Command::Key(KeyEvent::Escape) | Command::Cancel => {
                if self.rec.is_some() {
                    self.cancel(true);
                }
            }
            Command::Toggle { mode } => {
                if self.rec.is_some() {
                    self.finish();
                } else {
                    self.start(mode, true, dictation_language(&s, false));
                }
            }
            Command::Stop => {
                if self.rec.is_some() {
                    self.finish();
                }
            }
            Command::PasteLast | Command::InsertRaw if self.refuse_invalid_policy() => {}
            Command::PasteLast => {
                let last = self.last_text.clone().or_else(|| {
                    self.shared
                        .store
                        .lock()
                        .unwrap()
                        .as_ref()
                        .and_then(|st| st.last_history().ok().flatten())
                        .map(|h| h.final_text)
                });
                match last {
                    Some(_) if self.target_blocked("paste_last") => {}
                    Some(t) => {
                        let t = insert::with_smart_space(&t);
                        if let Err(e) = insert::insert(&t, s.insert, s.restore_clipboard) {
                            self.notice_with(
                                NoticeLevel::Error,
                                "paste_failed",
                                e.to_string(),
                                Some(e.to_string()),
                            );
                        }
                    }
                    None => self.notice(
                        NoticeLevel::Info,
                        "nothing_dictated",
                        "Nothing dictated yet.",
                    ),
                }
            }
            Command::InsertRaw => self.insert_raw(&s),
            Command::ReloadSettings | Command::ReloadModels => {
                set_shortcuts(&s);
                if self.rec.is_none() {
                    self.load_models();
                }
            }
            Command::Shutdown => {}
        }
    }

    fn insert_raw(&self, s: &Settings) {
        let (stored, dictionary) = {
            let guard = self.shared.store.lock().unwrap();
            match guard.as_ref() {
                // A suspended history is not read (policy value that cannot
                // be used); this run's own last dictation still is.
                Some(st) if self.shared.policy.history_suspended => {
                    (None, st.dictionary().unwrap_or_default())
                }
                Some(st) => (
                    st.last_dictation().ok().flatten().map(|h| h.raw_text),
                    st.dictionary().unwrap_or_default(),
                ),
                None => (None, Vec::new()),
            }
        };
        let Some(raw) = self.last_raw.clone().or(stored) else {
            self.notice(
                NoticeLevel::Info,
                "nothing_dictated",
                "Nothing dictated yet.",
            );
            return;
        };
        if self.target_blocked("insert_raw") {
            return;
        }
        let text = pipeline::raw_with_dictionary(&raw, &dictionary);
        let inserted = match insert::insert(
            &insert::with_smart_space(&text),
            s.insert,
            s.restore_clipboard,
        ) {
            Ok(()) => {
                self.notice(
                    NoticeLevel::Info,
                    "raw_inserted",
                    "Inserted the last dictation without clean-up. It replaces the selection, so select the cleaned text first to swap it.",
                );
                true
            }
            Err(e) => {
                insert::copy_to_clipboard(&text);
                self.notice_with(
                    NoticeLevel::Warning,
                    "copied_instead",
                    format!("{e}. The text was copied to the clipboard."),
                    Some(e.to_string()),
                );
                false
            }
        };
        audit::log(
            "raw_inserted",
            json!({"words": text::word_count(&text), "inserted": inserted}),
        );
    }

    fn tick(&mut self) {
        if self.rec.is_none() {
            return;
        }
        if let Some(why) = self.recorder.failure() {
            // The microphone went away (unplugged, switched off, the system
            // stopped the stream): keep what was said so far and tell the
            // person. The next dictation opens the device that is the
            // default then.
            self.notice_with(
                NoticeLevel::Error,
                "microphone_lost",
                format!("The microphone stopped while recording: {why}"),
                Some(why),
            );
            self.finish();
            return;
        }
        let s = self.settings();
        let Some(rec) = &self.rec else { return };
        if let Some(t) = rec.tap_released
            && t.elapsed() > DOUBLE_TAP
        {
            // A single short tap: accidental, discard silently.
            self.cancel(false);
            return;
        }
        if rec.started.elapsed() > Duration::from_secs(s.max_recording_secs as u64) {
            self.notice(
                NoticeLevel::Info,
                "max_length",
                "Maximum recording length reached.",
            );
            self.finish();
        }
    }

    fn start(&mut self, mode: Mode, hands_free: bool, language: Option<String>) {
        if self.refuse_invalid_policy() {
            return;
        }
        if !self.ready() {
            match &*self.shared.phase.read().unwrap() {
                Phase::Unavailable { message } => self.notice_with(
                    NoticeLevel::Warning,
                    "not_ready",
                    message.clone(),
                    Some(message.clone()),
                ),
                Phase::Loading { .. } => self.notice(
                    NoticeLevel::Warning,
                    "still_loading",
                    "Still loading the speech model.",
                ),
                _ => {}
            }
            return;
        }
        let s = self.settings();
        // A new dictation ends the watch on the previous one.
        self.watch = None;
        let app = context::frontmost_app();
        if self.refuse_blocked_app(&app, "start") {
            if s.sounds {
                sounds::play(Cue::Error);
            }
            return;
        }
        // The test hooks replay a recording in real time instead.
        let started = match &self.options.audio_override {
            Some(path) => crate::audio::read_wav(path).and_then(|a| self.recorder.start_replay(a)),
            None => self.recorder.start(s.input_device.as_deref()),
        };
        if let Err(e) = started {
            self.notice_with(
                NoticeLevel::Error,
                "microphone",
                format!("Microphone: {e:#}"),
                Some(format!("{e:#}")),
            );
            if s.sounds {
                sounds::play(Cue::Error);
            }
            return;
        }
        if s.sounds {
            sounds::play(Cue::Start);
        }
        // Read while the person speaks, so it adds no wait afterwards.
        let context_terms = if mode == Mode::Dictate {
            self.field_hints(&app, &s, language.as_deref())
        } else {
            Vec::new()
        };
        self.rec = Some(Recording {
            mode,
            hands_free,
            started: Instant::now(),
            tap_released: None,
            app,
            language,
            context_terms,
        });
        self.phase(Phase::Recording { mode, hands_free });
        if s.live_text {
            self.live.begin();
        }
    }

    /// Starts or collects a live-text pass while recording (see `live`).
    fn live_tick(&mut self) {
        let Some(rec) = &self.rec else { return };
        if !self.options.live_text {
            return;
        }
        let s = self.settings();
        let shown = s.overlay != crate::settings::OverlayPosition::Hidden;
        if !self.live.enabled(s.live_text && shown) {
            return;
        }
        let Some(t) = self.transcriber.as_ref() else {
            return;
        };
        let opts = stt::Options {
            language: rec.language.clone(),
            vocabulary: Vec::new(),
        };
        let recognise = crate::live::recogniser(Arc::clone(t), opts);
        let recorder = &self.recorder;
        self.live
            .tick(&self.cb, |secs| recorder.snapshot(secs), recognise);
    }

    /// Whether the focused field of `app` may be read now: the platform can,
    /// the app is identified and not blocked by the organisation, and no
    /// password field or locked screen has the input.
    fn field_readable(&self, app: &AppInfo) -> bool {
        context::FIELD_READABLE
            && app.bundle_id.is_some()
            && !self.shared.policy.app_blocked(app.bundle_id.as_deref())
            && !context::secure_input_active()
    }

    /// Names and terms before the caret, if hints from the field are on.
    /// The text itself is dropped here; only capped single terms remain.
    fn field_hints(&self, app: &AppInfo, s: &Settings, language: Option<&str>) -> Vec<String> {
        if !s.context_from_field || !self.field_readable(app) {
            return Vec::new();
        }
        let Some(text) = context::text_before_caret(hints::CONTEXT_CHARS) else {
            return Vec::new();
        };
        hints::extract_terms(&text, language)
    }

    /// Starts watching the field that just received `text` for a correction.
    fn start_watch(&mut self, text: &str, s: &Settings) {
        self.watch = None;
        if !s.learn_from_corrections || self.shared.store.lock().unwrap().is_none() {
            return;
        }
        let app = context::frontmost_app();
        if self.field_readable(&app) {
            self.watch = Some(learn::Watch::new(
                text,
                app.bundle_id.as_deref(),
                Instant::now(),
            ));
        }
    }

    fn poll_watch(&mut self) {
        if self.watch.is_none() {
            return;
        }
        if !self.settings().learn_from_corrections {
            self.watch = None;
            return;
        }
        let app = context::frontmost_app();
        let value = if self.field_readable(&app) {
            context::focused_text(learn::MAX_FIELD_CHARS)
        } else {
            None
        };
        let Some(watch) = self.watch.as_mut() else {
            return;
        };
        match watch.observe(Instant::now(), app.bundle_id.as_deref(), value.as_deref()) {
            Step::Continue => {}
            Step::Done(found) => {
                self.watch = None;
                if let Some(c) = found {
                    self.propose(&c);
                }
            }
        }
    }

    /// Records a proposed dictionary entry and tells the person. Never adds
    /// it: that takes their consent (Dictionary → Suggestions).
    fn propose(&self, c: &Correction) {
        let id = self
            .shared
            .store
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|st| st.add_suggestion(&c.written, &c.heard).ok().flatten());
        if id.is_none() {
            return;
        }
        self.notice_with(
            NoticeLevel::Info,
            "dictionary_suggestion",
            format!(
                "You corrected \"{}\" to \"{}\". Add it to the dictionary? See Dictionary → Suggestions.",
                c.heard, c.written
            ),
            Some(format!("{} → {}", c.heard, c.written)),
        );
        // Metadata only: never the words.
        audit::log("dictionary_suggested", json!({}));
    }

    /// With an organisation policy that cannot be used, nothing is inserted
    /// (its `BlockedApps` cannot be checked): tells the user and returns true.
    fn refuse_invalid_policy(&self) -> bool {
        let Some(e) = &self.shared.policy_error else {
            return false;
        };
        self.notice_with(
            NoticeLevel::Error,
            "policy_invalid",
            e.to_string(),
            Some(format!("{}: {}", e.source, e.reason)),
        );
        true
    }

    /// The organisation's `BlockedApps`: tells the user and writes an audit
    /// entry (app id and stage, never text) when `app` is one of them.
    fn refuse_blocked_app(&self, app: &AppInfo, stage: &str) -> bool {
        if !self.shared.policy.app_blocked(app.bundle_id.as_deref()) {
            return false;
        }
        let label = app
            .name
            .clone()
            .or_else(|| app.bundle_id.clone())
            .unwrap_or_else(|| "this app".into());
        self.notice_with(
            NoticeLevel::Warning,
            "app_blocked",
            format!("Your organisation does not allow dictation in {label}."),
            Some(label),
        );
        audit::log(
            "dictation_blocked",
            json!({"app": app.bundle_id, "stage": stage}),
        );
        true
    }

    /// Checks the app that would receive text right before inserting.
    fn target_blocked(&self, stage: &str) -> bool {
        if !self.shared.policy.blocks_apps() {
            return false;
        }
        self.refuse_blocked_app(&context::frontmost_app(), stage)
    }

    fn cancel(&mut self, audible: bool) {
        self.live.stop();
        self.recorder.cancel();
        self.rec = None;
        if audible && self.settings().sounds {
            sounds::play(Cue::Cancel);
        }
        self.phase(Phase::Idle);
    }

    fn finish(&mut self) {
        let Some(rec) = self.rec.take() else { return };
        self.live.stop();
        let s = self.settings();
        let samples = self.recorder.stop();
        if s.sounds {
            sounds::play(Cue::Stop);
        }
        self.phase(Phase::Processing { mode: rec.mode });
        let result = self.process(&rec, &samples, &s);
        match result {
            Ok(Some(done)) => {
                self.last_text = Some(done.text.clone());
                if done.mode == Mode::Dictate {
                    self.last_raw = Some(done.raw.clone());
                }
                (self.cb)(Event::Done(done));
            }
            Ok(None) => self.notice(NoticeLevel::Info, "nothing_heard", "Nothing was heard."),
            // Already reported and audited; the text is dropped.
            Err(e) if e.is::<AppBlocked>() => {
                if s.sounds {
                    sounds::play(Cue::Error);
                }
            }
            Err(e) => {
                if s.sounds {
                    sounds::play(Cue::Error);
                }
                self.notice_with(
                    NoticeLevel::Error,
                    "dictation_failed",
                    format!("{e:#}"),
                    Some(format!("{e:#}")),
                );
                audit::log("dictation_failed", json!({"mode": rec.mode}));
            }
        }
        self.phase(Phase::Idle);
    }

    fn process(&mut self, rec: &Recording, samples: &[f32], s: &Settings) -> Result<Option<Done>> {
        let transcriber = self
            .transcriber
            .as_ref()
            .ok_or_else(|| anyhow!("speech model not loaded"))?;
        let (dictionary, snippets) = {
            let guard = self.shared.store.lock().unwrap();
            match guard.as_ref() {
                Some(st) => (
                    st.dictionary().unwrap_or_default(),
                    st.snippets().unwrap_or_default(),
                ),
                None => (Vec::new(), Vec::new()),
            }
        };
        let audio_ms = (samples.len() as f32 / crate::audio::TARGET_RATE as f32 * 1000.0) as u32;
        // Latency is measured from the end of the recording to the text being ready.
        let released = Instant::now();
        let t0 = Instant::now();
        let transcript = transcriber.transcribe(
            samples,
            &stt::Options {
                language: rec.language.clone(),
                vocabulary: hints::stt_vocabulary(
                    &pipeline::vocabulary(&dictionary),
                    &rec.context_terms,
                ),
            },
        )?;
        let stt_ms = t0.elapsed().as_millis() as u32;
        self.live.note_final(audio_ms, stt_ms);
        if transcript.text.is_empty() {
            return Ok(None);
        }
        let category = context::category_for(rec.app.bundle_id.as_deref(), s);
        let style = s.style_for(category);
        let (final_text, llm_ms, fallback, snippets_used) = match rec.mode {
            Mode::Dictate => {
                let llm = &mut self.llm;
                let provider = s.llm.clone();
                let out = pipeline::clean(
                    &pipeline::Input {
                        raw: &transcript.text,
                        level: s.cleanup,
                        style,
                        category,
                        language: transcript.language.as_deref(),
                        app_name: rec.app.name.as_deref(),
                        dictionary: &dictionary,
                        snippets: &snippets,
                        context_terms: &rec.context_terms,
                    },
                    &mut |m| llm.complete(&provider, m, 1024),
                );
                if let Some(f) = &out.fallback {
                    log::warn!("clean-up fallback: {f}");
                }
                (out.text, out.llm_ms, out.fallback, out.snippets_used)
            }
            Mode::Command => {
                let selected = s
                    .context_from_selection
                    .then(context::selected_text)
                    .flatten();
                let msgs = prompt::command_messages(
                    &transcript.text,
                    selected.as_deref(),
                    transcript.language.as_deref(),
                );
                let t = Instant::now();
                let answer = self
                    .llm
                    .complete(&s.llm, &msgs, 2048)
                    .map_err(|e| anyhow!("command mode needs the language model: {e:#}"))?;
                (
                    answer.trim().to_string(),
                    t.elapsed().as_millis() as u32,
                    None,
                    Vec::new(),
                )
            }
        };
        let total_ms = released.elapsed().as_millis() as u32;
        // Dictation lands at the caret: keep it from sticking to the word
        // before. Command mode replaces a selection and is left alone.
        let to_insert = match rec.mode {
            Mode::Dictate => insert::with_smart_space(&final_text),
            Mode::Command => final_text.as_str().into(),
        };
        // The user may have switched to a blocked app while speaking or
        // while the text was prepared: drop the text, do not even copy it.
        if self.target_blocked("insert") {
            return Err(AppBlocked.into());
        }
        let inserted = match insert::insert(&to_insert, s.insert, s.restore_clipboard) {
            Ok(()) => true,
            Err(e) => {
                // Keep the text reachable: copy it and tell the user.
                insert::copy_to_clipboard(&final_text);
                self.notice_with(
                    NoticeLevel::Warning,
                    "copied_instead",
                    format!("{e}. The text was copied to the clipboard."),
                    Some(e.to_string()),
                );
                false
            }
        };
        if inserted && rec.mode == Mode::Dictate {
            self.start_watch(&final_text, s);
        }
        let words = text::word_count(&final_text);
        let app_label = rec.app.name.clone().unwrap_or_else(|| "Unknown".into());
        let mut history_id = None;
        if let Some(store) = self.shared.store.lock().unwrap().as_ref() {
            for t in &snippets_used {
                let _ = store.count_snippet_use(t);
            }
            let _ = store.record_usage(
                words,
                audio_ms,
                &app_label,
                category.as_str(),
                stt_ms + llm_ms,
            );
            if s.history {
                history_id = store
                    .add_history(&HistoryEntry {
                        id: 0,
                        created_at: Utc::now(),
                        mode: match rec.mode {
                            Mode::Dictate => "dictate".into(),
                            Mode::Command => "command".into(),
                        },
                        app_bundle: rec.app.bundle_id.clone(),
                        app_name: rec.app.name.clone(),
                        category: category.as_str().into(),
                        style: serde_json::to_value(style)
                            .ok()
                            .and_then(|v| v.as_str().map(String::from))
                            .unwrap_or_default(),
                        language: transcript.language.clone(),
                        raw_text: transcript.text.clone(),
                        final_text: final_text.clone(),
                        audio_ms,
                        stt_ms,
                        llm_ms,
                        words,
                        inserted,
                    })
                    .ok();
            }
        }
        audit::log(
            "dictation",
            json!({
                "mode": rec.mode, "category": category.as_str(), "words": words,
                "audio_ms": audio_ms, "stt_ms": stt_ms, "llm_ms": llm_ms, "total_ms": total_ms,
                "inserted": inserted, "history": s.history, "fallback": fallback.is_some(),
            }),
        );
        Ok(Some(Done {
            history_id,
            mode: rec.mode,
            text: final_text,
            raw: transcript.text,
            inserted,
            app: rec.app.name.clone(),
            words,
            audio_ms,
            stt_ms,
            llm_ms,
            fallback,
        }))
    }
}

/// Transcribes and cleans a file without inserting (CLI, MCP, app import).
/// Other formats than WAV go through `afconvert` (part of macOS) or, on
/// Windows and Linux, `ffmpeg` (if installed) to 16 kHz WAV.
pub fn transcribe_file(
    path: &std::path::Path,
    settings: &Settings,
    cleanup: bool,
    store: Option<&Store>,
) -> Result<(String, String, Option<String>)> {
    let (dictionary, snippets) = match store {
        Some(st) => (st.dictionary()?, st.snippets()?),
        None => (Vec::new(), Vec::new()),
    };
    transcribe_file_with(path, settings, cleanup, &dictionary, &snippets)
}

/// Like [`transcribe_file`], with the dictionary and snippets read
/// beforehand, so the caller need not hold the store (and block everyone
/// else who needs it) while the model loads and runs.
pub fn transcribe_file_with(
    path: &std::path::Path,
    settings: &Settings,
    cleanup: bool,
    dictionary: &[crate::store::DictionaryEntry],
    snippets: &[crate::store::SnippetEntry],
) -> Result<(String, String, Option<String>)> {
    let wav = to_wav(path)?;
    let samples = crate::audio::read_wav(&wav.0)?;
    let policy = crate::policy::Policy::load()?;
    let t = Transcriber::load_configured(&settings.speech_model, &settings.language, |m| {
        policy.model_allowed(m.id)
    })?;
    recognise(&t, &samples, settings, cleanup, dictionary, snippets)
}

/// Recognises and, if wanted, cleans `samples` with a loaded model.
fn recognise(
    t: &Transcriber,
    samples: &[f32],
    settings: &Settings,
    cleanup: bool,
    dictionary: &[crate::store::DictionaryEntry],
    snippets: &[crate::store::SnippetEntry],
) -> Result<(String, String, Option<String>)> {
    let transcript = t.transcribe(
        samples,
        &stt::Options {
            language: (settings.language != "auto").then(|| settings.language.clone()),
            vocabulary: pipeline::vocabulary(dictionary),
        },
    )?;
    if !cleanup || settings.cleanup == CleanupLevel::None {
        return Ok((
            transcript.text.clone(),
            transcript.text,
            transcript.language,
        ));
    }
    let mut llm = Llm::default();
    let provider = settings.llm.clone();
    let out = pipeline::clean(
        &pipeline::Input {
            raw: &transcript.text,
            level: settings.cleanup,
            style: crate::settings::Style::Formal,
            category: crate::settings::Category::Other,
            language: transcript.language.as_deref(),
            app_name: None,
            dictionary,
            snippets,
            context_terms: &[],
        },
        &mut |m| llm.complete(&provider, m, 4096),
    );
    Ok((out.text, transcript.text, transcript.language))
}

/// Transcribes audio that another program sends (`sayglyph serve`): the
/// speech model is loaded with the first request and kept.
pub struct FileTranscriber {
    settings: Settings,
    loaded: Option<Transcriber>,
}

impl FileTranscriber {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            loaded: None,
        }
    }

    /// `audio` is the content of a file of the format `ext`. It is written
    /// to a folder only the user can read, for the converter, and deleted
    /// before the recognition starts. `language` replaces the setting.
    pub fn transcribe(
        &mut self,
        audio: &[u8],
        ext: &str,
        language: Option<&str>,
        cleanup: bool,
        dictionary: &[crate::store::DictionaryEntry],
        snippets: &[crate::store::SnippetEntry],
    ) -> Result<(String, String, Option<String>)> {
        let mut settings = self.settings.clone();
        if let Some(l) = language {
            settings.language = l.into();
        }
        let samples = {
            let dir = TempDir::new()?;
            let file = dir.0.join(format!("upload.{ext}"));
            std::fs::write(&file, audio)?;
            let wav = to_wav(&file)?;
            crate::audio::read_wav(&wav.0)?
        };
        let policy = crate::policy::Policy::load()?;
        let allowed = |m: &crate::models::ModelInfo| policy.model_allowed(m.id);
        let plan = crate::speech::plan(
            &settings.speech_model,
            &settings.language,
            crate::models::installed,
            allowed,
        )?;
        let t = match self.loaded.take() {
            Some(t) if t.serves(&settings.speech_model, &plan) => t,
            // The old model is freed before the new one is loaded.
            _ => Transcriber::load_configured(&settings.speech_model, &settings.language, allowed)?,
        };
        let t = self.loaded.insert(t);
        recognise(t, &samples, &settings, cleanup, dictionary, snippets)
    }
}

/// A WAV file path, converting with `afconvert` when needed. The second
/// field keeps a temporary directory alive.
fn to_wav(path: &std::path::Path) -> Result<(PathBuf, Option<TempDir>)> {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("wav"))
    {
        return Ok((path.to_path_buf(), None));
    }
    let dir = TempDir::new()?;
    let out = dir.0.join("audio.wav");
    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("/usr/bin/afconvert")
        .args(["-f", "WAVE", "-d", "LEI16@16000", "-c", "1"])
        .arg(path)
        .arg(&out)
        .status()
        .map_err(|e| anyhow!("afconvert: {e}"))?;
    // Windows and Linux have no converter built in: ffmpeg, if installed.
    #[cfg(not(target_os = "macos"))]
    let status = std::process::Command::new("ffmpeg")
        .args(["-nostdin", "-loglevel", "error", "-y", "-i"])
        .arg(path)
        .args(["-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le"])
        .arg(&out)
        .status()
        .map_err(|e| anyhow!("only WAV files can be read without ffmpeg ({e})"))?;
    anyhow::ensure!(
        status.success(),
        "could not convert {} (unsupported format?)",
        path.display()
    );
    Ok((out, Some(dir)))
}

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Result<Self> {
        let mut rnd = [0u8; 8];
        getrandom::fill(&mut rnd).map_err(|e| anyhow!("random: {e}"))?;
        let p = std::env::temp_dir().join(format!("sayglyph-{}", hex::encode(rnd)));
        // Audio passes through here: nobody else may read it.
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut dir = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            dir.mode(0o700);
        }
        dir.create(&p)?;
        Ok(Self(p))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::SecondLanguage;

    fn settings(language: &str, second: Option<(&str, &str)>) -> Settings {
        Settings {
            trigger: "ctrl+shift+space".parse().unwrap(),
            language: language.into(),
            second_language: second.map(|(trigger, language)| SecondLanguage {
                trigger: trigger.parse().unwrap(),
                language: language.into(),
            }),
            ..Settings::default()
        }
    }

    #[test]
    fn each_shortcut_dictates_in_its_language() {
        let lang = |s: &Settings, second| dictation_language(s, second);
        let s = settings("de", Some(("right-ctrl", "en")));
        assert_eq!(lang(&s, false).as_deref(), Some("de"));
        assert_eq!(lang(&s, true).as_deref(), Some("en"));
        let s = settings("de", Some(("right-ctrl", "auto")));
        assert_eq!(lang(&s, true), None);
        // Switched off, or with a shortcut that cannot be used.
        for s in [
            settings("de", None),
            settings("de", Some(("ctrl+shift+space", "en"))),
        ] {
            assert_eq!(lang(&s, true).as_deref(), Some("de"));
        }
    }

    #[test]
    fn a_language_set_by_the_organisation_covers_the_second_shortcut() {
        let policy = Policy {
            language: Some("de".into()),
            ..Policy::default()
        };
        let mine = settings("fr", Some(("right-ctrl", "en")));
        let e = policy.apply(mine.clone());
        assert_eq!(e.settings.language, "de");
        assert_eq!(e.settings.second_language, None);
        // The user's own choice is kept for when the policy is gone.
        let saved = merge_unlocked(mine.clone(), e.settings, &e.locked);
        assert_eq!(saved.second_language, mine.second_language);
    }

    #[cfg(unix)]
    #[test]
    fn temporary_audio_is_private_and_deleted() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new().unwrap();
        let path = dir.0.clone();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
        std::fs::write(path.join("a.wav"), b"x").unwrap();
        drop(dir);
        assert!(!path.exists());
    }
}
