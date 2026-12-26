//! `sayglyph`: command line of Sayglyph, local dictation for macOS, Windows and Linux.

mod mcp;
mod serve;

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use anyhow::{Context, Result, anyhow, bail};
use clap::{Parser, Subcommand};
use serde_json::json;

use sayglyph_core::engine::{self, Event, Phase};
use sayglyph_core::policy::Policy;
use sayglyph_core::settings::{Category, Settings, Style};
use sayglyph_core::shortcut;
use sayglyph_core::store::Store;
use sayglyph_core::{audit, context, llm::Llm, models, paths, pipeline, secrets};

#[derive(Parser)]
#[command(name = "sayglyph", version, about = "Local dictation: hold the shortcut, speak, release.", long_about = None)]
struct Cli {
    /// Print machine-readable JSON.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Check models, permissions, policy and the encrypted store.
    Doctor {
        /// Also re-hash every installed model (slow).
        #[arg(long)]
        verify: bool,
    },
    /// List, download, verify or remove models.
    Models {
        #[command(subcommand)]
        cmd: Option<ModelsCmd>,
    },
    /// Transcribe an audio file (wav, m4a, mp3, aiff, caf).
    Transcribe {
        file: PathBuf,
        /// Skip the clean-up.
        #[arg(long)]
        raw: bool,
    },
    /// Clean up text like a dictation ("-" reads stdin).
    Clean {
        text: String,
        #[arg(long, value_enum, default_value = "formal")]
        style: StyleArg,
    },
    /// Dictate with the trigger key in this terminal, without the app.
    Listen,
    /// Dictation history.
    History {
        #[command(subcommand)]
        cmd: Option<HistoryCmd>,
    },
    /// Personal dictionary.
    Dict {
        #[command(subcommand)]
        cmd: Option<DictCmd>,
    },
    /// Snippets: spoken cues that expand to text.
    Snippets {
        #[command(subcommand)]
        cmd: Option<SnippetCmd>,
    },
    /// Words, speed, streaks and top apps.
    Stats,
    /// Show the active settings and where they are stored.
    Settings,
    /// Show, check or set the dictation shortcut, e.g. fn, right-opt, ctrl+shift+space.
    Shortcut {
        /// New shortcut; omit to show the current one and the ready-made choices.
        spec: Option<String>,
        /// Only check the shortcut, do not save it.
        #[arg(long)]
        check: bool,
    },
    /// Show the organisation policy (managed preferences) in effect.
    Policy,
    /// Show the last entries of the audit log.
    Audit {
        #[arg(long, default_value_t = 20)]
        tail: usize,
    },
    /// Delete history, dictionary, snippets and the database key.
    Reset {
        #[arg(long)]
        yes: bool,
    },
    /// Experimental: transcribe for other programs on this computer
    /// (OpenAI format, 127.0.0.1 only, with a key).
    Serve {
        /// Port on 127.0.0.1; 0 takes a free one.
        #[arg(long, default_value_t = serve::DEFAULT_PORT)]
        port: u16,
        /// Clean up every transcript like a dictation.
        #[arg(long)]
        cleanup: bool,
    },
    /// Run the MCP server on stdio for an AI assistant.
    Mcp {
        /// Offer reading tools only.
        #[arg(long)]
        read_only: bool,
        /// Do not offer the history search.
        #[arg(long)]
        no_history: bool,
    },
}

#[derive(Subcommand)]
enum ModelsCmd {
    /// Show the catalogue with size, licence and what is installed.
    List,
    /// Download a model from its publisher, pinned and hash-checked.
    Download {
        /// Model id from `models list`, e.g. qwen3-4b.
        id: String,
        /// Where to download from: huggingface, modelscope (reachable from
        /// mainland China) or the https:// address of a mirror with the
        /// layout of Hugging Face. Default: the source in the settings
        /// (Hugging Face unless changed). The file is checked against the
        /// same pinned SHA-256 whatever the source.
        #[arg(long, value_name = "SOURCE")]
        source: Option<String>,
    },
    /// Check the SHA-256 of every installed model.
    Verify,
    /// Delete an installed model.
    Remove {
        /// Model id from `models list`.
        id: String,
    },
}

