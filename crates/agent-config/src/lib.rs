//! Agent configuration management for `TokenFleet` Switch.
//!
//! Provides environment checking, hook installation, and CLI dependency
//! management for AI coding agents (Claude Code, Cursor, Windsurf, etc.).
//!
//! # Architecture
//!
//! The module performs a four-layer environment check:
//! 1. **Binary** -- Verifies `tokenless` and `rtk` are on `PATH`.
//! 2. **Config** -- Checks that agent-specific config files exist and are valid JSON.
//! 3. **Permission** -- Verifies file read, write, and shell execution permissions.
//! 4. **Network** -- Checks outbound HTTPS connectivity.
//!
//! The [`AgentManager`] struct is the main entry point. Use [`install_hooks`]
//! and [`download_cli_deps`] for initial setup (currently stub implementations).

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

mod claude_config;
pub mod codex_config;
mod config_paths;
mod manager;
pub mod version_check;

use std::path::PathBuf;

pub use claude_config::{
    ClaudeConfigMode, ClaudeConfigResponse, ClaudeSettingsError, generate_auth_token,
    read_claude_settings, write_claude_settings,
};
pub use config_paths::get_config_paths;
pub use manager::{AgentManager, DevToolInfo, InstallConfig, InstallResult, ToolVersionStatus};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use token_fleet_switch_core::AgentType;

/// Error type for agent configuration operations.
#[derive(Debug, Error)]
pub enum AgentConfigError {
    /// A required binary was not found on `PATH`.
    #[error("binary not found: {0}")]
    BinaryNotFound(String),

    /// A configuration file is invalid or missing.
    #[error("config error for {path}: {message}")]
    ConfigError {
        /// Path to the config file.
        path: PathBuf,
        /// Error message.
        message: String,
    },

    /// Permission check failed.
    #[error("permission denied: {0}")]
    PermissionDenied(String),

    /// Network connectivity check failed.
    #[error("network error: {0}")]
    NetworkError(String),

    /// I/O error.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    /// Hook installation failed.
    #[error("hook installation failed: {0}")]
    HookInstallError(String),

    /// CLI dependency download failed.
    #[error("dependency download failed: {0}")]
    DepDownloadError(String),
}

/// Result type alias for agent configuration operations.
pub type Result<T> = std::result::Result<T, AgentConfigError>;

/// Overall environment check status aggregated from all four layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CheckStatus {
    /// All four check layers passed -- system is fully ready.
    Ready,
    /// At least one but not all layers passed -- system is partially functional.
    Partial,
    /// No layers passed -- system is not ready.
    NotReady,
}

impl CheckStatus {
    /// Returns `true` if the status is [`CheckStatus::Ready`].
    #[must_use]
    pub fn is_ready(self) -> bool {
        matches!(self, Self::Ready)
    }
}

/// Result of a binary presence check on `PATH`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinaryCheck {
    /// Binary name (e.g. `"tokenless"`, `"rtk"`).
    pub name: String,
    /// Whether the binary was found on `PATH`.
    pub installed: bool,
    /// Version string if the binary was found and queried.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

impl BinaryCheck {
    /// Creates a new [`BinaryCheck`] for a binary that was not found.
    #[must_use]
    pub fn not_found(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            installed: false,
            version: None,
        }
    }

    /// Creates a new [`BinaryCheck`] for a binary that was found.
    #[must_use]
    pub fn found(name: impl Into<String>, version: Option<String>) -> Self {
        Self {
            name: name.into(),
            installed: true,
            version,
        }
    }
}

/// Result of a configuration file check.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigCheck {
    /// Path to the configuration file.
    pub path: PathBuf,
    /// Whether the file exists on disk.
    pub exists: bool,
    /// Whether the file contains valid JSON (only meaningful when `exists` is `true`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valid_json: Option<bool>,
}

