//! System and proxy management commands.
//!
//! Low-level proxy lifecycle commands (`start_proxy`, `stop_proxy`,
//! `proxy_status`) have been moved to [`crate::proxy`].  This module
//! retains the health-checking variant [`get_proxy_status`] and
//! CLI-dependency management commands.
//!
//! [`get_proxy_status`] now checks DB health and channel stats directly
//! via the unified [`Storage`] trait instead of the HTTP admin API.

use tauri::State;

use crate::{
    dtos::{CliDependency, ProxyStatus},
    state::AppState,
};

/// Returns the current embedded proxy server status with health-check data.
///
/// Checks database health and channel statistics directly via the Storage
/// trait instead of the HTTP admin health endpoint.
///
/// # Errors
///
/// Returns an error string if the storage operation fails.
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

    // Check DB health and channel stats directly via Storage.
    let db_healthy = state.storage.health_check().await.unwrap_or(false);

    let (healthy, total) = if db_healthy {
        match state.storage.list_channels(None).await {
            Ok(channels) => {
                let t = channels.len() as u32;
                let h = channels
                    .iter()
                    .filter(|c| c.enabled && c.health_status == "Healthy")
                    .count() as u32;
                (h, t)
            }
            Err(_) => (0, 0),
        }
    } else {
        (0, 0)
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
/// Returns an error string if the environment check fails.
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
/// Returns an error string if the download operation fails.
#[tauri::command]
pub async fn download_cli_deps(state: State<'_, AppState>) -> Result<String, String> {
    state
        .agent_manager
        .download_cli_deps()
        .await
        .map_err(|e| e.to_string())
}
