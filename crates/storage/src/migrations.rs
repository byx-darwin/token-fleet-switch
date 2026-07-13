//! Schema migration — runs numbered SQL scripts on startup.
//!
//! `usize` → `i32` casts are safe because migration count is bounded.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "migration count is bounded; usize-to-i32 casts are safe"
)]

use rusqlite::Connection;

/// Applies pending migrations in a transaction.
///
/// # Errors
/// Returns `rusqlite::Error` on SQL failure.
pub fn run(conn: &Connection) -> Result<(), rusqlite::Error> {
    let tx = conn.unchecked_transaction()?;
    let version: i32 = tx
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap_or(0);
    apply_migrations(&tx, version)?;
    tx.pragma_update(None, "user_version", MIGRATIONS.len() as i32)?;
    tx.commit()?;
    Ok(())
}

const MIGRATIONS: &[&str] = &[
    // V1: Desktop-only tables (shared tables are in proxy-storage V1)
    "CREATE TABLE IF NOT EXISTS agent_configs (
        id TEXT PRIMARY KEY, agent_type TEXT NOT NULL, project_path TEXT NOT NULL DEFAULT '',
        hooks_installed INTEGER NOT NULL DEFAULT 0,
        model_mapping TEXT NOT NULL DEFAULT '[]', created_at TEXT NOT NULL,
        UNIQUE(agent_type, project_path)
    );
    CREATE TABLE IF NOT EXISTS sessions (
        id TEXT PRIMARY KEY, agent_type TEXT NOT NULL, external_id TEXT NOT NULL,
        title TEXT NOT NULL DEFAULT '', project_path TEXT NOT NULL DEFAULT '',
        file_path TEXT NOT NULL DEFAULT '', message_count INTEGER NOT NULL DEFAULT 0,
        last_active_at TEXT NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_sessions_agent ON sessions(agent_type, last_active_at);
    CREATE VIRTUAL TABLE IF NOT EXISTS sessions_fts USING fts5(title, content='sessions', \
     content_rowid='rowid');
    ",
    // V5: sessions 扩展列 + FTS5 重建
    "ALTER TABLE sessions ADD COLUMN summary TEXT NOT NULL DEFAULT '';
    ALTER TABLE sessions ADD COLUMN total_tokens INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE sessions ADD COLUMN tags TEXT NOT NULL DEFAULT '[]';
    ALTER TABLE sessions ADD COLUMN created_at TEXT NOT NULL DEFAULT (datetime('now'));
    DROP TABLE IF EXISTS sessions_fts;
    CREATE VIRTUAL TABLE IF NOT EXISTS sessions_fts USING fts5(title, summary, content='sessions', \
     content_rowid='rowid');
    INSERT INTO sessions_fts(sessions_fts) VALUES('rebuild');
    CREATE TRIGGER IF NOT EXISTS sessions_fts_ai AFTER INSERT ON sessions BEGIN
        INSERT INTO sessions_fts(rowid, title, summary) VALUES (new.rowid, new.title, new.summary);
    END;
    CREATE TRIGGER IF NOT EXISTS sessions_fts_ad AFTER DELETE ON sessions BEGIN
        INSERT INTO sessions_fts(sessions_fts, rowid, title, summary) VALUES('delete', old.rowid, \
     old.title, old.summary);
    END;
    CREATE TRIGGER IF NOT EXISTS sessions_fts_au AFTER UPDATE ON sessions BEGIN
        INSERT INTO sessions_fts(sessions_fts, rowid, title, summary) VALUES('delete', old.rowid, \
     old.title, old.summary);
        INSERT INTO sessions_fts(rowid, title, summary) VALUES (new.rowid, new.title, new.summary);
    END;
    ",
    // V6: Settings
    "CREATE TABLE IF NOT EXISTS settings (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL DEFAULT '',
        updated_at TEXT NOT NULL DEFAULT (datetime('now'))
    );",
];

fn apply_migrations(tx: &rusqlite::Transaction, current: i32) -> Result<(), rusqlite::Error> {
    for (i, sql) in MIGRATIONS.iter().enumerate() {
        let idx = i as i32 + 1;
        if idx > current {
            tx.execute_batch(sql)?;
        }
    }
    Ok(())
}
