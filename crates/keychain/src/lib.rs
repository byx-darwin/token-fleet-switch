//! Platform-adaptive keychain abstraction.
//!
//! Uses macOS Keychain via `security-framework` on macOS,
//! Windows DPAPI via `windows` crate on Windows,
//! AES-256-GCM encrypted file store as Linux fallback.

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

pub mod crypto_store;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

use async_trait::async_trait;
use secrecy::SecretString;
use thiserror::Error;
use token_fleet_switch_core::{CoreError, Result};

/// Keychain-specific errors.
#[derive(Debug, Error)]
pub enum KeychainError {
    /// The platform keychain operation failed.
    #[error("keychain operation failed: {0}")]
    OperationFailed(String),
    /// The requested key was not found.
    #[error("key not found: {0}")]
    NotFound(String),
}

impl From<KeychainError> for CoreError {
    fn from(e: KeychainError) -> Self {
        Self::Storage(e.to_string())
    }
}

/// Platform-adaptive keychain implementation using the `KeychainRepo` trait.
#[derive(Debug)]
pub struct PlatformKeychain {
    service_name: String,
}

impl PlatformKeychain {
    /// Creates a new [`PlatformKeychain`] with the given service name.
    #[must_use]
    pub fn new(service_name: impl Into<String>) -> Self {
        Self {
            service_name: service_name.into(),
        }
    }
}

#[async_trait]
impl token_fleet_switch_core::KeychainRepo for PlatformKeychain {
    async fn store(&self, key_ref: &str, secret: SecretString) -> Result<()> {
        #[cfg(target_os = "macos")]
        {
            macos::store(&self.service_name, key_ref, secret).await
        }
        #[cfg(windows)]
        {
            windows::store(&self.service_name, key_ref, secret)
        }
        #[cfg(target_os = "linux")]
        {
            linux::store(&self.service_name, key_ref, secret)
        }
        #[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
        {
            Err(CoreError::Storage("unsupported platform".into()))
        }
    }

    async fn resolve(&self, key_ref: &str) -> Result<SecretString> {
        #[cfg(target_os = "macos")]
        {
            macos::resolve(&self.service_name, key_ref).await
        }
        #[cfg(windows)]
        {
            windows::resolve(&self.service_name, key_ref)
        }
        #[cfg(target_os = "linux")]
        {
            linux::resolve(&self.service_name, key_ref)
        }
        #[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
        {
            Err(CoreError::Storage("unsupported platform".into()))
        }
    }

    async fn delete(&self, key_ref: &str) -> Result<()> {
        #[cfg(target_os = "macos")]
        {
            macos::delete(&self.service_name, key_ref).await
        }
        #[cfg(windows)]
        {
            windows::delete(&self.service_name, key_ref)
        }
        #[cfg(target_os = "linux")]
        {
            linux::delete(&self.service_name, key_ref)
        }
        #[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
        {
            Ok(())
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "unwrap, expect, and panic are acceptable in test code"
)]
mod tests {
    #[cfg(target_os = "macos")]
    use secrecy::ExposeSecret;
    #[cfg(target_os = "macos")]
    use token_fleet_switch_core::KeychainRepo;

    #[cfg(target_os = "macos")]
    use super::*;

    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn test_store_and_resolve() {
        let kc = PlatformKeychain::new("com.tokenfleet.test");
        let secret = SecretString::new("sk-test-12345".into());

        // Store
        kc.store("test-key", secret.clone()).await.unwrap();

        // Resolve
        let resolved = kc.resolve("test-key").await.unwrap();
        assert_eq!(resolved.expose_secret(), secret.expose_secret());

        // Cleanup
        kc.delete("test-key").await.unwrap();
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn test_resolve_nonexistent() {
        let kc = PlatformKeychain::new("com.tokenfleet.test");
        let result = kc.resolve("nonexistent-key-xyz").await;
        assert!(result.is_err());
    }
}
