//! Windows DPAPI integration (stub — to be implemented).
#![allow(clippy::unused_async)]

use secrecy::SecretString;
use token_fleet_switch_core::{CoreError, Result};

/// Stores a secret via Windows DPAPI (not yet implemented).
pub async fn store(_service_name: &str, _key_ref: &str, _secret: SecretString) -> Result<()> {
    // TODO: Implement via windows::Win32::Security::Cryptography::CryptProtectData
    Err(CoreError::Storage("Windows DPAPI not yet implemented".into()))
}

/// Resolves a secret via Windows DPAPI (not yet implemented).
pub async fn resolve(_service_name: &str, _key_ref: &str) -> Result<SecretString> {
    Err(CoreError::Storage("Windows DPAPI not yet implemented".into()))
}

/// Deletes a secret via Windows DPAPI (not yet implemented).
pub async fn delete(_service_name: &str, _key_ref: &str) -> Result<()> {
    Ok(())
}
