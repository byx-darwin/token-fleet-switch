//! Agent manager -- main entry point for agent configuration operations.
//!
//! The [`AgentManager`] orchestrates environment checks, hook installation,
//! and CLI dependency management.

use crate::{
    AgentConfigError, BinaryCheck, ConfigCheck, EnvCheckResult, NetworkCheck, PermissionCheck,
    Result,
};
use std::path::{Path, PathBuf};
use token_fleet_switch_core::AgentType;

/// Configuration for hook installation.
#[derive(Debug, Clone)]
pub struct InstallConfig {
    /// Whether to install hooks globally (vs per-project).
    pub global: bool,
}

#[allow(clippy::derivable_impls)]
impl Default for InstallConfig {
    fn default() -> Self {
        Self { global: false }
    }
}

/// Result of a hook installation operation.
#[derive(Debug, Clone, serde::Serialize)]
pub struct InstallResult {
    /// The agent type that hooks were installed for.
    pub agent: AgentType,
    /// Whether the installation was successful.
    pub success: bool,
    /// Path to the installed hooks file (if successful).
    pub hooks_path: Option<PathBuf>,
    /// Path to the installed rules file (if successful).
    pub rules_path: Option<PathBuf>,
}

/// Targets for the network connectivity check.
const NETWORK_CHECK_TARGETS: &[&str] = &["api.anthropic.com:443"];

/// Required binary names for the binary check layer.
const REQUIRED_BINARIES: &[&str] = &["tokenless", "rtk"];

/// Main entry point for agent configuration management.
///
/// Provides methods for environment checking, hook installation,
/// and CLI dependency management.
///
/// # Examples
///
/// ```no_run
/// use token_fleet_switch_agent_config::{AgentManager, InstallConfig};
/// use token_fleet_switch_core::AgentType;
/// use std::path::Path;
///
/// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
/// let manager = AgentManager::new();
/// let result = manager.check_environment(AgentType::ClaudeCode).await?;
/// println!("Environment status: {:?}", result.status);
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, Default)]
pub struct AgentManager;

impl AgentManager {
    /// Creates a new [`AgentManager`].
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Checks the environment for a given agent type.
    ///
    /// Performs a four-layer check:
    /// 1. **Binary** -- `tokenless` and `rtk` presence on `PATH`.
    /// 2. **Config** -- Configuration file existence and JSON validity.
    /// 3. **Permission** -- File read, write, and shell execution permissions.
    /// 4. **Network** -- Outbound HTTPS connectivity check.
    ///
    /// Returns an [`EnvCheckResult`] with the aggregated [`CheckStatus`].
    ///
    /// # Errors
    ///
    /// This method does not return errors for individual check failures
    /// (those are reflected in the result fields). It only returns errors
    /// for unexpected I/O or system failures.
    pub async fn check_environment(&self, agent: AgentType) -> Result<EnvCheckResult> {
        let binary = self.check_binaries().await;
        let config = self.check_configs(agent).await;
        let permission = self.check_permissions().await;
        let network = self.check_network().await;

        Ok(EnvCheckResult::new(
            agent, binary, config, permission, network,
        ))
    }

    /// Checks for required binary dependencies on `PATH`.
    async fn check_binaries(&self) -> Vec<BinaryCheck> {
        let mut results = Vec::with_capacity(REQUIRED_BINARIES.len());

        for name in REQUIRED_BINARIES {
            match which::which(name) {
                Ok(path) => {
                    let version = self.try_get_version(&path).await;
                    results.push(BinaryCheck::found(*name, version));
                }
                Err(_) => {
                    results.push(BinaryCheck::not_found(*name));
                }
            }
        }

        results
    }

    /// Checks configuration files for a given agent type.
    async fn check_configs(&self, agent: AgentType) -> Vec<ConfigCheck> {
        let paths = crate::get_config_paths(agent);
        let mut results = Vec::with_capacity(paths.len());

        for path in paths {
            match tokio::fs::read_to_string(&path).await {
                Ok(content) => {
                    let valid_json = serde_json::from_str::<serde_json::Value>(&content).is_ok();
                    results.push(ConfigCheck::existing(path, valid_json));
                }
                Err(_) => {
                    results.push(ConfigCheck::missing(path));
                }
            }
        }

        results
    }

