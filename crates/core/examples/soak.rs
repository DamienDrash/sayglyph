//! Soak test: thousands of dictations through the real engine, watching
//! memory, threads, file descriptors, the encrypted database and model
//! reloads for growth. No microphone, no key listener, nothing typed into
//! other apps: the test hooks replay WAV files in real time as the
//! microphone (`SAYGLYPH_TEST_AUDIO`, with live-text passes while
//! "recording") and write the text into a file instead of the focused app
//! (`SAYGLYPH_TEST_INSERT_SINK`). Everything runs in a throwaway data folder
//! with a random database key; models are linked from `--models`.
//!
//! ```text
//! cargo run --release -p sayglyph-core --features test-hooks --example soak -- \
//!     --models DIR [--minutes 120 | --cycles N] [--gap-ms 1500] [--cleanup] \
//!     [--speech-model ID] [--language de] [--warmup 30] [--csv out.csv] \
//!     [--max-rss-kib-per-cycle 8] [--max-thread-growth 2] [--max-fd-growth 4] a.wav [b.wav …]
//! ```
//!
//! Each cycle: start hands-free dictation, let the WAV play in real time
//! (live passes run as in the app), stop, wait for the final pass, the
//! clean-up (rules; with `--cleanup` also the local language model) and the
//! "insert". After every cycle one CSV row: resident memory, threads, open
//! descriptors, database and WAL size, model loads. At the end a summary:
//! the least-squares slope of the memory footprint (see
//! [`procstat::Usage::footprint`]) over the cycles after the warm-up, threads and descriptors after the warm-up and at the end. The
//! exit code is 1 when a threshold is exceeded (CI: `soak.yml`), 2 on an
//! error. `scripts/soak.sh` wraps it.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use sayglyph_core::engine::{self, Command, Event, Mode, Options, Phase};
use sayglyph_core::procstat::{self, Usage};
use sayglyph_core::settings::{CleanupLevel, Settings};
use sayglyph_core::{audio, models};

struct Args {
    models: PathBuf,
    minutes: Option<f64>,
    cycles: Option<usize>,
    gap: Duration,
    cleanup: bool,
    speech_model: Option<String>,
    language: String,
    warmup: usize,
    csv: Option<PathBuf>,
    max_rss_kib_per_cycle: f64,
    max_thread_growth: i64,
    max_fd_growth: i64,
    wavs: Vec<PathBuf>,
}

fn args() -> Result<Args> {
    let mut a = Args {
        models: PathBuf::new(),
        minutes: None,
        cycles: None,
        gap: Duration::from_millis(1500),
        cleanup: false,
        speech_model: None,
        language: "auto".into(),
        warmup: 30,
        csv: None,
        max_rss_kib_per_cycle: 8.0,
        max_thread_growth: 2,
        max_fd_growth: 4,
        wavs: Vec::new(),
    };
    let mut it = std::env::args().skip(1);
    let value = |name: &str, it: &mut dyn Iterator<Item = String>| {
        it.next().with_context(|| format!("{name} needs a value"))
    };
    while let Some(x) = it.next() {
        match x.as_str() {
            "--models" => a.models = value(&x, &mut it)?.into(),
            "--minutes" => a.minutes = Some(value(&x, &mut it)?.parse()?),
            "--cycles" => a.cycles = Some(value(&x, &mut it)?.parse()?),
            "--gap-ms" => a.gap = Duration::from_millis(value(&x, &mut it)?.parse()?),
            "--cleanup" => a.cleanup = true,
            "--speech-model" => a.speech_model = Some(value(&x, &mut it)?),
            "--language" => a.language = value(&x, &mut it)?,
            "--warmup" => a.warmup = value(&x, &mut it)?.parse()?,
            "--csv" => a.csv = Some(value(&x, &mut it)?.into()),
            "--max-rss-kib-per-cycle" => a.max_rss_kib_per_cycle = value(&x, &mut it)?.parse()?,
            "--max-thread-growth" => a.max_thread_growth = value(&x, &mut it)?.parse()?,
            "--max-fd-growth" => a.max_fd_growth = value(&x, &mut it)?.parse()?,
            f if !f.starts_with("--") => a.wavs.push(f.into()),
            other => bail!("unknown option {other}"),
        }
    }
    if a.wavs.is_empty() {
        bail!("no WAV files given");
    }
    if a.models.as_os_str().is_empty() {
        bail!("--models DIR is required (the folder with the speech model)");
    }
    if a.minutes.is_none() && a.cycles.is_none() {
        a.cycles = Some(100);
    }
    Ok(a)
}