impl ConfigCheck {
    /// Creates a new [`ConfigCheck`] for a missing config file.
    #[must_use]
    pub fn missing(path: PathBuf) -> Self {
        Self {
            path,
            exists: false,
            valid_json: None,
        }
    }

    /// Creates a new [`ConfigCheck`] for an existing config file.
    #[must_use]
    pub fn existing(path: PathBuf, valid_json: bool) -> Self {
        Self {
            path,
            exists: true,
            valid_json: Some(valid_json),
        }
    }
}

/// Result of a permission check.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionCheck {
    /// Permission name (e.g. `"file_read"`, `"file_write"`, `"exec_shell"`).
    pub name: String,
    /// Whether the permission is granted.
    pub granted: bool,
}

impl PermissionCheck {
    /// Creates a new [`PermissionCheck`].
    #[must_use]
    pub fn new(name: impl Into<String>, granted: bool) -> Self {
        Self {
            name: name.into(),
            granted,
        }
    }
}

/// Result of a network connectivity check.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkCheck {
    /// Target host or URL checked.
    pub target: String,
    /// Whether the target was reachable.
    pub reachable: bool,
    /// Latency in milliseconds (only meaningful when `reachable` is `true`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<u64>,
}

impl NetworkCheck {
    /// Creates a new [`NetworkCheck`] for an unreachable target.
    #[must_use]
    pub fn unreachable(target: impl Into<String>) -> Self {
        Self {
            target: target.into(),
            reachable: false,
            latency_ms: None,
        }
    }

    /// Creates a new [`NetworkCheck`] for a reachable target.
    #[must_use]
    pub fn reachable(target: impl Into<String>, latency_ms: u64) -> Self {
        Self {
            target: target.into(),
            reachable: true,
            latency_ms: Some(latency_ms),
        }
    }
}

/// Full result of an environment check for a given agent type.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvCheckResult {
    /// The agent type that was checked.
    pub agent: AgentType,
    /// Overall status aggregated from all check layers.
    pub status: CheckStatus,
    /// Binary check results.
    pub binary: Vec<BinaryCheck>,
    /// Configuration file check results.
    pub config: Vec<ConfigCheck>,
    /// Permission check results.
    pub permission: Vec<PermissionCheck>,
    /// Network check results.
    pub network: Vec<NetworkCheck>,
}

impl EnvCheckResult {
    /// Creates a new [`EnvCheckResult`] and automatically computes the
    /// overall [`CheckStatus`] via [`aggregate_status`].
    #[must_use]
    pub fn new(
        agent: AgentType,
        binary: Vec<BinaryCheck>,
        config: Vec<ConfigCheck>,
        permission: Vec<PermissionCheck>,
        network: Vec<NetworkCheck>,
    ) -> Self {
        let status = aggregate_status(&binary, &config, &permission, &network);
        Self {
            agent,
            status,
            binary,
            config,
            permission,
            network,
        }
    }
}

/// Aggregates the results of all four check layers into a single [`CheckStatus`].
///
/// # Rules
///
/// - [`CheckStatus::Ready`]: all four layers pass (all binaries installed, all configs exist and
///   valid, all permissions granted, at least one network target reachable).
/// - [`CheckStatus::Partial`]: at least one layer passes, but not all four.
/// - [`CheckStatus::NotReady`]: zero layers pass.
///
/// # Layer pass criteria
///
/// | Layer      | Criterion                                            |
/// |------------|------------------------------------------------------|
/// | Binary     | All checked binaries are marked `installed`.         |
/// | Config     | All config paths exist and contain valid JSON.       |
/// | Permission | All permissions are marked `granted`.                |
/// | Network    | At least one checked target is `reachable`.          |
#[must_use]
pub fn aggregate_status(
    binary: &[BinaryCheck],
    config: &[ConfigCheck],
    permission: &[PermissionCheck],
    network: &[NetworkCheck],
) -> CheckStatus {
    let binary_ok = !binary.is_empty() && binary.iter().all(|b| b.installed);
    let config_ok = !config.is_empty()
        && config
            .iter()
            .all(|c| c.exists && c.valid_json.unwrap_or(false));
    let permission_ok = !permission.is_empty() && permission.iter().all(|p| p.granted);
    let network_ok = !network.is_empty() && network.iter().any(|n| n.reachable);

    let layers_passed = [binary_ok, config_ok, permission_ok, network_ok];
    let count = layers_passed.iter().filter(|&&x| x).count();

    match count {
        0 => CheckStatus::NotReady,
        4 => CheckStatus::Ready,
        _ => CheckStatus::Partial,
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::unwrap_in_result,
    clippy::panic,
    clippy::pedantic,
    reason = "test module relaxes production lint strictness"
)]
mod tests {
    use super::*;