#[derive(Subcommand)]
enum HistoryCmd {
    /// Show the latest dictations, newest first.
    List {
        /// How many entries to show.
        #[arg(long, default_value_t = 20)]
        limit: u32,
        /// Only entries containing this text.
        #[arg(long)]
        search: Option<String>,
    },
    /// Print the whole history as JSON.
    Export,
    /// Print a dictation as recognised, before clean-up (with dictionary spellings).
    Raw {
        /// Entry id from `history list`; default: the last dictation.
        id: Option<i64>,
    },
    /// Delete one entry.
    Delete {
        /// Entry id from `history list`.
        id: i64,
    },
    /// Delete the whole history.
    Clear {
        /// Confirm the deletion.
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
enum DictCmd {
    /// Show all terms and replacements.
    List,
    /// Add a term that recognition should spell correctly.
    Add {
        /// The correct spelling, e.g. a name or product.
        term: String,
        /// Misrecognised spelling to replace.
        #[arg(long)]
        heard_as: Option<String>,
    },
    /// Remove a term.
    Remove {
        /// Term id from `dict list`.
        id: i64,
    },
    /// Import from a JSON file exported with `dict export`, or a text file with one term per line.
    Import { file: PathBuf },
    /// Print the dictionary as JSON.
    Export,
}

#[derive(Subcommand)]
enum SnippetCmd {
    /// Show all snippets.
    List,
    /// Add a snippet: saying the cue inserts the text.
    Add {
        /// What you say, e.g. "my address".
        cue: String,
        /// What is inserted.
        text: String,
    },
    /// Remove a snippet.
    Remove {
        /// Snippet id from `snippets list`.
        id: i64,
    },
    /// Import from a JSON file exported with `snippets export`.
    Import { file: PathBuf },
    /// Print all snippets as JSON.
    Export,
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum StyleArg {
    Formal,
    Casual,
    /// Also `very_casual`, as in the settings file and the MCP tool.
    #[value(alias = "very_casual")]
    VeryCasual,
    Excited,
    Verbatim,
}

impl From<StyleArg> for Style {
    fn from(s: StyleArg) -> Self {
        match s {
            StyleArg::Formal => Style::Formal,
            StyleArg::Casual => Style::Casual,
            StyleArg::VeryCasual => Style::VeryCasual,
            StyleArg::Excited => Style::Excited,
            StyleArg::Verbatim => Style::Verbatim,
        }
    }
}

/// The settings with the policy applied, for showing them. An unusable
/// policy counts as none here; commands that act use [`usable_effective`].
fn effective() -> sayglyph_core::policy::Effective {
    Policy::load()
        .unwrap_or_default()
        .apply(Settings::load().unwrap_or_default())
}

/// As [`effective`], but fails closed: an organisation policy that is
/// installed but cannot be used refuses the command (and is written to the
/// audit log as `policy_invalid`).
fn usable_effective() -> Result<sayglyph_core::policy::Effective> {
    match sayglyph_core::policy::load_for_run() {
        (_, Some(e)) => Err(e.into()),
        (p, None) => Ok(p.apply(Settings::load().unwrap_or_default())),
    }
}

fn print_json(v: &impl serde::Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(v)?);
    Ok(())
}

fn mark(ok: bool) -> &'static str {
    if ok { "✓" } else { "✗" }
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("warn,whisper_rs=error"),
    )
    .init();
    let cli = Cli::parse();
    let json_out = cli.json;
    match cli.cmd {
        Cmd::Doctor { verify } => doctor(verify, json_out),
        Cmd::Models { cmd } => models_cmd(cmd.unwrap_or(ModelsCmd::List), json_out),
        Cmd::Transcribe { file, raw } => {
            let eff = usable_effective()?;
            let store = Store::open_default().ok();
            let (text, raw_text, lang) =
                engine::transcribe_file(&file, &eff.settings, !raw, store.as_ref())?;
            if json_out {
                print_json(&json!({"text": text, "raw": raw_text, "language": lang}))
            } else {
                println!("{text}");
                Ok(())
            }
        }
        Cmd::Clean { text, style } => {
            let text = if text == "-" {
                let mut s = String::new();
                std::io::stdin().read_to_string(&mut s)?;
                s
            } else {
                text
            };
            let eff = usable_effective()?;
            let store = Store::open_default().ok();
            let dict = store
                .as_ref()
                .map(|s| s.dictionary())
                .transpose()?
                .unwrap_or_default();
            let snippets = store
                .as_ref()
                .map(|s| s.snippets())
                .transpose()?
                .unwrap_or_default();
            let mut llm = Llm::default();
            let provider = eff.settings.llm.clone();
            let out = pipeline::clean(
                &pipeline::Input {
                    raw: &text,
                    level: eff.settings.cleanup,
                    style: style.into(),
                    category: Category::Other,
                    language: None,
                    app_name: None,
                    dictionary: &dict,
                    snippets: &snippets,
                    context_terms: &[],
                },
                &mut |m| llm.complete(&provider, m, 4096),
            );
            if let Some(f) = &out.fallback {
                eprintln!("note: rules only ({f})");
            }
            if json_out {
                print_json(
                    &json!({"text": out.text, "used_model": out.used_llm, "llm_ms": out.llm_ms}),
                )
            } else {
                println!("{}", out.text);
                Ok(())
            }
        }
        Cmd::Listen => listen(json_out),
        Cmd::Serve { port, cleanup } => {
            let eff = usable_effective()?;
            if !Policy::load()?.local_server_allowed() {
                bail!("your organisation does not allow the local server (AllowLocalServer)");
            }
            serve::run(port, cleanup, eff.settings, json_out)
        }
        Cmd::History { cmd } => history(
            cmd.unwrap_or(HistoryCmd::List {
                limit: 20,
                search: None,
            }),
            json_out,
        ),
        Cmd::Dict { cmd } => dict(cmd.unwrap_or(DictCmd::List), json_out),
        Cmd::Snippets { cmd } => snippets(cmd.unwrap_or(SnippetCmd::List), json_out),
        Cmd::Stats => {
            let st = Store::open_default()?.stats()?;
            if json_out {
                return print_json(&st);
            }
            println!("Words today      {}", st.words_today);
            println!("Words this week  {}", st.words_week);
            println!("Words in total   {}", st.total_words);
            println!("Dictations       {}", st.total_dictations);
            println!("Speed            {:.0} wpm", st.wpm);
            println!("Time saved       {:.0} min", st.minutes_saved);
            println!(
                "Streak           {} days (longest {})",
                st.current_streak, st.longest_streak
            );
            println!("Median latency   {} ms", st.median_latency_ms);
            for a in &st.apps {
                println!("  {:<24} {}", a.name, a.words);
            }
            Ok(())
        }
        Cmd::Shortcut { spec, check } => {
            let Some(spec) = spec else {
                let current = Settings::load().unwrap_or_default().trigger;
                if json_out {
                    return print_json(&serde_json::json!({
                        "current": current.spec(),
                        "presets": shortcut::presets().iter().map(|p| p.spec()).collect::<Vec<_>>(),
                    }));
                }
                println!("current: {current}   ({})", current.spec());
                println!(
                    "command mode: {current} + {}",
                    current.command_modifier().symbol()
                );
                println!(
                    "ready-made: {}",
                    shortcut::presets()
                        .iter()
                        .map(|p| p.spec())
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                return Ok(());
            };
            let sc: shortcut::Shortcut = spec.parse().map_err(|e: String| anyhow!(e))?;
            sc.check().map_err(|c| anyhow!("{sc}: {c}"))?;
            if !check {
                let mut s = Settings::load().unwrap_or_default();
                if let Some(l) = &s.second_language
                    && l.trigger.overlaps(&sc)
                {
                    bail!(
                        "{sc} overlaps with the shortcut of the second language ({})",
                        l.trigger
                    );
                }
                s.trigger = sc.clone();
                s.save()?;
            }
            if json_out {
                return print_json(&serde_json::json!({
                    "spec": sc.spec(),
                    "shortcut": sc,
                    "caps": sc.caps(),
                    "command_modifier": sc.command_modifier().symbol(),
                    "saved": !check,
                }));
            }
            if check {
                println!("{sc}: can be used");
            } else {
                println!(
                    "Shortcut set to {sc}. A running Sayglyph app picks it up after a restart."
                );
            }
            Ok(())
        }
        Cmd::Settings => {
            let eff = effective();
            if json_out {
                return print_json(&eff);
            }
            println!("# {}", paths::settings_file()?.display());
            println!("{}", serde_json::to_string_pretty(&eff.settings)?);
            if !eff.locked.is_empty() {
                println!("# managed by your organisation: {}", eff.locked.join(", "));
            }
            Ok(())
        }
        Cmd::Policy => {
            // An unusable policy is an error (exit status 1), with the file
            // and the reason. Single values that cannot be used are listed
            // with their fallback (`invalid_values`); the policy is in force,
            // so the exit status stays 0.
            let p = match sayglyph_core::policy::load_for_run() {
                (_, Some(e)) => return Err(e.into()),
                (p, None) => p,
            };
            if json_out {
                return print_json(&p);
            }
            if p.is_empty() {
                println!("No organisation policy installed.");
            } else {
                println!("{}", serde_json::to_string_pretty(&p)?);
                if let Some(apps) = p.blocked_apps.as_ref().filter(|a| !a.is_empty()) {
                    println!(
                        "# dictation refused in: {} (and in apps Sayglyph cannot identify)",
                        apps.join(", ")
                    );
                }
                match p.updates_enabled {
                    Some(false) => println!(
                        "# updates: off; the app never looks for updates (your organisation distributes them)"
                    ),
                    Some(true) => println!(
                        "# updates: the automatic daily check is on and cannot be switched off"
                    ),
                    None => {}
                }
                if p.history_suspended {
                    println!(
                        "# history suspended: nothing new is stored, stored entries are kept but not shown until the policy is fixed"
                    );
                }
                if p.block_all_apps {
                    println!("# dictation refused in every app: BlockedApps cannot be read");
                }
                if p.downloads_blocked {
                    println!(
                        "# model downloads blocked: ModelSource or ModelMirrorUrl cannot be used"
                    );
                } else if let Some(source) = p.forced_source() {
                    println!("# models are downloaded from {} only", source.host());
                }
                if !p.invalid.is_empty() {
                    println!(
                        "# values that cannot be used ({}), each replaced by its fallback:",
                        p.invalid.len()
                    );
                    for v in &p.invalid {
                        println!("#   {v}");
                    }
                }
            }
            Ok(())
        }
        Cmd::Audit { tail } => {
            let lines = audit::tail(tail);
            if json_out {
                return print_json(&lines);
            }
            for line in lines {
                println!("{line}");
            }
            Ok(())
        }
        Cmd::Reset { yes } => {
            if !yes {
                bail!(
                    "this deletes history, dictionary, snippets and statistics; repeat with --yes"
                );
            }
            let db = paths::database_file()?;
            for suffix in ["", "-wal", "-shm"] {
                let p = PathBuf::from(format!("{}{suffix}", db.display()));
                if p.exists() {
                    std::fs::remove_file(&p)?;
                }
            }
            secrets::delete_database_key()?;
            audit::log("reset", json!({}));
            if json_out {
                return print_json(&json!({"reset": true}));
            }
            println!("Deleted the encrypted store and its key.");
            Ok(())
        }
        Cmd::Mcp {
            read_only,
            no_history,
        } => mcp::serve(read_only, no_history),
    }
}

fn doctor(verify: bool, json_out: bool) -> Result<()> {
    let eff = effective();
    let s = &eff.settings;
    let speech = models::find(&s.speech_model)?;
    let mut checks: Vec<(String, bool, String)> = Vec::new();
    checks.push((
        "Speech model".into(),
        models::installed(speech),
        speech.id.into(),
    ));
    if !speech.languages.is_empty() {
        // Parakeet: the engine is in this build, and the dictation language
        // is one of its own or a Whisper model stands in.
        let policy = Policy::load().unwrap_or_default();
        let plan =
            sayglyph_core::speech::plan(&s.speech_model, &s.language, models::installed, |m| {
                policy.model_allowed(m.id)
            });
        checks.push((
            "Speech engine".into(),
            plan.as_ref().is_ok_and(|p| p.instead.is_none()),
            match &plan {
                Ok(p) if p.instead.is_some() => format!("{} instead", p.primary.id),
                Ok(p) => p.fallback.map_or_else(
                    || "parakeet".into(),
                    |f| format!("parakeet, {} for other languages", f.id),
                ),
                Err(e) => format!("{e:#}"),
            },
        ));
    }
    if let sayglyph_core::settings::LlmProvider::Builtin { model } = &s.llm {
        let m = models::find(model)?;
        checks.push(("Clean-up model".into(), models::installed(m), m.id.into()));
        checks.push((
            "Model host".into(),
            sayglyph_core::llm::host_binary().is_ok(),
            "sayglyph-llm".into(),
        ));
    }
    checks.push(("Models run on".into(), true, sayglyph_core::gpu::describe()));
    let vad = models::find(models::VAD)?;
    checks.push((
        "Voice activity model".into(),
        models::installed(vad),
        vad.id.into(),
    ));
    if verify {
        for m in models::MODELS.iter().filter(|m| models::installed(m)) {
            checks.push((
                format!("Hash {}", m.id),
                models::verify(m)?,
                m.sha256[..12].to_string(),
            ));
        }
    }
    // The two macOS permissions; Windows and Linux ask for nothing comparable.
    if cfg!(target_os = "macos") {
        checks.push((
            "Accessibility (insert text)".into(),
            context::accessibility_trusted(),
            "System Settings → Privacy & Security → Accessibility".into(),
        ));
        checks.push((
            "Input Monitoring (trigger key)".into(),
            context::input_monitoring_granted(),
            "System Settings → Privacy & Security → Input Monitoring".into(),
        ));
    }
    let store = Store::open_default();
    checks.push((
        "Encrypted store".into(),
        store.is_ok(),
        store.err().map(|e| format!("{e:#}")).unwrap_or_else(|| {
            paths::database_file()
                .map(|p| p.display().to_string())
                .unwrap_or_default()
        }),
    ));
    let (p, policy_error) = sayglyph_core::policy::load_for_run();
    checks.push((
        "Organisation policy".into(),
        policy_error.is_none(),
        match &policy_error {
            None if p.is_empty() => "none".into(),
            None => p.organization.clone().unwrap_or_else(|| "installed".into()),
            Some(e) => format!("{}: {}", e.source, e.reason),
        },
    ));
    // A warning: the policy is in force, each of these got its fallback.
    if !p.invalid.is_empty() {
        checks.push((
            "Organisation policy values".into(),
            false,
            format!(
                "{} cannot be used, fallback applied (sayglyph policy): {}",
                p.invalid.len(),
                p.invalid
                    .iter()
                    .map(|v| v.key.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ));
    }
    if json_out {
        print_json(
            &checks
                .iter()
                .map(|(n, ok, d)| json!({"check": n, "ok": ok, "detail": d}))
                .collect::<Vec<_>>(),
        )?;
        return match policy_error {
            Some(e) => Err(e.into()),
            None => Ok(()),
        };
    }
    for (name, ok, detail) in &checks {
        println!("{} {:<32} {}", mark(*ok), name, detail);
    }
    if checks.iter().all(|c| c.1) {
        println!("\nAll checks passed.");
    }
    // Fail closed: an unusable policy blocks dictation, so doctor fails.
    match policy_error {
        Some(e) => Err(e.into()),
        None => Ok(()),
    }
}

/// `--source`: a source name or the https:// address of a mirror.
fn parse_source(s: &str) -> Result<models::Source> {
    let s = s.trim();
    if s.contains("://") {
        return models::Source::new(models::ModelSource::Custom, Some(s));
    }
    match models::ModelSource::parse(&s.to_ascii_lowercase()) {
        Some(models::ModelSource::Custom) => {
            bail!("give the mirror's address instead: --source https://…")
        }
        Some(kind) => models::Source::new(kind, None),
        None => bail!("unknown source {s} (use huggingface, modelscope or an https:// address)"),
    }
}

fn models_cmd(cmd: ModelsCmd, json_out: bool) -> Result<()> {
    let eff = effective();
    let policy = Policy::load().unwrap_or_default();
    match cmd {
        ModelsCmd::List => {
            if json_out {
                return print_json(
                    &models::MODELS
                        .iter()
                        .map(
                            |m| json!({"model": m.for_device(), "installed": models::installed(m)}),
                        )
                        .collect::<Vec<_>>(),
                );
            }
            for m in models::MODELS {
                println!(
                    "{} {:<28} {:>6} MB  {:<9} {}",
                    mark(models::installed(m)),
                    m.id,
                    m.size / 1_000_000,
                    format!("{:?}", m.kind).to_lowercase(),
                    m.name
                );
            }
            Ok(())
        }
        ModelsCmd::Download { id, source } => {
            usable_effective()?;
            let m = models::find(&id)?;
            if !policy.downloads_allowed() {
                // The reason (switched off, or a source value that cannot
                // be used) comes from the policy check.
                policy.check_download(&models::Source::default())?;
            }
            if !policy.model_allowed(m.id) {
                bail!("{id} is not allowed by your organisation");
            }
            let source = match source.as_deref() {
                None => models::Source::from_settings(&eff.settings)?,
                Some(s) => parse_source(s)?,
            };
            let cancel = AtomicBool::new(false);
            let mut last = u64::MAX;
            let path = models::download(m, &source, &cancel, |done, total| {
                let pct = done * 100 / total.max(1);
                if pct != last {
                    last = pct;
                    eprint!("\r{} {pct:>3} %", m.id);
                    let _ = std::io::stderr().flush();
                }
            })?;
            eprintln!();
            audit::log(
                "model_downloaded",
                json!({"model": m.id, "sha256": m.sha256, "source": source.kind()}),
            );
            if json_out {
                return print_json(&json!({"id": m.id, "path": path, "sha256": m.sha256}));
            }
            println!("{}", path.display());
            Ok(())
        }
        ModelsCmd::Verify => {
            let mut results = Vec::new();
            for m in models::MODELS.iter().filter(|m| models::installed(m)) {
                let ok = models::verify(m)?;
                if !json_out {
                    println!("{} {}", mark(ok), m.id);
                }
                results.push(json!({"id": m.id, "ok": ok}));
            }
            if json_out {
                return print_json(&results);
            }
            Ok(())
        }
        ModelsCmd::Remove { id } => {
            let m = models::find(&id)?;
            models::remove(m)?;
            if json_out {
                return print_json(&json!({"id": m.id, "removed": true}));
            }
            println!("Removed {id}.");
            Ok(())
        }
    }
}

fn history(cmd: HistoryCmd, json_out: bool) -> Result<()> {
    // A policy value about the history that cannot be used suspends it: the
    // entries are kept, but neither shown nor changed until a valid policy
    // decides.
    if Policy::load().is_ok_and(|p| p.history_suspended) {
        bail!(
            "the history is suspended: the organisation policy sets it with a value that cannot be used (see sayglyph policy); stored entries are kept"
        );
    }
    let store = Store::open_default()?;
    match cmd {
        HistoryCmd::List { limit, search } => {
            let rows = store.history(search.as_deref(), limit, 0)?;
            if json_out {
                return print_json(&rows);
            }
            for h in rows.iter().rev() {
                println!(
                    "#{:<5} {}  {:<14} {}",
                    h.id,
                    h.created_at
                        .with_timezone(&chrono::Local)
                        .format("%Y-%m-%d %H:%M"),
                    h.app_name.as_deref().unwrap_or("-"),
                    h.final_text.replace('\n', " ⏎ ")
                );
            }
            Ok(())
        }
        HistoryCmd::Export => print_json(&store.history(None, u32::MAX, 0)?),
        HistoryCmd::Raw { id } => {
            let entry = match id {
                Some(id) => store.history_entry(id)?,
                None => store.last_dictation()?,
            };
            let Some(h) = entry else {
                bail!("no dictation in the history");
            };
            let raw = pipeline::raw_with_dictionary(&h.raw_text, &store.dictionary()?);
            if json_out {
                return print_json(&json!({"id": h.id, "raw": raw, "text": h.final_text}));
            }
            println!("{raw}");
            Ok(())
        }
        HistoryCmd::Delete { id } => {
            if !store.delete_history(id)? {
                bail!("no history entry {id}");
            }
            removed(id, json_out)
        }
        HistoryCmd::Clear { yes } => {
            if !yes {
                bail!("repeat with --yes to delete the whole history");
            }
            let n = store.clear_history()?;
            audit::log("history_cleared", json!({"entries": n}));
            if json_out {
                return print_json(&json!({"deleted": n}));
            }
            println!("Deleted {n} entries.");
            Ok(())
        }
    }
}

fn dict(cmd: DictCmd, json_out: bool) -> Result<()> {
    let store = Store::open_default()?;
    match cmd {
        DictCmd::List => {
            let rows = store.dictionary()?;
            if json_out {
                return print_json(&rows);
            }
            for d in rows {
                match d.heard_as {
                    Some(h) => println!("#{:<4} {}  ← {}", d.id, d.term, h),
                    None => println!("#{:<4} {}", d.id, d.term),
                }
            }
            Ok(())
        }
        DictCmd::Add { term, heard_as } => {
            added(store.add_dictionary(&term, heard_as.as_deref())?, json_out)
        }
        DictCmd::Remove { id } => {
            if !store.delete_dictionary(id)? {
                bail!("no dictionary entry {id}");
            }
            removed(id, json_out)
        }
        DictCmd::Import { file } => {
            let text = std::fs::read_to_string(&file)
                .with_context(|| format!("read {}", file.display()))?;
            let mut n = 0;
            if let Ok(v) = serde_json::from_str::<Vec<serde_json::Value>>(&text) {
                for e in v {
                    if let Some(term) = e["term"].as_str() {
                        store.add_dictionary(term, e["heard_as"].as_str())?;
                        n += 1;
                    }
                }
            } else {
                for line in text
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty() && !l.starts_with('#'))
                {
                    store.add_dictionary(line, None)?;
                    n += 1;
                }
            }
            imported(n, "entries", json_out)
        }
        DictCmd::Export => print_json(&store.dictionary()?),
    }
}

fn snippets(cmd: SnippetCmd, json_out: bool) -> Result<()> {
    let store = Store::open_default()?;
    match cmd {
        SnippetCmd::List => {
            let rows = store.snippets()?;
            if json_out {
                return print_json(&rows);
            }
            for s in rows {
                println!(
                    "#{:<4} {:<24} {}",
                    s.id,
                    s.trigger,
                    s.expansion.replace('\n', " ⏎ ")
                );
            }
            Ok(())
        }
        SnippetCmd::Add { cue, text } => added(store.upsert_snippet(&cue, &text)?, json_out),
        SnippetCmd::Remove { id } => {
            if !store.delete_snippet(id)? {
                bail!("no snippet {id}");
            }
            removed(id, json_out)
        }
        SnippetCmd::Import { file } => {
            let text = std::fs::read_to_string(&file)
                .with_context(|| format!("read {}", file.display()))?;
            let v: Vec<serde_json::Value> = serde_json::from_str(&text)?;
            let mut n = 0;
            for e in v {
                // `snippets export` writes trigger/expansion; `cue`/`text`
                // (the names of `snippets add` and the MCP tool) work as well.
                let cue = e["trigger"].as_str().or(e["cue"].as_str());
                let text = e["expansion"].as_str().or(e["text"].as_str());
                if let (Some(cue), Some(text)) = (cue, text) {
                    store.upsert_snippet(cue, text)?;
                    n += 1;
                }
            }
            imported(n, "snippets", json_out)
        }
        SnippetCmd::Export => print_json(&store.snippets()?),
    }
}

fn added(id: i64, json_out: bool) -> Result<()> {
    if json_out {
        return print_json(&json!({"id": id}));
    }
    println!("#{id}");
    Ok(())
}

fn removed(id: i64, json_out: bool) -> Result<()> {
    if json_out {
        return print_json(&json!({"id": id, "removed": true}));
    }
    Ok(())
}

fn imported(n: usize, what: &str, json_out: bool) -> Result<()> {
    if json_out {
        return print_json(&json!({"imported": n}));
    }
    println!("Imported {n} {what}.");
    Ok(())
}

/// `--json`: one JSON object per finished dictation and line.
fn listen(json_out: bool) -> Result<()> {
    usable_effective()?;
    let handle = engine::spawn(
        engine::Options::default(),
        std::sync::Arc::new(move |e| match e {
            Event::Phase(Phase::Idle) => {
                eprintln!("ready – hold the trigger key and speak (Ctrl+C quits)")
            }
            Event::Phase(Phase::Recording { hands_free, .. }) => {
                eprintln!("listening{}", if hands_free { " (hands-free)" } else { "" })
            }
            Event::Phase(Phase::Processing { .. }) => eprintln!("transcribing …"),
            Event::Phase(Phase::Loading { what }) => eprintln!("loading {what} …"),
            Event::Phase(Phase::Unavailable { message }) => eprintln!("unavailable: {message}"),
            Event::Done(d) if json_out => println!("{}", json!({"text": d.text})),
            Event::Done(d) => println!("{}", d.text),
            Event::Notice { message, .. } => eprintln!("{message}"),
            // Live text is for the indicator; stdout carries results only.
            Event::Level { .. } | Event::Partial { .. } => {}
        }),
    )?;
    let (tx, rx) = std::sync::mpsc::channel();
    ctrlc::set_handler(move || {
        let _ = tx.send(());
    })?;
    let _ = rx.recv();
    eprintln!("stopping …");
    handle.shutdown();
    Ok(())
}

/// Snapshot of a public interface (see crates/core/tests/contract.rs).
#[cfg(test)]
pub(crate) fn snapshot(name: &str, actual: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(name);
    if std::env::var_os("SAYGLYPH_BLESS").is_some() {
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!(
            "missing snapshot {}; run with SAYGLYPH_BLESS=1",
            path.display()
        )
    });
    assert_eq!(
        expected.replace("\r\n", "\n"),
        actual,
        "{} changed: a public interface changed (docs/STABILITY.md). If intended, run with SAYGLYPH_BLESS=1",
        path.display()
    );
}

#[cfg(test)]
mod contract {
    use clap::CommandFactory;