    /// Checks file system permissions.
    ///
    /// Verifies:
    /// - `file_read`: Can read the home directory.
    /// - `file_write`: Can create and remove a directory under home.
    /// - `exec_shell`: A shell binary (`sh`) is available on `PATH`.
    async fn check_permissions(&self) -> Vec<PermissionCheck> {
        let mut results = Vec::with_capacity(3);

        // Resolve home directory
        let home = if let Ok(h) = std::env::var("HOME") {
            PathBuf::from(h)
        } else {
            results.push(PermissionCheck::new("home_directory", false));
            results.push(PermissionCheck::new("file_read", false));
            results.push(PermissionCheck::new("file_write", false));
            results.push(PermissionCheck::new("exec_shell", false));
            return results;
        };

        // File read: can we list the home directory?
        let read_ok = tokio::fs::read_dir(&home).await.is_ok();
        results.push(PermissionCheck::new("file_read", read_ok));

        // File write: can we create and remove a temp directory?
        let tmp = home.join(".tokenfleet-perm-check");
        let write_ok = tokio::fs::create_dir_all(&tmp).await.is_ok();
        if write_ok {
            let _ = tokio::fs::remove_dir(&tmp).await;
        }
        results.push(PermissionCheck::new("file_write", write_ok));

        // Shell execution: is `sh` available?
        let exec_ok = which::which("sh").is_ok();
        results.push(PermissionCheck::new("exec_shell", exec_ok));

        results
    }

    /// Checks network connectivity to known API endpoints.
    async fn check_network(&self) -> Vec<NetworkCheck> {
        let mut results = Vec::with_capacity(NETWORK_CHECK_TARGETS.len());

        for target in NETWORK_CHECK_TARGETS {
            let start = std::time::Instant::now();

            let reachable = tokio::time::timeout(
                std::time::Duration::from_secs(5),
                tokio::net::TcpStream::connect(target),
            )
            .await
            .is_ok_and(|r| r.is_ok());

            let latency_ms = if reachable {
                Some(u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX))
            } else {
                None
            };

            results.push(NetworkCheck {
                target: (*target).into(),
                reachable,
                latency_ms,
            });
        }

        results
    }

    /// Attempts to get the version string from a binary.
    ///
    /// The actual implementation would run `binary --version` and parse the
    /// output. Currently returns `None` as a stub.
    #[allow(clippy::unused_async)]
    async fn try_get_version(&self, _path: &Path) -> Option<String> {
        // TODO: Implement version parsing with tokio::process::Command.
        // Example:
        //   let output = tokio::process::Command::new(path)
        //       .arg("--version")
        //       .output()
        //       .await
        //       .ok()?;
        //   String::from_utf8(output.stdout).ok()
        None
    }

    /// Installs tokenless hooks for a given agent type at the specified path.
    ///
    /// This is a **stub implementation** that validates inputs and checks
    /// for the `tokenless` binary, but does not actually run the installation.
    /// The full implementation requires the `tokenless` binary to be present
    /// and will execute:
    ///
    /// ```text
    /// tokenless init [--global] --agent <agent_arg>
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`AgentConfigError::HookInstallError`] if the project path
    /// does not exist.
    ///
    /// Returns [`AgentConfigError::BinaryNotFound`] if `tokenless` is not
    /// installed.
    #[allow(clippy::unused_async)]
    pub async fn install_hooks(
        &self,
        agent: AgentType,
        project_path: &Path,
        config: &InstallConfig,
    ) -> Result<InstallResult> {
        // Validate the project path exists
        if !project_path.exists() {
            return Err(AgentConfigError::HookInstallError(format!(
                "project path does not exist: {}",
                project_path.display()
            )));
        }

        // Check that tokenless is available
        if which::which("tokenless").is_err() {
            return Err(AgentConfigError::BinaryNotFound(
                "tokenless is not installed. Run download_cli_deps() first.".into(),
            ));
        }

        // Stub: the actual implementation would run
        //   tokenless init [--global] --agent <agent_arg> --cwd <project_path>
        let _ = agent;
        let _ = config;

        Ok(InstallResult {
            agent,
            success: false,
            hooks_path: None,
            rules_path: None,
        })
    }

    /// Downloads required CLI dependencies (`tokenless`, `rtk`).
    ///
    /// This is a **stub implementation**. The real implementation will:
    /// 1. Check if `tokenless` exists and is up-to-date.
    /// 2. Check if `rtk` exists and is up-to-date.
    /// 3. Download missing or outdated binaries from release URLs.
    /// 4. Set executable permissions (`chmod 755`).
    /// 5. Ensure the binary directory is in `PATH`.
    ///
    /// # Errors
    ///
    /// Currently always returns [`AgentConfigError::DepDownloadError`] with
    /// a "not yet implemented" message.
    #[allow(clippy::unused_async)]
    pub async fn download_cli_deps(&self) -> Result<()> {
        Err(AgentConfigError::DepDownloadError(
            "download_cli_deps is not yet implemented".into(),
        ))
    }

    /// Returns the default project root directory for a given agent type.
    ///
    /// This is the directory where the agent stores its configuration and
    /// session data, typically `$HOME/.agent-name/`.
    #[must_use]
    pub fn get_project_root(&self, agent: AgentType) -> Option<PathBuf> {
        let home = std::env::var("HOME").ok()?;
        let home = PathBuf::from(home);
        match agent {
            AgentType::ClaudeCode => Some(home.join(".claude")),
            AgentType::Cursor => Some(home.join(".cursor")),
            AgentType::Windsurf => Some(home.join(".windsurf")),
            AgentType::Cline => Some(home.join(".cline")),
            AgentType::KiloCode => Some(home.join(".kilo-code")),
            AgentType::Antigravity => Some(home.join(".antigravity")),
            AgentType::Augment => Some(home.join(".augment")),
            AgentType::GeminiCli => Some(home.join(".gemini")),
            AgentType::Copilot => Some(home.join(".github-copilot")),
            AgentType::OpenCode => Some(home.join(".opencode")),
            AgentType::Hermes => Some(home.join(".hermes")),
            AgentType::Pi => Some(home.join(".pi")),
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::unwrap_in_result,
    clippy::panic,
    clippy::pedantic
)]
mod tests {
    use super::*;

