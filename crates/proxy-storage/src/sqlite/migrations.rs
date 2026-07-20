//! Database migrations for `TokenFleet` unified database.
//! V1 creates all tables in a single migration.

use rusqlite::Connection;
use tracing::info;

const MIGRATION_V1: &str = include_str!("../../migrations/001_init.sql");

/// Run all migrations based on the current `user_version` pragma.
///
/// The unified schema DDL (`001_init.sql`) is always executed because it uses
/// `CREATE TABLE IF NOT EXISTS` / `INSERT OR IGNORE` and is fully idempotent.
/// This is necessary because the desktop storage crate also uses `user_version`
/// and may have already set it to `1` before proxy-storage runs.
///
/// # Errors
///
/// Returns a `rusqlite::Error` if any migration statement fails.
pub fn run_migrations(conn: &Connection) -> Result<(), rusqlite::Error> {
    let version: i64 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap_or(0);

    info!(version, "checking pending database migrations");

    // Always execute the DDL — all statements are idempotent (`CREATE TABLE IF NOT EXISTS`).
    // This is required because the desktop storage crate may have already bumped `user_version`
    // to `1` (it uses the same pragma for its own migrations).
    conn.execute_batch(MIGRATION_V1)?;

    // Fix legacy data: some older databases store `created_at` as INTEGER (Unix timestamp)
    // instead of TEXT (RFC 3339).  `CREATE TABLE IF NOT EXISTS` does not modify existing
    // tables, so we must convert the data in-place.
    conn.execute_batch(
        "UPDATE providers SET created_at = datetime(created_at, 'unixepoch')
         WHERE typeof(created_at) = 'integer';
         UPDATE models SET created_at = datetime(created_at, 'unixepoch')
         WHERE typeof(created_at) = 'integer';
         UPDATE channels SET created_at = datetime(created_at, 'unixepoch')
         WHERE typeof(created_at) = 'integer';",
    )?;

    // Reconcile model_mappings.billing with parent channels.billing_type.
    // Historically these could diverge (seed data bug, missing sync on
    // update). The router reads mapping billing, so inconsistency breaks
    // FlatFee priority. Fix: align all mappings to match their channel.
    conn.execute_batch(
        "UPDATE model_mappings SET billing = 'flatfee'
         WHERE channel_id IN (SELECT id FROM channels WHERE billing_type = 'FlatFee')
           AND billing != 'flatfee';
         UPDATE model_mappings SET billing = 'metered'
         WHERE channel_id IN (SELECT id FROM channels WHERE billing_type = 'Metered')
           AND billing != 'metered';",
    )?;

    conn.pragma_update(None, "user_version", 1)?;
    info!("All database migrations up to date");
    Ok(())
}