    fn walk(cmd: &clap::Command, path: &str, out: &mut Vec<String>) {
        let mut args: Vec<String> = cmd
            .get_arguments()
            .filter(|a| !["help", "version"].contains(&a.get_id().as_str()))
            .map(|a| {
                let name = match a.get_long() {
                    Some(l) => format!("--{l}"),
                    None => format!("<{}>", a.get_id()),
                };
                let values: Vec<String> = a
                    .get_possible_values()
                    .iter()
                    .map(|v| v.get_name().to_string())
                    .collect();
                if values.is_empty() || a.get_id() == "json" || !a.get_action().takes_values() {
                    name
                } else {
                    format!("{name}={}", values.join("|"))
                }
            })
            .collect();
        args.sort();
        out.push(format!("{path} {}", args.join(" ")).trim_end().to_string());
        for sub in cmd.get_subcommands().filter(|s| s.get_name() != "help") {
            walk(sub, &format!("{path} {}", sub.get_name()), out);
        }
    }

    /// Every command, subcommand, flag and positional argument.
    #[test]
    fn command_line() {
        let mut out = Vec::new();
        walk(&super::Cli::command(), "sayglyph", &mut out);
        super::snapshot("cli.txt", &(out.join("\n") + "\n"));
        super::Cli::command().debug_assert();
    }
}
