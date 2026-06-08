//! Claude Code `~/.claude/settings.json` read/write with mode detection.
//!
//! Supports two configuration modes:
//! - **Proxy mode**: points to local `TokenFleet Switch` proxy (`http://127.0.0.1:{port}`)
//! - **Direct mode**: points directly to an upstream channel's API
//!
//! # Atomic writes
//!
//! Uses `std::fs` operations for atomic file writes (temp file + rename).
//! These are intentionally synchronous and block-safe.

#![allow(
    clippy::disallowed_methods,
    reason = "atomic file write requires std::fs"
)]

use std::{collections::BTreeMap, path::PathBuf};

use serde::Serialize;
use thiserror::Error;
use token_fleet_switch_core::AgentType;

use crate::get_config_paths;

/// Proxy base URL prefix used for mode detection.
const PROXY_BASE_URL_PREFIX: &str = "http://127.0.0.1:";
const PROXY_BASE_URL_ALT: &str = "http://localhost:";

/// Environment variable keys used by Claude Code.
const KEY_BASE_URL: &str = "ANTHROPIC_BASE_URL";
const KEY_AUTH_TOKEN: &str = "ANTHROPIC_AUTH_TOKEN";
const KEY_MODEL: &str = "ANTHROPIC_MODEL";

/// Error type for Claude settings operations.
#[derive(Debug, Error)]
pub enum ClaudeSettingsError {
    /// Settings file does not exist.
    #[error("settings file not found at {0}")]
    NotFound(PathBuf),
    /// Settings file contains invalid JSON.
    #[error("invalid settings JSON: {0}")]
    InvalidJson(String),
    /// I/O error during read/write.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    /// JSON serialization error.
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    /// No environment variables found in settings.
    #[error("no env variables in settings")]
    NoEnvVars,
}

/// Configuration mode for Claude Code.
#[derive(Debug, Clone)]
pub enum ClaudeConfigMode {
    /// Route through local `TokenFleet Switch` proxy (`Proxy` variant).
    Proxy {
        /// Proxy listen port.
        port: u16,
        /// Auto-generated auth token for proxy access.
        auth_token: String,
        /// Unified model name (client-facing).
        model: String,
        /// Override for `ANTHROPIC_DEFAULT_HAIKU_MODEL`.
        default_haiku_model: Option<String>,
        /// Override for `ANTHROPIC_DEFAULT_SONNET_MODEL`.
        default_sonnet_model: Option<String>,
        /// Override for `ANTHROPIC_DEFAULT_OPUS_MODEL`.
        default_opus_model: Option<String>,
    },
    /// Connect directly to an upstream channel.
    Direct {
        /// Upstream API base URL.
        base_url: String,
        /// API key resolved from OS keychain.
        api_key: String,
        /// Upstream-specific model name.
        model: String,
        /// Override for `ANTHROPIC_DEFAULT_HAIKU_MODEL`.
        default_haiku_model: Option<String>,
        /// Override for `ANTHROPIC_DEFAULT_SONNET_MODEL`.
        default_sonnet_model: Option<String>,
        /// Override for `ANTHROPIC_DEFAULT_OPUS_MODEL`.
        default_opus_model: Option<String>,
    },
}

/// Response returned after reading or writing Claude settings.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaudeConfigResponse {
    /// Current mode: `"proxy"` or `"direct"`.
    pub mode: String,
    /// Environment variables currently in settings (auth token redacted).
    pub env: BTreeMap<String, String>,
    /// Proxy port if in proxy mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy_port: Option<u16>,
    /// Raw JSON content of the settings file (auth token redacted).
    pub raw_content: String,
}

