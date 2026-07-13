//! Integration tests for embedded server key lifecycle.
//!
//! Covers:
//! - Proxy key generation and on-disk persistence ([`generate_key`], [`load_or_create_proxy_key`]).
//!
//! [`generate_key`]: token_fleet_switch_desktop::embedded_server::generate_key
//! [`load_or_create_proxy_key`]: token_fleet_switch_desktop::embedded_server::load_or_create_proxy_key

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "integration test code uses unwrap/expect/panic for assertions"
)]

use token_fleet_switch_desktop::embedded_server::{generate_key, load_or_create_proxy_key};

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
