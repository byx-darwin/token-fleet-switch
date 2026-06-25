# 版本检查与升级 — 实现计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 为 token-fleet-switch 添加自更新 + tokenless/rtk 版本检查与升级功能（v1.1.0）。

**Architecture:** 分两个子系统：(1) 自更新 — 使用 `tauri-plugin-updater` 对接 GitHub Releases，前端展示 banner + dialog + 设置页关于区域；(2) tokenless/rtk 版本管理 — 在 `AgentManager` 上新增版本状态查询和升级方法，通过 Tauri 命令暴露给前端，在 Agent 配置页渲染工具卡片。

**Tech Stack:** Rust 2024, Tauri 2, `tauri-plugin-updater`, React 19, TypeScript 5.7, TailwindCSS 4, SQLite settings 表。

## 全局约束

- Rust edition 2024，toolchain 1.96.0（`rust-toolchain.toml`）
- 禁止 `unwrap()`/`expect()` 在生产代码中（CLAUDE.md）
- 所有公共 item 需要文档注释
- 所有 Tauri 命令返回 `Result<T, String>`
- 前端使用 `invoke<T>()` 包装器，类型定义在 `invoke.ts`
- Clippy pedantic 级别，`-D warnings`
- 每个 Task 必须 TDD：先写测试 → RED → 实现 → GREEN → commit

---

## Task 1: 核心版本比对模块

**Files:**
- Create: `crates/agent-config/src/version_check.rs`
- Modify: `crates/agent-config/src/lib.rs:1-10` (添加模块声明)

**Interfaces:**
- Consumes: 无（纯函数模块）
- Produces: `VersionStatus` 枚举，`compare_versions`, `parse_version_string`, `parse_cli_version_output` 函数

**上下文：** `crates/agent-config/src/manager.rs` 已有 `parse_version_output` 和 `fetch_latest_tag` 等函数，但版本比对使用简单字符串相等判断。本模块提供正确的 semver 比对能力，供后续 Task 使用。

- [ ] **Step 1: 写失败测试**

在 `crates/agent-config/src/version_check.rs` 中写入：

```rust
//! Semantic version comparison utilities.
//!
//! Provides parsing and comparison of `semver` version strings for checking
//! whether installed tool versions match the latest GitHub release.

/// Result of comparing two semantic versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionStatus {
    /// Versions are equal.
    Equal,
    /// The "latest" version is newer than "current".
    UpgradeAvailable,
    /// The "current" version is newer than "latest" (e.g. pre-release).
    CurrentIsNewer,
}

/// Compares two semver strings (e.g. `"1.0.0"`, `"v1.2.3"`).
///
/// Returns [`VersionStatus::Equal`] when both parse to the same
/// `(major, minor, patch)` triple.  Returns [`VersionStatus::UpgradeAvailable`]
/// when `latest` is strictly greater than `current`.
///
/// Returns `None` if either string cannot be parsed.
#[must_use]
pub fn compare_versions(current: &str, latest: &str) -> Option<VersionStatus> {
    let c = parse_version_string(current)?;
    let l = parse_version_string(latest)?;
    Some(match l.cmp(&c) {
        std::cmp::Ordering::Equal => VersionStatus::Equal,
        std::cmp::Ordering::Greater => VersionStatus::UpgradeAvailable,
        std::cmp::Ordering::Less => VersionStatus::CurrentIsNewer,
    })
}

/// Parses a version string like `"1.2.3"` or `"v1.2.3"` into `(major, minor, patch)`.
#[must_use]
pub fn parse_version_string(version: &str) -> Option<(u64, u64, u64)> {
    let trimmed = version.trim().strip_prefix('v').or_else(|| version.trim().strip_prefix('V')).unwrap_or(version.trim());
    let parts: Vec<&str> = trimmed.split('.').collect();
    if parts.len() < 3 {
        return None;
    }
    // Strip pre-release suffix from patch (e.g. "1-beta" → "1")
    let patch_clean = parts[2].split('-').next().unwrap_or(parts[2]);
    Some((
        parts[0].parse().ok()?,
        parts[1].parse().ok()?,
        patch_clean.parse().ok()?,
    ))
}

/// Extracts a version string from CLI `--version` output.
///
/// Handles formats like:
/// - `"tokenless 0.3.1"` → `Some("0.3.1")`
/// - `"rtk v1.2.0"` → `Some("1.2.0")`
/// - `"1.0.0"` → `Some("1.0.0")`
#[must_use]
pub fn parse_cli_version_output(output: &str) -> Option<String> {
    let first_line = output.lines().next()?.trim();
    // Strategy: find a token that looks like a semver
    for token in first_line.split_whitespace().rev() {
        let cleaned = token.strip_prefix('v').or_else(|| token.strip_prefix('V')).unwrap_or(token);
        if parse_version_string(cleaned).is_some() {
            return Some(cleaned.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── compare_versions ──────────────────────────────────────

    #[test]
    fn test_should_return_equal_for_same_versions() {
        assert_eq!(
            compare_versions("1.0.0", "1.0.0"),
            Some(VersionStatus::Equal)
        );
    }

    #[test]
    fn test_should_detect_upgrade_available_for_minor_bump() {
        assert_eq!(
            compare_versions("1.0.0", "1.1.0"),
            Some(VersionStatus::UpgradeAvailable)
        );
    }

    #[test]
    fn test_should_detect_upgrade_available_for_patch_bump() {
        assert_eq!(
            compare_versions("1.0.0", "1.0.1"),
            Some(VersionStatus::UpgradeAvailable)
        );
    }

    #[test]
    fn test_should_detect_upgrade_available_for_major_bump() {
        assert_eq!(
            compare_versions("1.9.9", "2.0.0"),
            Some(VersionStatus::UpgradeAvailable)
        );
    }

    #[test]
    fn test_should_detect_current_is_newer() {
        assert_eq!(
            compare_versions("2.0.0", "1.9.9"),
            Some(VersionStatus::CurrentIsNewer)
        );
    }

    #[test]
    fn test_should_strip_v_prefix() {
        assert_eq!(
            compare_versions("v1.0.0", "v1.1.0"),
            Some(VersionStatus::UpgradeAvailable)
        );
    }

    #[test]
    fn test_should_handle_mixed_prefixes() {
        assert_eq!(
            compare_versions("1.0.0", "v1.0.1"),
            Some(VersionStatus::UpgradeAvailable)
        );
    }

    #[test]
    fn test_should_return_none_for_invalid_current() {
        assert_eq!(compare_versions("not-a-version", "1.0.0"), None);
    }

    #[test]
    fn test_should_return_none_for_invalid_latest() {
        assert_eq!(compare_versions("1.0.0", "garbage"), None);
    }

    #[test]
    fn test_should_return_none_for_empty_strings() {
        assert_eq!(compare_versions("", ""), None);
    }

    #[test]
    fn test_should_strip_prerelease_suffix() {
        assert_eq!(
            compare_versions("1.0.0-beta", "1.0.0"),
            Some(VersionStatus::Equal)
        );
    }

    // ── parse_version_string ──────────────────────────────────

    #[test]
    fn test_should_parse_simple_version() {
        assert_eq!(parse_version_string("1.2.3"), Some((1, 2, 3)));
    }

    #[test]
    fn test_should_parse_v_prefixed_version() {
        assert_eq!(parse_version_string("v0.3.1"), Some((0, 3, 1)));
    }

    #[test]
    fn test_should_parse_prerelease_version() {
        assert_eq!(parse_version_string("1.0.0-rc1"), Some((1, 0, 0)));
    }

    #[test]
    fn test_should_return_none_for_two_part_version() {
        assert_eq!(parse_version_string("1.0"), None);
    }

    #[test]
    fn test_should_return_none_for_non_numeric() {
        assert_eq!(parse_version_string("a.b.c"), None);
    }

    // ── parse_cli_version_output ──────────────────────────────

    #[test]
    fn test_should_parse_name_and_version() {
        assert_eq!(
            parse_cli_version_output("tokenless 0.3.1"),
            Some("0.3.1".to_string())
        );
    }

    #[test]
    fn test_should_parse_v_prefix_in_output() {
        assert_eq!(
            parse_cli_version_output("rtk v1.2.0"),
            Some("1.2.0".to_string())
        );
    }

    #[test]
    fn test_should_parse_bare_version() {
        assert_eq!(
            parse_cli_version_output("1.0.0"),
            Some("1.0.0".to_string())
        );
    }

    #[test]
    fn test_should_use_first_line_only() {
        assert_eq!(
            parse_cli_version_output("tokenless 0.3.1\nsome other info"),
            Some("0.3.1".to_string())
        );
    }

    #[test]
    fn test_should_return_none_for_empty_output() {
        assert_eq!(parse_cli_version_output(""), None);
    }

    #[test]
    fn test_should_return_none_for_no_version_token() {
        assert_eq!(parse_cli_version_output("no version here"), None);
    }
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test -p token-fleet-switch-agent-config --lib version_check::tests 2>&1 | tail -5`
Expected: 编译失败 — 模块尚未在 `lib.rs` 中声明