    // ── aggregate_status tests ──────────────────────────────────────────

    #[test]
    fn test_aggregate_status_all_ready() {
        let binary = vec![
            BinaryCheck::found("tokenless", None),
            BinaryCheck::found("rtk", None),
        ];
        let config = vec![ConfigCheck::existing(PathBuf::from("/test.json"), true)];
        let permission = vec![
            PermissionCheck::new("file_read", true),
            PermissionCheck::new("file_write", true),
            PermissionCheck::new("exec_shell", true),
        ];
        let network = vec![NetworkCheck::reachable("api.example.com", 50)];

        assert_eq!(
            aggregate_status(&binary, &config, &permission, &network),
            CheckStatus::Ready
        );
    }

    #[test]
    fn test_aggregate_status_all_not_ready() {
        let binary = vec![
            BinaryCheck::not_found("tokenless"),
            BinaryCheck::not_found("rtk"),
        ];
        let config = vec![ConfigCheck::missing(PathBuf::from("/missing.json"))];
        let permission = vec![PermissionCheck::new("file_read", false)];
        let network = vec![NetworkCheck::unreachable("api.example.com")];

        assert_eq!(
            aggregate_status(&binary, &config, &permission, &network),
            CheckStatus::NotReady
        );
    }

    #[test]
    fn test_aggregate_status_partial_binary_only() {
        // Only binary layer passes
        let binary = vec![
            BinaryCheck::found("tokenless", None),
            BinaryCheck::found("rtk", None),
        ];
        let config = vec![ConfigCheck::missing(PathBuf::from("/missing.json"))];
        let permission = vec![PermissionCheck::new("file_read", false)];
        let network = vec![NetworkCheck::unreachable("api.example.com")];

        assert_eq!(
            aggregate_status(&binary, &config, &permission, &network),
            CheckStatus::Partial
        );
    }

    #[test]
    fn test_aggregate_status_partial_two_layers() {
        // Binary + Config pass, Permission + Network fail
        let binary = vec![
            BinaryCheck::found("tokenless", None),
            BinaryCheck::found("rtk", None),
        ];
        let config = vec![ConfigCheck::existing(PathBuf::from("/ok.json"), true)];
        let permission = vec![PermissionCheck::new("file_read", false)];
        let network = vec![NetworkCheck::unreachable("api.example.com")];

        assert_eq!(
            aggregate_status(&binary, &config, &permission, &network),
            CheckStatus::Partial
        );
    }

    #[test]
    fn test_aggregate_status_partial_three_layers() {
        let binary = vec![
            BinaryCheck::found("tokenless", None),
            BinaryCheck::found("rtk", None),
        ];
        let config = vec![ConfigCheck::existing(PathBuf::from("/ok.json"), true)];
        let permission = vec![
            PermissionCheck::new("file_read", true),
            PermissionCheck::new("file_write", true),
        ];
        let network = vec![NetworkCheck::unreachable("api.example.com")];

        assert_eq!(
            aggregate_status(&binary, &config, &permission, &network),
            CheckStatus::Partial
        );
    }

    #[test]
    fn test_aggregate_status_empty_layers_not_ready() {
        assert_eq!(aggregate_status(&[], &[], &[], &[]), CheckStatus::NotReady);
    }

