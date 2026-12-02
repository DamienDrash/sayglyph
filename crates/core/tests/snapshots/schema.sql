CREATE INDEX history_created ON history(created_at);
CREATE TABLE app_usage (
        app TEXT NOT NULL,
        category TEXT NOT NULL,
        words INTEGER NOT NULL,
        PRIMARY KEY (app, category)
    );
CREATE TABLE daily (
        day TEXT PRIMARY KEY,
        words INTEGER NOT NULL,
        dictations INTEGER NOT NULL,
        audio_ms INTEGER NOT NULL
    );
CREATE TABLE dictionary (
        id INTEGER PRIMARY KEY,
        term TEXT NOT NULL,
        heard_as TEXT,
        created_at TEXT NOT NULL,
        UNIQUE(term, heard_as)
    );
CREATE TABLE dictionary_suggestions (
        id INTEGER PRIMARY KEY,
        term TEXT NOT NULL,
        heard_as TEXT NOT NULL,
        created_at TEXT NOT NULL,
        dismissed INTEGER NOT NULL DEFAULT 0,
        UNIQUE(term, heard_as)
    );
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
CREATE TABLE latency (
        id INTEGER PRIMARY KEY,
        total_ms INTEGER NOT NULL
    );
CREATE TABLE snippets (
        id INTEGER PRIMARY KEY,
        trigger TEXT NOT NULL UNIQUE COLLATE NOCASE,
        expansion TEXT NOT NULL,
        created_at TEXT NOT NULL,
        uses INTEGER NOT NULL DEFAULT 0
    );