    // ── AgentManager construction ───────────────────────────────────────

    #[test]
    fn test_agent_manager_new() {
        let mgr = AgentManager::new();
        // Verify it's constructable and Debug-printable
        let _debug = format!("{mgr:?}");
    }

    #[test]
    fn test_agent_manager_default_is_same_as_new() {
        // Default and new() should be equivalent
        let mgr1 = AgentManager::new();
        #[allow(clippy::default_constructed_unit_structs)]
        let mgr2 = AgentManager::default();
        // Both are zero-size types, so this is trivially true
        let _ = (mgr1, mgr2);
    }

    // ── get_project_root tests ──────────────────────────────────────────

    #[test]
    fn test_get_project_root_claude_code() {
        let mgr = AgentManager::new();
        let home = std::env::var("HOME").unwrap();
        let expected = PathBuf::from(&home).join(".claude");
        assert_eq!(mgr.get_project_root(AgentType::ClaudeCode), Some(expected));
    }

    #[test]
    fn test_get_project_root_cursor() {
        let mgr = AgentManager::new();
        let home = std::env::var("HOME").unwrap();
        let expected = PathBuf::from(&home).join(".cursor");
        assert_eq!(mgr.get_project_root(AgentType::Cursor), Some(expected));
    }

    #[test]
    fn test_get_project_root_windsurf() {
        let mgr = AgentManager::new();
        let home = std::env::var("HOME").unwrap();
        let expected = PathBuf::from(&home).join(".windsurf");
        assert_eq!(mgr.get_project_root(AgentType::Windsurf), Some(expected));
    }

    #[test]
    fn test_get_project_root_cline() {
        let mgr = AgentManager::new();
        let home = std::env::var("HOME").unwrap();
        let expected = PathBuf::from(&home).join(".cline");
        assert_eq!(mgr.get_project_root(AgentType::Cline), Some(expected));
    }

    #[test]
    fn test_get_project_root_kilo_code() {
        let mgr = AgentManager::new();
        let home = std::env::var("HOME").unwrap();
        let expected = PathBuf::from(&home).join(".kilo-code");
        assert_eq!(mgr.get_project_root(AgentType::KiloCode), Some(expected));
    }

