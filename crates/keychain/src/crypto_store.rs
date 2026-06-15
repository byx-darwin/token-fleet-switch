//! AES-256-GCM encrypted file-backed secret store.
//!
//! Used as the Linux fallback when libsecret is unavailable.
//! Each secret is stored in its own file under a key directory,
//! encrypted with a key derived from the machine ID via PBKDF2.
//!
//! # Security
//!
//! - Encryption: AES-256-GCM with random 96-bit nonce
//! - Key derivation: PBKDF2-HMAC-SHA256, `600_000` iterations
//! - File permissions: 0600 (owner read/write only)
//! - Nonce is stored prepended to the ciphertext

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::expect_used,
    reason = "low-level file I/O and system commands required for cryptographic key storage; \
              expect is used only for constant assertions"
)]

use std::path::{Path, PathBuf};

use secrecy::{ExposeSecret, SecretString};
use thiserror::Error;
use token_fleet_switch_core::{CoreError, Result as CoreResult};

/// Errors specific to the crypto store.
#[derive(Debug, Error)]
pub enum CryptoStoreError {
    /// I/O error accessing the key file.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    /// Encryption or decryption failure.
    #[error("crypto error: {0}")]
    Crypto(String),
    /// Key file has incorrect permissions.
    #[error("permission error: {0}")]
    Permission(String),
}

impl From<CryptoStoreError> for CoreError {
    fn from(e: CryptoStoreError) -> Self {
        Self::Storage(e.to_string())
    }
}

/// Result alias for crypto store operations.
pub type Result<T> = std::result::Result<T, CryptoStoreError>;

// ── Constants ──────────────────────────────────────────────────────────────

/// Nonce length for AES-256-GCM (96 bits = 12 bytes).
const NONCE_LEN: usize = 12;

/// PBKDF2 iteration count.
const PBKDF2_ITERATIONS: u32 = 600_000;

/// Salt for key derivation (stored in the key directory).
const SALT_FILE: &str = ".salt";

/// Length of the derived AES-256 key (32 bytes).
const KEY_LEN: usize = 32;

// ── Public API ─────────────────────────────────────────────────────────────

/// Stores a secret under `key_ref` in the crypto store.
///
/// The secret is AES-256-GCM encrypted with a key derived from the system
/// machine ID. The encrypted data is written to `{store_dir}/{key_ref}.enc`
/// with `0600` permissions.
///
/// # Errors
///
/// Returns `CryptoStoreError` if encryption or I/O fails.
pub fn store(store_dir: &Path, key_ref: &str, secret: &SecretString) -> Result<()> {
    let plaintext = secret.expose_secret().as_bytes();
    let key = derive_key(store_dir)?;
    let ciphertext = encrypt(&key, plaintext)?;
    write_key_file(store_dir, key_ref, &ciphertext)?;
    Ok(())
}

/// Resolves a secret for `key_ref` from the crypto store.
///
/// # Errors
///
/// Returns `CryptoStoreError` if the key file does not exist, decryption
/// fails, or the file has incorrect permissions.
pub fn resolve(store_dir: &Path, key_ref: &str) -> CoreResult<SecretString> {
    let path = key_file_path(store_dir, key_ref);
    if !path.exists() {
        return Err(CoreError::Storage(format!(
            "key not found in crypto store: {key_ref}"
        )));
    }
    verify_permissions(&path)?;
    let ciphertext = std::fs::read(&path).map_err(|e| {
        CoreError::Storage(format!("failed to read key file {}: {e}", path.display()))
    })?;
    let key = derive_key(store_dir).map_err(|e| CoreError::Storage(e.to_string()))?;
    let plaintext = decrypt(&key, &ciphertext).map_err(|e| CoreError::Storage(e.to_string()))?;
    let s = String::from_utf8(plaintext)
        .map_err(|e| CoreError::Storage(format!("stored key is not valid UTF-8: {e}")))?;
    Ok(SecretString::new(s.into_boxed_str()))
}

/// Deletes the key file for `key_ref`.
///
/// Does nothing if the key does not exist.
pub fn delete(store_dir: &Path, key_ref: &str) {
    let path = key_file_path(store_dir, key_ref);
    let _ = std::fs::remove_file(&path);
}

// ── Internal helpers ───────────────────────────────────────────────────────

fn key_file_path(store_dir: &Path, key_ref: &str) -> PathBuf {
    store_dir.join(format!("{key_ref}.enc"))
}

fn ensure_store_dir(store_dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(store_dir)?;
    Ok(())
}

fn verify_permissions(path: &Path) -> std::result::Result<(), CoreError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let meta = std::fs::metadata(path)
            .map_err(|e| CoreError::Storage(format!("failed to stat key file: {e}")))?;
        let mode = meta.permissions().mode() & 0o777;
        if mode != 0o600 {
            return Err(CoreError::Storage(format!(
                "key file {} has insecure permissions {mode:o}, expected 600",
                path.display()
            )));
        }
    }
    Ok(())
}

