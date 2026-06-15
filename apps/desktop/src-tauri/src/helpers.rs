//! Shared utility functions for the Tauri backend.

use token_fleet_switch_core::AgentType;

use crate::{dtos::AdminCostAggregate, state::AppState};

/// Parses a string to an [`AgentType`], returning [`AgentType::ClaudeCode`] on failure.
#[must_use]
pub fn parse_agent_type(s: &str) -> AgentType {
    match s.to_lowercase().as_str() {
        "cursor" => AgentType::Cursor,
        "windsurf" => AgentType::Windsurf,
        "cline" => AgentType::Cline,
        "kilocode" | "kilo_code" => AgentType::KiloCode,
        "antigravity" => AgentType::Antigravity,
        "augment" => AgentType::Augment,
        "gemini" | "gemini_cli" => AgentType::GeminiCli,
        "copilot" => AgentType::Copilot,
        "opencode" => AgentType::OpenCode,
        "hermes" => AgentType::Hermes,
        "pi" => AgentType::Pi,
        "codex" => AgentType::Codex,
        _ => AgentType::ClaudeCode,
    }
}

/// Returns a human-readable display name for an [`AgentType`].
#[must_use]
pub fn agent_type_display_name(at: AgentType) -> &'static str {
    match at {
        AgentType::ClaudeCode => "Claude Code",
        AgentType::Cursor => "Cursor",
        AgentType::Windsurf => "Windsurf",
        AgentType::Cline => "Cline",
        AgentType::KiloCode => "Kilo Code",
        AgentType::Antigravity => "Antigravity",
        AgentType::Augment => "Augment Code",
        AgentType::GeminiCli => "Gemini CLI",
        AgentType::Copilot => "GitHub Copilot",
        AgentType::OpenCode => "OpenCode",
        AgentType::Hermes => "Hermes",
        AgentType::Pi => "Pi",
        AgentType::Codex => "Codex",
        AgentType::Openclaw => "Openclaw",
    }
}

/// Helper: fetches JSON from the Admin API.
///
/// # Errors
///
/// Returns an error string on HTTP client build failure, network request failure,
/// or JSON deserialization failure.
#[allow(
    dead_code,
    reason = "admin_get is used via Tauri command registration but clippy does not detect this"
)]
pub async fn admin_get<T: serde::de::DeserializeOwned>(
    state: &AppState,
    path: &str,
) -> Result<T, String> {
    let url = format!("{}{path}", state.admin_base_url);
    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_millis(500))
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))?;
    client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Admin API request failed: {e}"))?
        .json::<T>()
        .await
        .map_err(|e| format!("Admin API parse failed: {e}"))
}

/// Returns the local timezone offset in minutes east of UTC.
#[must_use]
pub fn local_tz_offset_minutes() -> i32 {
    chrono::Local::now().offset().local_minus_utc() / 60
}

/// Helper: fetches cost report aggregates from Admin API.
///
/// # Errors
///
/// Returns an error string on network request failure or JSON deserialization failure.
pub async fn fetch_cost_report(
    state: &AppState,
    project: &str,
    days: u32,
) -> Result<Vec<AdminCostAggregate>, String> {
    let tz = local_tz_offset_minutes();
    let url = if project.is_empty() {
        format!(
            "{}/admin/cost-records/report?days={days}&tz_offset={tz}",
            state.admin_base_url
        )
    } else {
        format!(
            "{}/admin/cost-records/report?project={project}&days={days}&tz_offset={tz}",
            state.admin_base_url
        )
    };
    state
        .http
        .get(&url)
        .header("x-admin-key", &state.active_admin_key())
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?
        .json::<Vec<AdminCostAggregate>>()
        .await
        .map_err(|e| format!("JSON parse: {e}"))
}

/// Extracts the model name from a `group_key` like "project|model-name|2026-06".
#[must_use]
pub fn extract_model_from_key(key: &str) -> String {
    let parts: Vec<&str> = key.split('|').collect();
    if parts.len() >= 2 {
        parts.get(1).map_or_else(String::new, |s| (*s).to_string())
    } else {
        key.to_string()
    }
}

/// Maps a `PascalCase` protocol name to the `snake_case` format used by agent-proxy-rust.
#[must_use]
pub fn protocol_pascal_to_snake(protocol: &str) -> String {
    match protocol {
        "AnthropicMessages" => "anthropic_messages".to_string(),
        "OpenaiChat" => "openai_chat".to_string(),
        "OpenaiResponses" => "openai_responses".to_string(),
        other => other.to_string(),
    }
}

/// Builds a settings-table key for agent config storage.
#[must_use]
pub fn agent_config_key(agent_type: &str, mode: &str, field: &str) -> String {
    if mode.is_empty() {
        format!("agent.{agent_type}.{field}")
    } else {
        format!("agent.{agent_type}.{mode}.{field}")
    }
}

/// Extracts a channel's API key from the admin API channel JSON.
///
/// # Errors
///
/// Returns a user-facing error string if `apiKeyRef` is missing or empty.
pub fn extract_channel_api_key(channel_json: &serde_json::Value) -> Result<String, String> {
    let key = channel_json["apiKeyRef"].as_str().unwrap_or("").to_string();
    if key.is_empty() {
        return Err(
            "Channel has no API key configured. Please set an API key in Channel settings."
                .to_string(),
        );
    }
    Ok(key)
}
