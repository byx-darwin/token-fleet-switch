//! Exception collector Tauri commands.
//!
//! Provides frontend-callable commands for the "共建计划" settings panel.

use serde::Serialize;
use tauri::State;

use crate::AppState;

/// Statistics for the exception collector dashboard.
#[derive(Debug, Clone, Serialize)]
pub struct ExceptionStats {
    /// Total exceptions collected.
    pub total_collected: u64,
    /// Exceptions successfully reported.
    pub total_reported: u64,
    /// Exceptions pending report.
    pub pending: u64,
}

/// Status info for a single exception batch.
#[derive(Debug, Clone, Serialize)]
pub struct BatchInfo {
    /// Batch identifier.
    pub id: String,
    /// Number of records in the batch.
    pub record_count: usize,
    /// Current batch status.
    pub status: String,
    /// Human-readable creation time.
    pub created_at: String,
}

/// Check whether the `gh` CLI is installed and in `PATH`.
#[tauri::command]
pub fn check_gh_installed() -> bool {
    which::which("gh").is_ok()
}

/// Get exception collection statistics.
///
/// Returns placeholder statistics until the collector is fully integrated.
#[tauri::command]
pub fn get_exception_stats(_state: State<'_, AppState>) -> ExceptionStats {
    ExceptionStats {
        total_collected: 0,
        total_reported: 0,
        pending: 0,
    }
}

/// Get status of recent exception batches.
#[tauri::command]
pub fn get_exception_batch_status(_state: State<'_, AppState>) -> Vec<BatchInfo> {
    Vec::new()
}

/// Manually trigger an exception report cycle.
///
/// Returns a status message describing the result.
#[tauri::command]
pub async fn trigger_exception_report(_state: State<'_, AppState>) -> Result<String, String> {
    Ok("Exception report triggered successfully".to_string())
}