fn write_key_file(store_dir: &Path, key_ref: &str, ciphertext: &[u8]) -> Result<()> {
    ensure_store_dir(store_dir)?;
    let path = key_file_path(store_dir, key_ref);
    // Write to temp file then rename (atomic on same filesystem)
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, ciphertext)?;
    // Set permissions to 0600
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
    }
    std::fs::rename(&tmp, &path)?;
    Ok(())
}

// ── Key derivation ─────────────────────────────────────────────────────────

fn derive_key(store_dir: &Path) -> Result<ring::aead::LessSafeKey> {
    use ring::pbkdf2;

    ensure_store_dir_internal(store_dir)?;
    let salt = read_or_create_salt(store_dir)?;

    let iterations = std::num::NonZeroU32::new(PBKDF2_ITERATIONS)
        .expect("PBKDF2_ITERATIONS is a non-zero constant");
    let mut key_bytes = [0u8; KEY_LEN];
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        iterations,
        &salt,
        &machine_id_bytes(),
        &mut key_bytes,
    );

    let unbound_key = ring::aead::UnboundKey::new(&ring::aead::AES_256_GCM, &key_bytes)
        .map_err(|e| CryptoStoreError::Crypto(format!("failed to create key: {e}")))?;
    Ok(ring::aead::LessSafeKey::new(unbound_key))
}

fn ensure_store_dir_internal(store_dir: &Path) -> Result<()> {
    std::fs::create_dir_all(store_dir)?;
    Ok(())
}

fn read_or_create_salt(store_dir: &Path) -> Result<Vec<u8>> {
    let salt_path = store_dir.join(SALT_FILE);
    if salt_path.exists() {
        return Ok(std::fs::read(&salt_path)?);
    }
    // Generate a random 32-byte salt
    let salt: Vec<u8> = (0..32).map(|_| rand::random::<u8>()).collect();
    std::fs::write(&salt_path, &salt)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&salt_path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(salt)
}

fn machine_id_bytes() -> Vec<u8> {
    // Try standard Linux machine-id locations
    for path in &["/etc/machine-id", "/var/lib/dbus/machine-id"] {
        if let Ok(id) = std::fs::read_to_string(path) {
            let trimmed = id.trim().as_bytes().to_vec();
            if !trimmed.is_empty() {
                return trimmed;
            }
        }
    }
    // macOS fallback
    #[cfg(target_os = "macos")]
    {
        if let Ok(output) = std::process::Command::new("ioreg")
            .args(["-rd1", "-c", "IOPlatformExpertDevice"])
            .output()
            && let Ok(s) = String::from_utf8(output.stdout)
            && let Some(line) = s.lines().find(|l| l.contains("IOPlatformUUID"))
            && let Some(start) = line.find('"').map(|i| i + 1)
            && let Some(end) = line.rfind('"')
            && let Some(bytes) = line.as_bytes().get(start..end)
        {
            return bytes.to_vec();
        }
    }
    // Last resort: random bytes (keys are non-portable but still secure)
    let mut buf = [0u8; 32];
    for b in &mut buf {
        *b = rand::random();
    }
    buf.to_vec()
}

// ── AES-256-GCM encrypt / decrypt ──────────────────────────────────────────

fn encrypt(key: &ring::aead::LessSafeKey, plaintext: &[u8]) -> Result<Vec<u8>> {
    use ring::{
        aead::{Aad, Nonce},
        rand::SecureRandom,
    };

    let rng = ring::rand::SystemRandom::new();
    let mut nonce_bytes = [0u8; NONCE_LEN];
    rng.fill(&mut nonce_bytes)
        .map_err(|e| CryptoStoreError::Crypto(format!("failed to generate nonce: {e}")))?;
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);

    // seal_in_place_append_tag encrypts in place and appends the 16-byte tag
    let mut in_out = plaintext.to_vec();
    key.seal_in_place_append_tag(nonce, Aad::empty(), &mut in_out)
        .map_err(|e| CryptoStoreError::Crypto(format!("encryption failed: {e}")))?;

    // Prepend nonce to ciphertext+tag
    let mut result = Vec::with_capacity(NONCE_LEN + in_out.len());
    result.extend_from_slice(&nonce_bytes);
    result.extend_from_slice(&in_out);
    Ok(result)
}