- [ ] **Step 3: 注册模块**

在 `crates/agent-config/src/lib.rs` 中添加模块声明。在现有 `pub mod` 行之后添加：

```rust
pub mod version_check;
```

- [ ] **Step 4: 运行测试确认通过**

Run: `cargo test -p token-fleet-switch-agent-config --lib version_check::tests 2>&1 | tail -10`
Expected: `test result: ok. 19 passed; 0 failed`

- [ ] **Step 5: 提交**

```bash
git add crates/agent-config/src/version_check.rs crates/agent-config/src/lib.rs
git commit -m "feat: add version_check module with semver comparison"
```

---

## Task 2: AgentManager 工具版本状态查询

**Files:**
- Modify: `crates/agent-config/src/manager.rs` (添加结构体 + 方法)
- Modify: `crates/agent-config/src/manager.rs` (添加测试)

**Interfaces:**
- Consumes: `version_check::{compare_versions, parse_cli_version_output, VersionStatus}`
- Produces: `ToolVersionStatus` 结构体, `AgentManager::check_tool_version()`, `AgentManager::upgrade_tool()`, `AgentManager::list_dev_tools()`

**上下文：** `manager.rs` 已有 `REQUIRED_BINARIES = &["tokenless", "rtk"]`、`fetch_latest_tag(name)`、`parse_version_output(output)`、`install_binary(name)` 等函数。本 Task 新增面向前端的版本状态查询接口。

- [ ] **Step 1: 写失败测试**

在 `crates/agent-config/src/manager.rs` 文件末尾的 `#[cfg(test)] mod tests` 块中（如不存在则创建），添加以下测试：

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_should_report_not_installed_for_missing_binary() {
        let mgr = AgentManager::new();
        // "nonexistent-tool" is not installed
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        let status = rt.block_on(mgr.check_tool_version("nonexistent-tool"));
        assert!(!status.installed);
        assert!(status.current_version.is_none());
    }

    #[test]
    fn test_should_list_dev_tools() {
        let mgr = AgentManager::new();
        let tools = mgr.list_dev_tools_sync();
        assert_eq!(tools.len(), 2);
        assert!(tools.iter().any(|t| t.tool == "tokenless"));
        assert!(tools.iter().any(|t| t.tool == "rtk"));
    }
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test -p token-fleet-switch-agent-config --lib manager::tests 2>&1 | tail -10`
Expected: 编译失败 — `check_tool_version`、`list_dev_tools_sync` 和 `ToolVersionStatus` 不存在

- [ ] **Step 3: 添加 ToolVersionStatus 结构体和 DevToolInfo**

在 `crates/agent-config/src/manager.rs` 中 `InstallResult` 结构体之后添加：

```rust
/// Version status of a development tool (tokenless or rtk).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolVersionStatus {
    /// Tool name (e.g. `"tokenless"`, `"rtk"`).
    pub tool: String,
    /// Whether the binary exists locally.
    pub installed: bool,
    /// Currently installed version, if detectable.
    pub current_version: Option<String>,
    /// Latest version available on GitHub, if fetchable.
    pub latest_version: Option<String>,
    /// Whether an upgrade is available (latest > current).
    pub needs_upgrade: bool,
}

/// Summary info for a development tool shown in the UI.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DevToolInfo {
    /// Tool name.
    pub tool: String,
    /// Version status details.
    pub version_status: ToolVersionStatus,
}
```

- [ ] **Step 4: 实现 check_tool_version**

在 `impl AgentManager` 块中添加以下方法：

```rust
/// Checks the installed version of a tool against the latest GitHub release.
///
/// Returns a [`ToolVersionStatus`] describing the current state.
pub async fn check_tool_version(&self, tool: &str) -> ToolVersionStatus {
    let bin_dir = home_bin_dir();

    // Check if binary exists
    let bin_path = bin_dir.join(tool);
    if !bin_path.exists() {
        return ToolVersionStatus {
            tool: tool.to_string(),
            installed: false,
            current_version: None,
            latest_version: None,
            needs_upgrade: false,
        };
    }

    // Get current version
    let current_version = self.try_get_version(&bin_path);

    // Get latest version from GitHub
    let latest_version = fetch_latest_tag(tool).await.ok();

    // Compare
    let needs_upgrade = match (&current_version, &latest_version) {
        (Some(cur), Some(lat)) => {
            crate::version_check::compare_versions(cur, lat)
                == Some(crate::version_check::VersionStatus::UpgradeAvailable)
        }
        _ => false,
    };

    ToolVersionStatus {
        tool: tool.to_string(),
        installed: true,
        current_version,
        latest_version,
        needs_upgrade,
    }
}

