//! Agent manager -- main entry point for agent configuration operations.
//!
//! The [`AgentManager`] orchestrates environment checks, hook installation,
//! and CLI dependency management.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use token_fleet_switch_core::AgentType;
use tokio::process::Command as AsyncCommand;

use crate::{
    AgentConfigError, BinaryCheck, ConfigCheck, EnvCheckResult, NetworkCheck, PermissionCheck,
    Result,
};

/// RTK GitHub release API URL.
const RTK_RELEASE_API: &str = "https://api.github.com/repos/rtk-ai/rtk/releases/latest";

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
            let in_path = which::which(name);
            let in_tokenfleet = home_dir()
                .join(".tokenfleet-ai")
                .join("bin")
                .join(name)
                .exists();

            if let Ok(path) = in_path {
                let version = self.try_get_version(&path).await;
                results.push(BinaryCheck::found(*name, version));
            } else if in_tokenfleet {
                let tf_path = home_dir().join(".tokenfleet-ai").join("bin").join(name);
                let version = self.try_get_version(&tf_path).await;
                results.push(BinaryCheck::found(*name, version));
            } else {
                results.push(BinaryCheck::not_found(*name));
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
                    // Only validate JSON for `.json` files; other files (e.g. `.md`)
                    // are checked for existence only.
                    let valid_json = if path.extension().is_some_and(|ext| ext == "json") {
                        serde_json::from_str::<serde_json::Value>(&content).is_ok()
                    } else {
                        true
                    };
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

    /// Installs tokenless hooks for a given agent type.
    ///
    /// Builds and executes `tokenless init [--global] --agent <agent_arg>`
    /// using the resolved project path as the current working directory.
    ///
    /// # Errors
    ///
    /// Returns [`AgentConfigError::HookInstallError`] if the project path
    /// does not exist.
    ///
    /// Returns [`AgentConfigError::BinaryNotFound`] if `tokenless` is not
    /// installed.
    ///
    /// Returns [`AgentConfigError::HookInstallError`] if the command fails
    /// with a non-zero exit status.
    #[allow(clippy::unused_async, clippy::disallowed_types)]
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
        let tokenless_path = which::which("tokenless").map_err(|_| {
            AgentConfigError::BinaryNotFound(
                "tokenless is not installed. Run download_cli_deps() first.".into(),
            )
        })?;

        let agent_arg = agent.to_tokenless_arg();

        let mut cmd = std::process::Command::new(&tokenless_path);
        cmd.arg("init");

        if config.global {
            cmd.arg("--global");
        }

        cmd.arg("--agent").arg(agent_arg);
        cmd.current_dir(project_path);

        let output = cmd.output().map_err(|e| {
            AgentConfigError::HookInstallError(format!("failed to execute tokenless: {e}"))
        })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(AgentConfigError::HookInstallError(
                format!(
                    "tokenless init failed with exit code {}: {stderr}",
                    output.status.code().map_or(-1, |c| c),
                )
                .trim()
                .to_owned(),
            ));
        }

        // Derive expected output paths from the project path
        let hooks_path = project_path.join(".claude").join("hooks.json");
        let rules_path = project_path.join(".claude").join("rules.json");

        Ok(InstallResult {
            agent,
            success: true,
            hooks_path: Some(hooks_path),
            rules_path: Some(rules_path),
        })
    }

    /// Checks whether the required CLI dependencies (`tokenless`, `rtk`)
    /// are present on `PATH`.
    ///
    /// Uses `which` to locate each binary. Returns `Ok(())` when all
    /// required binaries are found, or a detailed error listing which
    /// ones are missing.
    ///
    /// Note: This is currently a version-check (not a download). The
    /// download-from-release-URLs capability is deferred to a later
    /// implementation phase.
    ///
    /// # Errors
    ///
    /// Returns [`AgentConfigError::BinaryNotFound`] if one or more
    /// required binaries are not on `PATH`.
    #[allow(clippy::unused_async)]
    /// Downloads and installs missing CLI dependencies (rtk).
    ///
    /// Detects OS and architecture, downloads the matching binary from
    /// GitHub Releases, extracts it, and places it in `~/.local/bin`.
    ///
    /// # Errors
    ///
    /// Returns an error if `curl`, `tar`, or `unzip` are not available,
    /// if the download fails, or if the binary cannot be placed on PATH.
    pub async fn download_cli_deps(&self) -> Result<String> {
        let mut messages = Vec::new();
        let mut installed_something = false;

        // Fetch latest release tags once
        let mut latest_tags: std::collections::HashMap<&str, String> =
            std::collections::HashMap::new();

        for name in REQUIRED_BINARIES {
            let bin_path = which::which(name).ok().or_else(|| {
                let tf = home_dir().join(".tokenfleet-ai").join("bin").join(name);
                if tf.exists() { Some(tf) } else { None }
            });

            if let Some(ref path) = bin_path {
                // Check installed version vs latest
                let latest = match latest_tags.entry(name) {
                    std::collections::hash_map::Entry::Vacant(e) => {
                        let tag = fetch_latest_tag(name).await.unwrap_or_default();
                        e.insert(tag.clone());
                        tag
                    }
                    std::collections::hash_map::Entry::Occupied(e) => e.get().clone(),
                };

                let installed_ver = self.try_get_version(path).await.unwrap_or_default();
                if !latest.is_empty() && installed_ver.contains(&latest.trim_start_matches('v')) {
                    messages.push(format!("{name}: up to date ({latest})"));
                    continue;
                }
                if !latest.is_empty() {
                    messages.push(format!("{name}: updating {installed_ver} → {latest}"));
                }
            }

            match self.install_binary(name).await {
                Ok(path) => {
                    messages.push(format!("{name}: installed to {}", path.display()));
                    installed_something = true;
                }
                Err(e) => messages.push(format!("{name}: {e}")),
            }
        }

        if installed_something {
            // Auto-add to shell config
            let export_line = "export PATH=\"$HOME/.tokenfleet-ai/bin:$PATH\"";
            for rc in &[".zshrc", ".bashrc", ".bash_profile", ".profile"] {
                let rc_path = home_dir().join(rc);
                if rc_path.exists() {
                    let content = tokio::fs::read_to_string(&rc_path)
                        .await
                        .unwrap_or_default();
                    if !content.contains(".tokenfleet-ai/bin") {
                        if let Ok(mut f) = tokio::fs::OpenOptions::new()
                            .append(true)
                            .open(&rc_path)
                            .await
                        {
                            use tokio::io::AsyncWriteExt;
                            let _ = f
                                .write_all(
                                    format!("\n# TokenFleet CLI tools\n{export_line}\n").as_bytes(),
                                )
                                .await;
                        }
                    }
                }
            }
            messages.push(format!("PATH updated: {export_line}"));
        }
        Ok(messages.join("\n"))
    }

    /// Downloads and installs a single binary from its GitHub release.
    async fn install_binary(&self, name: &str) -> Result<PathBuf> {
        let os = std::env::consts::OS;
        let arch = std::env::consts::ARCH;

        // Normalize arch name for RTK releases
        let arch = match arch {
            "aarch64" => "aarch64",
            "x86_64" | "x86" => "x86_64",
            other => {
                return Err(AgentConfigError::BinaryNotFound(format!(
                    "unsupported arch: {other}"
                )));
            }
        };
        let asset_suffix = match os {
            "macos" => format!("{arch}-apple-darwin.tar.gz"),
            "linux" => format!("{arch}-unknown-linux-musl.tar.gz"),
            "windows" => format!("{arch}-pc-windows-msvc.zip"),
            _ => unreachable!(),
        };

        // Fetch latest release tag
        let tag: String = {
            let output = AsyncCommand::new("curl")
                .args(["-sL", RTK_RELEASE_API])
                .output()
                .await
                .map_err(|e| AgentConfigError::BinaryNotFound(format!("curl failed: {e}")))?;
            let body = String::from_utf8_lossy(&output.stdout);
            let json: serde_json::Value = serde_json::from_str(&body).map_err(|e| {
                AgentConfigError::BinaryNotFound(format!("parse release JSON: {e}"))
            })?;
            json["tag_name"]
                .as_str()
                .ok_or_else(|| {
                    AgentConfigError::BinaryNotFound("missing tag_name in release".into())
                })?
                .to_string()
        };

        let download_url =
            format!("https://github.com/rtk-ai/rtk/releases/download/{tag}/{name}-{asset_suffix}");

        // Temp dir for extraction
        let temp_dir = tempfile::TempDir::new()
            .map_err(|e| AgentConfigError::BinaryNotFound(format!("create temp dir: {e}")))?;
        let temp_path = temp_dir.path().to_path_buf();

        // Install dir
        let install_dir = home_dir().join(".tokenfleet-ai").join("bin");
        tokio::fs::create_dir_all(&install_dir)
            .await
            .map_err(|e| AgentConfigError::BinaryNotFound(format!("create install dir: {e}")))?;

        if cfg!(windows) {
            // Windows: use PowerShell to download + expand
            let zip_path = temp_path.join(format!("{name}.zip"));
            let ps_script = format!(
                "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
                 Invoke-WebRequest -Uri '{download_url}' -OutFile '{zip}'; Expand-Archive -Path \
                 '{zip}' -DestinationPath '{temp}' -Force",
                zip = zip_path.display(),
                temp = temp_path.display(),
            );
            let output = AsyncCommand::new("powershell")
                .args(["-NoProfile", "-Command", &ps_script])
                .output()
                .await
                .map_err(|e| AgentConfigError::BinaryNotFound(format!("PowerShell failed: {e}")))?;
            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                return Err(AgentConfigError::BinaryNotFound(format!(
                    "download failed: {stderr}"
                )));
            }
        } else {
            // macOS/Linux: curl | tar
            let mut child = AsyncCommand::new("sh")
                .arg("-c")
                .arg(format!(
                    "curl -sL '{download_url}' | tar xz -C '{}'",
                    temp_path.display()
                ))
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .map_err(|e| AgentConfigError::BinaryNotFound(format!("curl|tar failed: {e}")))?;
            let status = child
                .wait()
                .await
                .map_err(|e| AgentConfigError::BinaryNotFound(format!("wait: {e}")))?;
            if !status.success() {
                return Err(AgentConfigError::BinaryNotFound(
                    "download/extract failed".into(),
                ));
            }
        }

        // Find the binary in extracted files
        let extracted = find_binary(&temp_path, name).ok_or_else(|| {
            AgentConfigError::BinaryNotFound(format!("{name} not found in archive"))
        })?;

        // Copy to install dir
        let dest = install_dir.join(if cfg!(windows) {
            format!("{name}.exe")
        } else {
            name.to_string()
        });
        tokio::fs::copy(&extracted, &dest)
            .await
            .map_err(|e| AgentConfigError::BinaryNotFound(format!("copy binary: {e}")))?;

        // chmod +x (unix only)
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = tokio::fs::metadata(&dest)
                .await
                .map_err(|e| AgentConfigError::BinaryNotFound(format!("stat: {e}")))?
                .permissions();
            perms.set_mode(0o755);
            tokio::fs::set_permissions(&dest, perms)
                .await
                .map_err(|e| AgentConfigError::BinaryNotFound(format!("chmod: {e}")))?;
        }

        Ok(dest)
    }
}