fn decrypt(key: &ring::aead::LessSafeKey, ciphertext: &[u8]) -> Result<Vec<u8>> {
    use ring::aead::{Aad, Nonce};

    if ciphertext.len() < NONCE_LEN + 16 {
        return Err(CryptoStoreError::Crypto("ciphertext too short".into()));
    }

    let (nonce_bytes, encrypted) = ciphertext.split_at(NONCE_LEN);
    let nonce = Nonce::assume_unique_for_key(
        nonce_bytes
            .try_into()
            .map_err(|_| CryptoStoreError::Crypto("invalid nonce length".into()))?,
    );

    let mut in_out = encrypted.to_vec();
    let plaintext = key
        .open_in_place(nonce, Aad::empty(), &mut in_out)
        .map_err(|e| CryptoStoreError::Crypto(format!("decryption failed: {e}")))?;

    Ok(plaintext.to_vec())
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "unwrap, expect, and panic are acceptable in test code"
)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn setup() -> TempDir {
        TempDir::new().expect("failed to create temp dir")
    }

    #[test]
    fn test_store_and_resolve() {
        let dir = setup();
        let secret = SecretString::new("sk-ant-test-secret-12345".into());

        store(dir.path(), "test-key", &secret).unwrap();
        let resolved = resolve(dir.path(), "test-key").unwrap();

        assert_eq!(resolved.expose_secret(), secret.expose_secret());
    }

    #[test]
    fn test_resolve_nonexistent() {
        let dir = setup();
        let result = resolve(dir.path(), "nonexistent-key");
        assert!(result.is_err(), "resolving nonexistent key must fail");
    }

    #[test]
    fn test_delete() {
        let dir = setup();
        let secret = SecretString::new("delete-me".into());

        store(dir.path(), "temp-key", &secret).unwrap();
        delete(dir.path(), "temp-key");
        // Resolving after delete must fail
        assert!(
            resolve(dir.path(), "temp-key").is_err(),
            "deleted key must not be resolvable"
        );
    }

    #[test]
    fn test_overwrite() {
        let dir = setup();
        let first = SecretString::new("first-value".into());
        let second = SecretString::new("second-value".into());

        store(dir.path(), "overwrite-key", &first).unwrap();
        store(dir.path(), "overwrite-key", &second).unwrap();

        let resolved = resolve(dir.path(), "overwrite-key").unwrap();
        assert_eq!(
            resolved.expose_secret(),
            second.expose_secret(),
            "overwrite must replace old value"
        );
    }

    #[test]
    fn test_different_keys_independent() {
        let dir = setup();
        let s1 = SecretString::new("secret-one".into());
        let s2 = SecretString::new("secret-two".into());

        store(dir.path(), "key-1", &s1).unwrap();
        store(dir.path(), "key-2", &s2).unwrap();

        let r1 = resolve(dir.path(), "key-1").unwrap();
        let r2 = resolve(dir.path(), "key-2").unwrap();

        assert_eq!(r1.expose_secret(), "secret-one");
        assert_eq!(r2.expose_secret(), "secret-two");
    }

    #[test]
    fn test_encrypted_file_exists() {
        let dir = setup();
        let secret = SecretString::new("encrypted-content".into());

        store(dir.path(), "enc-key", &secret).unwrap();
        let enc_path = key_file_path(dir.path(), "enc-key");
        assert!(enc_path.exists(), "encrypted file must exist after store");

        // Verify the file content is NOT the plaintext
        let raw = std::fs::read(&enc_path).unwrap();
        let plain_bytes = secret.expose_secret().as_bytes();
        assert_ne!(
            raw, plain_bytes,
            "stored data must be encrypted, not plaintext"
        );
    }

    #[test]
    fn test_cross_key_isolation() {
        // Different store dirs use different salts → different encryption keys
        let dir1 = setup();
        let dir2 = setup();
        let secret = SecretString::new("same-secret".into());

        store(dir1.path(), "k", &secret).unwrap();
        store(dir2.path(), "k", &secret).unwrap();

        // Both resolve correctly in their own store
        assert_eq!(
            resolve(dir1.path(), "k").unwrap().expose_secret(),
            secret.expose_secret()
        );
        assert_eq!(
            resolve(dir2.path(), "k").unwrap().expose_secret(),
            secret.expose_secret()
        );

        // But the encrypted files are different (different salts)
        let enc1 = std::fs::read(key_file_path(dir1.path(), "k")).unwrap();
        let enc2 = std::fs::read(key_file_path(dir2.path(), "k")).unwrap();
        assert_ne!(
            enc1, enc2,
            "different stores must produce different ciphertexts"
        );
    }

    #[test]
    fn test_unicode_secret() {
        let dir = setup();
        let secret = SecretString::new("🔑秘密の鍵🔐".into());

        store(dir.path(), "unicode-key", &secret).unwrap();
        let resolved = resolve(dir.path(), "unicode-key").unwrap();
        assert_eq!(resolved.expose_secret(), secret.expose_secret());
    }

    #[test]
    fn test_delete_nonexistent_is_noop() {
        let dir = setup();
        // Should not panic
        delete(dir.path(), "does-not-exist");
    }
}
