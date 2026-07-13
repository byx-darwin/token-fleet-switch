//! System and proxy management commands.
//!
//! Low-level proxy lifecycle commands (`start_proxy`, `stop_proxy`,
//! `proxy_status`) have been moved to [`crate::proxy`].  This module
//! retains the health-checking variant [`get_proxy_status`] and
//! CLI-dependency management commands.

use tauri::State;

use crate::{
    dtos::{CliDependency, ProxyStatus},
    state::AppState,
};

/// Returns the current embedded proxy server status with health-check data.
///
/// Issues a GET `/admin/health` request to the proxy's admin API to
/// collect live channel-health statistics.  For a lightweight status
/// check that only inspects the task handle, use
/// [`crate::proxy::proxy_status`].
///
/// # Errors
///
/// Returns an error string if the database or HTTP operation fails.
#[tauri::command]
pub async fn get_proxy_status(state: State<'_, AppState>) -> Result<ProxyStatus, String> {
    let running = {
        let handle_lock = state
            .server_handle
            .lock()
            .map_err(|e| format!("mutex poisoned: {e}"))?;
        handle_lock
            .as_ref()
            .is_some_and(|es| !es.handle.is_finished())
    };

    if !running {
        return Ok(ProxyStatus {
            running: false,
            port: None,
            pid: None,
            uptime_secs: None,
            healthy_channels: 0,
            total_channels: 0,
            proxy_key: None,
        });
    }

    let admin_key = {
        state
            .server_handle
            .lock()
            .ok()
            .and_then(|lock| lock.as_ref().map(|es| es.admin_key.clone()))
            .unwrap_or_else(|| state.active_admin_key())
    };

    let health_url = format!("{}/admin/health", state.admin_base_url);
    let (healthy, total) = match state
        .http
        .get(&health_url)
        .header("x-admin-key", &admin_key)
        .timeout(std::time::Duration::from_secs(2))
        .send()
        .await
    {
        Ok(resp) => match resp.json::<serde_json::Value>().await {
            Ok(json) => {
                let h = json
                    .get("healthyChannels")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0) as u32;
                let t = json
                    .get("totalChannels")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0) as u32;
                (h, t)
            }
            Err(_) => (0, 0),
        },
        Err(_) => (0, 0),
    };

    Ok(ProxyStatus {
        running: true,
        port: Some(state.port),
        pid: None,
        uptime_secs: None,
        healthy_channels: healthy,
        total_channels: total,
        proxy_key: Some(state.active_proxy_key()),
    })
}

/// Returns the status of CLI dependencies (tokenless, rtk).
///
/// # Errors
///
/// Returns an error string if the database or HTTP operation fails.
#[tauri::command]
pub async fn get_cli_deps_status(
    _state: State<'_, AppState>,
) -> Result<Vec<CliDependency>, String> {
    let deps = [("tokenless", true), ("rtk", true), ("node", false)];
    Ok(deps
        .into_iter()
        .map(|(name, required)| {
            let installed = which::which(name).is_ok();
            CliDependency {
                name: (*name).into(),
                installed,
                version: None,
                required,
            }
        })
        .collect())
}

/// Checks and attempts to install CLI dependencies.
///
/// # Errors
///
/// Returns an error string if the database or HTTP operation fails.
#[tauri::command]
pub async fn download_cli_deps(state: State<'_, AppState>) -> Result<String, String> {
    state
        .agent_manager
        .download_cli_deps()
        .await
        .map_err(|e| e.to_string())
}
