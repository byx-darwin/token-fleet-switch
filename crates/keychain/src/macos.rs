//! macOS Keychain integration via security-framework.
#![allow(
    clippy::disallowed_methods,
    clippy::unused_async,
    reason = "FFI calls to macOS Security framework are required; async signatures match the \
              KeychainRepo trait"
)]

use secrecy::{ExposeSecret, SecretString};
use token_fleet_switch_core::{CoreError, Result};

/// Stores a secret in macOS Keychain.
///
/// Deletes any existing entry for the same service+account pair before
/// storing, so that rebuilds (which change the app code signature on macOS)
/// do not leave orphaned entries behind.
/// Errors from the pre-delete are intentionally ignored — the entry may not
/// exist or may be tied to a previous buildʼs code signature.
pub async fn store(service_name: &str, key_ref: &str, secret: SecretString) -> Result<()> {
    use security_framework::passwords::{delete_generic_password, set_generic_password};
    // Remove stale entry first (ignore errors — entry may not exist or belong
    // to a prior build with a different code signature).
    let _ = delete_generic_password(service_name, key_ref);
    set_generic_password(service_name, key_ref, secret.expose_secret().as_bytes())
        .map_err(|e| CoreError::Storage(format!("macOS keychain store failed: {e}")))
}

/// Resolves a secret from macOS Keychain.
pub async fn resolve(service_name: &str, key_ref: &str) -> Result<SecretString> {
    use security_framework::passwords::get_generic_password;
    let bytes = get_generic_password(service_name, key_ref)
        .map_err(|e| CoreError::Storage(format!("macOS keychain resolve failed: {e}")))?;
    let s = String::from_utf8(bytes)
        .map_err(|e| CoreError::Storage(format!("keychain value not valid UTF-8: {e}")))?;
    Ok(SecretString::new(s.into_boxed_str()))
}

/// Deletes a secret from macOS Keychain.
pub async fn delete(service_name: &str, key_ref: &str) -> Result<()> {
    use security_framework::passwords::delete_generic_password;
    let _ = delete_generic_password(service_name, key_ref);
    Ok(())
}