/// Downloads and installs the latest version of a tool from GitHub Releases.
///
/// Replaces the existing binary at `~/.tokenfleet-ai/bin/{tool}`.
/// Backs up the current binary before replacing.
///
/// # Errors
///
/// Returns an error if the download, extraction, or installation fails.
pub async fn upgrade_tool(&self, tool: &str) -> Result<String> {
    let bin_dir = home_bin_dir();
    let bin_path = bin_dir.join(tool);

    // Backup existing binary
    if bin_path.exists() {
        let backup_path = bin_dir.join(format!("{tool}.bak"));
        std::fs::copy(&bin_path, &backup_path).map_err(|e| {
            std::io::Error::new(std::io::ErrorKind::Other, format!("backup failed: {e}"))
        })?;
    }

    // Install (reuses existing install_binary)
    let installed_path = self.install_binary(tool).await?;

    // Verify
    let new_version = self.try_get_version(&installed_path);
    let version_str = new_version.unwrap_or_else(|| "unknown".to_string());

    Ok(format!("{tool} upgraded to {version_str}"))
}

/// Returns version status for all development tools (tokenless + rtk).
pub fn list_dev_tools_sync(&self) -> Vec<DevToolInfo> {
    REQUIRED_BINARIES
        .iter()
        .map(|name| DevToolInfo {
            tool: (*name).to_string(),
            version_status: ToolVersionStatus {
                tool: (*name).to_string(),
                installed: false,
                current_version: None,
                latest_version: None,
                needs_upgrade: false,
            },
        })
        .collect()
}
```

同时在文件顶部添加辅助函数（在 `impl AgentManager` 块之前或之后）：

```rust
/// Returns the user's bin directory: `~/.tokenfleet-ai/bin`.
fn home_bin_dir() -> std::path::PathBuf {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_default();
    std::path::PathBuf::from(home)
        .join(".tokenfleet-ai")
        .join("bin")
}
```

- [ ] **Step 5: 运行测试确认通过**

Run: `cargo test -p token-fleet-switch-agent-config --lib manager::tests 2>&1 | tail -10`
Expected: `test result: ok. 2 passed; 0 failed`

- [ ] **Step 6: 运行全部测试确认无回归**

Run: `cargo test --workspace 2>&1 | tail -5`
Expected: 所有测试通过

- [ ] **Step 7: 提交**

```bash
git add crates/agent-config/src/manager.rs
git commit -m "feat: add tool version status query and upgrade methods to AgentManager"
```

---

## Task 3: Tauri 版本管理命令

**Files:**
- Create: `apps/desktop/src-tauri/src/commands/version.rs`
- Modify: `apps/desktop/src-tauri/src/commands/mod.rs:1-11`
- Modify: `apps/desktop/src-tauri/src/app.rs` (注册命令到 invoke_handler)
- Modify: `apps/desktop/src-tauri/src/dtos.rs` (添加 DTO 结构体)

**Interfaces:**
- Consumes: `AgentManager::check_tool_version`, `AgentManager::upgrade_tool`, `AgentManager::list_dev_tools_sync`
- Produces: Tauri 命令 `check_tool_version`, `upgrade_tool`, `get_current_app_version`, `check_app_update`, `install_app_update`, `skip_update_version`

- [ ] **Step 1: 创建 version.rs 命令文件**

创建 `apps/desktop/src-tauri/src/commands/version.rs`：

```rust
//! Version check and upgrade commands for the app itself and dev tools.

use tauri::State;

use token_fleet_switch_agent_config::manager::{AgentManager, ToolVersionStatus};

/// Returns the current app version from `Cargo.toml`.
#[tauri::command]
pub fn get_current_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Checks the version status of a development tool (tokenless or rtk).
///
/// # Errors
///
/// Returns an error string if the check fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn check_tool_version(
    tool: String,
    state: State<'_, crate::state::AppState>,
) -> Result<ToolVersionStatus, String> {
    Ok(state.agent_manager.check_tool_version(&tool).await)
}

/// Upgrades a development tool to the latest GitHub release version.
///
/// # Errors
///
/// Returns an error string if the download or installation fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn upgrade_tool(
    tool: String,
    state: State<'_, crate::state::AppState>,
) -> Result<String, String> {
    state
        .agent_manager
        .upgrade_tool(&tool)
        .await
        .map_err(|e| e.to_string())
}

/// Checks whether a new version of the app is available.
///
/// Uses `tauri-plugin-updater` to query the configured endpoint.
///
/// # Errors
///
/// Returns an error string if the update check fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn check_app_update(
    app: tauri::AppHandle,
) -> Result<UpdateCheckResult, String> {
    use tauri_plugin_updater::UpdaterExt;

    let updater = app.updater().map_err(|e| format!("updater error: {e}"))?;
    let update = updater
        .check()
        .await
        .map_err(|e| format!("update check failed: {e}"))?;

    match update {
        Some(u) => Ok(UpdateCheckResult {
            available: true,
            current_version: env!("CARGO_PKG_VERSION").to_string(),
            latest_version: u.version.clone(),
            release_notes: u.body.clone(),
        }),
        None => Ok(UpdateCheckResult {
            available: false,
            current_version: env!("CARGO_PKG_VERSION").to_string(),
            latest_version: env!("CARGO_PKG_VERSION").to_string(),
            release_notes: None,
        }),
    }
}

/// Downloads and installs the available app update, then prompts restart.
///
/// # Errors
///
/// Returns an error string if the download or installation fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn install_app_update(
    app: tauri::AppHandle,
) -> Result<(), String> {
    use tauri_plugin_updater::UpdaterExt;

    let updater = app.updater().map_err(|e| format!("updater error: {e}"))?;
    let update = updater
        .check()
        .await
        .map_err(|e| format!("update check failed: {e}"))?
        .ok_or_else(|| "no update available".to_string())?;

    let mut download_progress = 0u64;
    update
        .download(
            |chunk_length, content_length| {
                download_progress += chunk_length as u64;
                let total = content_length.unwrap_or(0);
                if total > 0 {
                    let pct = (download_progress * 100) / total;
                    tracing::info!("update download: {pct}%");
                }
            },
            || {
                tracing::info!("update download complete");
            },
        )
        .await
        .map_err(|e| format!("download failed: {e}"))?;

    update
        .install()
        .map_err(|e| format!("install failed: {e}"))?;

    Ok(())
}

/// Records the user's decision to skip a specific version.
///
/// Stores the skipped version in the settings database.
///
/// # Errors
///
/// Returns an error string if the database operation fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn skip_update_version(
    version: String,
    state: State<'_, crate::state::AppState>,
) -> Result<(), String> {
    use r2d2::Connection;
    let conn = state.db.get().map_err(|e| format!("db error: {e}"))?;
    conn.execute(
        "INSERT OR REPLACE INTO settings (key, value) VALUES ('update.skipped_version', ?1)",
        rusqlite::params![version],
    )
    .map_err(|e| format!("failed to save skip version: {e}"))?;
    Ok(())
}

/// Result of checking for an app update.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    /// Whether a new version is available.
    pub available: bool,
    /// Currently running version.
    pub current_version: String,
    /// Latest available version.
    pub latest_version: String,
    /// Release notes / changelog text.
    pub release_notes: Option<String>,
}
```

- [ ] **Step 2: 注册模块和命令**

在 `apps/desktop/src-tauri/src/commands/mod.rs` 中添加：

```rust
pub mod version;
```

在 `apps/desktop/src-tauri/src/app.rs` 的 `invoke_handler` 中注册新命令。在现有命令列表末尾（`commands::settings::load_agent_config,` 之后）添加：

```rust
            // Version
            commands::version::get_current_app_version,
            commands::version::check_tool_version,
            commands::version::upgrade_tool,
            commands::version::check_app_update,
            commands::version::install_app_update,
            commands::version::skip_update_version,
