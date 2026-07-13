//! Claude and Codex configuration commands, plus model alias management.
//!
//! Model alias commands now read/write directly via the unified [`Storage`] trait
//! instead of making HTTP admin API calls.

use desktop_config::{
    ClaudeConfigMode, ClaudeConfigResponse, ClaudeSettingsError,
    codex_config::{write_codex_direct, write_codex_proxy},
    read_claude_settings, write_claude_settings,
};
use proxy_storage::ModelAliasRequest;
use secrecy::ExposeSecret;
use tauri::State;

use crate::{
    commands::settings::persist_agent_config,
    dtos::{AuthKeyStatus, CodexCurrentConfig},
    state::AppState,
};

/// Reads the current Claude Code `~/.claude/settings.json` configuration.
///
/// # Errors
/// Returns an error string if the file read or parse fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn get_claude_current_settings(
    _state: State<'_, AppState>,
) -> Result<ClaudeConfigResponse, String> {
    read_claude_settings().map_err(|e| match e {
        ClaudeSettingsError::NotFound(_) => {
            "Claude settings not found. Run Claude Code once to generate them.".to_string()
        }
        ClaudeSettingsError::InvalidJson(msg) => format!("Invalid Claude settings: {msg}"),
        ClaudeSettingsError::Io(msg) => format!("IO error: {msg}"),
        ClaudeSettingsError::NoEnvVars => "No env variables found in Claude settings".to_string(),
        ClaudeSettingsError::Json(msg) => format!("JSON error: {msg}"),
    })
}

/// Applies proxy mode configuration to `~/.claude/settings.json`.
///
/// # Errors
/// Returns an error string if the settings write fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn apply_proxy_config(
    model: String,
    default_sonnet_model: Option<String>,
    default_opus_model: Option<String>,
    default_haiku_model: Option<String>,
    state: State<'_, AppState>,
) -> Result<ClaudeConfigResponse, String> {
    if model.is_empty() {
        return Err("model name is required".to_string());
    }

    let port = state.port;

    // Use the proxy's actual x-api-key instead of generating a random one,
    // so the agent's ANTHROPIC_AUTH_TOKEN matches what the proxy expects.
    let auth_token = state.active_proxy_key();

    if let Ok(conn) = state.db.get() {
        let _ = conn.execute(
            "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, datetime('now')) ON \
             CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = datetime('now')",
            r2d2_sqlite::rusqlite::params!["proxy.auth_token", &auth_token],
        );
    }

    persist_agent_config(
        &state,
        "ClaudeCode",
        "proxy",
        None,
        Some(&model),
        default_haiku_model.as_deref(),
        default_sonnet_model.as_deref(),
        default_opus_model.as_deref(),
    );

    let mode = ClaudeConfigMode::Proxy {
        port,
        auth_token,
        model: model.clone(),
        default_haiku_model,
        default_sonnet_model,
        default_opus_model,
    };

    write_claude_settings(&mode).map_err(|e| format!("Failed to write settings: {e}"))?;

    read_claude_settings().map_err(|e| format!("Settings written but read failed: {e}"))
}

