//! Encrypted local store (SQLCipher, AES-256): history, dictionary,
//! snippets and the numbers behind the statistics.

use std::path::Path;

use anyhow::{Context, Result};
use chrono::{DateTime, Local, NaiveDate, Utc};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

/// Schema steps, oldest first: step `i` takes the database from
/// `user_version` `i` to `i + 1`. Never edit a released step; add one.
/// Sayglyph 0.2.x writes version 1.
const MIGRATIONS: &[&str] = &[SCHEMA_V1, SCHEMA_V2];

/// The schema version this build writes (`PRAGMA user_version`).
pub const SCHEMA_VERSION: i32 = MIGRATIONS.len() as i32;

const SCHEMA_V1: &str = "
    CREATE TABLE history (
        id INTEGER PRIMARY KEY,
        created_at TEXT NOT NULL,
        mode TEXT NOT NULL,
        app_bundle TEXT,
        app_name TEXT,
        category TEXT NOT NULL,
        style TEXT NOT NULL,
        language TEXT,
        raw_text TEXT NOT NULL,
        final_text TEXT NOT NULL,
        audio_ms INTEGER NOT NULL,
        stt_ms INTEGER NOT NULL,
        llm_ms INTEGER NOT NULL,
        words INTEGER NOT NULL,
        inserted INTEGER NOT NULL
    );
    CREATE INDEX history_created ON history(created_at);
    CREATE TABLE dictionary (
        id INTEGER PRIMARY KEY,
        term TEXT NOT NULL,
        heard_as TEXT,
        created_at TEXT NOT NULL,
        UNIQUE(term, heard_as)
    );
    CREATE TABLE snippets (
        id INTEGER PRIMARY KEY,
        trigger TEXT NOT NULL UNIQUE COLLATE NOCASE,
        expansion TEXT NOT NULL,
        created_at TEXT NOT NULL,
        uses INTEGER NOT NULL DEFAULT 0
    );
    -- Counters survive history deletion so statistics stay.
    CREATE TABLE daily (
        day TEXT PRIMARY KEY,
        words INTEGER NOT NULL,
        dictations INTEGER NOT NULL,
        audio_ms INTEGER NOT NULL
    );
    CREATE TABLE app_usage (
        app TEXT NOT NULL,
        category TEXT NOT NULL,
        words INTEGER NOT NULL,
        PRIMARY KEY (app, category)
    );
    CREATE TABLE latency (
        id INTEGER PRIMARY KEY,
        total_ms INTEGER NOT NULL
    );";

/// Learning dictionary: proposals from corrections. Dismissed ones stay
/// (dismissed = 1) so they are not proposed again.
const SCHEMA_V2: &str = "
    CREATE TABLE dictionary_suggestions (
        id INTEGER PRIMARY KEY,
        term TEXT NOT NULL,
        heard_as TEXT NOT NULL,
        created_at TEXT NOT NULL,
        dismissed INTEGER NOT NULL DEFAULT 0,
        UNIQUE(term, heard_as)
    );";

/// Pending dictionary suggestions kept at most; older ones are dropped.
const MAX_SUGGESTIONS: i64 = 50;