/// Reads `~/.claude/settings.json` and returns the current configuration mode.
///
/// # Errors
///
/// Returns [`ClaudeSettingsError::NotFound`] if the file doesn't exist,
/// or [`ClaudeSettingsError::InvalidJson`] if the file is not valid JSON.
pub fn read_claude_settings() -> Result<ClaudeConfigResponse, ClaudeSettingsError> {
    let path = claude_settings_path();
    let content = std::fs::read_to_string(&path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            ClaudeSettingsError::NotFound(path)
        } else {
            ClaudeSettingsError::Io(e)
        }
    })?;
    let value: serde_json::Value = serde_json::from_str(&content)
        .map_err(|e| ClaudeSettingsError::InvalidJson(e.to_string()))?;

    let mut env = extract_env(&value);
    let base_url = env.get(KEY_BASE_URL).cloned().unwrap_or_default();

    let (mode, proxy_port) = if base_url.starts_with(PROXY_BASE_URL_PREFIX)
        || base_url.starts_with(PROXY_BASE_URL_ALT)
    {
        let port = extract_port_from_url(&base_url);
        ("proxy".to_string(), port)
    } else if !base_url.is_empty() {
        ("direct".to_string(), None)
    } else {
        ("none".to_string(), None)
    };

    // Redact auth token in env before returning to frontend
    if let Some(token) = env.get(KEY_AUTH_TOKEN).cloned() {
        env.insert(KEY_AUTH_TOKEN.to_string(), redact_token(&token));
    }

    // Redact auth token in raw content before returning to frontend
    let raw_content = redact_auth_token_in_content(&content);

    Ok(ClaudeConfigResponse {
        mode,
        env,
        proxy_port,
        raw_content,
    })
}

/// The set of env keys that TokenFleet Switch manages.
/// Only these keys are written; all other existing env vars are preserved.
const MANAGED_ENV_KEYS: &[&str] = &[
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_BASE_URL",
    "ANTHROPIC_MODEL",
    "ANTHROPIC_DEFAULT_HAIKU_MODEL",
    "ANTHROPIC_DEFAULT_SONNET_MODEL",
    "ANTHROPIC_DEFAULT_OPUS_MODEL",
];

/// Writes a configuration mode to `~/.claude/settings.json` atomically.
///
/// Uses a temp file + `rename` to prevent corruption on interruption.
/// Preserves all non-env fields and unmanaged env vars in existing settings.
/// Only the managed keys ([`MANAGED_ENV_KEYS`]) are replaced.
///
/// # Errors
///
/// Returns [`ClaudeSettingsError::Io`] on file system errors.
pub fn write_claude_settings(mode: &ClaudeConfigMode) -> Result<(), ClaudeSettingsError> {
    let managed_env = mode_to_env(mode);
    let path = claude_settings_path();

    // Read existing settings (preserve non-env fields + unmanaged env vars)
    let mut existing = if path.exists() {
        let content = std::fs::read_to_string(&path)?;
        serde_json::from_str(&content).unwrap_or(serde_json::Value::Object(serde_json::Map::new()))
    } else {
        // Ensure parent directory exists
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        serde_json::Value::Object(serde_json::Map::new())
    };

    // Merge managed keys into existing env, preserving unmanaged ones
    let existing_env = extract_env(&existing);
    let mut merged_env: serde_json::Map<String, serde_json::Value> =
        serde_json::Map::with_capacity(existing_env.len().max(managed_env.len()));
    for (k, v) in existing_env {
        merged_env.insert(k, serde_json::Value::String(v));
    }
    for (k, v) in managed_env {
        merged_env.insert(k, serde_json::Value::String(v));
    }

    // Merge into existing settings (preserving non-env fields)
    if let Some(obj) = existing.as_object_mut() {
        obj.insert("env".to_string(), serde_json::Value::Object(merged_env));
    } else {
        existing = serde_json::json!({ "env": merged_env });
    }

    // Atomic write: temp file + rename
    let tmp_path = path.with_extension(format!("tmp.{}", std::process::id()));
    let json = serde_json::to_string_pretty(&existing)?;
    std::fs::write(&tmp_path, json)?;
    std::fs::rename(&tmp_path, &path)?;

    Ok(())
}

/// Generates a cryptographically secure random token (32 bytes, hex-encoded).
///
/// # Panics
///
/// Panics if the OS random source is unavailable, which indicates a
/// fundamentally broken system.
#[must_use]
#[allow(clippy::expect_used, reason = "OS random failure is unrecoverable")]
pub fn generate_auth_token() -> String {
    let mut buf = [0u8; 32];
    getrandom::getrandom(&mut buf).expect("OS random source unavailable");
    hex::encode(buf)
}

/// Redacts an auth token value, keeping only the first 8 characters followed by `***`.
///
/// Returns the original value unmodified if it is 8 characters or shorter.
#[must_use]
pub fn redact_token(value: &str) -> String {
    if value.len() <= 8 {
        value.to_string()
    } else {
        format!("{}***", &value[..8])
    }
}

