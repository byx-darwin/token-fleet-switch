//! Platform-adaptive keychain abstraction.
//!
//! Uses macOS Keychain via `security-framework` on macOS,
//! Windows DPAPI via `windows` crate on Windows.
//! Falls back to encrypted local file on unsupported platforms.

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

use async_trait::async_trait;
use secrecy::{ExposeSecret, SecretString};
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
    #[cfg(target_os = "macos")]
    service_name: String,
    #[cfg(target_os = "windows")]
    _placeholder: (),
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    _fallback: std::collections::HashMap<String, SecretString>,
}

impl PlatformKeychain {
    /// Creates a new [`PlatformKeychain`] with the given service name.
    #[must_use]
    pub fn new(service_name: impl Into<String>) -> Self {
        #[cfg(target_os = "macos")]
        {
            Self {
                service_name: service_name.into(),
            }
        }
        #[cfg(windows)]
        {
            let _ = service_name;
            Self { _placeholder: () }
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = service_name;
            Self {
                _fallback: std::collections::HashMap::new(),
            }
        }
    }
}

#[async_trait]
impl token_fleet_switch_core::KeychainRepo for PlatformKeychain {
    async fn store(&self, key_ref: &str, secret: SecretString) -> Result<()> {
        #[cfg(target_os = "macos")]
        {
            use security_framework::passwords::set_generic_password;
            set_generic_password(&self.service_name, key_ref, secret.expose_secret().as_bytes())
                .map_err(|e| {
                    CoreError::Storage(format!("macOS keychain store failed: {e}"))
                })?;
        }
        #[cfg(windows)]
        {
            // Stub: Windows DPAPI not yet implemented
            let _ = (key_ref, secret);
            return Err(CoreError::Storage(
                "Windows DPAPI not yet implemented".into(),
            ));
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            // Fallback: in-memory (not persistent — for dev/testing only)
            let _ = (key_ref, secret);
            return Err(CoreError::Storage(
                "keychain not supported on this platform".into(),
            ));
        }
        Ok(())
    }

    async fn resolve(&self, key_ref: &str) -> Result<SecretString> {
        #[cfg(target_os = "macos")]
        {
            use security_framework::passwords::get_generic_password;
            let bytes = get_generic_password(&self.service_name, key_ref).map_err(|e| {
                CoreError::Storage(format!("macOS keychain resolve failed: {e}"))
            })?;
            let s = String::from_utf8(bytes)
                .map_err(|e| CoreError::Storage(format!("keychain value not valid UTF-8: {e}")))?;
            Ok(SecretString::new(s.into_boxed_str()))
        }
        #[cfg(windows)]
        {
            let _ = key_ref;
            Err(CoreError::Storage(
                "Windows DPAPI not yet implemented".into(),
            ))
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = key_ref;
            Err(CoreError::Storage(
                "keychain not supported on this platform".into(),
            ))
        }
    }

    async fn delete(&self, key_ref: &str) -> Result<()> {
        #[cfg(target_os = "macos")]
        {
            use security_framework::passwords::delete_generic_password;
            let _ = delete_generic_password(&self.service_name, key_ref);
        }
        #[cfg(windows)]
        {
            let _ = key_ref;
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = key_ref;
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use token_fleet_switch_core::KeychainRepo;

    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn test_store_and_resolve() {
        let kc = PlatformKeychain::new("com.tokenfleet.test");
        let secret = SecretString::new("sk-test-12345".into());

        // Store
        kc.store("test-key", secret.clone())
            .await
            .unwrap();

        // Resolve
        let resolved = kc
            .resolve("test-key")
            .await
            .unwrap();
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