    #[test]
    fn test_get_project_root_antigravity() {
        let mgr = AgentManager::new();
        let home = std::env::var("HOME").unwrap();
        let expected = PathBuf::from(&home).join(".antigravity");
        assert_eq!(mgr.get_project_root(AgentType::Antigravity), Some(expected));
    }

    #[test]
    fn test_get_project_root_augment() {
        let mgr = AgentManager::new();
        let home = std::env::var("HOME").unwrap();
        let expected = PathBuf::from(&home).join(".augment");
        assert_eq!(mgr.get_project_root(AgentType::Augment), Some(expected));
    }

    #[test]
    fn test_get_project_root_gemini_cli() {
        let mgr = AgentManager::new();
        let home = std::env::var("HOME").unwrap();
        let expected = PathBuf::from(&home).join(".gemini");
        assert_eq!(mgr.get_project_root(AgentType::GeminiCli), Some(expected));
    }

    #[test]
    fn test_get_project_root_copilot() {
        let mgr = AgentManager::new();
        let home = std::env::var("HOME").unwrap();
        let expected = PathBuf::from(&home).join(".github-copilot");
        assert_eq!(mgr.get_project_root(AgentType::Copilot), Some(expected));
    }

    #[test]
    fn test_get_project_root_opencode() {
        let mgr = AgentManager::new();
        let home = std::env::var("HOME").unwrap();
        let expected = PathBuf::from(&home).join(".opencode");
        assert_eq!(mgr.get_project_root(AgentType::OpenCode), Some(expected));
    }

    #[test]
    fn test_get_project_root_hermes() {
        let mgr = AgentManager::new();
        let home = std::env::var("HOME").unwrap();
        let expected = PathBuf::from(&home).join(".hermes");
        assert_eq!(mgr.get_project_root(AgentType::Hermes), Some(expected));
    }

    #[test]
    fn test_get_project_root_pi() {
        let mgr = AgentManager::new();
        let home = std::env::var("HOME").unwrap();
        let expected = PathBuf::from(&home).join(".pi");
        assert_eq!(mgr.get_project_root(AgentType::Pi), Some(expected));
    }

    // ── complete coverage of all agent types ────────────────────────────

    #[test]
    fn test_get_project_root_all_agents_non_empty() {
        let mgr = AgentManager::new();
        let agents = [
            AgentType::ClaudeCode,
            AgentType::Cursor,
            AgentType::Windsurf,
            AgentType::Cline,
            AgentType::KiloCode,
            AgentType::Antigravity,
            AgentType::Augment,
            AgentType::GeminiCli,
            AgentType::Copilot,
            AgentType::OpenCode,
            AgentType::Hermes,
            AgentType::Pi,
        ];
        for agent in &agents {
            let root = mgr.get_project_root(*agent);
            assert!(
                root.is_some(),
                "get_project_root returned None for {agent:?}"
            );
        }
    }

    #[test]
    fn test_get_project_root_agent_uniqueness() {
        let mgr = AgentManager::new();
        let agents = [
            AgentType::ClaudeCode,
            AgentType::Cursor,
            AgentType::Windsurf,
            AgentType::Cline,
            AgentType::KiloCode,
            AgentType::Antigravity,
            AgentType::Augment,
            AgentType::GeminiCli,
            AgentType::Copilot,
            AgentType::OpenCode,
            AgentType::Hermes,
            AgentType::Pi,
        ];
        for i in 0..agents.len() {
            for j in (i + 1)..agents.len() {
                let root_i = mgr.get_project_root(agents[i]).unwrap();
                let root_j = mgr.get_project_root(agents[j]).unwrap();
                assert_ne!(
                    root_i, root_j,
                    "agents {:?} and {:?} share the same project root: {root_i:?}",
                    agents[i], agents[j]
                );
            }
        }
    }

    // ── install_hooks stub tests ────────────────────────────────────────

    #[tokio::test]
    async fn test_install_hooks_missing_path() {
        let mgr = AgentManager::new();
        let result = mgr
            .install_hooks(
                AgentType::ClaudeCode,
                Path::new("/nonexistent/path/for/testing/12345"),
                &InstallConfig::default(),
            )
            .await;
        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        assert!(err.contains("does not exist"));
    }