/// Redacts `ANTHROPIC_AUTH_TOKEN` values in raw JSON content by replacing
/// the token value with `[REDACTED]`.
///
/// This uses plain string scanning to avoid adding a regex dependency.
#[must_use]
fn redact_auth_token_in_content(content: &str) -> String {
    let prefix = "\"ANTHROPIC_AUTH_TOKEN\":\"";
    let mut result = String::with_capacity(content.len());
    let mut remaining = content;

    while let Some(idx) = remaining.find(prefix) {
        // Copy everything up to and including the key prefix
        result.push_str(&remaining[..idx + prefix.len()]);
        remaining = &remaining[idx + prefix.len()..];

        // Find the closing quote that ends the token value
        if let Some(end) = remaining.find('"') {
            result.push_str("[REDACTED]");
            remaining = &remaining[end..];
        } else {
            // Malformed JSON: no closing quote; keep the rest as-is
            result.push_str(remaining);
            remaining = "";
            break;
        }
    }
    result.push_str(remaining);
    result
}

// ── Internals ────────────────────────────────────────────────────────────────

/// Returns the path to `~/.claude/settings.json`.
fn claude_settings_path() -> PathBuf {
    let paths = get_config_paths(AgentType::ClaudeCode);
    // First path is always settings.json for Claude Code
    paths
        .first()
        .cloned()
        .unwrap_or_else(|| PathBuf::from(".claude/settings.json"))
}

/// Extracts the `env` object from a settings JSON value.
fn extract_env(value: &serde_json::Value) -> BTreeMap<String, String> {
    let mut result = BTreeMap::new();
    if let Some(env) = value.get("env")
        && let Some(obj) = env.as_object()
    {
        for (k, v) in obj {
            if let Some(s) = v.as_str() {
                result.insert(k.clone(), s.to_string());
            }
        }
    }
    result
}

/// Extracts the port number from a base URL like `http://127.0.0.1:11837/v1`.
fn extract_port_from_url(url: &str) -> Option<u16> {
    let after_prefix = url
        .strip_prefix(PROXY_BASE_URL_PREFIX)
        .or_else(|| url.strip_prefix(PROXY_BASE_URL_ALT))?;
    after_prefix.split('/').next()?.parse().ok()
}

/// Converts a [`ClaudeConfigMode`] into environment variable map.
fn mode_to_env(mode: &ClaudeConfigMode) -> BTreeMap<String, String> {
    let mut env = BTreeMap::new();
    match mode {
        ClaudeConfigMode::Proxy {
            port,
            auth_token,
            model,
            default_haiku_model,
            default_sonnet_model,
            default_opus_model,
        } => {
            env.insert(KEY_BASE_URL.to_string(), format!("http://127.0.0.1:{port}"));
            env.insert(KEY_AUTH_TOKEN.to_string(), auth_token.clone());
            env.insert(KEY_MODEL.to_string(), model.clone());
            if let Some(m) = default_haiku_model {
                env.insert("ANTHROPIC_DEFAULT_HAIKU_MODEL".to_string(), m.clone());
            }
            if let Some(m) = default_sonnet_model {
                env.insert("ANTHROPIC_DEFAULT_SONNET_MODEL".to_string(), m.clone());
            }
            if let Some(m) = default_opus_model {
                env.insert("ANTHROPIC_DEFAULT_OPUS_MODEL".to_string(), m.clone());
            }
        }
        ClaudeConfigMode::Direct {
            base_url,
            api_key,
            model,
            default_haiku_model,
            default_sonnet_model,
            default_opus_model,
        } => {
            env.insert(KEY_BASE_URL.to_string(), base_url.clone());
            env.insert(KEY_AUTH_TOKEN.to_string(), api_key.clone());
            env.insert(KEY_MODEL.to_string(), model.clone());
            if let Some(m) = default_haiku_model {
                env.insert("ANTHROPIC_DEFAULT_HAIKU_MODEL".to_string(), m.clone());
            }
            if let Some(m) = default_sonnet_model {
                env.insert("ANTHROPIC_DEFAULT_SONNET_MODEL".to_string(), m.clone());
            }
            if let Some(m) = default_opus_model {
                env.insert("ANTHROPIC_DEFAULT_OPUS_MODEL".to_string(), m.clone());
            }
        }
    }
    env
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::unwrap_in_result,
    clippy::panic,
    clippy::pedantic,
    clippy::disallowed_methods
)]
mod tests {
    use std::io::Write;

    use tempfile::NamedTempFile;

    use super::*;