/// Applies direct connect mode to `~/.claude/settings.json`.
///
/// Fetches channel and model mapping data directly from Storage instead of
/// the admin HTTP API.
///
/// # Errors
/// Returns an error string if the channel is not found, is disabled, or the
/// settings write fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn apply_direct_config(
    channel_id: String,
    model: String,
    default_sonnet_model: Option<String>,
    default_opus_model: Option<String>,
    default_haiku_model: Option<String>,
    state: State<'_, AppState>,
) -> Result<ClaudeConfigResponse, String> {
    if channel_id.is_empty() {
        return Err("channel ID is required".to_string());
    }
    if model.is_empty() {
        return Err("model name is required".to_string());
    }

    // Fetch channel from Storage.
    let ch = state
        .storage
        .get_channel(&channel_id)
        .await
        .map_err(|e| format!("Storage error: {e}"))?
        .ok_or_else(|| format!("channel not found: {channel_id}"))?;

    if !ch.enabled {
        return Err(format!("channel '{}' is disabled", ch.name));
    }

    // Fetch all model mappings and find the matching one.
    let all_mappings = state
        .storage
        .list_all_mappings()
        .await
        .map_err(|e| format!("Storage error: {e}"))?;

    let binding = all_mappings.iter().find(|m| {
        m.channel_id == channel_id && (m.client_name == model || m.upstream_name == model)
    });

    let model_name = binding
        .map_or(model.as_str(), |m| m.upstream_name.as_str())
        .to_string();

    // Extract protocol info from the binding's protocols JSON.
    let (path, binding_proto_name) = binding
        .and_then(|m| {
            let parsed: Option<serde_json::Value> = serde_json::from_str(&m.protocols).ok();
            let arr = parsed.and_then(|v| v.as_array().cloned())?;
            let entry = arr.into_iter().find(|v| {
                v.get("protocol").and_then(|p| p.as_str()) == Some("AnthropicMessages")
            })?;
            let p = entry
                .get("path")
                .and_then(|p| p.as_str().map(String::from))
                .unwrap_or_default();
            let name = entry
                .get("protocol")
                .and_then(|p| p.as_str())
                .unwrap_or("AnthropicMessages")
                .to_string();
            Some((p, name))
        })
        .unwrap_or_else(|| (String::new(), "AnthropicMessages".to_string()));

    let proto_snake = crate::helpers::protocol_pascal_to_snake(&binding_proto_name);

    // Extract base URL from channel protocols.
    let channel_protocols: Vec<serde_json::Value> =
        serde_json::from_str(&ch.protocols).unwrap_or_default();

    let base_url = channel_protocols
        .iter()
        .find(|v| v.get("protocol").and_then(|p| p.as_str()) == Some(&proto_snake))
        .or_else(|| channel_protocols.first())
        .and_then(|v| v.get("baseUrl").and_then(|u| u.as_str()))
        .unwrap_or_default();

    let full_base_url = format!("{base_url}{path}");

    let api_key = ch.api_key.expose_secret().to_string();

    persist_agent_config(
        &state,
        "ClaudeCode",
        "direct",
        Some(&channel_id),
        Some(&model_name),
        default_haiku_model.as_deref(),
        default_sonnet_model.as_deref(),
        default_opus_model.as_deref(),
    );

    let mode = ClaudeConfigMode::Direct {
        base_url: full_base_url,
        api_key,
        model: model_name,
        default_haiku_model,
        default_sonnet_model,
        default_opus_model,
    };

    write_claude_settings(&mode).map_err(|e| format!("Failed to write settings: {e}"))?;

    read_claude_settings().map_err(|e| format!("Settings written but read failed: {e}"))
}