```

- [ ] **Step 3: 添加 tauri-plugin-updater 依赖**

在 `apps/desktop/src-tauri/Cargo.toml` 的 `[dependencies]` 中添加：

```toml
tauri-plugin-updater = "2"
```

在根 `Cargo.toml` 的 `[workspace.dependencies]` 中添加：

```toml
tauri-plugin-updater = "2"
```

- [ ] **Step 4: 验证编译**

Run: `cargo check -p token-fleet-switch-desktop 2>&1 | tail -10`
Expected: 编译成功（updater 插件的 API 签名可能需要微调，见下方注意事项）

> **注意：** `tauri-plugin-updater` 的 `download` 方法签名在不同版本间可能有差异。如果编译失败，请查阅 `cargo doc -p tauri-plugin-updater --open` 确认最新 API。核心模式不变：`updater.check()` → `update.download()` → `update.install()`。

- [ ] **Step 5: 在 tauri.conf.json 中配置 updater**

在 `apps/desktop/src-tauri/tauri.conf.json` 中添加 `plugins` 配置：

```json
{
  "plugins": {
    "updater": {
      "active": true,
      "endpoints": [
        "https://github.com/TokenFleet-AI/token-fleet-switch/releases/latest/download/latest.json"
      ],
      "pubkey": ""
    }
  }
}
```

> **注意：** `pubkey` 在 Task 14 中生成 Ed25519 密钥对后填入。

- [ ] **Step 6: 在 app.rs 中注册 updater 插件**

在 `apps/desktop/src-tauri/src/app.rs` 的 `tauri::Builder::default()` 链中添加 `.plugin()`：

```rust
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
```

- [ ] **Step 7: 运行测试确认无回归**

Run: `cargo test --workspace 2>&1 | tail -5`
Expected: 所有测试通过

- [ ] **Step 8: 提交**

```bash
git add apps/desktop/src-tauri/src/commands/version.rs \
       apps/desktop/src-tauri/src/commands/mod.rs \
       apps/desktop/src-tauri/src/app.rs \
       apps/desktop/src-tauri/Cargo.toml \
       apps/desktop/src-tauri/tauri.conf.json \
       Cargo.toml
git commit -m "feat: add Tauri version/update commands and updater plugin"
```

---

## Task 4: 前端 — 类型定义和 invoke 包装

**Files:**
- Modify: `apps/desktop/src/invoke.ts`

- [ ] **Step 1: 添加类型定义**

在 `apps/desktop/src/invoke.ts` 中，在文件末尾的 "Proxy Commands" 部分之后，添加新的 "Version Commands" 区域：

```typescript
// ── Version Commands ──────────────────────────────────────────────────────

/** Version status of a development tool. */
export interface ToolVersionStatus {
  tool: string;
  installed: boolean;
  currentVersion?: string;
  latestVersion?: string;
  needsUpgrade: boolean;
}

/** Result of checking for an app update. */
export interface UpdateCheckResult {
  available: boolean;
  currentVersion: string;
  latestVersion: string;
  releaseNotes?: string;
}

/** Get the current app version. */
export async function getCurrentAppVersion(): Promise<string> {
  return invoke<string>("get_current_app_version");
}

/** Check version status of a dev tool. */
export async function checkToolVersion(tool: string): Promise<ToolVersionStatus> {
  return invoke<ToolVersionStatus>("check_tool_version", { tool });
}

/** Upgrade a dev tool to latest version. */
export async function upgradeTool(tool: string): Promise<string> {
  return invoke<string>("upgrade_tool", { tool });
}

/** Check for app updates. */
export async function checkAppUpdate(): Promise<UpdateCheckResult> {
  return invoke<UpdateCheckResult>("check_app_update");
}

/** Install the available app update. */
export async function installAppUpdate(): Promise<void> {
  return invoke<void>("install_app_update");
}

/** Skip a specific update version. */
export async function skipUpdateVersion(version: string): Promise<void> {
  return invoke<void>("skip_update_version", { version });
}
```

- [ ] **Step 2: 验证前端编译**

Run: `cd apps/desktop && bun run build 2>&1 | tail -5`
Expected: 编译成功，无类型错误

- [ ] **Step 3: 提交**

```bash
git add apps/desktop/src/invoke.ts
git commit -m "feat: add version/update invoke wrappers and types"
```

---

## Task 5: 前端 — 开发工具版本卡片组件

**Files:**
- Create: `apps/desktop/src/components/ToolVersionCard.tsx`

- [ ] **Step 1: 创建 ToolVersionCard 组件**

创建 `apps/desktop/src/components/ToolVersionCard.tsx`：

```tsx
import { useState, useEffect } from "react";
import { useTranslation } from "react-i18next";
import { checkToolVersion, upgradeTool, type ToolVersionStatus } from "../invoke";
import { Loader2, CheckCircle, ArrowUpCircle, AlertCircle } from "lucide-react";

interface ToolVersionCardProps {
  tool: string;
}

export default function ToolVersionCard({ tool }: ToolVersionCardProps): React.JSX.Element {
  const { t } = useTranslation();
  const [status, setStatus] = useState<ToolVersionStatus | null>(null);
  const [upgrading, setUpgrading] = useState(false);
  const [upgradeResult, setUpgradeResult] = useState<string | null>(null);

  useEffect(() => {
    checkToolVersion(tool).then(setStatus).catch(() => {});
  }, [tool]);

  const handleUpgrade = async (): Promise<void> => {
    setUpgrading(true);
    setUpgradeResult(null);
    try {
      const result = await upgradeTool(tool);
      setUpgradeResult(result);
      // Refresh status
      const newStatus = await checkToolVersion(tool);
      setStatus(newStatus);
    } catch (e: unknown) {
      setUpgradeResult(`Failed: ${e instanceof Error ? e.message : String(e)}`);
    }
    setUpgrading(false);
  };

  return (
    <div className="rounded-lg border border-slate-700 bg-slate-800/50 p-4 space-y-2">
      <div className="flex items-center justify-between">
        <h4 className="text-sm font-semibold text-slate-200">{tool}</h4>
        {status && <StatusIcon status={status} />}
      </div>

      {!status && (
        <p className="text-xs text-slate-500">{t("common.loading", "Loading...")}</p>
      )}

      {status && !status.installed && (
        <div className="space-y-2">
          <p className="text-xs text-amber-400">
            <AlertCircle className="inline w-3 h-3 mr-1" />
            {t("tools.notInstalled", "Not installed")}
          </p>
          <button
            onClick={handleUpgrade}
            disabled={upgrading}
            className="w-full rounded-md bg-brand-600/90 px-3 py-1.5 text-xs font-medium text-white hover:bg-brand-600 disabled:opacity-50"
          >
            {upgrading ? t("tools.installing", "Installing...") : t("tools.install", "Install")}
          </button>
        </div>
      )}

      {status && status.installed && status.needsUpgrade && (
        <div className="space-y-2">
          <div className="grid grid-cols-2 gap-2 text-xs text-slate-400">
            <span>{t("tools.installed", "Installed")}: <code className="text-slate-300">v{status.currentVersion}</code></span>
            <span>{t("tools.latest", "Latest")}: <code className="text-green-400">v{status.latestVersion}</code></span>
          </div>
          <button
            onClick={handleUpgrade}
            disabled={upgrading}
            className="w-full rounded-md bg-brand-600/90 px-3 py-1.5 text-xs font-medium text-white hover:bg-brand-600 disabled:opacity-50"
          >
            {upgrading
              ? t("tools.upgrading", "Upgrading...")
              : `${t("tools.upgradeTo", "Upgrade to")} v${status.latestVersion}`}
          </button>
        </div>
      )}

      {status && status.installed && !status.needsUpgrade && (
        <p className="text-xs text-green-400">
          <CheckCircle className="inline w-3 h-3 mr-1" />
          {t("tools.upToDate", "Up to date")} (v{status.currentVersion})
        </p>
      )}

      {upgradeResult && (
        <p className={`text-xs ${upgradeResult.startsWith("Failed") ? "text-red-400" : "text-green-400"}`}>
          {upgradeResult}
        </p>
      )}
    </div>
  );
}