/// Cycles after the warm-up needed before the memory slope means anything.
const MIN_STEADY: usize = 20;

/// One row of the CSV.
struct Row {
    cycle: usize,
    secs: f64,
    usage: Usage,
    /// Child processes (the model host with `--cleanup`) and their footprint.
    children: usize,
    child_footprint: u64,
    db: u64,
    wal: u64,
    loads: usize,
    partials: usize,
    stt_ms: u32,
    llm_ms: u32,
    outcome: &'static str,
}

impl Row {
    const HEADER: &str = "cycle,secs,rss_kib,footprint_kib,threads,fds,children,child_footprint_kib,db_bytes,wal_bytes,model_loads,partials,stt_ms,llm_ms,outcome";

    fn csv(&self) -> String {
        format!(
            "{},{:.1},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            self.cycle,
            self.secs,
            self.usage.rss / 1024,
            self.usage.footprint / 1024,
            self.usage.threads,
            self.usage.fds,
            self.children,
            self.child_footprint / 1024,
            self.db,
            self.wal,
            self.loads,
            self.partials,
            self.stt_ms,
            self.llm_ms,
            self.outcome
        )
    }
}

fn file_len(p: &Path) -> u64 {
    std::fs::metadata(p).map_or(0, |m| m.len())
}

/// Receives engine events and counts the ones the summary needs.
struct Events {
    rx: Receiver<Event>,
    loads: usize,
    partials: usize,
}

impl Events {
    /// Waits for the first event `f` accepts; counts the others on the way.
    fn wait<T>(&mut self, timeout: Duration, mut f: impl FnMut(&Event) -> Option<T>) -> Result<T> {
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let e = self.rx.recv_timeout(left).context("timed out")?;
            match &e {
                Event::Phase(Phase::Loading { .. }) => self.loads += 1,
                Event::Partial { .. } => self.partials += 1,
                Event::Phase(Phase::Unavailable { message }) => bail!("unavailable: {message}"),
                Event::Notice { code, message, .. } => {
                    log::info!("notice {code}: {message}");
                }
                _ => {}
            }
            if let Some(v) = f(&e) {
                return Ok(v);
            }
        }
    }
}

fn main() {
    env_logger_lite();
    match run() {
        Ok(true) => {}
        Ok(false) => std::process::exit(1),
        Err(e) => {
            eprintln!("soak: {e:#}");
            std::process::exit(2);
        }
    }
}

/// Warnings of the engine on stderr without another dependency.
fn env_logger_lite() {
    struct L;
    impl log::Log for L {
        fn enabled(&self, m: &log::Metadata) -> bool {
            m.level() <= log::Level::Warn
        }
        fn log(&self, r: &log::Record) {
            if self.enabled(r.metadata()) {
                eprintln!("{} {}: {}", r.level(), r.target(), r.args());
            }
        }
        fn flush(&self) {}
    }
    let _ = log::set_logger(&L).map(|()| log::set_max_level(log::LevelFilter::Warn));
}

