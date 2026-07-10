//! Proxy server management for the Tauri application.
//!
//! Provides Tauri commands for starting, stopping, and querying the embedded
//! proxy server. The proxy server runs in-process using `proxy-core` and the
//! middleware stack from `proxy-bridge`, `proxy-compress`, `proxy-cost`, and
//! `proxy-router`.
//!
//! # Database path
//!
//! The database path is resolved via the `TOKEN_FLEET_DB_PATH` environment
//! variable. If unset, it defaults to `~/.tokenfleet-ai/token-fleet-switch/agent-proxy.db`.

use tauri::State;
use tracing::{error, info};

use crate::{dtos::ProxyStatus, embedded_server, state::AppState};

/// Proxy-specific application configuration.
///
/// Separate from [`AppState`] so proxy settings can be configured
/// independently of the broader application state.
#[derive(Debug, Clone)]
pub struct AppConfig {
    /// Port the proxy server listens on.
    pub proxy_port: u16,
    /// Path to the `SQLite` database file used by the proxy.
    pub db_path: String,
}

/// Start the embedded proxy server.
///
/// If the server is already running, this is a no-op and returns `Ok`
/// with the current status.  Otherwise, builds the full middleware stack
/// (compress, model-alias, router, bridge, cost) via
/// [`embedded_server::start_embedded_server`] and spawns the axum
/// listener on `127.0.0.1:{port}`.
///
/// The `db_path` parameter is an optional override for the proxy
/// database location.  When `None`, the default path is resolved via
/// [`resolve_proxy_db_path`].
///
/// # Errors
///
/// Returns a human-readable error string if the database cannot be
/// opened, the middleware stack fails to initialize, or the TCP port
/// cannot be bound.
#[tauri::command]
pub async fn start_proxy(
    db_path: Option<String>,
    _app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<ProxyStatus, String> {
    // Check if already running
    {
        let handle_lock = state
            .server_handle
            .lock()
            .map_err(|e| format!("mutex poisoned: {e}"))?;
        if handle_lock
            .as_ref()
            .is_some_and(|es| !es.handle.is_finished())
        {
            info!("Proxy server already running");
            return Ok(ProxyStatus {
                running: true,
                port: Some(state.port),
                pid: None,
                uptime_secs: None,
                healthy_channels: 0,
                total_channels: 0,
                proxy_key: None,
            });
        }
    }

    // Resolve proxy database path (use provided override or default)
    let db_path = db_path
        .filter(|p| !p.is_empty())
        .map_or_else(resolve_proxy_db_path, std::path::PathBuf::from);

    let port = state.port;

    info!("Starting proxy server on port {port}...");

    let embedded = embedded_server::start_embedded_server(
        &db_path,
        port,
        state.admin_key.clone(),
        state.db.clone(),
    )
    .await
    .map_err(|e| {
        error!("Failed to start proxy server: {e}");
        format!("Failed to start proxy server: {e}")
    })?;

    let proxy_key = embedded.proxy_key.clone();

    // Store the handle so the stop command can abort it
    *state
        .server_handle
        .lock()
        .map_err(|e| format!("mutex poisoned: {e}"))? = Some(embedded);

    info!("Proxy server started on port {port}");

    Ok(ProxyStatus {
        running: true,
        port: Some(port),
        pid: None,
        uptime_secs: Some(0),
        healthy_channels: 0,
        total_channels: 0,
        proxy_key: Some(proxy_key),
    })
}

/// Stop the embedded proxy server.
///
/// Aborts the spawned axum task via [`tokio::task::JoinHandle::abort`].
/// If no server is running, this is a no-op and returns `Ok(true)`.
///
/// # Errors
///
/// Returns a human-readable error string if the internal mutex is poisoned.
#[tauri::command]
pub async fn stop_proxy(state: State<'_, AppState>) -> Result<bool, String> {
    let mut handle_lock = state
        .server_handle
        .lock()
        .map_err(|e| format!("mutex poisoned: {e}"))?;

    if let Some(embedded) = handle_lock.take() {
        embedded.handle.abort();
        info!("Proxy server stopped");
    } else {
        info!("No proxy server to stop");
    }

    Ok(true)
}

/// Returns the lightweight proxy server status.
///
/// This is a simpler counterpart to [`get_proxy_status`](crate::commands::system::get_proxy_status)
/// that only checks whether the spawned task is still alive.  It does
/// not issue a health-check HTTP request to the proxy's admin API.
///
/// # Errors
///
/// Returns a human-readable error string if the internal mutex is poisoned.
#[tauri::command]
pub async fn proxy_status(state: State<'_, AppState>) -> Result<ProxyStatus, String> {
    let running = {
        let handle_lock = state
            .server_handle
            .lock()
            .map_err(|e| format!("mutex poisoned: {e}"))?;
        handle_lock
            .as_ref()
            .is_some_and(|es| !es.handle.is_finished())
    };

    Ok(ProxyStatus {
        running,
        port: if running { Some(state.port) } else { None },
        pid: None,
        uptime_secs: None,
        healthy_channels: 0,
        total_channels: 0,
        proxy_key: if running {
            Some(state.active_proxy_key())
        } else {
            None
        },
    })
}

/// Resolves the proxy database file path.
///
/// Checks the `TOKEN_FLEET_DB_PATH` environment variable first.
/// Falls back to `~/.tokenfleet-ai/token-fleet-switch/agent-proxy.db`.
#[must_use]
pub fn resolve_proxy_db_path() -> std::path::PathBuf {
    if let Ok(db_path) = std::env::var("TOKEN_FLEET_DB_PATH") {
        let path = std::path::PathBuf::from(&db_path);
        if !db_path.is_empty() {
            tracing::debug!(%db_path, "using TOKEN_FLEET_DB_PATH for proxy database");
            return path;
        }
    }

    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map_or_else(|_| std::path::PathBuf::from("."), std::path::PathBuf::from);

    let default_path = home
        .join(".tokenfleet-ai")
        .join("token-fleet-switch")
        .join("agent-proxy.db");

    tracing::debug!(
        path = %default_path.display(),
        "using default proxy database path"
    );

    default_path
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code uses unwrap/expect for assertions"
)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_proxy_db_path_returns_valid_path() {
        let path = resolve_proxy_db_path();
        // The returned path should end with agent-proxy.db
        assert!(path.ends_with("agent-proxy.db"));
    }

    #[test]
    fn test_resolve_proxy_db_path_contains_dot_tokenfleet() {
        let path = resolve_proxy_db_path();
        let path_str = path.to_string_lossy();
        assert!(
            path_str.contains(".tokenfleet-ai"),
            "expected path to contain .tokenfleet-ai, got: {path_str}"
        );
    }

    #[test]
    fn test_app_config_debug_format() {
        let config = AppConfig {
            proxy_port: 8787,
            db_path: "/tmp/test.db".into(),
        };
        let debug_str = format!("{config:?}");
        assert!(debug_str.contains("8787"));
        assert!(debug_str.contains("/tmp/test.db"));
    }
}