    #[test]
    fn test_aggregate_status_single_missing_binary_not_ready() {
        // One binary missing makes the whole binary layer fail
        let binary = vec![
            BinaryCheck::found("tokenless", None),
            BinaryCheck::not_found("rtk"),
        ];
        let config = vec![ConfigCheck::existing(PathBuf::from("/ok.json"), true)];
        let permission = vec![PermissionCheck::new("file_read", true)];
        let network = vec![NetworkCheck::reachable("api.example.com", 50)];

        // Binary fails, but config+permission+network pass = 3 layers pass
        assert_eq!(
            aggregate_status(&binary, &config, &permission, &network),
            CheckStatus::Partial
        );
    }

    #[test]
    fn test_aggregate_status_config_invalid_json_fails_layer() {
        let binary = vec![
            BinaryCheck::found("tokenless", None),
            BinaryCheck::found("rtk", None),
        ];
        // Config exists but JSON is invalid
        let config = vec![ConfigCheck::existing(PathBuf::from("/bad.json"), false)];
        let permission = vec![
            PermissionCheck::new("file_read", true),
            PermissionCheck::new("file_write", true),
            PermissionCheck::new("exec_shell", true),
        ];
        let network = vec![NetworkCheck::reachable("api.example.com", 50)];

        // Config layer fails (invalid JSON) = 3 layers pass
        assert_eq!(
            aggregate_status(&binary, &config, &permission, &network),
            CheckStatus::Partial
        );
    }

    #[test]
    fn test_aggregate_status_network_any_reachable() {
        // One network target reachable, one not -- layer should pass
        let binary = vec![
            BinaryCheck::found("tokenless", None),
            BinaryCheck::found("rtk", None),
        ];
        let config = vec![ConfigCheck::existing(PathBuf::from("/ok.json"), true)];
        let permission = vec![
            PermissionCheck::new("file_read", true),
            PermissionCheck::new("file_write", true),
            PermissionCheck::new("exec_shell", true),
        ];
        let network = vec![
            NetworkCheck::reachable("api.example.com", 50),
            NetworkCheck::unreachable("offline.example.com"),
        ];

        assert_eq!(
            aggregate_status(&binary, &config, &permission, &network),
            CheckStatus::Ready
        );
    }

    // ── CheckStatus tests ───────────────────────────────────────────────

    #[test]
    fn test_check_status_is_ready() {
        assert!(CheckStatus::Ready.is_ready());
        assert!(!CheckStatus::Partial.is_ready());
        assert!(!CheckStatus::NotReady.is_ready());
    }

    // ── BinaryCheck tests ───────────────────────────────────────────────

    #[test]
    fn test_binary_check_not_found() {
        let check = BinaryCheck::not_found("tokenless");
        assert_eq!(check.name, "tokenless");
        assert!(!check.installed);
        assert!(check.version.is_none());
    }

    #[test]
    fn test_binary_check_found_without_version() {
        let check = BinaryCheck::found("rtk", None);
        assert_eq!(check.name, "rtk");
        assert!(check.installed);
        assert!(check.version.is_none());
    }

    #[test]
    fn test_binary_check_found_with_version() {
        let check = BinaryCheck::found("rtk", Some("0.1.0".into()));
        assert_eq!(check.name, "rtk");
        assert!(check.installed);
        assert_eq!(check.version, Some("0.1.0".into()));
    }

    // ── ConfigCheck tests ───────────────────────────────────────────────

    #[test]
    fn test_config_check_missing() {
        let check = ConfigCheck::missing(PathBuf::from("/tmp/config.json"));
        assert!(!check.exists);
        assert!(check.valid_json.is_none());
        assert!(check.path.to_string_lossy().contains("config.json"));
    }

    #[test]
    fn test_config_check_existing_valid() {
        let check = ConfigCheck::existing(PathBuf::from("/tmp/config.json"), true);
        assert!(check.exists);
        assert_eq!(check.valid_json, Some(true));
    }

