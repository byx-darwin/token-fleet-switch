//! Version check and upgrade commands for the app itself and dev tools.

use tauri::State;
use token_fleet_switch_agent_config::ToolVersionStatus;

use crate::state::AppState;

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

/// Returns the current app version from `Cargo.toml`.
#[must_use]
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
    state: State<'_, AppState>,
) -> Result<ToolVersionStatus, String> {
    Ok(state.agent_manager.check_tool_version(&tool).await)
}

/// Upgrades a development tool to the latest GitHub release version.
///
/// # Errors
///
/// Returns an error string if the download or installation fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn upgrade_tool(tool: String, state: State<'_, AppState>) -> Result<String, String> {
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
pub async fn check_app_update(app: tauri::AppHandle) -> Result<UpdateCheckResult, String> {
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
pub async fn install_app_update(app: tauri::AppHandle) -> Result<(), String> {
    use tauri_plugin_updater::UpdaterExt;

    let updater = app.updater().map_err(|e| format!("updater error: {e}"))?;
    let update = updater
        .check()
        .await
        .map_err(|e| format!("update check failed: {e}"))?
        .ok_or_else(|| "no update available".to_string())?;

    let on_chunk = |chunk_length: usize, content_length: Option<u64>| {
        tracing::debug!(
            chunk_length,
            content_length,
            "update download progress"
        );
    };

    let on_download_finish = || {
        tracing::info!("update download complete");
    };

    update
        .download_and_install(on_chunk, on_download_finish)
        .await
        .map_err(|e| format!("download/install failed: {e}"))?;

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
    state: State<'_, AppState>,
) -> Result<(), String> {
    let conn = state.db.get().map_err(|e| format!("db error: {e}"))?;
    conn.execute(
        "INSERT OR REPLACE INTO settings (key, value) VALUES ('update.skipped_version', ?1)",
        r2d2_sqlite::rusqlite::params![version],
    )
    .map_err(|e| format!("failed to save skip version: {e}"))?;
    Ok(())
}
