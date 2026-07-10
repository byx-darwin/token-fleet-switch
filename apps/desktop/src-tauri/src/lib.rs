//! `TokenFleet` Switch Desktop — Tauri 2 backend.
//!
//! Provides a system tray indicator, health status, and all Tauri commands
//! for the `TokenFleet` Switch desktop application.

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]
// These lints are allowed because this Tauri backend has pervasive patterns
// that cannot be trivially fixed without architectural changes:
// - Casts: SQLite stores integers as i64; cost-tracking maps them to u64/u32. Casts are guarded by
//   domain knowledge (token counts are non-negative).
// - unwrap/expect: Mutex::lock() poisoning is unrecoverable in a Tauri context. App setup panics
//   are acceptable (the app cannot start without DB).
// - disallowed: std::fs is used for reading settings files in non-hot paths; std::process::Command
//   is used for pbcopy (macOS clipboard, one-shot).
// - too_many_*: Tauri command signatures match the frontend contract and cannot be changed without
//   a coordinated API update.
#![allow(
    clippy::cast_sign_loss,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "pervasive patterns in Tauri backend: casts guarded by domain knowledge \
              (non-negative token counts), unwrap/expect for mutex poisoning and app setup \
              (unrecoverable), std::fs/Command in non-hot paths, Tauri command signatures match \
              frontend contract"
)]

pub mod admin;
pub mod admin_auth;
pub mod admin_client;
pub mod app;
pub mod commands;
pub mod dtos;
pub mod embedded_server;
pub mod helpers;
pub mod proxy;
pub mod state;

pub use app::run;
pub use dtos::*;
pub use helpers::*;
pub use state::AppState;

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code uses expect/unwrap/panic for assertions"
)]
mod tests {
    use super::*;

    // ── extract_channel_api_key tests ──────────────────────────────────

    #[test]
    fn test_extract_api_key_success() {
        let ch = serde_json::json!({"apiKeyRef": "sk-test-key-123"});
        let result = extract_channel_api_key(&ch);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "sk-test-key-123");
    }

    #[test]
    fn test_extract_api_key_empty() {
        let ch = serde_json::json!({"apiKeyRef": ""});
        let result = extract_channel_api_key(&ch);
        assert!(result.is_err());
    }

    #[test]
    fn test_extract_api_key_missing() {
        let ch = serde_json::json!({"name": "no-key"});
        let result = extract_channel_api_key(&ch);
        assert!(result.is_err());
    }

    #[test]
    fn test_extract_api_key_null() {
        let ch = serde_json::json!({"apiKeyRef": null});
        let result = extract_channel_api_key(&ch);
        assert!(result.is_err());
    }

    // ── Agent config persistence tests ─────────────────────────────────

    #[test]
    fn test_agent_config_key_format() {
        assert_eq!(
            agent_config_key("ClaudeCode", "direct", "channel_id"),
            "agent.ClaudeCode.direct.channel_id"
        );
        assert_eq!(
            agent_config_key("ClaudeCode", "direct", "model"),
            "agent.ClaudeCode.direct.model"
        );
        assert_eq!(
            agent_config_key("ClaudeCode", "proxy", "model"),
            "agent.ClaudeCode.proxy.model"
        );
        assert_eq!(
            agent_config_key("Cursor", "direct", "channel_id"),
            "agent.Cursor.direct.channel_id"
        );
        assert_eq!(
            agent_config_key("Windsurf", "", "last_mode"),
            "agent.Windsurf.last_mode"
        );
    }

    #[test]
    fn test_agent_config_keys_independent_per_agent_and_mode() {
        let k1 = agent_config_key("ClaudeCode", "direct", "channel_id");
        let k2 = agent_config_key("ClaudeCode", "proxy", "model");
        let k3 = agent_config_key("Cursor", "direct", "channel_id");
        assert_ne!(k1, k2);
        assert_ne!(k1, k3);
        assert_ne!(k2, k3);
    }

    #[test]
    fn test_agent_config_state_serialization() {
        let state = dtos::AgentConfigState {
            mode: Some("direct".into()),
            channel_id: Some("deepseek".into()),
            model: Some("deepseek-v4-pro".into()),
            haiku_model: Some("claude-haiku-4-5".into()),
            sonnet_model: Some("deepseek-v4-pro".into()),
            opus_model: Some("deepseek-v4-pro".into()),
        };
        let json = serde_json::to_string(&state).unwrap();
        let parsed: dtos::AgentConfigState = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.mode.as_deref(), Some("direct"));
        assert_eq!(parsed.channel_id.as_deref(), Some("deepseek"));
        assert_eq!(parsed.model.as_deref(), Some("deepseek-v4-pro"));
    }

    #[test]
    fn test_agent_config_state_empty() {
        let state = dtos::AgentConfigState::default();
        assert!(state.mode.is_none());
        assert!(state.channel_id.is_none());
        assert!(state.model.is_none());
    }
}