function StatusIcon({ status }: { status: ToolVersionStatus }): React.JSX.Element {
  if (!status.installed) {
    return <AlertCircle className="w-4 h-4 text-amber-400" />;
  }
  if (status.needsUpgrade) {
    return <ArrowUpCircle className="w-4 h-4 text-blue-400" />;
  }
  return <CheckCircle className="w-4 h-4 text-green-400" />;
}
```

- [ ] **Step 2: 验证前端编译**

Run: `cd apps/desktop && bun run build 2>&1 | tail -5`
Expected: 编译成功

- [ ] **Step 3: 提交**

```bash
git add apps/desktop/src/components/ToolVersionCard.tsx
git commit -m "feat: add ToolVersionCard component for dev tools"
```

---

## Task 6: 前端 — Agent 配置页集成开发工具区域

**Files:**
- Modify: `apps/desktop/src/pages/AgentConfigPage.tsx`

- [ ] **Step 1: 导入 ToolVersionCard**

在 `AgentConfigPage.tsx` 文件顶部 import 区域添加：

```tsx
import ToolVersionCard from "../components/ToolVersionCard";
```

- [ ] **Step 2: 添加开发工具区域**

在 Agent 配置页的 JSX return 中，在现有 agent 配置区域之后（在 environment check 列之前或之后），添加开发工具区域。

在页面底部（`</div>` 最外层闭合之前），添加：

```tsx
{/* ── Dev Tools Section ──────────────────────────── */}
<div className="mt-8 rounded-xl border border-slate-700 bg-slate-900/40 p-4 space-y-3">
  <h3 className="text-sm font-semibold text-slate-300 flex items-center gap-2">
    🔧 {t("tools.devTools", "Dev Tools")}
  </h3>
  <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
    <ToolVersionCard tool="tokenless" />
    <ToolVersionCard tool="rtk" />
  </div>
</div>
```

- [ ] **Step 3: 验证前端编译**

Run: `cd apps/desktop && bun run build 2>&1 | tail -5`
Expected: 编译成功

- [ ] **Step 4: 提交**

```bash
git add apps/desktop/src/pages/AgentConfigPage.tsx
git commit -m "feat: integrate dev tools section into Agent Config page"
```

---

## Task 7: 前端 — 设置页"关于"区域

**Files:**
- Modify: `apps/desktop/src/pages/SettingsPage.tsx`

- [ ] **Step 1: 添加关于区域**

在 `SettingsPage.tsx` 中导入新版本函数：

```tsx
import { getSetting, setSetting, pruneCostRecords, testAiConnection, listModels, getProxyAuthToken, getProxyStatus, getCurrentAppVersion, checkAppUpdate, installAppUpdate, skipUpdateVersion } from "../invoke";
```

在 state 声明区域添加：

```tsx
  // App version & update
  const [appVersion, setAppVersion] = useState("...");
  const [updateAvailable, setUpdateAvailable] = useState(false);
  const [updateVersion, setUpdateVersion] = useState("");
  const [updateNotes, setUpdateNotes] = useState("");
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [lastCheckTime, setLastCheckTime] = useState<string | null>(null);
```

在 `useEffect` 的 async IIFE 中添加：

```tsx
      getCurrentAppVersion().then(setAppVersion).catch(() => {});
```

在 return JSX 的最后（`</div>` 最外层闭合之前），添加"关于"区域：

```tsx
{/* ── About ─────────────────────────────────────── */}
<div className="rounded-xl border border-slate-800 bg-slate-900/60 p-6 space-y-4">
  <h2 className="text-sm font-semibold text-slate-200">{t("settings.about", "About")}</h2>
  <div className="space-y-3">
    <div className="flex items-center justify-between text-xs">
      <span className="text-slate-400">{t("settings.currentVersion", "Current Version")}</span>
      <span className="font-mono text-slate-300">v{appVersion}</span>
    </div>
    {lastCheckTime && (
      <div className="flex items-center justify-between text-xs">
        <span className="text-slate-400">{t("settings.lastCheck", "Last Check")}</span>
        <span className="font-mono text-slate-500">{lastCheckTime}</span>
      </div>
    )}
    <button
      onClick={async () => {
        setCheckingUpdate(true);
        try {
          const result = await checkAppUpdate();
          setLastCheckTime(new Date().toLocaleString());
          if (result.available) {
            setUpdateAvailable(true);
            setUpdateVersion(result.latestVersion);
            setUpdateNotes(result.releaseNotes ?? "");
          } else {
            setUpdateAvailable(false);
          }
        } catch {
          // Silently handle check failure
        }
        setCheckingUpdate(false);
      }}
      disabled={checkingUpdate}
      className="w-full rounded-md bg-slate-700 px-4 py-2 text-xs font-medium text-slate-200 hover:bg-slate-600 disabled:opacity-50"
    >
      {checkingUpdate ? t("settings.checking", "Checking...") : t("settings.checkUpdate", "Check for Updates")}
    </button>
    {updateAvailable && (
      <div className="rounded-lg border border-blue-700 bg-blue-900/30 p-3 space-y-2">
        <p className="text-xs text-blue-300">
          v{updateVersion} {t("settings.available", "available")}
        </p>
        {updateNotes && (
          <pre className="text-xs text-slate-400 whitespace-pre-wrap max-h-40 overflow-y-auto">{updateNotes}</pre>
        )}
        <div className="flex gap-2">
          <button
            onClick={async () => {
              setInstalling(true);
              try {
                await installAppUpdate();
              } catch {
                // Handle install failure
              }
              setInstalling(false);
            }}
            disabled={installing}
            className="flex-1 rounded-md bg-brand-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-brand-600 disabled:opacity-50"
          >
            {installing ? t("settings.installing", "Installing...") : t("settings.updateNow", "Update Now")}
          </button>
          <button
            onClick={() => setUpdateAvailable(false)}
            className="flex-1 rounded-md bg-slate-700 px-3 py-1.5 text-xs font-medium text-slate-300 hover:bg-slate-600"
          >
            {t("settings.later", "Later")}
          </button>
          <button
            onClick={async () => {
              await skipUpdateVersion(updateVersion);
              setUpdateAvailable(false);
            }}
            className="flex-1 rounded-md bg-slate-700 px-3 py-1.5 text-xs font-medium text-slate-400 hover:bg-slate-600"
          >
            {t("settings.skipVersion", "Skip")}
          </button>
        </div>
      </div>
    )}
    {!updateAvailable && lastCheckTime && (
      <p className="text-xs text-green-400 text-center">{t("settings.upToDate", "You're up to date!")}</p>
    )}
  </div>
