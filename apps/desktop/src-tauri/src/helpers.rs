//! Shared utility functions for the Tauri backend.

use desktop_core::AgentType;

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

/// Maps a `snake_case` protocol identifier to `PascalCase` for the frontend.
#[must_use]
pub fn protocol_snake_to_pascal(protocol: &str) -> String {
    match protocol {
        "anthropic_messages" => "AnthropicMessages".to_string(),
        "openai_chat" => "OpenaiChat".to_string(),
        "openai_responses" => "OpenaiResponses".to_string(),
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