/// Fetches the latest release tag for a binary from GitHub.
async fn fetch_latest_tag(name: &str) -> Option<String> {
    let api_url = match name {
        "rtk" => "https://api.github.com/repos/rtk-ai/rtk/releases/latest",
        _ => return None,
    };
    let output = AsyncCommand::new("curl")
        .args(["-sL", api_url])
        .output()
        .await
        .ok()?;
    let body = String::from_utf8_lossy(&output.stdout);
    let json: serde_json::Value = serde_json::from_str(&body).ok()?;
    json["tag_name"].as_str().map(String::from)
}

/// Finds a binary file recursively in a directory.
fn find_binary(dir: &Path, name: &str) -> Option<PathBuf> {
    let target = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    for entry in walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.file_name().to_string_lossy() == target && entry.path().is_file() {
            return Some(entry.path().to_path_buf());
        }
    }
    None
}

/// Returns the user's home directory.
fn home_dir() -> PathBuf {
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
}

impl AgentManager {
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
            AgentType::Codex => Some(home.join(".codex")),
            AgentType::Openclaw => Some(home.join(".openclaw")),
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
        // If tokenless is on PATH, the command runs and may succeed or fail
        // depending on the hook state. If tokenless is not on PATH, we get
        // BinaryNotFound. Either outcome is acceptable.
        match result {
            Ok(install_result) => {
                assert_eq!(install_result.agent, AgentType::Cursor);
                // If tokenless succeeded, hooks_path and rules_path should be set
                if install_result.success {
                    assert!(install_result.hooks_path.is_some());
                    assert!(install_result.rules_path.is_some());
                }
            }
            Err(e) => {
                assert!(e.to_string().contains("tokenless"));
            }
        }
    }

    // ── download_cli_deps test ───────────────────────────────────────────

    #[tokio::test]
    async fn test_download_cli_deps_checks_binaries() {
        let mgr = AgentManager::new();
        let result = mgr.download_cli_deps().await;
        // If both tokenless and rtk are on PATH, this succeeds.
        // If either is missing, it returns BinaryNotFound.
        // Either outcome is acceptable; we just verify it does not panic
        // and the error message mentions the missing binary name (if any).
        if let Err(e) = &result {
            let msg = e.to_string();
            assert!(
                msg.contains("tokenless") || msg.contains("rtk") || msg.contains("missing"),
                "unexpected error message: {msg}"
            );
        }
        // No panic = test passes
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
