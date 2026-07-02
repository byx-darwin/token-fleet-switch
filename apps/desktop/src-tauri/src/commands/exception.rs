//! Exception collector Tauri commands — project list + scan control.
//!
//! The desktop hub scans the shared exceptions directory for all `TokenFleet`
//! components, shows their GitHub repo mappings, and triggers reports.

use serde::{Deserialize, Serialize};

/// Stats + metadata for one monitored component.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectInfo {
    /// Component name (matches repo-map key).
    pub component: String,
    /// GitHub repository, e.g. "TokenFleet-AI/agent-proxy-rust".
    pub github_repo: String,
    /// Total exceptions collected (lifetime).
    pub total_collected: u64,
    /// Total exceptions successfully reported.
    pub total_reported: u64,
    /// Exceptions pending report.
    pub pending: u64,
}

/// Check whether the `gh` CLI is installed and in `PATH`.
#[tauri::command]
#[must_use]
pub fn check_gh_installed() -> bool {
    which::which("gh").is_ok()
}

/// Check whether the `gh` CLI is installed AND authenticated.
#[tauri::command]
#[must_use]
pub fn check_gh_authenticated() -> bool {
    which::which("gh").is_ok()
        && std::process::Command::new("gh")
            .args(["auth", "status"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
}

/// Get the list of all known `TokenFleet` components with their GitHub repos and stats.
///
/// Reads the shared exceptions directory to count each component's pending/reported exceptions.
#[tauri::command]
#[must_use]
pub fn get_project_list() -> Vec<ProjectInfo> {
    let Ok(dir) = exception_collector::exceptions_dir() else {
        return repo_map_entries();
    };

    repo_map_entries()
        .into_iter()
        .map(|mut p| {
            let db_path = dir.join(format!("{}.db", p.component));
            if db_path.exists()
                && let Ok(buffer) = exception_collector::ExceptionBuffer::new(&db_path)
            {
                let _ = buffer.load();
                let pending = buffer.unreported_samples().len() as u64;
                let total = buffer.len() as u64;
                p.total_collected = total;
                p.total_reported = total.saturating_sub(pending);
                p.pending = pending;
            }
            p
        })
        .collect()
}

/// Scan all component databases and return the total number of unreported errors.
///
/// # Errors
///
/// Returns an error string if the exceptions directory cannot be determined or the scan fails.
#[tauri::command]
pub fn trigger_exception_scan() -> Result<String, String> {
    let Ok(dir) = exception_collector::exceptions_dir() else {
        return Err("Cannot determine exceptions directory".to_string());
    };
    let Ok(entries) = exception_collector::collect_unreported(&dir.to_string_lossy()) else {
        return Err("Scan failed".to_string());
    };
    let total: usize = entries.iter().map(|(_, r)| r.len()).sum();
    Ok(format!(
        "Found {total} unreported exceptions across {} components",
        entries.len()
    ))
}

/// Build the static repo-map list.
fn repo_map_entries() -> Vec<ProjectInfo> {
    vec![
        ProjectInfo {
            component: "agent-proxy-rust".into(),
            github_repo: "TokenFleet-AI/agent-proxy-rust".into(),
            total_collected: 0,
            total_reported: 0,
            pending: 0,
        },
        ProjectInfo {
            component: "token-fleet-switch".into(),
            github_repo: "TokenFleet-AI/token-fleet-switch".into(),
            total_collected: 0,
            total_reported: 0,
            pending: 0,
        },
        ProjectInfo {
            component: "tokenless".into(),
            github_repo: "TokenFleet-AI/tokenless".into(),
            total_collected: 0,
            total_reported: 0,
            pending: 0,
        },
        ProjectInfo {
            component: "rtk".into(),
            github_repo: "TokenFleet-AI/rtk".into(),
            total_collected: 0,
            total_reported: 0,
            pending: 0,
        },
        ProjectInfo {
            component: "llm-bridge-rust".into(),
            github_repo: "TokenFleet-AI/llm-bridge-rust".into(),
            total_collected: 0,
            total_reported: 0,
            pending: 0,
        },
    ]
}

// ── Scan Config Persistence ────────────────────────────────────────────────

/// Persistent scan config stored in `~/.tokenfleet-ai/exception-config.toml`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanConfig {
    /// Whether exception collection + reporting is enabled.
    pub enabled: bool,
    /// Scan interval in seconds.
    pub scan_interval_secs: u64,
}

impl Default for ScanConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            scan_interval_secs: 300,
        }
    }
}

fn config_path() -> std::path::PathBuf {
    std::env::var("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_default()
        .join(".tokenfleet-ai")
        .join("exception-config.toml")
}

/// Load scan config from disk (returns default if file missing).
#[must_use]
pub fn load_scan_config() -> ScanConfig {
    let path = config_path();
    if path.exists() {
        std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default()
    } else {
        ScanConfig::default()
    }
}

fn save_scan_config(cfg: &ScanConfig) -> Result<(), String> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir: {e}"))?;
    }
    let content = toml::to_string_pretty(cfg).map_err(|e| format!("serialize: {e}"))?;
    std::fs::write(&path, content).map_err(|e| format!("write: {e}"))?;
    Ok(())
}

/// Get current scan config.
///
/// # Errors
///
/// Returns an error string if the config cannot be loaded (currently never fails —
/// always returns `Ok` with default config as fallback).
#[tauri::command]
pub fn get_scan_config() -> Result<ScanConfig, String> {
    Ok(load_scan_config())
}

/// Set scan interval (seconds, minimum 30).
///
/// # Errors
///
/// Returns an error string if `secs < 30` or config save fails.
#[tauri::command]
pub fn set_scan_interval(secs: u64) -> Result<(), String> {
    if secs < 30 {
        return Err("Scan interval must be at least 30 seconds".to_string());
    }
    let mut cfg = load_scan_config();
    cfg.scan_interval_secs = secs;
    save_scan_config(&cfg)?;
    Ok(())
}

/// Enable or disable exception collection.
///
/// # Errors
///
/// Returns an error string if config save fails.
#[tauri::command]
pub fn set_exception_collector_enabled(enabled: bool) -> Result<(), String> {
    let mut cfg = load_scan_config();
    cfg.enabled = enabled;
    save_scan_config(&cfg)?;
    Ok(())
}