pub struct Store {
    conn: Connection,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HistoryEntry {
    pub id: i64,
    pub created_at: DateTime<Utc>,
    pub mode: String,
    pub app_bundle: Option<String>,
    pub app_name: Option<String>,
    pub category: String,
    pub style: String,
    pub language: Option<String>,
    pub raw_text: String,
    pub final_text: String,
    pub audio_ms: u32,
    pub stt_ms: u32,
    pub llm_ms: u32,
    pub words: u32,
    pub inserted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DictionaryEntry {
    pub id: i64,
    /// The term as it should be written.
    pub term: String,
    /// Optional misrecognised spelling that is replaced by `term`.
    pub heard_as: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// A dictionary entry Sayglyph proposes after the person corrected a
/// dictated word (learning dictionary). Added only when accepted.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DictionarySuggestion {
    pub id: i64,
    pub term: String,
    pub heard_as: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnippetEntry {
    pub id: i64,
    pub trigger: String,
    pub expansion: String,
    pub created_at: DateTime<Utc>,
    pub uses: u32,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Stats {
    pub total_words: u64,
    pub total_dictations: u64,
    pub words_today: u64,
    pub words_week: u64,
    /// Average dictation speed (words per minute of speech).
    pub wpm: f64,
    /// Minutes saved against typing at 40 wpm.
    pub minutes_saved: f64,
    pub current_streak: u32,
    pub longest_streak: u32,
    pub median_latency_ms: u32,
    pub days: Vec<DayCount>,
    pub apps: Vec<AppCount>,
    pub categories: Vec<AppCount>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DayCount {
    pub day: NaiveDate,
    pub words: u64,
    pub dictations: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppCount {
    pub name: String,
    pub words: u64,
}

impl Store {
    pub fn open_default() -> Result<Self> {
        crate::paths::ensure_home()?;
        Self::open(
            &crate::paths::database_file()?,
            &crate::secrets::database_key()?,
        )
    }

    pub fn open(path: &Path, key: &[u8; 32]) -> Result<Self> {
        let conn = Connection::open(path).with_context(|| format!("open {}", path.display()))?;
        conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", hex::encode(key)))?;
        // Fails here, not later, when the key is wrong.
        conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))
            .context("the encrypted database cannot be opened with the key in the keychain")?;
        conn.execute_batch(
            "PRAGMA cipher_memory_security = ON; PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL; PRAGMA secure_delete = ON;",
        )?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
        let store = Self { conn };
        store.migrate(Some(path), MIGRATIONS)?;
        Ok(store)
    }

    pub fn open_in_memory() -> Result<Self> {
        let store = Self {
            conn: Connection::open_in_memory()?,
        };
        store.migrate(None, MIGRATIONS)?;
        Ok(store)
    }

    /// The schema version of the open database.
    pub fn schema_version(&self) -> Result<i32> {
        Ok(self
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))?)
    }

    /// The schema as SQL, sorted by name (contract test, `doctor`).
    pub fn schema_sql(&self) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT sql FROM sqlite_master WHERE sql IS NOT NULL ORDER BY type, name")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Brings the schema to `steps.len()`. A database of a newer version is
    /// refused untouched. Before an existing database is changed, a copy of
    /// it (still encrypted) is kept as `<file>.bak-v<old version>`; each
    /// step runs in a transaction together with its version number, so a
    /// failed step leaves the database as it was.
    fn migrate(&self, path: Option<&Path>, steps: &[&str]) -> Result<()> {
        let target = steps.len() as i32;
        let v = self.schema_version()?;
        anyhow::ensure!(
            v <= target,
            "the history database was written by a newer Sayglyph (schema {v}, this version reads up to {target}); install the newer version again, nothing was changed"
        );
        if v == target {
            return Ok(());
        }
        if v > 0
            && let Some(path) = path
        {
            self.backup(path, v)?;
        }
        for (i, sql) in steps.iter().enumerate().skip(v.max(0) as usize) {
            let tx = self.conn.unchecked_transaction()?;
            tx.execute_batch(sql)
                .with_context(|| format!("database schema step {}", i + 1))?;
            tx.pragma_update(None, "user_version", i as i32 + 1)?;
            tx.commit()?;
        }
        Ok(())
    }

    /// Copies the database file before a schema change: the WAL is written
    /// into it first, the copy is owner-only and never overwritten.
    fn backup(&self, path: &Path, version: i32) -> Result<()> {
        self.conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        let mut name = path.as_os_str().to_owned();
        name.push(format!(".bak-v{version}"));
        let target = std::path::PathBuf::from(name);
        if !target.exists() {
            crate::paths::copy_private(path, &target)
                .with_context(|| format!("back up the database to {}", target.display()))?;
        }
        Ok(())
    }

    // ---- statistics counters (always kept, contain no text) ----

    pub fn record_usage(
        &self,
        words: u32,
        audio_ms: u32,
        app: &str,
        category: &str,
        latency_ms: u32,
    ) -> Result<()> {
        let day = Local::now().date_naive().to_string();
        self.conn.execute(
            "INSERT INTO daily(day, words, dictations, audio_ms) VALUES (?1, ?2, 1, ?3)
             ON CONFLICT(day) DO UPDATE SET words = words + ?2, dictations = dictations + 1, audio_ms = audio_ms + ?3",
            params![day, words, audio_ms],
        )?;
        self.conn.execute(
            "INSERT INTO app_usage(app, category, words) VALUES (?1, ?2, ?3)
             ON CONFLICT(app, category) DO UPDATE SET words = words + ?3",
            params![app, category, words],
        )?;
        self.conn.execute(
            "INSERT INTO latency(total_ms) VALUES (?1)",
            params![latency_ms],
        )?;
        self.conn.execute(
            "DELETE FROM latency WHERE id <= (SELECT max(id) FROM latency) - 200",
            [],
        )?;
        Ok(())
    }

    pub fn stats(&self) -> Result<Stats> {
        let mut st = Stats::default();
        let today = Local::now().date_naive();
        let mut stmt = self
            .conn
            .prepare("SELECT day, words, dictations, audio_ms FROM daily ORDER BY day")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })?;
        let mut audio_ms_total = 0i64;
        for row in rows {
            let (day, words, dictations, audio_ms) = row?;
            let Ok(day) = day.parse::<NaiveDate>() else {
                continue;
            };
            st.total_words += words as u64;
            st.total_dictations += dictations as u64;
            audio_ms_total += audio_ms;
            if day == today {
                st.words_today = words as u64;
            }
            if (today - day).num_days() < 7 {
                st.words_week += words as u64;
            }
            st.days.push(DayCount {
                day,
                words: words as u64,
                dictations: dictations as u64,
            });
        }
        if audio_ms_total > 0 {
            st.wpm = st.total_words as f64 / (audio_ms_total as f64 / 60_000.0);
        }
        // Typing at 40 wpm versus speaking.
        st.minutes_saved =
            (st.total_words as f64 / 40.0 - audio_ms_total as f64 / 60_000.0).max(0.0);
        let (cur, longest) = streaks(&st.days.iter().map(|d| d.day).collect::<Vec<_>>(), today);
        st.current_streak = cur;
        st.longest_streak = longest;

        let mut stmt = self.conn.prepare(
            "SELECT app, sum(words) FROM app_usage GROUP BY app ORDER BY 2 DESC LIMIT 8",
        )?;
        st.apps = stmt
            .query_map([], |r| {
                Ok(AppCount {
                    name: r.get(0)?,
                    words: r.get::<_, i64>(1)? as u64,
                })
            })?
            .collect::<Result<_, _>>()?;
        let mut stmt = self.conn.prepare(
            "SELECT category, sum(words) FROM app_usage GROUP BY category ORDER BY 2 DESC",
        )?;
        st.categories = stmt
            .query_map([], |r| {
                Ok(AppCount {
                    name: r.get(0)?,
                    words: r.get::<_, i64>(1)? as u64,
                })
            })?
            .collect::<Result<_, _>>()?;
        let mut lat: Vec<u32> = self
            .conn
            .prepare("SELECT total_ms FROM latency")?
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        lat.sort_unstable();
        st.median_latency_ms = lat.get(lat.len() / 2).copied().unwrap_or(0);
        Ok(st)
    }

