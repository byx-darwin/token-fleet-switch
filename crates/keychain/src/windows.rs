//! Windows keychain integration via encrypted file store.
//!
//! Currently uses the [`crypto_store`] module (AES-256-GCM encrypted files)
//! as the backend. Future enhancement: use DPAPI via the `windows` crate
//! for hardware-backed key protection.

use std::path::PathBuf;

use secrecy::SecretString;
use token_fleet_switch_core::{CoreError, Result};

use crate::crypto_store;

/// Returns the default store directory for Windows.
///
/// Uses `%LOCALAPPDATA%/token-fleet-switch/keys` or
/// `C:\ProgramData\token-fleet-switch\keys`.
fn store_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("C:\\ProgramData"))
        .join("token-fleet-switch")
        .join("keys")
}

/// Stores a secret using the encrypted file store.
///
/// # Errors
///
/// Returns `CoreError::Storage` on I/O or encryption failure.
pub async fn store(_service_name: &str, key_ref: &str, secret: SecretString) -> Result<()> {
    crypto_store::store(&store_dir(), key_ref, &secret)
        .map_err(|e| CoreError::Storage(format!("Windows keychain store failed: {e}")))
}

/// Resolves a secret from the encrypted file store.
///
/// # Errors
///
/// Returns `CoreError::Storage` if the key is not found or decryption fails.
pub async fn resolve(_service_name: &str, key_ref: &str) -> Result<SecretString> {
    crypto_store::resolve(&store_dir(), key_ref)
}

/// Deletes a secret from the encrypted file store.
pub async fn delete(_service_name: &str, key_ref: &str) -> Result<()> {
    crypto_store::delete(&store_dir(), key_ref);
    Ok(())
}
