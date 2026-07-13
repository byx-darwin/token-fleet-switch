//! End-to-end integration tests for the merged `token-fleet-switch` codebase.
//!
//! These tests validate the three pillars delivered by the project merge
//! (Tasks 1-9), exercising the real, wired-together components rather than
//! isolated units:
//!
//! 1. **Unified database storage** — the embedded proxy schema ([`SqliteStorage`]) migrates and
//!    seeds, and the desktop-local pool ([`token_fleet_switch_storage`]) migrates its own schema.
//! 2. **Embedded proxy server** — [`start_embedded_server`] boots the merged axum application
//!    (admin API + proxy middleware stack) inside the Tauri process on a loopback port.
//! 3. **Request routing** — the running server serves its health endpoint, enforces `x-admin-key`
//!    on `/admin/*`, and enforces `x-api-key` on the `/v1/*` forwarding routes before any upstream
//!    call is attempted.
//!
//! [`SqliteStorage`]: proxy_storage::sqlite::SqliteStorage
//! [`start_embedded_server`]: token_fleet_switch_desktop::embedded_server::start_embedded_server

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "integration test code uses unwrap/expect/panic for assertions"
)]

use std::{net::TcpListener, sync::Arc, time::Duration};

use proxy_storage::{SeedManager, Storage, sqlite::SqliteStorage};
use tempfile::TempDir;
use token_fleet_switch_desktop::embedded_server::start_embedded_server;

// ── Helpers ──────────────────────────────────────────────────────────────────

/// Reserves an ephemeral loopback port by binding, reading the assigned port,
/// then releasing the socket so the embedded server can rebind it.
///
/// There is a small race between release and rebind, but on loopback with a
/// freshly assigned ephemeral port it is reliable enough for tests and keeps
/// parallel test binaries from colliding on a fixed port.
fn reserve_free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    listener.local_addr().expect("read local addr").port()
}

/// Polls `url` until it answers or the attempt budget is exhausted.
///
/// The embedded server binds its `TcpListener` synchronously before returning,
/// so it is usually accepting immediately; this guards against the accept loop
/// task not yet being scheduled.
async fn wait_until_ready(client: &reqwest::Client, url: &str) {
    for _ in 0..100 {
        if client.get(url).send().await.is_ok() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("embedded server did not become ready at {url}");
}

/// Builds a migrated desktop-local pool inside `dir`, matching how the Tauri
/// app opens its per-user database.
fn local_pool(dir: &TempDir) -> Arc<r2d2::Pool<r2d2_sqlite::SqliteConnectionManager>> {
    let pool = token_fleet_switch_storage::open_pool(dir.path().join("local.db"))
        .expect("open local pool");
    token_fleet_switch_storage::run_migrations(&pool).expect("migrate local schema");
    Arc::new(pool)
}

// ── 1. Unified database initialization ───────────────────────────────────────

#[tokio::test]
async fn test_should_migrate_and_seed_proxy_database() {
    let storage = SqliteStorage::new_in_memory().expect("in-memory sqlite");
    storage.migrate().await.expect("proxy schema migration");
    storage.seed_init().await.expect("seed initialization");

    let providers = storage.list_providers().await.expect("list providers");
    let channels = storage.list_channels(None).await.expect("list channels");

    assert!(
        !providers.is_empty(),
        "seed must populate at least one provider"
    );
    assert!(
        !channels.is_empty(),
        "seed must populate at least one channel"
    );
}

#[test]
fn test_should_migrate_local_storage_schema() {
    let dir = TempDir::new().expect("tempdir");
    let pool = local_pool(&dir);
    let conn = pool.get().expect("get pooled connection");

    let table_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('sessions', \
             'settings', 'agent_configs')",
            [],
            |row| row.get(0),
        )
        .expect("query core tables");

    assert_eq!(
        table_count, 3,
        "local migration must create the sessions, settings, and agent_configs tables"
    );
}

// ── 2. Embedded server startup + 3. request routing ──────────────────────────

#[tokio::test]
async fn test_should_start_embedded_server_and_enforce_auth() {
    let dir = TempDir::new().expect("tempdir");
    let db_path = dir.path().join("agent-proxy.db");
    let pool = local_pool(&dir);

    let admin_key = "integration-admin-key".to_string();
    let port = reserve_free_port();

    let server = start_embedded_server(&db_path, port, admin_key.clone(), pool)
        .await
        .expect("start embedded proxy server");

    let base = format!("http://127.0.0.1:{port}");
    let client = reqwest::Client::new();
    wait_until_ready(&client, &format!("{base}/health")).await;

    // Proxy stack enforces x-api-key: unauthenticated /health is rejected.
    let health_unauth = client
        .get(format!("{base}/health"))
        .send()
        .await
        .expect("send unauthenticated proxy health request");
    assert_eq!(
        health_unauth.status().as_u16(),
        401,
        "proxy routes must reject requests missing x-api-key"
    );

    // The generated proxy key is accepted and reaches the proxy health handler.
    let health_authed = client
        .get(format!("{base}/health"))
        .header("x-api-key", &server.proxy_key)
        .send()
        .await
        .expect("send authenticated proxy health request");
    assert!(
        health_authed.status().is_success(),
        "proxy /health must accept the generated x-api-key, got {}",
        health_authed.status()
    );

    // Admin surface rejects requests without the admin key.
    let admin_unauth = client
        .get(format!("{base}/admin/health"))
        .send()
        .await
        .expect("send unauthenticated admin request");
    assert_eq!(
        admin_unauth.status().as_u16(),
        401,
        "/admin/* must reject requests missing x-admin-key"
    );

    // Admin surface accepts the correct admin key.
    let admin_authed = client
        .get(format!("{base}/admin/health"))
        .header("x-admin-key", &admin_key)
        .send()
        .await
        .expect("send authenticated admin request");
    assert!(
        admin_authed.status().is_success(),
        "/admin/health must accept the correct x-admin-key, got {}",
        admin_authed.status()
    );

    // Proxy forwarding route enforces x-api-key before any upstream routing.
    let proxy_unauth = client
        .post(format!("{base}/v1/chat/completions"))
        .json(&serde_json::json!({ "model": "irrelevant", "messages": [] }))
        .send()
        .await
        .expect("send unauthenticated proxy request");
    assert_eq!(
        proxy_unauth.status().as_u16(),
        401,
        "/v1/* forwarding routes must reject requests missing x-api-key"
    );

    server.handle.abort();
}