/// Reads the current Codex `~/.codex/config.toml` configuration.
///
/// Also checks if the auth key in `auth.json` matches the proxy's current key.
///
/// # Errors
/// Returns an error string if the file read or parse fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn get_codex_config(state: State<'_, AppState>) -> Result<CodexCurrentConfig, String> {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map_err(|_| "HOME not set".to_string())?;
    let codex_dir = std::path::PathBuf::from(&home).join(".codex");
    let config_path = codex_dir.join("config.toml");

    let raw = std::fs::read_to_string(&config_path).unwrap_or_default();
    if raw.is_empty() {
        return Ok(CodexCurrentConfig {
            exists: false,
            model: None,
            model_provider: None,
            base_url: None,
            wire_api: None,
            requires_openai_auth: false,
            auth_key_status: AuthKeyStatus::NotConfigured,
            raw: String::new(),
        });
    }

    let parsed: toml::Value = toml::from_str(&raw).map_err(|e| format!("Invalid TOML: {e}"))?;

    let model = parsed
        .get("model")
        .and_then(|v| v.as_str().map(String::from));
    let model_provider = parsed
        .get("model_provider")
        .and_then(|v| v.as_str().map(String::from));
    let base_url = parsed
        .get("model_providers")
        .and_then(|v| v.get("custom"))
        .and_then(|v| v.get("base_url"))
        .and_then(|v| v.as_str().map(String::from));
    let wire_api = parsed
        .get("model_providers")
        .and_then(|v| v.get("custom"))
        .and_then(|v| v.get("wire_api"))
        .and_then(|v| v.as_str().map(String::from));
    let requires_openai_auth = parsed
        .get("model_providers")
        .and_then(|v| v.get("custom"))
        .and_then(|v| v.get("requires_openai_auth"))
        .and_then(toml::Value::as_bool)
        .unwrap_or(false);

    // Check auth key synchronization
    let auth_key_status = check_codex_auth_key_status(&codex_dir, &state);

    Ok(CodexCurrentConfig {
        exists: true,
        model,
        model_provider,
        base_url,
        wire_api,
        requires_openai_auth,
        auth_key_status,
        raw,
    })
}

/// Checks if the Codex auth key matches the proxy's current key.
fn check_codex_auth_key_status(codex_dir: &std::path::Path, state: &AppState) -> AuthKeyStatus {
    let auth_path = codex_dir.join("auth.json");

    // Read auth.json
    let Ok(auth_content) = std::fs::read_to_string(&auth_path) else {
        return AuthKeyStatus::NotConfigured;
    };

    // Parse and extract OPENAI_API_KEY
    let Ok(auth_json) = serde_json::from_str::<serde_json::Value>(&auth_content) else {
        return AuthKeyStatus::NotConfigured;
    };

    let codex_key = match auth_json.get("OPENAI_API_KEY").and_then(|v| v.as_str()) {
        Some(key) if !key.is_empty() => key,
        _ => return AuthKeyStatus::NotConfigured,
    };

    // Get proxy's current key
    let proxy_key = state.active_proxy_key();
    if proxy_key.is_empty() {
        return AuthKeyStatus::ProxyUnavailable;
    }

    // Compare
    if codex_key == proxy_key {
        AuthKeyStatus::InSync
    } else {
        AuthKeyStatus::OutOfSync
    }
}

/// Applies Codex configuration to `~/.codex/`.
///
/// # Errors
/// Returns an error string if the settings write fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn apply_codex_config(
    mode: String,
    model: String,
    channel_id: Option<String>,
    base_url: Option<String>,
    api_key: Option<String>,
    aliases: Option<Vec<serde_json::Value>>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    if model.is_empty() {
        return Err("model name is required".to_string());
    }

    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map_err(|_| "HOME not set".to_string())?;
    let codex_dir = std::path::PathBuf::from(home).join(".codex");

    if let Some(ref alias_list) = aliases {
        sync_model_aliases(&state, alias_list)
            .await
            .map_err(|e| format!("Failed to sync model aliases: {e}"))?;
    }

    match mode.as_str() {
        "proxy" => {
            let port = state.port;
            let auth_token = state.active_proxy_key();

            if let Ok(conn) = state.db.get() {
                let _ = conn.execute(
                    "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, \
                     datetime('now')) ON CONFLICT(key) DO UPDATE SET value = excluded.value, \
                     updated_at = datetime('now')",
                    r2d2_sqlite::rusqlite::params!["proxy.auth_token", &auth_token],
                );
            }

            persist_agent_config(
                &state,
                "Codex",
                "proxy",
                None,
                Some(&model),
                None,
                None,
                None,
            );

            write_codex_proxy(&codex_dir, port, &auth_token, &model)
                .map_err(|e| format!("Failed to write Codex proxy config: {e}"))?;

            Ok(format!(
                "Codex proxy mode configured (port {port}, model {model})"
            ))
        }
        "direct" => {
            let base_url = base_url.ok_or("base_url required for direct mode")?;
            let api_key = api_key.ok_or("api_key required for direct mode")?;
            let channel_id = channel_id.ok_or("channel_id required for direct mode")?;

            persist_agent_config(
                &state,
                "Codex",
                "direct",
                Some(&channel_id),
                Some(&model),
                None,
                None,
                None,
            );

            write_codex_direct(&codex_dir, &base_url, &api_key, &model)
                .map_err(|e| format!("Failed to write Codex direct config: {e}"))?;

            Ok(format!(
                "Codex direct mode configured (channel {channel_id}, model {model})"
            ))
        }
        _ => Err(format!(
            "Unknown mode: {mode}. Expected 'proxy' or 'direct'."
        )),
    }
}