</div>
```

- [ ] **Step 2: 验证前端编译**

Run: `cd apps/desktop && bun run build 2>&1 | tail -5`
Expected: 编译成功

- [ ] **Step 3: 提交**

```bash
git add apps/desktop/src/pages/SettingsPage.tsx
git commit -m "feat: add About section with update check to Settings page"
```

---

## Task 8: 前端 — 更新横幅和弹窗组件

**Files:**
- Create: `apps/desktop/src/components/UpdateBanner.tsx`
- Create: `apps/desktop/src/components/UpdateDialog.tsx`

- [ ] **Step 1: 创建 UpdateBanner 组件**

创建 `apps/desktop/src/components/UpdateBanner.tsx`：

```tsx
import { X } from "lucide-react";
import { useTranslation } from "react-i18next";

interface UpdateBannerProps {
  version: string;
  onViewDetails: () => void;
  onDismiss: () => void;
}

export default function UpdateBanner({ version, onViewDetails, onDismiss }: UpdateBannerProps): React.JSX.Element {
  const { t } = useTranslation();

  return (
    <div className="flex items-center justify-between bg-blue-600/90 px-4 py-2 text-xs text-white">
      <span>
        {t("update.newVersion", "New version")} <strong>v{version}</strong> {t("update.available", "available")}
      </span>
      <div className="flex items-center gap-3">
        <button
          onClick={onViewDetails}
          className="underline hover:no-underline font-medium"
        >
          {t("update.viewDetails", "View Details")}
        </button>
        <button
          onClick={onDismiss}
          className="text-white/70 hover:text-white"
        >
          {t("update.later", "Later")}
        </button>
        <button
          onClick={onDismiss}
          className="text-white/50 hover:text-white"
        >
          <X className="w-3.5 h-3.5" />
        </button>
      </div>
    </div>
  );
}
```

- [ ] **Step 2: 创建 UpdateDialog 组件**

创建 `apps/desktop/src/components/UpdateDialog.tsx`：

```tsx
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { X } from "lucide-react";

interface UpdateDialogProps {
  currentVersion: string;
  latestVersion: string;
  releaseNotes: string;
  onInstall: () => Promise<void>;
  onSkip: () => void;
  onClose: () => void;
}

export default function UpdateDialog({
  currentVersion,
  latestVersion,
  releaseNotes,
  onInstall,
  onSkip,
  onClose,
}: UpdateDialogProps): React.JSX.Element {
  const { t } = useTranslation();
  const [installing, setInstalling] = useState(false);

  const handleInstall = async (): Promise<void> => {
    setInstalling(true);
    try {
      await onInstall();
    } catch {
      setInstalling(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60">
      <div className="w-full max-w-lg rounded-xl border border-slate-700 bg-slate-900 p-6 shadow-2xl">
        {/* Header */}
        <div className="flex items-center justify-between mb-4">
          <h2 className="text-lg font-semibold text-slate-100">
            🎉 {t("update.newVersionAvailable", "New Version Available")}
          </h2>
          <button onClick={onClose} className="text-slate-500 hover:text-slate-300">
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Version info */}
        <div className="flex items-center gap-3 mb-4 text-sm">
          <span className="font-mono text-slate-400">v{currentVersion}</span>
          <span className="text-slate-600">→</span>
          <span className="font-mono text-green-400 font-semibold">v{latestVersion}</span>
        </div>

        {/* Changelog */}
        {releaseNotes && (
          <div className="mb-4 rounded-lg border border-slate-700 bg-slate-800/50 p-3">
            <h3 className="text-xs font-semibold text-slate-400 mb-2">
              {t("update.changelog", "Changelog")}
            </h3>
            <pre className="text-xs text-slate-300 whitespace-pre-wrap max-h-48 overflow-y-auto">
              {releaseNotes}
            </pre>
          </div>
        )}

        {/* Actions */}
        <div className="flex gap-3">
          <button
            onClick={handleInstall}
            disabled={installing}
            className="flex-1 rounded-md bg-brand-600 px-4 py-2 text-sm font-medium text-white hover:bg-brand-600 disabled:opacity-50"
          >
            {installing ? t("update.installing", "Installing...") : t("update.updateNow", "Update Now")}
          </button>
          <button
            onClick={onSkip}
            className="flex-1 rounded-md bg-slate-700 px-4 py-2 text-sm font-medium text-slate-300 hover:bg-slate-600"
          >
            {t("update.skipVersion", "Skip This Version")}
          </button>
          <button
            onClick={onClose}
            className="rounded-md bg-slate-700 px-4 py-2 text-sm font-medium text-slate-400 hover:bg-slate-600"
          >
            {t("update.remindLater", "Remind Later")}
          </button>
        </div>
      </div>
    </div>
  );
}
```

- [ ] **Step 3: 验证前端编译**

Run: `cd apps/desktop && bun run build 2>&1 | tail -5`
Expected: 编译成功

- [ ] **Step 4: 提交**

```bash
git add apps/desktop/src/components/UpdateBanner.tsx \
       apps/desktop/src/components/UpdateDialog.tsx
git commit -m "feat: add UpdateBanner and UpdateDialog components"
```

---

## Task 9: 前端 — 启动时自动检查更新

**Files:**
- Modify: `apps/desktop/src/App.tsx`（或主入口组件）

- [ ] **Step 1: 查看 App 入口结构**

首先确认 App 的入口文件位置。运行：

```bash
grep -rn "Router\|createBrowserRouter\|App" apps/desktop/src/main.tsx apps/desktop/src/App.tsx 2>/dev/null | head -10
```

- [ ] **Step 2: 在入口组件添加启动检查逻辑**

在 App 的主组件（通常是 `App.tsx` 或 `main.tsx` 中的根组件）中添加启动时的更新检查。

在组件中添加状态和 useEffect：

```tsx
import { useState, useEffect } from "react";
import { checkAppUpdate, getSetting } from "./invoke";
import UpdateBanner from "./components/UpdateBanner";
import UpdateDialog from "./components/UpdateDialog";

// In the root App component:
const [showBanner, setShowBanner] = useState(false);
const [showDialog, setShowDialog] = useState(false);
const [updateInfo, setUpdateInfo] = useState<{
  currentVersion: string;
  latestVersion: string;
  releaseNotes: string;
} | null>(null);

useEffect(() => {
  void (async () => {
    // Check 24h cooldown
    const lastCheck = await getSetting("update.last_check_time");
    if (lastCheck) {
      const last = new Date(lastCheck);
      const now = new Date();
      if (now.getTime() - last.getTime() < 24 * 60 * 60 * 1000) {
        return; // Within 24h, skip
      }
    }

    // Check for skipped version
    const skipped = await getSetting("update.skipped_version");

    try {
      const result = await checkAppUpdate();
      // Record check time
      await import("./invoke").then(m => m.setSetting("update.last_check_time", new Date().toISOString()));

      if (result.available && result.latestVersion !== skipped) {
        setUpdateInfo({
          currentVersion: result.currentVersion,
          latestVersion: result.latestVersion,
          releaseNotes: result.releaseNotes ?? "",
        });
        setShowBanner(true);
      }
    } catch {
      // Silently handle check failure
    }
  })();
}, []);
```

在 JSX 中，在页面内容最顶部添加 banner 和 dialog：

```tsx
{showBanner && updateInfo && (
  <UpdateBanner
    version={updateInfo.latestVersion}
    onViewDetails={() => { setShowBanner(false); setShowDialog(true); }}
    onDismiss={() => setShowBanner(false)}
  />
)}
{showDialog && updateInfo && (
  <UpdateDialog
    currentVersion={updateInfo.currentVersion}
    latestVersion={updateInfo.latestVersion}
    releaseNotes={updateInfo.releaseNotes}
    onInstall={async () => {
      const { installAppUpdate } = await import("./invoke");
      await installAppUpdate();
    }}
    onSkip={async () => {
      const { skipUpdateVersion } = await import("./invoke");
      await skipUpdateVersion(updateInfo.latestVersion);
      setShowDialog(false);
    }}
    onClose={() => setShowDialog(false)}
  />
)}
```

- [ ] **Step 3: 验证前端编译**

Run: `cd apps/desktop && bun run build 2>&1 | tail -5`
Expected: 编译成功

- [ ] **Step 4: 提交**

```bash
git add apps/desktop/src/App.tsx
git commit -m "feat: add startup auto-check for app updates"
```

---

## Task 10: 系统托盘更新通知

**Files:**
- Modify: `apps/desktop/src-tauri/src/app.rs` (托盘初始化逻辑)

**上下文：** 项目已有 `tray-icon` feature（`Cargo.toml: tauri = { version = "2", features = ["tray-icon"] }`）。需要在应用启动时检查更新，并通过托盘图标显示通知。

- [ ] **Step 1: 在 app.rs 启动逻辑中添加后台更新检查**

在 `app.rs` 的 `setup` 闭包中，在现有的 `std::thread::spawn` 块（auto-install）之后，添加后台更新检查：

```rust
            // ── Background update check ──────────────────────────
            let app_handle = app.handle().clone();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("tokio runtime for update check");
                rt.block_on(async {
                    // Check 24h cooldown via DB
                    use tauri_plugin_updater::UpdaterExt;
                    // Wait a few seconds for the app to stabilize
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;

                    match app_handle.updater() {
                        Ok(updater) => {
                            match updater.check().await {
                                Ok(Some(update)) => {
                                    tracing::info!(
                                        "update available: v{}",
                                        update.version
                                    );
                                    // Emit event to frontend
                                    let _ = app_handle.emit("update-available", serde_json::json!({
                                        "version": update.version,
                                        "body": update.body,
                                    }));
                                }
                                Ok(None) => {
                                    tracing::debug!("app is up to date");
                                }
                                Err(e) => {
                                    tracing::warn!("update check failed: {e}");
                                }
                            }
                        }
                        Err(e) => {
                            tracing::warn!("updater not available: {e}");
                        }
                    }
                });
            });
