//! Integration tests for embedded server key lifecycle and admin auth.
//!
//! Covers:
//! - Proxy key generation and on-disk persistence ([`generate_key`], [`load_or_create_proxy_key`]).
//! - Admin key resolution from the environment ([`resolve_admin_key`]).
//! - Admin auth middleware enforcement of the `x-admin-key` header.
//!
//! [`generate_key`]: token_fleet_switch_desktop::embedded_server::generate_key
//! [`load_or_create_proxy_key`]: token_fleet_switch_desktop::embedded_server::load_or_create_proxy_key
//! [`resolve_admin_key`]: token_fleet_switch_desktop::admin_auth::resolve_admin_key

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "integration test code uses unwrap/expect/panic for assertions"
)]

use axum::http::{Method, StatusCode};
use token_fleet_switch_desktop::{
    admin_auth::ADMIN_KEY_ENV,
    embedded_server::{generate_key, load_or_create_proxy_key},
};
use tokio::process::Command;

mod common;

/// Env var the re-exec harness reads to know it is the child probe.
///
/// When set, the [`__resolve_admin_key_probe`] test runs [`resolve_admin_key`]
/// in this isolated process and prints the result to stdout; otherwise it is a
/// no-op so the parent run is unaffected.
///
/// [`resolve_admin_key`]: token_fleet_switch_desktop::admin_auth::resolve_admin_key
const PROBE_ENV: &str = "TFS_RESOLVE_ADMIN_KEY_PROBE";

