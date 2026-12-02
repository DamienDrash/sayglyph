//! Main-thread watchdog for debug and test-hooks builds: logs a warning
//! whenever the main thread (on macOS the one that draws every window and
//! the recording indicator) does not answer within [`BLOCKED_AFTER`]. A
//! thread posts a tiny task to the main thread every [`PING_EVERY`] and
//! measures how long it takes to run. Never in a release build.
#![cfg_attr(not(any(debug_assertions, feature = "test-hooks")), allow(dead_code))]

use std::time::{Duration, Instant};

/// Longer than this counts as blocked (about six frames at 60 Hz).
pub const BLOCKED_AFTER: Duration = Duration::from_millis(100);
pub const PING_EVERY: Duration = Duration::from_millis(50);
/// While a ping is still waiting, a reminder this often.
pub const STILL_EVERY: Duration = Duration::from_secs(1);

/// What one ping found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Report {
    /// The main thread ran the ping after this long (only above the limit).
    Blocked(Duration),
    /// No answer yet after this long.
    Still(Duration),
}

/// One ping in flight.
#[derive(Debug)]
pub struct Ping {
    sent: Instant,
    reminded: Duration,
}

impl Ping {
    pub fn new(sent: Instant) -> Self {
        Self {
            sent,
            reminded: Duration::ZERO,
        }
    }

    /// Checks the ping at `now`; `answered` says whether the main thread ran
    /// it. Returns what to log, if anything.
    pub fn poll(&mut self, answered: bool, now: Instant) -> Option<Report> {
        let waited = now.saturating_duration_since(self.sent);
        if answered {
            return (waited > BLOCKED_AFTER).then_some(Report::Blocked(waited));
        }
        if waited >= self.reminded + STILL_EVERY {
            self.reminded = waited;
            return Some(Report::Still(waited));
        }
        None
    }
}

/// Starts the watchdog thread (debug and test-hooks builds only).
#[cfg(any(debug_assertions, feature = "test-hooks"))]
pub fn start(app: &tauri::AppHandle) {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};

    let app = app.clone();
    let answered = Arc::new(AtomicU64::new(0));
    let spawned = std::thread::Builder::new()
        .name("sayglyph-main-watchdog".into())
        .spawn(move || {
            let mut id = 0u64;
            loop {
                id += 1;
                let a = Arc::clone(&answered);
                let mut ping = Ping::new(Instant::now());
                if app
                    .run_on_main_thread(move || a.store(id, Ordering::Release))
                    .is_err()
                {
                    return; // the event loop has ended
                }
                loop {
                    std::thread::sleep(Duration::from_millis(10));
                    let done = answered.load(Ordering::Acquire) >= id;
                    match ping.poll(done, Instant::now()) {
                        Some(Report::Blocked(d)) => {
                            log::warn!("main thread blocked for {} ms", d.as_millis())
                        }
                        Some(Report::Still(d)) => {
                            log::warn!("main thread blocked for {} ms and counting", d.as_millis())
                        }
                        None => {}
                    }
                    if done {
                        break;
                    }
                }
                std::thread::sleep(PING_EVERY);
            }
        });
    if let Err(e) = spawned {
        log::warn!("main-thread watchdog: {e}");
    }
}

#[cfg(not(any(debug_assertions, feature = "test-hooks")))]
pub fn start(_app: &tauri::AppHandle) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_answers_are_quiet_and_slow_ones_reported() {
        let t0 = Instant::now();
        let mut p = Ping::new(t0);
        assert_eq!(p.poll(false, t0 + Duration::from_millis(20)), None);
        assert_eq!(p.poll(true, t0 + Duration::from_millis(30)), None);

        let mut p = Ping::new(t0);
        assert_eq!(p.poll(false, t0 + Duration::from_millis(500)), None);
        assert_eq!(
            p.poll(true, t0 + Duration::from_millis(600)),
            Some(Report::Blocked(Duration::from_millis(600)))
        );
    }

    #[test]
    fn a_long_block_is_reminded_once_a_second() {
        let t0 = Instant::now();
        let mut p = Ping::new(t0);
        let at = |ms| t0 + Duration::from_millis(ms);
        assert_eq!(
            p.poll(false, at(1000)),
            Some(Report::Still(Duration::from_millis(1000)))
        );
        assert_eq!(p.poll(false, at(1500)), None);
        assert_eq!(
            p.poll(false, at(2100)),
            Some(Report::Still(Duration::from_millis(2100)))
        );
        assert_eq!(
            p.poll(true, at(2300)),
            Some(Report::Blocked(Duration::from_millis(2300)))
        );
        // A clock going backwards reports nothing.
        assert_eq!(Ping::new(at(10)).poll(true, t0), None);
    }
}
