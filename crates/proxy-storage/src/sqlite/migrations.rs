//! Database migrations for `TokenFleet` unified database.
//! V1 creates all tables in a single migration.

use rusqlite::Connection;
use tracing::info;

const MIGRATION_V1: &str = include_str!("../../migrations/001_init.sql");

/// Run all migrations based on the current `user_version` pragma.
///
/// # Errors
///
/// Returns a `rusqlite::Error` if any migration statement fails.
pub fn run_migrations(conn: &Connection) -> Result<(), rusqlite::Error> {
    let version: i64 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap_or(0);

    info!(version, "checking pending database migrations");

    if version < 1 {
        conn.execute_batch(MIGRATION_V1)?;
    }

    conn.pragma_update(None, "user_version", 1)?;
    info!("All database migrations up to date");
    Ok(())
}
