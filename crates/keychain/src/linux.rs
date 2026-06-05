//! Linux keychain integration via encrypted file store.
//!
//! Uses the [`crypto_store`] module (AES-256-GCM encrypted files)
//! as the primary backend. Future enhancement: try libsecret first,
//! fall back to crypto_store.

use std::path::PathBuf;

use secrecy::SecretString;
use token_fleet_switch_core::{CoreError, Result};

use crate::crypto_store;

/// Returns the default store directory for Linux.
///
/// Uses `$XDG_DATA_HOME/token-fleet-switch/keys` or
/// `~/.local/share/token-fleet-switch/keys`.
fn store_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("/var/tmp"))
        .join("token-fleet-switch")
        .join("keys")
}

/// Stores a secret using the encrypted file store.
///
/// # Errors
///
/// Returns `CoreError::Storage` on I/O or encryption failure.
pub async fn store(_service_name: &str, key_ref: &str, secret: SecretString) -> Result<()> {
    // Note: service_name is used as a namespace; on Linux we ignore it
    // and use the same store directory for all services.
    crypto_store::store(&store_dir(), key_ref, &secret)
        .map_err(|e| CoreError::Storage(format!("Linux keychain store failed: {e}")))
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use secrecy::ExposeSecret;

    use super::*;

    #[tokio::test]
    async fn test_linux_store_and_resolve() {
        let secret = SecretString::new("linux-test-secret-12345".into());
        store("com.tokenfleet.test", "linux-test-key", secret.clone())
            .await
            .unwrap();

        let resolved = resolve("com.tokenfleet.test", "linux-test-key")
            .await
            .unwrap();
        assert_eq!(resolved.expose_secret(), secret.expose_secret());

        delete("com.tokenfleet.test", "linux-test-key")
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn test_linux_resolve_nonexistent() {
        let result = resolve("com.tokenfleet.test", "linux-nonexistent-key").await;
        assert!(result.is_err(), "resolving nonexistent key must fail");
    }

    #[tokio::test]
    async fn test_linux_delete_is_noop_for_missing() {
        let result = delete("com.tokenfleet.test", "does-not-exist-key").await;
        assert!(result.is_ok(), "delete of missing key should not error");
    }
}