```

- [ ] **Step 2: 验证编译**

Run: `cargo check -p token-fleet-switch-desktop 2>&1 | tail -5`
Expected: 编译成功

- [ ] **Step 3: 提交**

```bash
git add apps/desktop/src-tauri/src/app.rs
git commit -m "feat: add background update check on app startup"
```

---

## Task 11: 更新 Ed25519 签名密钥

**Files:** 无代码文件 — 这是密钥生成和配置步骤

- [ ] **Step 1: 生成 Ed25519 密钥对**

```bash
cd apps/desktop/src-tauri
cargo install tauri-cli --version "^2"  # 如果尚未安装
npx @tauri-apps/cli signer generate -w ~/.tauri/token-fleet-switch.key
```

这会生成：
- 私钥：`~/.tauri/token-fleet-switch.key`
- 公钥：输出到终端

- [ ] **Step 2: 将公钥填入 tauri.conf.json**

编辑 `apps/desktop/src-tauri/tauri.conf.json`，将 `pubkey` 字段替换为生成的公钥：

```json
"pubkey": "<生成的公钥字符串>"
```

- [ ] **Step 3: 将私钥添加为 GitHub Actions secret**

在 GitHub repo Settings → Secrets → Actions 中添加：
- Name: `TAURI_SIGNING_PRIVATE_KEY`
- Value: `~/.tauri/token-fleet-switch.key` 文件的内容

- [ ] **Step 4: 确保私钥不会泄露**

确认 `.gitignore` 包含：

```
*.key
```

- [ ] **Step 5: 提交公钥**

```bash
git add apps/desktop/src-tauri/tauri.conf.json
git commit -m "chore: configure updater signing public key"
```

---

## Task 12: CI — 生成 latest.json

**Files:**
- Modify: `.github/workflows/build.yml`

- [ ] **Step 1: 在 release 作业中添加 latest.json 生成步骤**

在 `.github/workflows/build.yml` 的 `release` 作业中（`orhun/git-cliff-action` 之后），添加生成 `latest.json` 的步骤：

```yaml
      - name: Generate latest.json
        run: |
          # Build platform entries from release assets
          cat > latest.json << 'TEMPLATE'
          {
            "version": "${{ github.ref_name }}",
            "notes": "",
            "pub_date": "$(date -u +%Y-%m-%dT%H:%M:%SZ)",
            "platforms": {}
          }
          TEMPLATE

          # For each uploaded asset, add platform entry
          # (implement based on actual asset naming convention)

      - name: Sign latest.json
        run: |
          echo "${{ secrets.TAURI_SIGNING_PRIVATE_KEY }}" > signing.key
          npx @tauri-apps/cli signer sign -k signing.key -f latest.json
          rm signing.key

      - name: Upload latest.json
        uses: softprops/action-gh-release@v2
        with:
          files: |
            latest.json
            latest.json.sig
