//! SQLite-backed repository implementations with WAL mode and migrations.

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

mod agent_config_repo;
mod channel_repo;
mod cost_record_repo;
mod migrations;
mod model_repo;
mod provider_repo;
mod session_meta_repo;
mod switch_log_repo;

pub use agent_config_repo::SqliteAgentConfigRepo;
pub use channel_repo::SqliteChannelRepo;
pub use cost_record_repo::SqliteCostRecordRepo;
pub use model_repo::SqliteModelRepo;
pub use provider_repo::SqliteProviderRepo;
pub use session_meta_repo::SqliteSessionMetaRepo;
pub use switch_log_repo::SqliteSwitchLogRepo;

use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use std::path::Path;
use token_fleet_switch_core::{CoreError, Result};

/// Opens a `SQLite` pool with WAL mode + busy timeout + foreign keys.
///
/// # Errors
/// Returns `CoreError::Storage` on failure.
pub fn open_pool(path: impl AsRef<Path>) -> Result<Pool<SqliteConnectionManager>> {
    let manager = SqliteConnectionManager::file(path).with_init(|c| {
        c.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA busy_timeout = 5000;
             PRAGMA foreign_keys = ON;",
        )
    });
    Pool::builder()
        .max_size(4)
        .build(manager)
        .map_err(|e| CoreError::Storage(format!("pool: {e}")))
}

/// Runs all pending migrations.
///
/// # Errors
/// Returns `CoreError::Storage` on failure.
pub fn run_migrations(pool: &Pool<SqliteConnectionManager>) -> Result<()> {
    let conn = pool.get().map_err(|e| CoreError::Storage(e.to_string()))?;
    migrations::run(&conn).map_err(|e| CoreError::Storage(e.to_string()))
}

/// Runs seed data (idempotent). Inserts default providers and models if tables are empty.
///
/// # Errors
/// Returns `CoreError::Storage` on failure.
pub fn run_seed(pool: &Pool<SqliteConnectionManager>) -> Result<()> {
    let conn = pool.get().map_err(|e| CoreError::Storage(e.to_string()))?;
    if let Err(e) = conn.execute_batch(include_str!("seed.sql")) {
        eprintln!("[seed] FAILED: {e}");
        return Err(CoreError::Storage(e.to_string()));
    }
    eprintln!("[seed] executed successfully");
    Ok(())
}

/// Gets a connection from the pool.
///
/// # Errors
/// Returns `CoreError::Storage` on failure.
pub fn conn(
    pool: &Pool<SqliteConnectionManager>,
) -> Result<r2d2::PooledConnection<SqliteConnectionManager>> {
    pool.get().map_err(|e| CoreError::Storage(e.to_string()))
}

/// Parses an RFC3339 timestamp string to `DateTime<Utc>`, falling back to `now` on parse failure.
#[must_use]
pub fn parse_ts(s: &str) -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::parse_from_rfc3339(s)
        .map_or_else(|_| chrono::Utc::now(), |d| d.with_timezone(&chrono::Utc))
}

/// Parses a UUID string, returning `nil` on parse failure.
#[must_use]
pub fn parse_uuid(s: &str) -> uuid::Uuid {
    uuid::Uuid::parse_str(s).unwrap_or_default()
}

/// Parses an optional RFC3339 timestamp.
#[must_use]
pub fn parse_optional_ts(s: &Option<String>) -> Option<chrono::DateTime<chrono::Utc>> {
    s.as_ref().map(|s| parse_ts(s))
}