/// Sync model aliases — delete existing, create new via Storage.
async fn sync_model_aliases(state: &AppState, aliases: &[serde_json::Value]) -> Result<(), String> {
    // Delete all existing aliases.
    let existing = state
        .storage
        .list_model_aliases()
        .await
        .map_err(|e| format!("fetch aliases: {e}"))?;

    for a in &existing {
        if let Err(e) = state.storage.delete_model_alias(a.id).await {
            tracing::warn!(alias_id = a.id, error = %e, "failed to delete alias during sync");
        }
    }

    // Create new aliases.
    for a in aliases {
        let request: ModelAliasRequest =
            serde_json::from_value(a.clone()).map_err(|e| format!("invalid alias JSON: {e}"))?;
        if let Err(e) = state.storage.upsert_model_alias(&request).await {
            tracing::warn!(?request, error = %e, "failed to upsert alias during sync");
        }
    }

    // Hot-reload so model alias changes take effect.
    if let Err(e) =
        proxy_router::reload_channels_from_storage(state.storage.as_ref(), &state.channels_swap)
            .await
    {
        tracing::warn!(error = %e, "failed to reload channels after alias sync");
    }

    Ok(())
}

/// Fetch model aliases from Storage.
///
/// # Errors
/// Returns an error string if the storage operation fails.
#[tauri::command]
pub async fn list_model_aliases(
    state: State<'_, AppState>,
) -> Result<Vec<proxy_storage::ModelAlias>, String> {
    state
        .storage
        .list_model_aliases()
        .await
        .map_err(|e| format!("list aliases failed: {e}"))
}

/// Create or update a model alias via Storage.
///
/// # Errors
/// Returns an error string if the storage operation fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn create_model_alias(
    request: serde_json::Value,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let alias_request: ModelAliasRequest =
        serde_json::from_value(request).map_err(|e| format!("invalid alias request: {e}"))?;

    let alias = state
        .storage
        .upsert_model_alias(&alias_request)
        .await
        .map_err(|e| format!("create alias failed: {e}"))?;

    // Hot-reload so alias changes take effect.
    if let Err(e) =
        proxy_router::reload_channels_from_storage(state.storage.as_ref(), &state.channels_swap)
            .await
    {
        tracing::warn!(error = %e, "failed to reload channels after alias create");
    }

    serde_json::to_value(alias).map_err(|e| format!("serialize alias: {e}"))
}

/// Delete a model alias by ID via Storage.
///
/// # Errors
/// Returns an error string if the storage operation fails.
#[tauri::command]
pub async fn delete_model_alias(
    id: i64,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    state
        .storage
        .delete_model_alias(id)
        .await
        .map_err(|e| format!("delete alias failed: {e}"))?;

    // Hot-reload so alias changes take effect.
    if let Err(e) =
        proxy_router::reload_channels_from_storage(state.storage.as_ref(), &state.channels_swap)
            .await
    {
        tracing::warn!(error = %e, "failed to reload channels after alias delete");
    }

    Ok(serde_json::json!({"deleted": true, "id": id}))
}
