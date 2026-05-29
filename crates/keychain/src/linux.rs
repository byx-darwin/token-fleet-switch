//! Linux keychain integration (stub — to be implemented).
//! Will try libsecret first, fall back to AES-256-GCM encrypted file.
#![allow(clippy::unused_async)]

use secrecy::SecretString;
use token_fleet_switch_core::{CoreError, Result};

/// Stores a secret on Linux (not yet implemented).
pub async fn store(_service_name: &str, _key_ref: &str, _secret: SecretString) -> Result<()> {
    Err(CoreError::Storage("Linux keychain not yet implemented".into()))
}

/// Resolves a secret on Linux (not yet implemented).
pub async fn resolve(_service_name: &str, _key_ref: &str) -> Result<SecretString> {
    Err(CoreError::Storage("Linux keychain not yet implemented".into()))
}

/// Deletes a secret on Linux (not yet implemented).
pub async fn delete(_service_name: &str, _key_ref: &str) -> Result<()> {
    Ok(())
}