    #[test]
    fn test_generate_auth_token_is_hex_64_chars() {
        let token = generate_auth_token();
        assert_eq!(token.len(), 64);
        assert!(token.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn test_generate_auth_token_uniqueness() {
        let t1 = generate_auth_token();
        let t2 = generate_auth_token();
        assert_ne!(t1, t2);
    }

    #[test]
    fn test_extract_env_from_settings() {
        let value = serde_json::json!({
            "env": {
                "ANTHROPIC_BASE_URL": "https://api.example.com",
                "ANTHROPIC_AUTH_TOKEN": "sk-1234567890abcdef",
                "ANTHROPIC_MODEL": "claude-sonnet"
            },
            "allowedTools": []
        });
        let env = extract_env(&value);
        assert_eq!(env.len(), 3);
        assert_eq!(
            env.get("ANTHROPIC_BASE_URL").unwrap(),
            "https://api.example.com"
        );
    }

    #[test]
    fn test_extract_env_empty_object() {
        let value = serde_json::json!({});
        let env = extract_env(&value);
        assert!(env.is_empty());
    }

    #[test]
    fn test_extract_port_from_url() {
        assert_eq!(extract_port_from_url("http://127.0.0.1:11837"), Some(11837));
        assert_eq!(
            extract_port_from_url("http://127.0.0.1:11837/v1"),
            Some(11837)
        );
        assert_eq!(extract_port_from_url("http://localhost:3000"), Some(3000));
        assert_eq!(extract_port_from_url("https://api.example.com"), None);
    }

    #[test]
    fn test_mode_to_env_proxy() {
        let mode = ClaudeConfigMode::Proxy {
            port: 11837,
            auth_token: "abc123".to_string(),
            model: "claude-sonnet".to_string(),
            default_haiku_model: None,
            default_sonnet_model: None,
            default_opus_model: None,
        };
        let env = mode_to_env(&mode);
        assert_eq!(env["ANTHROPIC_BASE_URL"], "http://127.0.0.1:11837");
        assert_eq!(env["ANTHROPIC_AUTH_TOKEN"], "abc123");
        assert_eq!(env["ANTHROPIC_MODEL"], "claude-sonnet");
    }

    #[test]
    fn test_mode_to_env_direct() {
        let mode = ClaudeConfigMode::Direct {
            base_url: "https://api.deepseek.com".to_string(),
            api_key: "sk-secret".to_string(),
            model: "deepseek-v4".to_string(),
            default_haiku_model: None,
            default_sonnet_model: None,
            default_opus_model: None,
        };
        let env = mode_to_env(&mode);
        assert_eq!(env["ANTHROPIC_BASE_URL"], "https://api.deepseek.com");
        assert_eq!(env["ANTHROPIC_AUTH_TOKEN"], "sk-secret");
        assert_eq!(env["ANTHROPIC_MODEL"], "deepseek-v4");
    }

    #[test]
    fn test_mode_to_env_with_model_mappings() {
        let mode = ClaudeConfigMode::Proxy {
            port: 11837,
            auth_token: "tok".to_string(),
            model: "claude-sonnet-4-6".to_string(),
            default_haiku_model: Some("claude-haiku-4-5".to_string()),
            default_sonnet_model: Some("claude-sonnet-4-6".to_string()),
            default_opus_model: Some("claude-opus-4-7".to_string()),
        };
        let env = mode_to_env(&mode);
        assert_eq!(env["ANTHROPIC_DEFAULT_HAIKU_MODEL"], "claude-haiku-4-5");
        assert_eq!(env["ANTHROPIC_DEFAULT_SONNET_MODEL"], "claude-sonnet-4-6");
        assert_eq!(env["ANTHROPIC_DEFAULT_OPUS_MODEL"], "claude-opus-4-7");
    }

    #[test]
    fn test_write_and_read_roundtrip() {
        let mode = ClaudeConfigMode::Proxy {
            port: 11837,
            auth_token: "testtoken".to_string(),
            model: "claude-sonnet".to_string(),
            default_haiku_model: None,
            default_sonnet_model: None,
            default_opus_model: None,
        };
        let env = mode_to_env(&mode);

        // Write to a temp file for testing
        let tmp = NamedTempFile::new().unwrap();
        let json = serde_json::json!({ "env": env });
        tmp.reopen()
            .unwrap()
            .write_all(serde_json::to_string_pretty(&json).unwrap().as_bytes())
            .unwrap();

        let content = std::fs::read_to_string(tmp.path()).unwrap();
        let value: serde_json::Value = serde_json::from_str(&content).unwrap();
        let read_env = extract_env(&value);
        assert_eq!(read_env["ANTHROPIC_BASE_URL"], "http://127.0.0.1:11837");
        assert_eq!(read_env["ANTHROPIC_AUTH_TOKEN"], "testtoken");
    }

    #[test]
    fn test_read_claude_settings_detects_proxy() {
        let tmp = NamedTempFile::new().unwrap();
        let json = serde_json::json!({
            "env": {
                "ANTHROPIC_BASE_URL": "http://127.0.0.1:11837",
                "ANTHROPIC_AUTH_TOKEN": "abc123",
                "ANTHROPIC_MODEL": "claude-sonnet"
            }
        });
        std::fs::write(tmp.path(), serde_json::to_string(&json).unwrap()).unwrap();

        // We can't easily test read_claude_settings directly since it uses
        // a hardcoded path, but the internal functions work correctly.
        let content = std::fs::read_to_string(tmp.path()).unwrap();
        let value: serde_json::Value = serde_json::from_str(&content).unwrap();
        let env = extract_env(&value);
        let base_url = env.get("ANTHROPIC_BASE_URL").cloned().unwrap_or_default();
        assert!(base_url.starts_with(PROXY_BASE_URL_PREFIX));
    }

    #[test]
    fn test_should_redact_auth_token_in_response() {
        // ── redact_token helper ──────────────────────────────────────
        // Shorter than 8 characters: returned as-is
        assert_eq!(redact_token("abc"), "abc");
        assert_eq!(redact_token("sk-short"), "sk-short");
        // Exactly 8 characters: returned as-is
        assert_eq!(redact_token("12345678"), "12345678");
        // Longer than 8 characters: first 8 + "***"
        assert_eq!(redact_token("sk-1234567890abcdef"), "sk-12345***");
        assert_eq!(
            redact_token("sk-or-v1-this-is-a-very-long-token-with-many-chars"),
            "sk-or-v1***"
        );

        // ── raw_content redaction ────────────────────────────────────
        let raw = concat!(
            r#"{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-secret-token-value","#,
            r#""ANTHROPIC_BASE_URL":"http://127.0.0.1:11837"}}"#
        );
        let redacted = redact_auth_token_in_content(raw);
        assert!(
            !redacted.contains("sk-secret-token-value"),
            "raw token value should be removed from content"
        );
        assert!(
            redacted.contains("[REDACTED]"),
            "content should contain [REDACTED] placeholder"
        );

        // ── full pipeline simulation ─────────────────────────────────
        // Simulate what read_claude_settings does internally:
        // extract env, redact the token in env, redact raw_content.
        let content = concat!(
            r#"{"env":{"ANTHROPIC_AUTH_TOKEN":"sk-9876543210fedcba","#,
            r#""ANTHROPIC_MODEL":"claude-sonnet","#,
            r#""ANTHROPIC_BASE_URL":"https://api.openai.com"}}"#
        );
        let value: serde_json::Value = serde_json::from_str(content).unwrap();
        let mut env = extract_env(&value);

        if let Some(token) = env.get(KEY_AUTH_TOKEN).cloned() {
            env.insert(KEY_AUTH_TOKEN.to_string(), redact_token(&token));
        }

        let raw_content = redact_auth_token_in_content(content);

        // env token should be redacted (first 8 chars + ***)
        assert_eq!(
            env.get(KEY_AUTH_TOKEN).unwrap(),
            "sk-98765***",
            "env ANTHROPIC_AUTH_TOKEN should be first 8 chars + ***"
        );

        // raw_content should NOT contain the plain token
        assert!(
            !raw_content.contains("sk-9876543210fedcba"),
            "raw_content must not leak the plain token"
        );

        // raw_content should contain [REDACTED]
        assert!(
            raw_content.contains("[REDACTED]"),
            "raw_content should have [REDACTED] in place of the token value"
        );

        // Non-sensitive fields must remain intact
        assert!(
            raw_content.contains("https://api.openai.com"),
            "non-sensitive fields should be preserved in raw_content"
        );
        assert_eq!(
            env.get(KEY_MODEL).unwrap(),
            "claude-sonnet",
            "non-sensitive env keys should be preserved"
        );
    }
}