    // ---- history ----

    pub fn add_history(&self, e: &HistoryEntry) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO history(created_at, mode, app_bundle, app_name, category, style, language, raw_text, final_text, audio_ms, stt_ms, llm_ms, words, inserted)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                e.created_at.to_rfc3339(), e.mode, e.app_bundle, e.app_name, e.category, e.style, e.language,
                e.raw_text, e.final_text, e.audio_ms, e.stt_ms, e.llm_ms, e.words, e.inserted
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn history(
        &self,
        search: Option<&str>,
        limit: u32,
        offset: u32,
    ) -> Result<Vec<HistoryEntry>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {HISTORY_COLUMNS}
             FROM history
             WHERE {HISTORY_SEARCH}
             ORDER BY created_at DESC, id DESC LIMIT ?2 OFFSET ?3"
        ))?;
        let rows = stmt.query_map(params![search_pattern(search), limit, offset], history_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// How many entries [`Store::history`] finds for `search` in all
    /// (every entry without a search), for paging through the results.
    pub fn history_matches(&self, search: Option<&str>) -> Result<u64> {
        Ok(self.conn.query_row(
            &format!("SELECT count(*) FROM history WHERE {HISTORY_SEARCH}"),
            params![search_pattern(search)],
            |r| r.get::<_, i64>(0),
        )? as u64)
    }

    pub fn history_count(&self) -> Result<u64> {
        Ok(self
            .conn
            .query_row("SELECT count(*) FROM history", [], |r| r.get::<_, i64>(0))?
            as u64)
    }

    pub fn last_history(&self) -> Result<Option<HistoryEntry>> {
        Ok(self.history(None, 1, 0)?.into_iter().next())
    }

    /// The newest dictation (not a command-mode answer): the entry whose raw
    /// transcript "Insert raw text" uses.
    pub fn last_dictation(&self) -> Result<Option<HistoryEntry>> {
        self.one_entry(&format!(
            "SELECT {HISTORY_COLUMNS} FROM history WHERE mode = 'dictate' ORDER BY created_at DESC, id DESC LIMIT 1"
        ), [])
    }

    pub fn history_entry(&self, id: i64) -> Result<Option<HistoryEntry>> {
        self.one_entry(
            &format!("SELECT {HISTORY_COLUMNS} FROM history WHERE id = ?1"),
            [id],
        )
    }

    fn one_entry(&self, sql: &str, p: impl rusqlite::Params) -> Result<Option<HistoryEntry>> {
        let mut stmt = self.conn.prepare(sql)?;
        let mut rows = stmt.query_map(p, history_row)?;
        Ok(rows.next().transpose()?)
    }

    pub fn delete_history(&self, id: i64) -> Result<bool> {
        Ok(self
            .conn
            .execute("DELETE FROM history WHERE id = ?1", [id])?
            > 0)
    }

    pub fn clear_history(&self) -> Result<u64> {
        let n = self.conn.execute("DELETE FROM history", [])?;
        self.conn.execute_batch("VACUUM")?;
        Ok(n as u64)
    }

    /// Deletes entries older than `days` (0 keeps nothing beyond today).
    pub fn purge_older_than(&self, days: u32) -> Result<u64> {
        let cutoff = Utc::now() - chrono::Duration::days(days as i64);
        Ok(self.conn.execute(
            "DELETE FROM history WHERE created_at < ?1",
            [cutoff.to_rfc3339()],
        )? as u64)
    }

    // ---- dictionary ----

    pub fn dictionary(&self) -> Result<Vec<DictionaryEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, term, heard_as, created_at FROM dictionary ORDER BY term COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], |r| {
            let created: String = r.get(3)?;
            Ok(DictionaryEntry {
                id: r.get(0)?,
                term: r.get(1)?,
                heard_as: r.get(2)?,
                created_at: DateTime::parse_from_rfc3339(&created)
                    .map(|d| d.to_utc())
                    .unwrap_or_default(),
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn add_dictionary(&self, term: &str, heard_as: Option<&str>) -> Result<i64> {
        let term = term.trim();
        anyhow::ensure!(
            !term.is_empty() && term.chars().count() <= 100,
            "term must be 1–100 characters"
        );
        let heard_as = heard_as.map(str::trim).filter(|h| !h.is_empty());
        if let Some(h) = heard_as {
            anyhow::ensure!(
                h.chars().count() <= 100,
                "spelling must be at most 100 characters"
            );
        }
        self.conn.execute(
            "INSERT OR IGNORE INTO dictionary(term, heard_as, created_at) VALUES (?1, ?2, ?3)",
            params![term, heard_as, Utc::now().to_rfc3339()],
        )?;
        let id = self.conn.query_row(
            "SELECT id FROM dictionary WHERE term = ?1 AND heard_as IS ?2",
            params![term, heard_as],
            |r| r.get(0),
        )?;
        Ok(id)
    }

    pub fn delete_dictionary(&self, id: i64) -> Result<bool> {
        Ok(self
            .conn
            .execute("DELETE FROM dictionary WHERE id = ?1", [id])?
            > 0)
    }

    // ---- dictionary suggestions (learning dictionary) ----

    /// Records a proposal. `None` when it is already in the dictionary, was
    /// proposed before (pending or dismissed), or is not a valid entry.
    pub fn add_suggestion(&self, term: &str, heard_as: &str) -> Result<Option<i64>> {
        let (term, heard_as) = (term.trim(), heard_as.trim());
        if term.is_empty()
            || heard_as.is_empty()
            || term.chars().count() > 100
            || heard_as.chars().count() > 100
            || term == heard_as
        {
            return Ok(None);
        }
        // A word the dictionary already replaces is not proposed again.
        let known: i64 = self.conn.query_row(
            "SELECT count(*) FROM dictionary WHERE heard_as = ?1 COLLATE NOCASE",
            [heard_as],
            |r| r.get(0),
        )?;
        if known > 0 {
            return Ok(None);
        }
        let n = self.conn.execute(
            "INSERT OR IGNORE INTO dictionary_suggestions(term, heard_as, created_at) VALUES (?1, ?2, ?3)",
            params![term, heard_as, Utc::now().to_rfc3339()],
        )?;
        if n == 0 {
            return Ok(None);
        }
        let id = self.conn.last_insert_rowid();
        self.conn.execute(
            "DELETE FROM dictionary_suggestions WHERE dismissed = 0 AND id NOT IN
             (SELECT id FROM dictionary_suggestions WHERE dismissed = 0 ORDER BY id DESC LIMIT ?1)",
            [MAX_SUGGESTIONS],
        )?;
        Ok(Some(id))
    }

    /// Pending proposals, newest first.
    pub fn suggestions(&self) -> Result<Vec<DictionarySuggestion>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, term, heard_as, created_at FROM dictionary_suggestions WHERE dismissed = 0 ORDER BY id DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let created: String = r.get(3)?;
            Ok(DictionarySuggestion {
                id: r.get(0)?,
                term: r.get(1)?,
                heard_as: r.get(2)?,
                created_at: DateTime::parse_from_rfc3339(&created)
                    .map(|d| d.to_utc())
                    .unwrap_or_default(),
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Adds a pending proposal to the dictionary; returns the new entry's id,
    /// `None` if there is no such pending proposal.
    pub fn accept_suggestion(&self, id: i64) -> Result<Option<i64>> {
        let row: Option<(String, String)> = self
            .conn
            .query_row(
                "SELECT term, heard_as FROM dictionary_suggestions WHERE id = ?1 AND dismissed = 0",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();
        let Some((term, heard_as)) = row else {
            return Ok(None);
        };
        let entry = self.add_dictionary(&term, Some(&heard_as))?;
        self.conn
            .execute("DELETE FROM dictionary_suggestions WHERE id = ?1", [id])?;
        Ok(Some(entry))
    }

    /// Dismisses a pending proposal; it is not proposed again.
    pub fn dismiss_suggestion(&self, id: i64) -> Result<bool> {
        Ok(self.conn.execute(
            "UPDATE dictionary_suggestions SET dismissed = 1 WHERE id = ?1 AND dismissed = 0",
            [id],
        )? > 0)
    }

    // ---- snippets ----

    pub fn snippets(&self) -> Result<Vec<SnippetEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, trigger, expansion, created_at, uses FROM snippets ORDER BY trigger COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], |r| {
            let created: String = r.get(3)?;
            Ok(SnippetEntry {
                id: r.get(0)?,
                trigger: r.get(1)?,
                expansion: r.get(2)?,
                created_at: DateTime::parse_from_rfc3339(&created)
                    .map(|d| d.to_utc())
                    .unwrap_or_default(),
                uses: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn upsert_snippet(&self, trigger: &str, expansion: &str) -> Result<i64> {
        let trigger = trigger.trim();
        anyhow::ensure!(
            (2..=80).contains(&trigger.chars().count()),
            "the cue must be 2–80 characters"
        );
        anyhow::ensure!(
            !expansion.trim().is_empty() && expansion.chars().count() <= 10_000,
            "the text must be 1–10,000 characters"
        );
        self.conn.execute(
            "INSERT INTO snippets(trigger, expansion, created_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(trigger) DO UPDATE SET expansion = ?2",
            params![trigger, expansion, Utc::now().to_rfc3339()],
        )?;
        Ok(self.conn.query_row(
            "SELECT id FROM snippets WHERE trigger = ?1",
            [trigger],
            |r| r.get(0),
        )?)
    }

    pub fn delete_snippet(&self, id: i64) -> Result<bool> {
        Ok(self
            .conn
            .execute("DELETE FROM snippets WHERE id = ?1", [id])?
            > 0)
    }

    pub fn count_snippet_use(&self, trigger: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE snippets SET uses = uses + 1 WHERE trigger = ?1",
            [trigger],
        )?;
        Ok(())
    }

    pub fn find_snippet(&self, trigger: &str) -> Result<Option<SnippetEntry>> {
        let t = trigger.trim().to_lowercase();
        Ok(self
            .snippets()?
            .into_iter()
            .find(|s| s.trigger.to_lowercase() == t))
    }
}

const HISTORY_COLUMNS: &str = "id, created_at, mode, app_bundle, app_name, category, style, language, raw_text, final_text, audio_ms, stt_ms, llm_ms, words, inserted";

/// The history search: `?1` is the pattern from [`search_pattern`] or NULL.
const HISTORY_SEARCH: &str = "?1 IS NULL OR final_text LIKE ?1 ESCAPE '\\' OR raw_text LIKE ?1 ESCAPE '\\' OR app_name LIKE ?1 ESCAPE '\\'";

/// A LIKE pattern for a history search, its wildcards escaped; None for no
/// or an empty search.
fn search_pattern(search: Option<&str>) -> Option<String> {
    search.filter(|s| !s.trim().is_empty()).map(|s| {
        format!(
            "%{}%",
            s.replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        )
    })
}

fn history_row(r: &rusqlite::Row) -> rusqlite::Result<HistoryEntry> {
    let created: String = r.get(1)?;
    Ok(HistoryEntry {
        id: r.get(0)?,
        created_at: DateTime::parse_from_rfc3339(&created)
            .map(|d| d.to_utc())
            .unwrap_or_default(),
        mode: r.get(2)?,
        app_bundle: r.get(3)?,
        app_name: r.get(4)?,
        category: r.get(5)?,
        style: r.get(6)?,
        language: r.get(7)?,
        raw_text: r.get(8)?,
        final_text: r.get(9)?,
        audio_ms: r.get(10)?,
        stt_ms: r.get(11)?,
        llm_ms: r.get(12)?,
        words: r.get(13)?,
        inserted: r.get(14)?,
    })
}

/// Current streak (ending today or yesterday) and the longest streak.
pub fn streaks(days: &[NaiveDate], today: NaiveDate) -> (u32, u32) {
    let mut sorted = days.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut longest = 0;
    let mut run = 0;
    let mut prev: Option<NaiveDate> = None;
    for d in &sorted {
        run = match prev {
            Some(p) if (*d - p).num_days() == 1 => run + 1,
            _ => 1,
        };
        longest = longest.max(run);
        prev = Some(*d);
    }
    let current = match sorted.last() {
        Some(last) if (today - *last).num_days() <= 1 => run,
        _ => 0,
    };
    (current, longest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrong_key_is_reported_clearly() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        Store::open(&path, &[1; 32])
            .unwrap()
            .add_dictionary("Sayglyph", None)
            .unwrap();
        let err = Store::open(&path, &[2; 32]).err().unwrap();
        assert!(format!("{err}").contains("key in the keychain"), "{err:#}");
        // The right key still opens it, and the data is there.
        assert_eq!(
            Store::open(&path, &[1; 32])
                .unwrap()
                .dictionary()
                .unwrap()
                .len(),
            1
        );
    }

    fn entry(text: &str) -> HistoryEntry {
        HistoryEntry {
            created_at: Utc::now(),
            mode: "dictate".into(),
            category: "other".into(),
            style: "casual".into(),
            raw_text: text.into(),
            final_text: text.into(),
            words: crate::text::word_count(text),
            ..Default::default()
        }
    }

    #[test]
    fn history_search_and_purge() {
        let s = Store::open_in_memory().unwrap();
        s.add_history(&entry("Treffen am Mittwoch")).unwrap();
        s.add_history(&entry("100% sicher_")).unwrap();
        assert_eq!(s.history(Some("mittwoch"), 10, 0).unwrap().len(), 1);
        assert_eq!(
            s.history(Some("%"), 10, 0).unwrap().len(),
            1,
            "LIKE wildcards are escaped"
        );
        assert_eq!(s.history(None, 10, 0).unwrap().len(), 2);
        assert_eq!(s.history_matches(Some("mittwoch")).unwrap(), 1);
        assert_eq!(s.history_matches(Some("%")).unwrap(), 1);
        assert_eq!(s.history_matches(Some("  ")).unwrap(), 2);
        assert_eq!(s.history_matches(None).unwrap(), 2);
        assert_eq!(s.purge_older_than(1).unwrap(), 0);
        assert_eq!(s.clear_history().unwrap(), 2);
    }

    #[test]
    fn last_dictation_skips_command_answers() {
        let s = Store::open_in_memory().unwrap();
        assert!(s.last_dictation().unwrap().is_none());
        let mut d = entry("Treffen am Mittwoch.");
        d.raw_text = "ähm treffen am mittwoch".into();
        let id = s.add_history(&d).unwrap();
        let mut c = entry("Rewritten text");
        c.mode = "command".into();
        s.add_history(&c).unwrap();
        let last = s.last_dictation().unwrap().unwrap();
        assert_eq!(last.id, id);
        assert_eq!(last.raw_text, "ähm treffen am mittwoch");
        assert_eq!(
            s.history_entry(id).unwrap().unwrap().final_text,
            "Treffen am Mittwoch."
        );
        assert!(s.history_entry(id + 100).unwrap().is_none());
    }

    #[test]
    fn dictionary_and_snippets() {
        let s = Store::open_in_memory().unwrap();
        let a = s.add_dictionary("Sayglyph", Some("Seigliff")).unwrap();
        assert_eq!(
            s.add_dictionary("Sayglyph", Some("Seigliff")).unwrap(),
            a,
            "no duplicates"
        );
        s.add_dictionary("Kubernetes", None).unwrap();
        assert_eq!(s.dictionary().unwrap().len(), 2);
        assert!(s.add_dictionary("  ", None).is_err());
        s.upsert_snippet("meine Adresse", "Hauptstr. 1").unwrap();
        s.upsert_snippet("Meine Adresse", "Hauptstr. 2").unwrap();
        let sn = s.snippets().unwrap();
        assert_eq!(sn.len(), 1);
        assert_eq!(sn[0].expansion, "Hauptstr. 2");
        assert!(s.find_snippet("MEINE ADRESSE").unwrap().is_some());
    }

    #[test]
    fn suggestions_accept_dismiss_and_no_repeats() {
        let s = Store::open_in_memory().unwrap();
        let a = s.add_suggestion("Sayglyph", "Seigliff").unwrap().unwrap();
        assert_eq!(s.add_suggestion("Sayglyph", "Seigliff").unwrap(), None);
        let b = s
            .add_suggestion("Kubernetes", "cooper nettis")
            .unwrap()
            .unwrap();
        assert_eq!(s.suggestions().unwrap().len(), 2);
        assert_eq!(s.suggestions().unwrap()[0].id, b, "newest first");
        // Accepting adds the entry and removes the proposal.
        let id = s.accept_suggestion(a).unwrap().unwrap();
        let d = s.dictionary().unwrap();
        assert!(d.iter().any(|e| e.id == id
            && e.term == "Sayglyph"
            && e.heard_as.as_deref() == Some("Seigliff")));
        assert_eq!(s.accept_suggestion(a).unwrap(), None);
        // Already in the dictionary: not proposed again.
        assert_eq!(s.add_suggestion("Sayglyph", "seigliff").unwrap(), None);
        // Dismissed: gone from the list and never proposed again.
        assert!(s.dismiss_suggestion(b).unwrap());
        assert!(!s.dismiss_suggestion(b).unwrap());
        assert!(s.suggestions().unwrap().is_empty());
        assert_eq!(
            s.add_suggestion("Kubernetes", "cooper nettis").unwrap(),
            None
        );
        assert_eq!(s.accept_suggestion(b).unwrap(), None);
        // Invalid input is ignored.
        assert_eq!(s.add_suggestion(" ", "x").unwrap(), None);
        assert_eq!(s.add_suggestion("Same", "Same").unwrap(), None);
    }

    #[test]
    fn version_1_database_gains_the_suggestions_table() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE dictionary (id INTEGER PRIMARY KEY, term TEXT NOT NULL, heard_as TEXT,
                created_at TEXT NOT NULL, UNIQUE(term, heard_as));
             INSERT INTO dictionary(term, heard_as, created_at) VALUES ('Sayglyph', 'Seigliff', '2026-01-01T00:00:00Z');
             PRAGMA user_version = 1;",
        )
        .unwrap();
        let s = Store { conn };
        s.migrate(None, MIGRATIONS).unwrap();
        let v: i32 = s
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, SCHEMA_VERSION);
        assert_eq!(s.dictionary().unwrap().len(), 1);
        assert_eq!(s.add_suggestion("Sayglyph", "seigliff").unwrap(), None);
        assert!(s.add_suggestion("Priya", "Pria").unwrap().is_some());
        // Running it again changes nothing.
        s.migrate(None, MIGRATIONS).unwrap();
        assert_eq!(s.suggestions().unwrap().len(), 1);
    }

    #[test]
    fn suggestions_are_capped() {
        let s = Store::open_in_memory().unwrap();
        for i in 0..(MAX_SUGGESTIONS + 5) {
            s.add_suggestion(&format!("Term{i}"), &format!("heard {i}"))
                .unwrap()
                .unwrap();
        }
        let list = s.suggestions().unwrap();
        assert_eq!(list.len() as i64, MAX_SUGGESTIONS);
        assert_eq!(list[0].term, format!("Term{}", MAX_SUGGESTIONS + 4));
    }

    #[test]
    fn stats_count_words_and_streaks() {
        let s = Store::open_in_memory().unwrap();
        s.record_usage(30, 12_000, "Mail", "email", 900).unwrap();
        s.record_usage(10, 4_000, "Slack", "work", 700).unwrap();
        let st = s.stats().unwrap();
        assert_eq!(st.total_words, 40);
        assert_eq!(st.words_today, 40);
        assert_eq!(st.current_streak, 1);
        assert!((st.wpm - 150.0).abs() < 0.1);
        assert_eq!(st.apps[0].name, "Mail");
    }

    #[test]
    fn streak_logic() {
        let d = |s: &str| s.parse::<NaiveDate>().unwrap();
        let days = [
            d("2026-11-01"),
            d("2026-11-02"),
            d("2026-11-03"),
            d("2026-11-10"),
            d("2026-11-11"),
        ];
        assert_eq!(streaks(&days, d("2026-11-12")), (2, 3));
        assert_eq!(streaks(&days, d("2026-11-20")), (0, 3));
    }

    #[test]
    fn encrypted_file_needs_the_key() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        let key = [7u8; 32];
        Store::open(&path, &key)
            .unwrap()
            .add_history(&entry("geheim"))
            .unwrap();
        assert!(Store::open(&path, &[8u8; 32]).is_err());
        let bytes = std::fs::read(&path).unwrap();
        assert!(
            !bytes.windows(6).any(|w| w == b"geheim"),
            "plaintext on disk"
        );
        assert_eq!(
            Store::open(&path, &key).unwrap().history_count().unwrap(),
            1
        );
    }

    fn file_with_data(dir: &Path) -> std::path::PathBuf {
        let path = dir.join("t.db");
        let s = Store::open(&path, &[3; 32]).unwrap();
        s.add_history(&entry("Treffen am Mittwoch")).unwrap();
        s.add_dictionary("Sayglyph", Some("Seigliff")).unwrap();
        path
    }

    #[test]
    fn a_new_step_backs_up_first_and_keeps_the_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = file_with_data(dir.path());
        let s = Store::open(&path, &[3; 32]).unwrap();
        assert_eq!(s.schema_version().unwrap(), SCHEMA_VERSION);
        s.migrate(
            Some(&path),
            &[
                SCHEMA_V1,
                SCHEMA_V2,
                "CREATE TABLE later (id INTEGER PRIMARY KEY);",
            ],
        )
        .unwrap();
        assert_eq!(s.schema_version().unwrap(), 3);
        assert_eq!(s.history_count().unwrap(), 1);
        let backup = dir.path().join("t.db.bak-v2");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = backup.metadata().unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        // The copy is a complete, still encrypted version-2 database.
        let old = Store {
            conn: Connection::open(&backup).unwrap(),
        };
        old.conn
            .execute_batch(&format!("PRAGMA key = \"x'{}'\";", hex::encode([3u8; 32])))
            .unwrap();
        assert_eq!(old.schema_version().unwrap(), 2);
        assert_eq!(old.history_count().unwrap(), 1);
        assert!(
            Connection::open(&backup)
                .unwrap()
                .query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))
                .is_err()
        );
    }

    #[test]
    fn a_failed_step_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = file_with_data(dir.path());
        let s = Store::open(&path, &[3; 32]).unwrap();
        let err = s
            .migrate(
                Some(&path),
                &[
                    SCHEMA_V1,
                    SCHEMA_V2,
                    "CREATE TABLE half (id INTEGER); CREATE TABLE history (x);",
                ],
            )
            .unwrap_err();
        assert!(format!("{err:#}").contains("step 3"), "{err:#}");
        assert_eq!(s.schema_version().unwrap(), 2);
        assert_eq!(s.history_count().unwrap(), 1);
        assert_eq!(s.dictionary().unwrap().len(), 1);
        let half: i64 = s
            .conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name = 'half'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(half, 0, "the failed step was rolled back");
        assert!(dir.path().join("t.db.bak-v2").exists());
    }

    #[test]
    fn a_newer_schema_is_refused_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = file_with_data(dir.path());
        {
            let s = Store::open(&path, &[3; 32]).unwrap();
            s.conn
                .pragma_update(None, "user_version", SCHEMA_VERSION + 1)
                .unwrap();
        }
        let err = Store::open(&path, &[3; 32]).err().unwrap();
        assert!(format!("{err:#}").contains("newer Sayglyph"), "{err:#}");
        // Still the newer version, with its data: a downgrade did not touch it.
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", hex::encode([3u8; 32])))
            .unwrap();
        let v: i32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, SCHEMA_VERSION + 1);
        assert!(!dir.path().join("t.db.bak-v3").exists());
    }
}