/// Runs `resolve_admin_key()` in a child process with the given
/// `AGENT_PROXY_ADMIN_KEY` value, returning the resolved key it printed.
///
/// In Rust 2024 `std::env::set_var` is `unsafe`, and this workspace forbids
/// `unsafe` (`unsafe_code = "forbid"`). Mutating a process-global env var
/// in-process is also unsound under test parallelism. Re-executing the test
/// binary with the env var preset sidesteps both: the child gets a private,
/// race-free environment set safely by [`Command::env`].
///
/// `admin_env` of `None` removes the var (via [`Command::env_remove`]);
/// `Some(v)` sets it to `v`.
async fn resolve_admin_key_in_subprocess(admin_env: Option<&str>) -> String {
    let exe = std::env::current_exe().expect("locate test binary");
    let mut cmd = Command::new(exe);
    cmd.env(PROBE_ENV, "1")
        // Run only the probe so the child does not recurse into the suite.
        .arg("--exact")
        .arg("__resolve_admin_key_probe")
        .arg("--nocapture");
    match admin_env {
        Some(value) => {
            cmd.env(ADMIN_KEY_ENV, value);
        }
        None => {
            cmd.env_remove(ADMIN_KEY_ENV);
        }
    }
    let output = cmd.output().await.expect("run child probe");
    assert!(
        output.status.success(),
        "child probe failed: status={:?} stderr={}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("probe stdout is utf-8");
    let Some(key) = stdout
        .lines()
        .find_map(|line| line.strip_prefix("RESOLVED_KEY="))
    else {
        panic!("probe did not emit RESOLVED_KEY; stdout:\n{stdout}");
    };
    key.to_string()
}

/// Child-side probe: prints the real `resolve_admin_key()` result, then exits.
///
/// This is itself a test so it can be targeted by name via `--exact`, but it
/// only does real work when invoked as the [`PROBE_ENV`] child; in the parent
/// run it is a no-op so it does not interfere with the suite.
#[test]
fn __resolve_admin_key_probe() {
    if std::env::var(PROBE_ENV).is_err() {
        return;
    }
    let key = token_fleet_switch_desktop::admin_auth::resolve_admin_key();
    println!("RESOLVED_KEY={key}");
}

// ── Proxy key generation ─────────────────────────────────────────────────────

#[test]
fn test_generate_key_returns_64_hex_chars() {
    let key = generate_key();
    assert_eq!(key.len(), 64, "32 bytes hex-encoded is 64 chars");
    assert!(
        key.chars().all(|c| c.is_ascii_hexdigit()),
        "key must be all hex digits: {key}"
    );
    assert!(
        key.chars().all(|c| !c.is_ascii_uppercase()),
        "hex is formatted lowercase: {key}"
    );
}

#[test]
fn test_generate_key_is_random() {
    let a = generate_key();
    let b = generate_key();
    assert_ne!(a, b, "two generated keys must differ");
}

#[tokio::test]
async fn test_load_or_create_proxy_key_creates_file() {
    let db_dir = tempfile::tempdir().expect("create temp dir");
    let key = load_or_create_proxy_key(db_dir.path());

    assert_eq!(key.len(), 64, "freshly generated proxy key is 64 hex chars");
    let key_path = db_dir.path().join(".proxy-key");
    assert!(key_path.exists(), ".proxy-key file must be created");

    let on_disk = tokio::fs::read_to_string(&key_path)
        .await
        .expect("read .proxy-key");
    assert_eq!(on_disk.trim(), key, "file contents must match returned key");
}

#[tokio::test]
async fn test_load_or_create_proxy_key_reuses_existing() {
    let db_dir = tempfile::tempdir().expect("create temp dir");
    let key_path = db_dir.path().join(".proxy-key");
    let existing = "abc123def456abc123def456abc123def456abc123def456abc123def4560000";
    tokio::fs::write(&key_path, existing)
        .await
        .expect("write existing key");

    let key = load_or_create_proxy_key(db_dir.path());
    assert_eq!(key, existing, "must reuse the persisted key verbatim");

    let on_disk = tokio::fs::read_to_string(&key_path)
        .await
        .expect("read .proxy-key");
    assert_eq!(on_disk.trim(), existing, "file must be left untouched");
}

#[test]
fn test_load_or_create_proxy_key_different_dirs() {
    let dir_a = tempfile::tempdir().expect("create temp dir a");
    let dir_b = tempfile::tempdir().expect("create temp dir b");

    let key_a = load_or_create_proxy_key(dir_a.path());
    let key_b = load_or_create_proxy_key(dir_b.path());

    assert_ne!(
        key_a, key_b,
        "independent dirs must each get their own random key"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn test_load_or_create_proxy_key_sets_unix_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let db_dir = tempfile::tempdir().expect("create temp dir");
    let _key = load_or_create_proxy_key(db_dir.path());

    let key_path = db_dir.path().join(".proxy-key");
    let mode = tokio::fs::metadata(&key_path)
        .await
        .expect("stat .proxy-key")
        .permissions()
        .mode();
    // Mask to the permission bits; the file-type bits are not relevant here.
    assert_eq!(
        mode & 0o777,
        0o600,
        "proxy key file must be owner-read/write only"
    );
}

// ── Admin key resolution ─────────────────────────────────────────────────────

#[tokio::test]
async fn test_resolve_admin_key_prefers_env() {
    let key = resolve_admin_key_in_subprocess(Some("explicit-admin-key")).await;
    assert_eq!(
        key, "explicit-admin-key",
        "the env var value must take priority over generation"
    );
}

#[tokio::test]
async fn test_resolve_admin_key_generates_when_no_env() {
    let key = resolve_admin_key_in_subprocess(None).await;
    assert_eq!(
        key.len(),
        64,
        "absent env var must yield a generated 64-char key"
    );
    assert!(
        key.chars().all(|c| c.is_ascii_hexdigit()),
        "generated key must be hex: {key}"
    );
}

#[tokio::test]
async fn test_resolve_admin_key_generates_when_env_empty() {
    let key = resolve_admin_key_in_subprocess(Some("")).await;
    assert_eq!(
        key.len(),
        64,
        "empty env var must be treated as unset and generate a key"
    );
}

// ── Admin auth middleware integration ────────────────────────────────────────

#[tokio::test]
async fn test_auth_missing_key_returns_401() {
    let app = common::build_admin_app().await;
    let req = axum::http::Request::builder()
        .method(Method::GET)
        .uri("/admin/providers")
        .body(axum::body::Body::empty())
        .expect("build request");

    let (status, _body) = common::send_request(app, req).await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "request without x-admin-key must be rejected"
    );
}

#[tokio::test]
async fn test_auth_wrong_key_returns_401() {
    let app = common::build_admin_app().await;
    let req = axum::http::Request::builder()
        .method(Method::GET)
        .uri("/admin/providers")
        .header("x-admin-key", "definitely-not-the-key")
        .body(axum::body::Body::empty())
        .expect("build request");

    let (status, _body) = common::send_request(app, req).await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "request with a wrong x-admin-key must be rejected"
    );
}

#[tokio::test]
async fn test_auth_valid_key_allows_access() {
    let app = common::build_admin_app().await;
    let req = common::authed_get("/admin/health");

    let (status, _body) = common::send_request(app, req).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "request with the correct x-admin-key must be allowed"
    );
}
