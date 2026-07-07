//! Shared helpers for integration tests.

// Each integration test binary includes this module via `mod common;` but may
// use only a subset of the helpers, so unused-helper warnings are expected.
#![allow(
    dead_code,
    reason = "shared test helpers are not all used by every test binary"
)]

use std::sync::{Arc, atomic::AtomicBool};

use agent_proxy_rust_storage::{SeedManager, Storage};
use agent_proxy_rust_storage_sqlite::SqliteStorage;
use arc_swap::ArcSwap;
use axum::{Router, body::Body, http::Method};
use dashmap::DashMap;
use serde_json::Value;
use tempfile::TempDir;
use tower::ServiceExt;

/// Builds an admin router backed by in-memory `SQLite` with seed data.
///
/// Uses a known admin key (`"test-admin-key"`) so tests can authenticate.
///
/// # Panics
///
/// Panics if `SQLite` initialization, migration, or seed fails.
pub async fn build_admin_app() -> Router {
    build_admin_app_with_key("test-admin-key").await
}

/// Builds an admin router backed by in-memory `SQLite` with seed data,
/// using the specified admin key.
///
/// # Panics
///
/// Panics if `SQLite` initialization, migration, or seed fails.
pub async fn build_admin_app_with_key(admin_key: &str) -> Router {
    let storage = SqliteStorage::new_in_memory().expect("in-memory SQLite");
    storage.migrate().await.expect("migrate");
    storage.seed_init().await.expect("seed");
    let seed: Arc<dyn SeedManager> = Arc::new(storage.clone());
    let dir = TempDir::new().expect("tempdir");
    let local_pool = Arc::new(
        token_fleet_switch_storage::open_pool(dir.path().join("test.db")).expect("open local pool"),
    );
    token_fleet_switch_storage::run_migrations(&local_pool).expect("migrate local");
    token_fleet_switch_desktop::admin::admin_routes(
        Arc::new(storage) as Arc<dyn Storage>,
        seed,
        Some(admin_key.into()),
        Arc::new(DashMap::new()),
        Arc::new(DashMap::new()),
        Arc::new(AtomicBool::new(true)),
        Arc::new(ArcSwap::from_pointee(Vec::new())),
        local_pool,
    )
}

/// Builds an authenticated GET request with the default test admin key.
pub fn authed_get(uri: &str) -> axum::http::Request<Body> {
    authed_request(Method::GET, uri, None)
}

/// Builds an authenticated request with the default test admin key.
///
/// For `GET`/`DELETE`, pass `None` for body. For `PUT`/`POST`, pass
/// `Some(value)`.
pub fn authed_request(method: Method, uri: &str, body: Option<Value>) -> axum::http::Request<Body> {
    let builder = axum::http::Request::builder()
        .method(method)
        .uri(uri)
        .header("x-admin-key", "test-admin-key");
    match body {
        Some(v) => builder
            .header("Content-Type", "application/json")
            .body(Body::from(
                serde_json::to_string(&v).expect("serialize body"),
            ))
            .expect("build request"),
        None => builder.body(Body::empty()).expect("build request"),
    }
}

/// Sends a request to the router and returns the response status + body bytes.
///
/// # Panics
///
/// Panics if the oneshot fails or body cannot be read.
pub async fn send_request(
    app: Router,
    req: axum::http::Request<Body>,
) -> (axum::http::StatusCode, Vec<u8>) {
    let resp = app.oneshot(req).await.expect("oneshot");
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .expect("read body");
    (status, bytes.to_vec())
}

/// Sends a request and parses the JSON body.
///
/// # Panics
///
/// Panics if the body is not valid JSON.
pub async fn send_json<T: serde::de::DeserializeOwned>(
    app: Router,
    req: axum::http::Request<Body>,
) -> (axum::http::StatusCode, T) {
    let (status, bytes) = send_request(app, req).await;
    let value: T = serde_json::from_slice(&bytes).expect("parse JSON body");
    (status, value)
}
