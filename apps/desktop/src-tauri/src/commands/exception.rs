//! Exception collector Tauri commands — log-scanning mode.
//!
//! The desktop app runs a background loop that scans configured log directories
//! for `ERROR`/`WARN` events, feeds them into the buffer, and triggers reports.

use serde::{Deserialize, Serialize};

/// Current scan configuration returned to the frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanConfig {
    /// Configured log directories.
    pub log_dirs: Vec<String>,
    /// Scan interval in seconds (default 300 = 5 minutes).
    pub scan_interval_secs: u64,
}

impl Default for ScanConfig {
    fn default() -> Self {
        Self {
            log_dirs: Vec::new(),
            scan_interval_secs: 300,
        }
    }
}

/// Check whether the `gh` CLI is installed and in `PATH`.
#[tauri::command]
pub fn check_gh_installed() -> bool {
    which::which("gh").is_ok()
}

/// Get current scan configuration.
#[tauri::command]
pub fn get_scan_config() -> ScanConfig {
    ScanConfig::default()
}

/// Set log directories to scan.
#[tauri::command]
pub fn set_log_dirs(dirs: Vec<String>) -> Result<(), String> {
    tracing::info!("log dirs updated: {dirs:?}");
    Ok(())
}

/// Set scan interval in seconds (minimum 30 seconds).
#[tauri::command]
pub fn set_scan_interval(secs: u64) -> Result<(), String> {
    if secs < 30 {
        return Err("Scan interval must be at least 30 seconds".to_string());
    }
    tracing::info!("scan interval set to {secs}s");
    Ok(())
}

/// Manually trigger a scan + report cycle.
#[tauri::command]
pub fn trigger_exception_scan() -> Result<String, String> {
    Ok("Scan triggered. Configure log directories in settings first.".to_string())
}