fn run() -> Result<bool> {
    if !sayglyph_core::TEST_HOOKS {
        bail!("needs the test hooks: build with --features test-hooks (or a debug build)");
    }
    let a = args()?;
    let home = tempfile::Builder::new().prefix("sayglyph-soak").tempdir()?;
    let models_dir = std::fs::canonicalize(&a.models)
        .with_context(|| format!("models folder {}", a.models.display()))?;
    #[cfg(unix)]
    std::os::unix::fs::symlink(&models_dir, home.path().join("models"))?;
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(&models_dir, home.path().join("models"))?;
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).map_err(|e| anyhow::anyhow!("random: {e}"))?;
    let audio_path = home.path().join("current.wav");
    let sink = home.path().join("inserted.txt");
    // SAFETY: set before any other thread of this process starts.
    unsafe {
        std::env::set_var("SAYGLYPH_HOME", home.path());
        std::env::set_var("SAYGLYPH_DB_KEY", hex::encode(key));
        std::env::set_var("SAYGLYPH_TEST_INSERT_SINK", &sink);
    }

    let mut s = Settings {
        onboarding_done: true,
        sounds: false,
        learn_from_corrections: false,
        context_from_field: false,
        context_from_selection: false,
        update_check: false,
        live_text: true,
        history: true,
        language: a.language.clone(),
        cleanup: if a.cleanup {
            CleanupLevel::Full
        } else {
            CleanupLevel::Light
        },
        ..Settings::default()
    };
    if let Some(m) = &a.speech_model {
        s.speech_model = m.clone();
    }
    let speech = models::find(&s.speech_model)?;
    if !models::installed(speech) {
        bail!("{} is not in {}", s.speech_model, models_dir.display());
    }
    s.save()?;

    let wavs: Vec<(PathBuf, Duration)> = a
        .wavs
        .iter()
        .map(|p| {
            let n = audio::read_wav(p)?.len();
            Ok((
                p.clone(),
                Duration::from_secs_f64(n as f64 / audio::TARGET_RATE as f64),
            ))
        })
        .collect::<Result<_>>()?;
    std::fs::copy(&wavs[0].0, &audio_path)?;

    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let handle = engine::spawn(
        Options {
            listen_keys: false,
            audio_override: Some(audio_path.clone()),
            live_text: true,
        },
        Arc::new(move |e| {
            let _ = tx.lock().unwrap().send(e);
        }),
    )?;
    let mut ev = Events {
        rx,
        loads: 0,
        partials: 0,
    };
    let t0 = Instant::now();
    ev.wait(Duration::from_secs(600), |e| {
        matches!(e, Event::Phase(Phase::Idle)).then_some(())
    })
    .context("models did not load")?;
    eprintln!(
        "models loaded in {:.1} s; start: {:?}",
        t0.elapsed().as_secs_f64(),
        procstat::current()?
    );

    let mut csv = match &a.csv {
        Some(p) => Some(std::fs::File::create(p)?),
        None => None,
    };
    if let Some(f) = &mut csv {
        writeln!(f, "{}", Row::HEADER)?;
    }
    let db = home.path().join("sayglyph.db");
    let wal = home.path().join("sayglyph.db-wal");
    let deadline = a
        .minutes
        .map(|m| Instant::now() + Duration::from_secs_f64(m * 60.0));
    let start = Instant::now();
    let mut rows: Vec<Row> = Vec::new();
    let (mut done, mut empty, mut failed) = (0usize, 0usize, 0usize);
    for cycle in 0.. {
        if a.cycles.is_some_and(|n| cycle >= n) || deadline.is_some_and(|d| Instant::now() >= d) {
            break;
        }
        let (wav, length) = &wavs[cycle % wavs.len()];
        if wavs.len() > 1 {
            std::fs::copy(wav, &audio_path)?;
        }
        let partials_before = ev.partials;
        handle.send(Command::Toggle {
            mode: Mode::Dictate,
        });
        ev.wait(Duration::from_secs(30), |e| {
            matches!(e, Event::Phase(Phase::Recording { .. })).then_some(())
        })
        .with_context(|| format!("cycle {cycle}: recording did not start"))?;
        // Let the recording play to its end, as someone speaking would.
        let until = Instant::now() + *length + Duration::from_millis(200);
        while Instant::now() < until {
            let _ = ev.wait(
                until.saturating_duration_since(Instant::now()),
                |_| None::<()>,
            );
        }
        handle.send(Command::Stop);
        let mut outcome = "failed";
        let (mut stt_ms, mut llm_ms) = (0, 0);
        ev.wait(Duration::from_secs(180), |e| match e {
            Event::Done(d) => {
                outcome = "done";
                (stt_ms, llm_ms) = (d.stt_ms, d.llm_ms);
                None
            }
            Event::Notice {
                code: "nothing_heard",
                ..
            } => {
                outcome = "nothing_heard";
                None
            }
            Event::Phase(Phase::Idle) => Some(()),
            _ => None,
        })
        .with_context(|| format!("cycle {cycle}: no result"))?;
        match outcome {
            "done" => {
                done += 1;
                if std::fs::read_to_string(&sink).map_or(true, |t| t.trim().is_empty()) {
                    bail!("cycle {cycle}: nothing reached the insert sink");
                }
                let _ = std::fs::remove_file(&sink);
            }
            "nothing_heard" => empty += 1,
            _ => failed += 1,
        }
        std::thread::sleep(a.gap);
        let kids = procstat::children();
        let row = Row {
            cycle,
            secs: start.elapsed().as_secs_f64(),
            usage: procstat::current()?,
            children: kids.len(),
            child_footprint: kids
                .iter()
                .filter_map(|&p| procstat::of(p).ok())
                .map(|u| u.footprint)
                .sum(),
            db: file_len(&db),
            wal: file_len(&wal),
            loads: ev.loads,
            partials: ev.partials - partials_before,
            stt_ms,
            llm_ms,
            outcome,
        };
        if let Some(f) = &mut csv {
            writeln!(f, "{}", row.csv())?;
        }
        if cycle % 50 == 0 {
            eprintln!("{}", row.csv());
        }
        rows.push(row);
    }
    let elapsed = start.elapsed();
    handle.shutdown();
    let after_shutdown = procstat::current()?;

    let total = rows.len();
    let steady: &[Row] = if total > a.warmup + 2 {
        &rows[a.warmup..]
    } else {
        &rows[..]
    };
    let (Some(first), Some(last)) = (steady.first(), steady.last()) else {
        bail!("no cycles ran");
    };
    let points: Vec<(f64, f64)> = steady
        .iter()
        .map(|r| (r.cycle as f64, r.usage.footprint as f64 / 1024.0))
        .collect();
    let kib_per_cycle = procstat::slope(&points);
    let cycles_per_hour = total as f64 / elapsed.as_secs_f64().max(1.0) * 3600.0;
    let max_threads = steady.iter().map(|r| r.usage.threads).max().unwrap_or(0);
    let max_fds = steady.iter().map(|r| r.usage.fds).max().unwrap_or(0);
    let thread_growth = last.usage.threads as i64 - first.usage.threads as i64;
    let fd_growth = last.usage.fds as i64 - first.usage.fds as i64;
    let partials: usize = rows.iter().map(|r| r.partials).sum();
    println!("cycles            {total} ({done} done, {empty} nothing heard, {failed} failed)");
    println!(
        "duration          {:.1} min ({cycles_per_hour:.0} cycles/h)",
        elapsed.as_secs_f64() / 60.0
    );
    println!(
        "live passes shown {partials} ({:.1} per cycle)",
        partials as f64 / total.max(1) as f64
    );
    println!("model loads       {} (1 at start = no reloads)", last.loads);
    let mib = |b: u64| b as f64 / 1048576.0;
    println!(
        "rss (MiB)         after warm-up {:.1}, end {:.1}, max {:.1}, slope {:.2} KiB/cycle",
        mib(first.usage.rss),
        mib(last.usage.rss),
        mib(steady.iter().map(|r| r.usage.rss).max().unwrap_or(0)),
        procstat::slope(
            &steady
                .iter()
                .map(|r| (r.cycle as f64, r.usage.rss as f64 / 1024.0))
                .collect::<Vec<_>>()
        )
    );
    println!(
        "footprint (MiB)   after warm-up {:.1}, end {:.1}, max {:.1}",
        mib(first.usage.footprint),
        mib(last.usage.footprint),
        mib(steady.iter().map(|r| r.usage.footprint).max().unwrap_or(0))
    );
    println!(
        "footprint slope   {kib_per_cycle:.2} KiB/cycle ({:.1} MiB/h) over cycles {}..{}",
        kib_per_cycle * cycles_per_hour / 1024.0,
        first.cycle,
        last.cycle
    );
    println!(
        "threads           after warm-up {}, end {}, max {max_threads}, after shutdown {}",
        first.usage.threads, last.usage.threads, after_shutdown.threads
    );
    println!(
        "fds               after warm-up {}, end {}, max {max_fds}, after shutdown {}",
        first.usage.fds, last.usage.fds, after_shutdown.fds
    );
    println!(
        "child processes   after warm-up {}, end {}, max {} (footprint {:.1} → {:.1} MiB)",
        first.children,
        last.children,
        steady.iter().map(|r| r.children).max().unwrap_or(0),
        mib(first.child_footprint),
        mib(last.child_footprint)
    );
    println!(
        "database          {} KiB, WAL {} KiB ({total} history entries)",
        last.db / 1024,
        last.wal / 1024
    );
    let mut ok = true;
    let mut fail = |what: String| {
        println!("FAIL: {what}");
        ok = false;
    };
    if steady.len() < MIN_STEADY {
        println!(
            "note: fewer than {MIN_STEADY} cycles after the warm-up; the memory slope is not judged"
        );
    } else if kib_per_cycle > a.max_rss_kib_per_cycle {
        fail(format!(
            "memory grows {kib_per_cycle:.2} KiB per cycle (limit {})",
            a.max_rss_kib_per_cycle
        ));
    }
    if thread_growth > a.max_thread_growth {
        fail(format!(
            "threads grew by {thread_growth} (limit {})",
            a.max_thread_growth
        ));
    }
    if fd_growth > a.max_fd_growth {
        fail(format!(
            "file descriptors grew by {fd_growth} (limit {})",
            a.max_fd_growth
        ));
    }
    if last.children > first.children {
        fail(format!(
            "child processes grew from {} to {}",
            first.children, last.children
        ));
    }
    if last.loads > 1 {
        fail(format!("the speech model was loaded {} times", last.loads));
    }
    if failed > 0 {
        fail(format!("{failed} dictations failed"));
    }
    if done == 0 {
        fail("no dictation produced text".into());
    }
    Ok(ok)
}