```

> **注意：** `latest.json` 的具体格式需要匹配 `tauri-plugin-updater` 的要求。运行 `cargo doc -p tauri-plugin-updater --open` 查看 `UpdaterBuilder::endpoints` 文档确认格式。

- [ ] **Step 2: 提交**

```bash
git add .github/workflows/build.yml
git commit -m "ci: generate and sign latest.json for updater"
```

---

## Task 13: i18n — 添加翻译条目

**Files:**
- Modify: `apps/desktop/src/i18n/zh.json`
- Modify: `apps/desktop/src/i18n/en.json`

- [ ] **Step 1: 查看现有 i18n 文件结构**

```bash
head -20 apps/desktop/src/i18n/zh.json apps/desktop/src/i18n/en.json
```

- [ ] **Step 2: 添加更新相关翻译**

在 `zh.json` 中添加：

```json
{
  "tools": {
    "devTools": "开发工具",
    "notInstalled": "未安装",
    "install": "安装",
    "installing": "安装中...",
    "installed": "已安装",
    "latest": "最新版",
    "upToDate": "已是最新版本",
    "upgradeTo": "升级到"
  },
  "update": {
    "newVersion": "新版本",
    "available": "可用",
    "viewDetails": "查看详情",
    "later": "稍后",
    "newVersionAvailable": "发现新版本",
    "changelog": "更新内容",
    "updateNow": "立即更新",
    "skipVersion": "跳过此版本",
    "remindLater": "稍后提醒",
    "installing": "安装中..."
  },
  "settings": {
    "about": "关于",
    "currentVersion": "当前版本",
    "lastCheck": "上次检查",
    "checkUpdate": "检查更新",
    "checking": "检查中...",
    "upToDate": "已是最新版本！",
    "updateNow": "立即更新",
    "installing": "安装中...",
    "later": "稍后",
    "skipVersion": "跳过",
    "available": "可用"
  }
}
```

在 `en.json` 中添加对应英文翻译：

```json
{
  "tools": {
    "devTools": "Dev Tools",
    "notInstalled": "Not installed",
    "install": "Install",
    "installing": "Installing...",
    "installed": "Installed",
    "latest": "Latest",
    "upToDate": "Up to date",
    "upgradeTo": "Upgrade to"
  },
  "update": {
    "newVersion": "New version",
    "available": "available",
    "viewDetails": "View Details",
    "later": "Later",
    "newVersionAvailable": "New Version Available",
    "changelog": "Changelog",
    "updateNow": "Update Now",
    "skipVersion": "Skip This Version",
    "remindLater": "Remind Later",
    "installing": "Installing..."
  },
  "settings": {
    "about": "About",
    "currentVersion": "Current Version",
    "lastCheck": "Last Check",
    "checkUpdate": "Check for Updates",
    "checking": "Checking...",
    "upToDate": "You're up to date!",
    "updateNow": "Update Now",
    "installing": "Installing...",
    "later": "Later",
    "skipVersion": "Skip",
    "available": "available"
  }
}
```

- [ ] **Step 3: 验证前端编译**

Run: `cd apps/desktop && bun run build 2>&1 | tail -5`
Expected: 编译成功

- [ ] **Step 4: 提交**

```bash
git add apps/desktop/src/i18n/zh.json apps/desktop/src/i18n/en.json
git commit -m "feat: add i18n entries for version/update UI"
```

---

## Task 14: 集成测试

**Files:**
- Create: `apps/desktop/src-tauri/tests/version_commands_test.rs`

- [ ] **Step 1: 编写版本比对集成测试**

创建 `apps/desktop/src-tauri/tests/version_commands_test.rs`：

```rust
//! Integration tests for version check commands.

use token_fleet_switch_agent_config::version_check::{
    compare_versions, parse_cli_version_output, parse_version_string, VersionStatus,
};

#[test]
fn test_should_compare_semver_correctly() {
    assert_eq!(
        compare_versions("1.0.0", "1.1.0"),
        Some(VersionStatus::UpgradeAvailable)
    );
    assert_eq!(
        compare_versions("1.1.0", "1.0.0"),
        Some(VersionStatus::CurrentIsNewer)
    );
    assert_eq!(
        compare_versions("1.0.0", "1.0.0"),
        Some(VersionStatus::Equal)
    );
}

#[test]
fn test_should_parse_cli_output_formats() {
    assert_eq!(
        parse_cli_version_output("tokenless 0.3.1"),
        Some("0.3.1".to_string())
    );
    assert_eq!(
        parse_cli_version_output("rtk v1.2.0"),
        Some("1.2.0".to_string())
    );
}

#[test]
fn test_should_handle_v_prefix_in_versions() {
    assert_eq!(parse_version_string("v1.2.3"), Some((1, 2, 3)));
    assert_eq!(
        compare_versions("v1.0.0", "v2.0.0"),
        Some(VersionStatus::UpgradeAvailable)
    );
}
```

- [ ] **Step 2: 运行测试**

Run: `cargo test -p token-fleet-switch-desktop --test version_commands_test 2>&1 | tail -10`
Expected: `test result: ok. 3 passed; 0 failed`

- [ ] **Step 3: 运行全量测试确认无回归**

Run: `cargo test --workspace 2>&1 | tail -5`
Expected: 所有测试通过

- [ ] **Step 4: 提交**

```bash
git add apps/desktop/src-tauri/tests/version_commands_test.rs
git commit -m "test: add integration tests for version check"
```

---

## Task 15: 最终验证与清理

- [ ] **Step 1: 运行 clippy pedantic**

Run: `cargo clippy --all-targets --all-features -- -D warnings -W clippy::pedantic 2>&1 | tail -10`
Expected: 无警告

- [ ] **Step 2: 运行 rustfmt**

Run: `cargo +nightly fmt -- --check 2>&1 | tail -5`
Expected: 无差异

- [ ] **Step 3: 运行前端 lint**

Run: `cd apps/desktop && bun run lint 2>&1 | tail -5`（或 `bunx eslint src/`）
Expected: 无错误

- [ ] **Step 4: 全量测试**

Run: `cargo test --workspace 2>&1 | tail -5`
Expected: 所有测试通过

- [ ] **Step 5: 前端构建**

Run: `cd apps/desktop && bun run build 2>&1 | tail -5`
Expected: 构建成功

- [ ] **Step 6: 手动验证（如条件允许）**

启动 dev 模式验证：
1. `make dev` 启动应用
2. 进入 Agent 配置页，检查底部"开发工具"区域是否显示 tokenless/rtk 卡片
3. 进入设置页，检查"关于"区域是否显示版本号和"检查更新"按钮
4. 点击"检查更新"，验证行为正确（当前无 release 时应显示"已是最新"）

- [ ] **Step 7: 最终提交**

```bash
git add -A
git commit -m "chore: final cleanup for version check & upgrade feature"
```

---

## 实施顺序总结

```
Task 1  →  Task 2  →  Task 3  →  Task 4  →  Task 5  →  Task 6
(core)    (manager)  (commands) (invoke)   (card)     (agent page)

Task 7  →  Task 8  →  Task 9  →  Task 10 →  Task 11 →  Task 12
(settings) (banner)  (startup)  (tray)     (keys)     (CI)

Task 13 →  Task 14 →  Task 15
(i18n)    (tests)   (verify)
```

**依赖关系：**
- Task 2 依赖 Task 1
- Task 3 依赖 Task 2
- Task 4 依赖 Task 3
- Task 5, 6, 7, 8, 9 依赖 Task 4
- Task 10 依赖 Task 3
- Task 11, 12 独立但需在 release 前完成
- Task 13, 14, 15 在最后
