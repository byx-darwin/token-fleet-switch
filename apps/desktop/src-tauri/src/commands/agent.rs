//! Agent management commands.

use std::collections::HashMap;

use tauri::State;
use token_fleet_switch_agent_config::get_config_paths;
use token_fleet_switch_core::{AgentType, Crud};
use token_fleet_switch_storage::SqliteAgentConfigRepo;

use crate::{
    dtos::{AgentConfigSummary, AgentStatus},
    helpers::{agent_type_display_name, parse_agent_type},
    state::AppState,
};

/// Lists all agent configurations.
///
/// # Errors
///
/// Returns an error string if the database operation fails.
#[tauri::command]
pub async fn list_agent_configs(
    state: State<'_, AppState>,
) -> Result<Vec<AgentConfigSummary>, String> {
    let repo = SqliteAgentConfigRepo::new(state.db.clone());
    let configs = repo.list_all().await.map_err(|e| e.to_string())?;

    let mut type_counts: HashMap<AgentType, u32> = HashMap::new();
    let mut type_hooks: HashMap<AgentType, bool> = HashMap::new();
    for cfg in &configs {
        *type_counts.entry(cfg.agent_type).or_default() += 1;
        type_hooks
            .entry(cfg.agent_type)
            .and_modify(|v| *v = *v || cfg.hooks_installed)
            .or_insert(cfg.hooks_installed);
    }

    if configs.is_empty() {
        let all_agents = [
            AgentType::ClaudeCode,
            AgentType::Cursor,
            AgentType::Windsurf,
            AgentType::Cline,
            AgentType::KiloCode,
            AgentType::Antigravity,
            AgentType::Augment,
            AgentType::GeminiCli,
            AgentType::Copilot,
            AgentType::OpenCode,
            AgentType::Hermes,
            AgentType::Pi,
            AgentType::Codex,
            AgentType::Openclaw,
        ];
        for agent in all_agents {
            let paths = get_config_paths(agent);
            let discovered = paths.iter().any(|p| p.exists());
            let hooks_path = paths
                .first()
                .and_then(|p| p.parent())
                .map(|d| d.join("hooks.json"));
            let hooks_installed = hooks_path.is_some_and(|p| p.exists());
            if discovered {
                type_counts.entry(agent).or_insert(1);
                type_hooks.entry(agent).or_insert(hooks_installed);
            }
        }
    }

    let mut summaries: Vec<AgentConfigSummary> = type_counts
        .into_iter()
        .map(|(at, count)| AgentConfigSummary {
            agent_type: format!("{at:?}"),
            display_name: agent_type_display_name(at).into(),
            hooks_installed: type_hooks.get(&at).copied().unwrap_or(false),
            project_count: count,
        })
        .collect();
    summaries.sort_by(|a, b| a.display_name.cmp(&b.display_name));
    Ok(summaries)
}

/// Checks which agent CLI binaries are installed on PATH.
#[tauri::command]
pub async fn check_agent_binaries() -> Vec<(String, bool)> {
    let all = [
        AgentType::ClaudeCode,
        AgentType::Cursor,
        AgentType::Windsurf,
        AgentType::Cline,
        AgentType::KiloCode,
        AgentType::Antigravity,
        AgentType::Augment,
        AgentType::GeminiCli,
        AgentType::Copilot,
        AgentType::OpenCode,
        AgentType::Hermes,
        AgentType::Pi,
    ];
    all.into_iter()
        .map(|agent| {
            let name = agent.to_binary_name();
            let installed = which::which(name).is_ok();
            (format!("{agent:?}"), installed)
        })
        .collect()
}

/// Checks the runtime environment for a given agent.
///
/// # Errors
///
/// Returns an error string if the database operation fails.
#[tauri::command]
pub async fn check_environment(
    agent: String,
    state: State<'_, AppState>,
) -> Result<token_fleet_switch_agent_config::EnvCheckResult, String> {
    let agent_type = parse_agent_type(&agent);
    state
        .agent_manager
        .check_environment(agent_type)
        .await
        .map_err(|e| e.to_string())
}

/// Returns the list of detected/installed agents and their status.
///
/// # Errors
///
/// Returns an error string if the database operation fails.
#[tauri::command]
pub async fn get_installed_agents(state: State<'_, AppState>) -> Result<Vec<AgentStatus>, String> {
    let repo = SqliteAgentConfigRepo::new(state.db.clone());
    let configs = repo.list_all().await.map_err(|e| e.to_string())?;

    let mut seen: HashMap<AgentType, bool> = HashMap::new();
    for cfg in &configs {
        seen.entry(cfg.agent_type)
            .and_modify(|v| *v = *v || cfg.hooks_installed)
            .or_insert(cfg.hooks_installed);
    }

    let all_agents = [
        AgentType::ClaudeCode,
        AgentType::Cursor,
        AgentType::Windsurf,
        AgentType::Cline,
        AgentType::KiloCode,
        AgentType::Antigravity,
        AgentType::Augment,
        AgentType::GeminiCli,
        AgentType::Copilot,
        AgentType::OpenCode,
        AgentType::Hermes,
        AgentType::Pi,
    ];

    let mut results: Vec<AgentStatus> = all_agents
        .iter()
        .map(|&at| {
            let config_valid = seen.get(&at).copied().unwrap_or(false);
            let installed = config_valid;
            AgentStatus {
                agent_type: format!("{at:?}"),
                display_name: agent_type_display_name(at).into(),
                installed,
                version: None,
                config_valid,
            }
        })
        .collect();
    results.sort_by(|a, b| a.display_name.cmp(&b.display_name));
    Ok(results)
}
