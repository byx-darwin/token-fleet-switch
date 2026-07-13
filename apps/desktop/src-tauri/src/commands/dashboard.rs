//! Dashboard commands: health status, realtime cost, switch logs.
//!
//! All commands now read directly via the unified [`Storage`] trait
//! instead of making HTTP admin API calls.

use desktop_core::cost_analyzer::RealtimeCost;
use proxy_storage::{CostGroupBy, TimeRange};
use tauri::State;

use crate::{dtos::ProxyStatus, state::AppState};

/// Returns overall system health status including channel health and proxy state.
///
/// # Errors
///
/// Returns an error string if the database or storage operation fails.
#[tauri::command]
pub async fn get_health_status(state: State<'_, AppState>) -> Result<ProxyStatus, String> {
    let db_ok = state.db.get().is_ok();
    let (total, healthy) = if db_ok {
        match state.storage.list_channels(None).await {
            Ok(channels) => {
                let t = channels.len() as u32;
                let h = channels
                    .iter()
                    .filter(|c| c.enabled && c.health_status == "Healthy")
                    .count() as u32;
                (t, h)
            }
            Err(_) => (0, 0),
        }
    } else {
        (0, 0)
    };

    let running = state
        .server_handle
        .lock()
        .map_err(|e| format!("mutex poisoned: {e}"))?
        .as_ref()
        .is_some_and(|es| !es.handle.is_finished());

    Ok(ProxyStatus {
        running: db_ok && running,
        port: Some(state.port),
        pid: None,
        uptime_secs: None,
        healthy_channels: healthy,
        total_channels: total,
        proxy_key: None,
    })
}

/// Returns real-time cost snapshot for a project via Storage.
///
/// # Errors
///
/// Returns an error string if the storage operation fails.
#[tauri::command]
pub async fn get_realtime_cost(
    project: String,
    state: State<'_, AppState>,
) -> Result<RealtimeCost, String> {
    let today_range = make_daily_range(&project, 1);
    let month_range = make_daily_range(&project, 30);

    let today_aggregates = state
        .storage
        .aggregate_costs(CostGroupBy::Daily, today_range)
        .await
        .map_err(|e| format!("today cost query failed: {e}"))?;

    let month_aggregates = state
        .storage
        .aggregate_costs(CostGroupBy::Daily, month_range)
        .await
        .map_err(|e| format!("month cost query failed: {e}"))?;

    let today_cost = rust_decimal::Decimal::from_f64_retain(
        today_aggregates.iter().map(|a| a.total_actual_cost).sum(),
    )
    .unwrap_or(rust_decimal::Decimal::ZERO);

    let month_cost = rust_decimal::Decimal::from_f64_retain(
        month_aggregates.iter().map(|a| a.total_actual_cost).sum(),
    )
    .unwrap_or(rust_decimal::Decimal::ZERO);

    Ok(RealtimeCost {
        session_cost: rust_decimal::Decimal::ZERO,
        today_cost,
        month_cost,
    })
}

/// Build a [`TimeRange`] from a project name and day count.
fn make_daily_range(project: &str, days: u32) -> TimeRange {
    let end = chrono::Utc::now().timestamp();
    let start = end - i64::from(days) * 86_400;
    TimeRange {
        start,
        end,
        project: if project.is_empty() {
            None
        } else {
            Some(project.to_string())
        },
    }
}

/// Returns recent channel switch event logs via Storage.
///
/// # Errors
///
/// Returns an error string if the storage operation fails.
#[tauri::command]
pub async fn get_switch_logs(
    limit: Option<u32>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let limit = limit.unwrap_or(20).min(100);
    let logs = state
        .storage
        .query_switch_logs(Some(limit))
        .await
        .map_err(|e| format!("switch logs query failed: {e}"))?;

    serde_json::to_value(logs).map_err(|e| format!("serialize logs: {e}"))
}
