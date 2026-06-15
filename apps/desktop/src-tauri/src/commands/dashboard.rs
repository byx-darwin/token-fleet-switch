//! Dashboard commands: health status, realtime cost, switch logs.

use tauri::State;
use token_fleet_switch_core::{Crud, HealthStatus, cost_analyzer::RealtimeCost};
use token_fleet_switch_storage::SqliteChannelRepo;

use crate::{dtos::ProxyStatus, helpers::fetch_cost_report, state::AppState};

/// Returns overall system health status including channel health and proxy state.
///
/// # Errors
///
/// Returns an error string if the database or HTTP operation fails.
#[tauri::command]
pub async fn get_health_status(state: State<'_, AppState>) -> Result<ProxyStatus, String> {
    let db_ok = state.db.get().is_ok();
    let (total, healthy) = if db_ok {
        let repo = SqliteChannelRepo::new(state.db.clone());
        match repo.list_all().await {
            Ok(channels) => {
                let t = channels.len() as u32;
                let h = channels
                    .iter()
                    .filter(|c| c.enabled && c.health_status == HealthStatus::Healthy)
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

/// Returns real-time cost snapshot for a project via Admin API.
///
/// # Errors
///
/// Returns an error string if the database or HTTP operation fails.
#[tauri::command]
pub async fn get_realtime_cost(
    project: String,
    state: State<'_, AppState>,
) -> Result<RealtimeCost, String> {
    let today = fetch_cost_report(&state, &project, 1).await?;
    let month = fetch_cost_report(&state, &project, 30).await?;
    let today_cost =
        rust_decimal::Decimal::from_f64_retain(today.iter().map(|a| a.total_actual_cost).sum())
            .unwrap_or(rust_decimal::Decimal::ZERO);
    let month_cost =
        rust_decimal::Decimal::from_f64_retain(month.iter().map(|a| a.total_actual_cost).sum())
            .unwrap_or(rust_decimal::Decimal::ZERO);
    Ok(RealtimeCost {
        session_cost: rust_decimal::Decimal::ZERO,
        today_cost,
        month_cost,
    })
}

/// Returns recent channel switch event logs via Admin API.
///
/// # Errors
///
/// Returns an error string if the database or HTTP operation fails.
#[tauri::command]
pub async fn get_switch_logs(
    limit: Option<u32>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let limit = limit.unwrap_or(20).min(100);
    let url = format!("{}/admin/switch-logs?limit={limit}", state.admin_base_url,);
    state
        .http
        .get(&url)
        .header("x-admin-key", &state.active_admin_key())
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?
        .json::<serde_json::Value>()
        .await
        .map_err(|e| format!("JSON parse: {e}"))
}