    #[test]
    fn test_config_check_existing_invalid() {
        let check = ConfigCheck::existing(PathBuf::from("/tmp/bad.json"), false);
        assert!(check.exists);
        assert_eq!(check.valid_json, Some(false));
    }

    // ── PermissionCheck tests ───────────────────────────────────────────

    #[test]
    fn test_permission_check_granted() {
        let check = PermissionCheck::new("file_read", true);
        assert_eq!(check.name, "file_read");
        assert!(check.granted);
    }

    #[test]
    fn test_permission_check_denied() {
        let check = PermissionCheck::new("exec_shell", false);
        assert_eq!(check.name, "exec_shell");
        assert!(!check.granted);
    }

    // ── NetworkCheck tests ──────────────────────────────────────────────

    #[test]
    fn test_network_check_unreachable() {
        let check = NetworkCheck::unreachable("offline.example.com");
        assert_eq!(check.target, "offline.example.com");
        assert!(!check.reachable);
        assert!(check.latency_ms.is_none());
    }

    #[test]
    fn test_network_check_reachable() {
        let check = NetworkCheck::reachable("api.example.com", 42);
        assert_eq!(check.target, "api.example.com");
        assert!(check.reachable);
        assert_eq!(check.latency_ms, Some(42));
    }

    // ── EnvCheckResult tests ────────────────────────────────────────────

    #[test]
    fn test_env_check_result_auto_computes_status_ready() {
        let result = EnvCheckResult::new(
            AgentType::ClaudeCode,
            vec![
                BinaryCheck::found("tokenless", None),
                BinaryCheck::found("rtk", None),
            ],
            vec![ConfigCheck::existing(PathBuf::from("/test.json"), true)],
            vec![
                PermissionCheck::new("file_read", true),
                PermissionCheck::new("file_write", true),
                PermissionCheck::new("exec_shell", true),
            ],
            vec![NetworkCheck::reachable("api.example.com", 42)],
        );
        assert_eq!(result.status, CheckStatus::Ready);
        assert_eq!(result.agent, AgentType::ClaudeCode);
        assert_eq!(result.binary.len(), 2);
    }

    #[test]
    fn test_env_check_result_from_no_checks_is_not_ready() {
        let result = EnvCheckResult::new(AgentType::ClaudeCode, vec![], vec![], vec![], vec![]);
        assert_eq!(result.status, CheckStatus::NotReady);
    }

    // ── Serialization tests ─────────────────────────────────────────────

    #[test]
    fn test_check_status_serialization() {
        assert_eq!(
            serde_json::to_string(&CheckStatus::Ready).unwrap(),
            r#""Ready""#
        );
        assert_eq!(
            serde_json::to_string(&CheckStatus::Partial).unwrap(),
            r#""Partial""#
        );
        assert_eq!(
            serde_json::to_string(&CheckStatus::NotReady).unwrap(),
            r#""NotReady""#
        );
    }

    #[test]
    fn test_env_check_result_roundtrip() {
        let result = EnvCheckResult::new(
            AgentType::Cursor,
            vec![BinaryCheck::found("tokenless", Some("1.0".into()))],
            vec![ConfigCheck::existing(PathBuf::from("/test.json"), true)],
            vec![PermissionCheck::new("file_read", true)],
            vec![NetworkCheck::reachable("api.example.com", 42)],
        );
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("Cursor"));
        assert!(json.contains("Ready"));
        assert!(json.contains("tokenless"));
        assert!(json.contains("1.0"));

        let deserialized: EnvCheckResult = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.status, result.status);
        assert_eq!(deserialized.agent, result.agent);
        assert_eq!(deserialized.binary.len(), result.binary.len());
    }

    #[test]
    fn test_binary_check_skips_none_version_in_json() {
        let check = BinaryCheck::found("rtk", None);
        let json = serde_json::to_string(&check).unwrap();
        // version should not appear in JSON when None
        assert!(!json.contains("version"));
    }
}
