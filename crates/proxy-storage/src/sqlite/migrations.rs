//! Database migrations for `TokenFleet` unified database.
//!
//! Provides incremental schema migrations that build on the base schema
//! defined in `migrations/001_init.sql` and `migrations/002_model_aliases.sql`.
//! New tables from the unified design are added via V3+ migrations.

use rusqlite::Connection;
use tracing::info;

const MIGRATION_V1: &str = include_str!("../../migrations/001_init.sql");
const MIGRATION_V2: &str = include_str!("../../migrations/002_model_aliases.sql");

/// V3 migration: Unified schema tables.
///
/// Adds tables from the merged project design:
/// - `channel_models`: Many-to-many junction between channels and models.
/// - `agent_configs`: AI agent configuration storage.
/// - `settings`: Global application settings key-value store.
const MIGRATION_V3: &str = r"
-- ── Channel-Model Junction ────────────────────────────────────────────────
-- Many-to-many relationship between channels and models with enable flag.

CREATE TABLE IF NOT EXISTS channel_models (
    channel_id TEXT NOT NULL REFERENCES channels(id),
    model_id TEXT NOT NULL REFERENCES models(id),
    is_enabled BOOLEAN DEFAULT 1,
    PRIMARY KEY (channel_id, model_id)
);

-- ── Agent Configurations ──────────────────────────────────────────────────
-- Stores AI agent configuration data keyed by agent name and config type.

CREATE TABLE IF NOT EXISTS agent_configs (
    id TEXT PRIMARY KEY,
    agent_name TEXT NOT NULL,
    config_type TEXT NOT NULL,
    config_data TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_agent_configs_name ON agent_configs(agent_name);

-- ── System Settings ───────────────────────────────────────────────────────
-- Global application key-value settings store.

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
";

/// Run the V3 migration adding unified schema tables.
///
/// # Errors
///
/// Returns a `rusqlite::Error` if any DDL statement fails.
pub fn run_migration_v3(conn: &Connection) -> Result<(), rusqlite::Error> {
    info!("Running V3 database migration: unified schema tables");
    conn.execute_batch(MIGRATION_V3)?;
    info!("V3 database migration completed");
    Ok(())
}

/// Run all incremental migrations based on the current `user_version` pragma.
///
/// This is the main entry point called during storage initialization.
/// It inspects `PRAGMA user_version` and applies any pending migrations
/// in order (V1 base schema, V2 model aliases, V3 unified tables).
///
/// # Errors
///
/// Returns a `rusqlite::Error` if any migration step fails.
pub fn run_migrations(conn: &Connection) -> Result<(), rusqlite::Error> {
    let version: i64 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap_or(0);

    info!(version, "checking pending database migrations");

    if version < 1 {
        conn.execute_batch(MIGRATION_V1)?;
    }

    if version < 2 {
        conn.execute_batch(MIGRATION_V2)?;
    }

    if version < 3 {
        run_migration_v3(conn)?;
    }

    conn.pragma_update(None, "user_version", 3)?;

    info!("All database migrations up to date");
    Ok(())
}