    #[tokio::test]
    async fn test_install_hooks_with_global_flag() {
        let mgr = AgentManager::new();
        // Use a path that exists (e.g., /tmp) to bypass the existence check
        let result = mgr
            .install_hooks(
                AgentType::Cursor,
                Path::new("/tmp"),
                &InstallConfig { global: true },
            )
            .await;
        // The result depends on whether tokenless is installed.
        // If tokenless is on PATH, the stub returns success=false.
        // If not, it returns BinaryNotFound error.
        match result {
            Ok(install_result) => {
                assert!(!install_result.success);
                assert_eq!(install_result.agent, AgentType::Cursor);
                assert!(install_result.hooks_path.is_none());
                assert!(install_result.rules_path.is_none());
            }
            Err(e) => {
                assert!(e.to_string().contains("tokenless"));
            }
        }
    }

    // ── download_cli_deps stub test ─────────────────────────────────────

    #[tokio::test]
    async fn test_download_cli_deps_stub() {
        let mgr = AgentManager::new();
        let result = mgr.download_cli_deps().await;
        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        assert!(err.contains("not yet implemented"));
    }

    // ── InstallConfig tests ─────────────────────────────────────────────

    #[test]
    fn test_install_config_default() {
        let config = InstallConfig::default();
        assert!(!config.global);
    }

    #[test]
    fn test_install_config_global_true() {
        let config = InstallConfig { global: true };
        assert!(config.global);
    }

    // ── InstallResult tests ─────────────────────────────────────────────

    #[test]
    fn test_install_result_failure() {
        let result = InstallResult {
            agent: AgentType::ClaudeCode,
            success: false,
            hooks_path: None,
            rules_path: None,
        };
        assert!(!result.success);
        assert!(result.hooks_path.is_none());
        assert!(result.rules_path.is_none());
    }

    #[test]
    fn test_install_result_success() {
        let hooks = PathBuf::from("/home/user/.claude/hooks.json");
        let result = InstallResult {
            agent: AgentType::ClaudeCode,
            success: true,
            hooks_path: Some(hooks.clone()),
            rules_path: None,
        };
        assert!(result.success);
        assert_eq!(result.hooks_path, Some(hooks));
        assert!(result.rules_path.is_none());
    }

    // ── integration: check_environment runs all layers ──────────────────

    #[tokio::test]
    async fn test_check_environment_runs_all_layers() {
        let mgr = AgentManager::new();
        let result = mgr.check_environment(AgentType::ClaudeCode).await;

        match result {
            Ok(env) => {
                assert_eq!(env.agent, AgentType::ClaudeCode);
                // Binary layer should have 2 entries
                assert_eq!(env.binary.len(), 2);
                // Config layer should have entries for Claude Code
                assert!(!env.config.is_empty());
                // Permission layer should have 3 entries
                assert_eq!(env.permission.len(), 3);
                // Network layer should have 1 entry
                assert_eq!(env.network.len(), 1);
                // Status should be one of the defined variants
                assert!(matches!(
                    env.status,
                    crate::CheckStatus::Ready
                        | crate::CheckStatus::Partial
                        | crate::CheckStatus::NotReady
                ));
            }
            Err(e) => {
                // Network or I/O errors are acceptable in some environments
                let msg = e.to_string();
                assert!(
                    msg.contains("network") || msg.contains("io") || msg.contains("permission"),
                    "unexpected error: {msg}"
                );
            }
        }
    }

    // ── binary check returns expected names ─────────────────────────────

    #[tokio::test]
    async fn test_check_binaries_has_correct_names() {
        let mgr = AgentManager::new();
        // Access the private method via check_environment
        let result = mgr.check_environment(AgentType::ClaudeCode).await;
        if let Ok(env) = result {
            let names: Vec<&str> = env.binary.iter().map(|b| b.name.as_str()).collect();
            assert!(names.contains(&"tokenless"));
            assert!(names.contains(&"rtk"));
        }
    }

    // ── AgentConfigError display ────────────────────────────────────────

    #[test]
    fn test_agent_config_error_display() {
        let err = AgentConfigError::BinaryNotFound("test-bin".into());
        assert!(err.to_string().contains("test-bin"));

        let err = AgentConfigError::HookInstallError("failed".into());
        assert!(err.to_string().contains("failed"));

        let err = AgentConfigError::DepDownloadError("not ready".into());
        assert!(err.to_string().contains("not ready"));
    }
}
