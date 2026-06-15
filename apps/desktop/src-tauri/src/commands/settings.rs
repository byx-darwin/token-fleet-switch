//! Settings commands and agent config persistence.

use std::collections::BTreeMap;

use tauri::State;
use token_fleet_switch_agent_config::{ClaudeConfigResponse, read_claude_settings};

use crate::{dtos::AgentConfigState, helpers::agent_config_key, state::AppState};

/// Gets a setting value by key.
///
/// # Errors
///
/// Returns an error string if the database operation fails.
#[tauri::command]
pub async fn get_setting(
    key: String,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let conn = state.db.get().map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare("SELECT value FROM settings WHERE key = ?1")
        .map_err(|e| e.to_string())?;
    let result: Option<String> = stmt
        .query_map(r2d2_sqlite::rusqlite::params![key], |row| row.get(0))
        .map_err(|e| e.to_string())?
        .next()
        .transpose()
        .map_err(|e| e.to_string())?;
    Ok(result)
}

/// Sets a setting value by key.
///
/// # Errors
///
/// Returns an error string if the database operation fails.
#[tauri::command]
pub async fn set_setting(
    key: String,
    value: String,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let conn = state.db.get().map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, datetime('now')) ON \
         CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = datetime('now')",
        r2d2_sqlite::rusqlite::params![key, value],
    )
    .map_err(|e| e.to_string())?;
    Ok(true)
}

/// Writes agent config to the settings table synchronously.
///
/// Called from `apply_direct_config` / `apply_proxy_config` after
/// successfully writing Claude settings.
pub fn persist_agent_config(
    state: &AppState,
    agent_type: &str,
    mode: &str,
    channel_id: Option<&str>,
    model: Option<&str>,
    haiku_model: Option<&str>,
    sonnet_model: Option<&str>,
    opus_model: Option<&str>,
) {
    let conn = match state.db.get() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[persist_agent_config] DB error: {e}");
            return;
        }
    };

    let save = |key: &str, value: &str| {
        if let Err(e) = conn.execute(
            "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, datetime('now')) ON \
             CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = datetime('now')",
            r2d2_sqlite::rusqlite::params![key, value],
        ) {
            eprintln!("[persist_agent_config] failed to save {key}: {e}");
        }
    };

    save(&agent_config_key(agent_type, "", "last_mode"), mode);
    if let Some(v) = channel_id {
        save(&agent_config_key(agent_type, mode, "channel_id"), v);
    }
    if let Some(v) = model {
        save(&agent_config_key(agent_type, mode, "model"), v);
    }
    if let Some(v) = haiku_model {
        save(&agent_config_key(agent_type, mode, "haiku_model"), v);
    }
    if let Some(v) = sonnet_model {
        save(&agent_config_key(agent_type, mode, "sonnet_model"), v);
    }
    if let Some(v) = opus_model {
        save(&agent_config_key(agent_type, mode, "opus_model"), v);
    }
}

/// Saves agent config selections to the settings table.
///
/// # Errors
///
/// Returns an error string if the database operation fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn save_agent_config(
    agent_type: String,
    mode: String,
    channel_id: Option<String>,
    model: Option<String>,
    haiku_model: Option<String>,
    sonnet_model: Option<String>,
    opus_model: Option<String>,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let conn = state.db.get().map_err(|e| e.to_string())?;

    let save = |field: &str, value: &Option<String>| -> Result<(), String> {
        if let Some(v) = value {
            let key = agent_config_key(&agent_type, &mode, field);
            conn.execute(
                "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, datetime('now')) \
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = \
                 datetime('now')",
                r2d2_sqlite::rusqlite::params![key, v],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    };

    {
        let key = agent_config_key(&agent_type, "", "last_mode");
        conn.execute(
            "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, datetime('now')) ON \
             CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = datetime('now')",
            r2d2_sqlite::rusqlite::params![key, &mode],
        )
        .map_err(|e| e.to_string())?;
    }

    save("channel_id", &channel_id)?;
    save("model", &model)?;
    save("haiku_model", &haiku_model)?;
    save("sonnet_model", &sonnet_model)?;
    save("opus_model", &opus_model)?;

    Ok(true)
}

/// Loads agent config, preferring DB settings over local agent config files.
///
/// # Errors
///
/// Returns an error string if the database operation fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn load_agent_config(
    agent_type: String,
    state: State<'_, AppState>,
) -> Result<AgentConfigState, String> {
    let conn = state.db.get().map_err(|e| e.to_string())?;

    let mode_key = agent_config_key(&agent_type, "", "last_mode");
    let mut stmt = conn
        .prepare("SELECT value FROM settings WHERE key = ?1")
        .map_err(|e| e.to_string())?;
    let mode: Option<String> = stmt
        .query_map(r2d2_sqlite::rusqlite::params![&mode_key], |row| row.get(0))
        .map_err(|e| e.to_string())?
        .next()
        .transpose()
        .map_err(|e| e.to_string())?;

    let Some(ref m) = mode else {
        return Ok(load_agent_config_from_local(&agent_type));
    };

    let read_field = |field: &str| -> Result<Option<String>, String> {
        let key = agent_config_key(&agent_type, m, field);
        let mut s = conn
            .prepare("SELECT value FROM settings WHERE key = ?1")
            .map_err(|e| e.to_string())?;
        s.query_map(r2d2_sqlite::rusqlite::params![&key], |row| row.get(0))
            .map_err(|e| e.to_string())?
            .next()
            .transpose()
            .map_err(|e| e.to_string())
    };

    let channel_id = read_field("channel_id")?;
    let model = read_field("model")?;
    let haiku_model = read_field("haiku_model")?;
    let sonnet_model = read_field("sonnet_model")?;
    let opus_model = read_field("opus_model")?;

    Ok(AgentConfigState {
        mode,
        channel_id,
        model,
        haiku_model,
        sonnet_model,
        opus_model,
    })
}

/// Fallback: extract relevant params from the agent's local config file.
fn load_agent_config_from_local(agent_type: &str) -> AgentConfigState {
    if agent_type != "ClaudeCode" {
        return AgentConfigState::default();
    }

    let cfg = read_claude_settings().unwrap_or_else(|_| ClaudeConfigResponse {
        mode: "none".into(),
        env: BTreeMap::new(),
        proxy_port: None,
        raw_content: String::new(),
    });

    if cfg.mode == "none" {
        return AgentConfigState {
            mode: Some("proxy".into()),
            ..Default::default()
        };
    }

    let mode = Some(cfg.mode);
    let model = cfg.env.get("ANTHROPIC_MODEL").cloned();
    let haiku_model = cfg.env.get("ANTHROPIC_DEFAULT_HAIKU_MODEL").cloned();
    let sonnet_model = cfg.env.get("ANTHROPIC_DEFAULT_SONNET_MODEL").cloned();
    let opus_model = cfg.env.get("ANTHROPIC_DEFAULT_OPUS_MODEL").cloned();

    AgentConfigState {
        mode,
        channel_id: None,
        model,
        haiku_model,
        sonnet_model,
        opus_model,
    }
}
