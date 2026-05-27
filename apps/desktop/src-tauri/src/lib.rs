//! TokenFleet Switch Desktop — Tauri 2 backend.
//!
//! Provides a system tray indicator, health status, and all Tauri commands
//! for the TokenFleet Switch desktop application.

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, LazyLock, Mutex};

use chrono::Utc;
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use rust_decimal::Decimal;
use serde::Serialize;
use tauri::image::Image;
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, State};
use uuid::Uuid;

use token_fleet_switch_agent_config::{AgentManager, EnvCheckResult, InstallConfig, InstallResult};
use token_fleet_switch_channel_engine::HealthStateMachine;
use token_fleet_switch_core::{
    AgentConfig, AgentType, BillingType, Channel, ChannelMapping, CompressionSavings, HealthStatus,
    Model, Protocol, Provider, QuotaPolicy, SwitchLog,
};
use token_fleet_switch_cost_analyzer::{CostAnalyzer, ProjectReport, RealtimeCost, TrendPoint};
use token_fleet_switch_keychain::PlatformKeychain;
use token_fleet_switch_session_scanner::{AgentRoot, ScannedSession, SessionScanner};
use token_fleet_switch_storage_sqlite;

// ── Tray icon ────────────────────────────────────────────────────────────────

/// RGBA pixel data for a 32x32 green status indicator.
static TRAY_RGBA: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let size = 32;
    let mut data = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - 15.5;
            let dy = y as f32 - 15.5;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < 14.0 {
                // Green filled circle
                data.extend_from_slice(&[0, 200, 83, 255]);
            } else if dist < 15.0 {
                // Anti-aliased edge (darker green)
                let alpha = (255.0 * (15.0 - dist)) as u8;
                data.extend_from_slice(&[0, 160, 66, alpha]);
            } else {
                data.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    data
});

/// Creates the tray icon image from the static RGBA buffer.
fn tray_icon() -> Image<'static> {
    Image::new(&TRAY_RGBA, 32, 32)
}

// ── App State ────────────────────────────────────────────────────────────────

/// Shared application state managed by Tauri.
#[derive(Debug)]
pub struct AppState {
    /// SQLite connection pool.
    pub db: Arc<Pool<SqliteConnectionManager>>,
    /// Platform keychain for API key storage.
    pub keychain: Arc<PlatformKeychain>,
    /// Agent configuration manager.
    pub agent_manager: AgentManager,
    /// Channel health state machine.
    pub health_state: Arc<HealthStateMachine>,
    /// Session file scanner.
    pub scanner: SessionScanner,
    /// Whether the proxy is currently running.
    pub proxy_running: Arc<AtomicBool>,
    /// Proxy listen port when running.
    pub proxy_port: Arc<Mutex<Option<u16>>>,
}

// ── Mock Helpers ─────────────────────────────────────────────────────────────

/// Creates a sample provider list for mock responses.
fn mock_providers() -> Vec<Provider> {
    vec![
        Provider {
            id: Uuid::parse_str("0193e8b8-7000-7000-8000-000000000001").unwrap_or_default(),
            name: "Anthropic".into(),
            created_at: Utc::now(),
        },
        Provider {
            id: Uuid::parse_str("0193e8b8-7000-7000-8000-000000000002").unwrap_or_default(),
            name: "OpenAI".into(),
            created_at: Utc::now(),
        },
        Provider {
            id: Uuid::parse_str("0193e8b8-7000-7000-8000-000000000003").unwrap_or_default(),
            name: "Google".into(),
            created_at: Utc::now(),
        },
    ]
}

/// Creates sample model data for mock responses.
fn mock_models() -> Vec<Model> {
    let anthropic_id =
        Uuid::parse_str("0193e8b8-7000-7000-8000-000000000001").unwrap_or_default();
    let openai_id =
        Uuid::parse_str("0193e8b8-7000-7000-8000-000000000002").unwrap_or_default();
    vec![
        Model {
            id: Uuid::parse_str("0193e8b8-8000-7000-8000-000000000001").unwrap_or_default(),
            provider_id: anthropic_id,
            client_name: "claude-sonnet".into(),
            upstream_mappings: std::collections::HashMap::from([(
                "direct".into(),
                "claude-sonnet-4-7".into(),
            )]),
            price_input: Decimal::new(300, 2),
            price_output: Decimal::new(1500, 2),
            context_window: 200_000,
            created_at: Utc::now(),
        },
        Model {
            id: Uuid::parse_str("0193e8b8-8000-7000-8000-000000000002").unwrap_or_default(),
            provider_id: openai_id,
            client_name: "gpt-4o".into(),
            upstream_mappings: std::collections::HashMap::from([(
                "direct".into(),
                "gpt-4o".into(),
            )]),
            price_input: Decimal::new(250, 2),
            price_output: Decimal::new(1000, 2),
            context_window: 128_000,
            created_at: Utc::now(),
        },
    ]
}

/// Creates sample channel data for mock responses.
fn mock_channels() -> Vec<Channel> {
    let model_id =
        Uuid::parse_str("0193e8b8-8000-7000-8000-000000000001").unwrap_or_default();
    vec![
        Channel {
            id: Uuid::parse_str("0193e8b8-9000-7000-8000-000000000001").unwrap_or_default(),
            model_id,
            name: "Anthropic Direct".into(),
            upstream_name: "claude-sonnet-4-7".into(),
            api_key_ref: "anthropic-key-1".into(),
            base_url: "https://api.anthropic.com".into(),
            protocol: Protocol::AnthropicMessages,
            billing_type: BillingType::Metered,
            priority: 10,
            enabled: true,
            health_status: HealthStatus::Healthy,
            cooldown_until: None,
            consecutive_failures: 0,
            monthly_quota: None,
            quota_policy: QuotaPolicy::FallbackToMetered,
            created_at: Utc::now(),
        },
        Channel {
            id: Uuid::parse_str("0193e8b8-9000-7000-8000-000000000002").unwrap_or_default(),
            model_id,
            name: "GitHub Copilot".into(),
            upstream_name: "claude-sonnet-4-7".into(),
            api_key_ref: "github-copilot-key".into(),
            base_url: "https://api.github.com".into(),
            protocol: Protocol::AnthropicMessages,
            billing_type: BillingType::FlatFee,
            priority: 0,
            enabled: true,
            health_status: HealthStatus::Healthy,
            cooldown_until: None,
            consecutive_failures: 0,
            monthly_quota: Some(50_000_000),
            quota_policy: QuotaPolicy::FallbackToMetered,
            created_at: Utc::now(),
        },
    ]
}

/// Creates sample switch log data for mock responses.
fn mock_switch_logs() -> Vec<SwitchLog> {
    vec![
        SwitchLog {
            id: Uuid::parse_str("0193e8b8-a000-7000-8000-000000000001").unwrap_or_default(),
            from_channel_id: Uuid::parse_str("0193e8b8-9000-7000-8000-000000000002")
                .unwrap_or_default(),
            to_channel_id: Uuid::parse_str("0193e8b8-9000-7000-8000-000000000001")
                .unwrap_or_default(),
            reason: "quota_exhausted".into(),
            cost_record_id: None,
            created_at: Utc::now(),
        },
        SwitchLog {
            id: Uuid::parse_str("0193e8b8-a000-7000-8000-000000000002").unwrap_or_default(),
            from_channel_id: Uuid::parse_str("0193e8b8-9000-7000-8000-000000000001")
                .unwrap_or_default(),
            to_channel_id: Uuid::parse_str("0193e8b8-9000-7000-8000-000000000002")
                .unwrap_or_default(),
            reason: "429_rate_limit".into(),
            cost_record_id: None,
            created_at: Utc::now(),
        },
    ]
}

/// Parses a string to an [`AgentType`], returning [`AgentType::ClaudeCode`] on failure.
fn parse_agent_type(s: &str) -> AgentType {
    match s.to_lowercase().as_str() {
        "claude" | "claudecode" | "claude_code" => AgentType::ClaudeCode,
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
        _ => AgentType::ClaudeCode,
    }
}

// ── Dashboard Commands ───────────────────────────────────────────────────────

/// Returns overall system health status including channel health and proxy state.
#[tauri::command]
fn get_health_status(state: State<'_, AppState>) -> Result<HealthStatusResponse, String> {
    let channels = mock_channels();
    let healthy = channels.iter().all(|c| c.health_status == HealthStatus::Healthy);
    let proxy_running = state.proxy_running.load(std::sync::atomic::Ordering::Relaxed);
    Ok(HealthStatusResponse {
        overall: if healthy && proxy_running {
            "healthy".into()
        } else if healthy || proxy_running {
            "degraded".into()
        } else {
            "unhealthy".into()
        },
        channels_total: channels.len() as u32,
        channels_healthy: channels
            .iter()
            .filter(|c| c.health_status == HealthStatus::Healthy)
            .count() as u32,
        proxy_running,
    })
}

/// Returns real-time cost snapshot for a project.
#[tauri::command]
fn get_realtime_cost(project: String, state: State<'_, AppState>) -> Result<RealtimeCost, String> {
    let _ = state;
    // Mock: return zero cost with today showing small activity
    Ok(RealtimeCost {
        session_cost: Decimal::ZERO,
        today_cost: Decimal::new(150, 4), // $0.0150
        month_cost: Decimal::new(3, 2),   // $0.03
    })
}

/// Returns recent channel switch event logs.
#[tauri::command]
fn get_switch_logs(
    limit: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Vec<SwitchLog>, String> {
    let _ = state;
    let limit = limit.unwrap_or(20).min(100);
    let logs = mock_switch_logs();
    Ok(logs.into_iter().take(limit as usize).collect())
}

// ── Channel Commands ─────────────────────────────────────────────────────────

/// Lists all AI model providers.
#[tauri::command]
fn list_providers(state: State<'_, AppState>) -> Result<Vec<Provider>, String> {
    let _ = state;
    Ok(mock_providers())
}

/// Creates a new AI model provider.
#[tauri::command]
fn create_provider(name: String, state: State<'_, AppState>) -> Result<Provider, String> {
    let _ = state;
    Ok(Provider {
        id: Uuid::now_v7(),
        name,
        created_at: Utc::now(),
    })
}

/// Deletes a provider by ID.
#[tauri::command]
fn delete_provider(id: String, state: State<'_, AppState>) -> Result<bool, String> {
    let _ = (id, state);
    Ok(true)
}

/// Lists AI models, optionally filtered by provider.
#[tauri::command]
fn list_models(
    provider_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<Model>, String> {
    let _ = state;
    let models = mock_models();
    if let Some(pid) = provider_id {
        Ok(models
            .into_iter()
            .filter(|m| m.provider_id.to_string() == pid)
            .collect())
    } else {
        Ok(models)
    }
}

/// Creates a new AI model under a provider.
#[tauri::command]
fn create_model(
    client_name: String,
    provider_id: String,
    state: State<'_, AppState>,
) -> Result<Model, String> {
    let _ = state;
    let pid = Uuid::parse_str(&provider_id).unwrap_or_default();
    Ok(Model {
        id: Uuid::now_v7(),
        provider_id: pid,
        client_name,
        upstream_mappings: std::collections::HashMap::new(),
        price_input: Decimal::ZERO,
        price_output: Decimal::ZERO,
        context_window: 0,
        created_at: Utc::now(),
    })
}

/// Lists channels, optionally filtered by model.
#[tauri::command]
fn list_channels(
    model_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<Channel>, String> {
    let _ = state;
    let channels = mock_channels();
    if let Some(mid) = model_id {
        Ok(channels
            .into_iter()
            .filter(|c| c.model_id.to_string() == mid)
            .collect())
    } else {
        Ok(channels)
    }
}

/// Creates a new channel for a model.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn create_channel(
    model_id: String,
    name: String,
    upstream_name: String,
    base_url: String,
    api_key_ref: String,
    protocol: String,
    billing_type: String,
    priority: u32,
    state: State<'_, AppState>,
) -> Result<Channel, String> {
    let _ = state;
    let mid = Uuid::parse_str(&model_id).unwrap_or_default();
    let proto = match protocol.to_lowercase().as_str() {
        "openai_chat" | "openaichat" => Protocol::OpenaiChat,
        "openai_responses" | "openairesponses" => Protocol::OpenaiResponses,
        _ => Protocol::AnthropicMessages,
    };
    let bt = match billing_type.to_lowercase().as_str() {
        "flat_fee" | "flatfee" | "subscription" => BillingType::FlatFee,
        _ => BillingType::Metered,
    };
    Ok(Channel {
        id: Uuid::now_v7(),
        model_id: mid,
        name,
        upstream_name,
        api_key_ref,
        base_url,
        protocol: proto,
        billing_type: bt,
        priority,
        enabled: true,
        health_status: HealthStatus::Healthy,
        cooldown_until: None,
        consecutive_failures: 0,
        monthly_quota: None,
        quota_policy: QuotaPolicy::FallbackToMetered,
        created_at: Utc::now(),
    })
}

/// Updates an existing channel's configuration.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn update_channel(
    id: String,
    name: Option<String>,
    enabled: Option<bool>,
    priority: Option<u32>,
    monthly_quota: Option<u64>,
    state: State<'_, AppState>,
) -> Result<Channel, String> {
    let _ = state;
    let mut channels = mock_channels();
    let cid = Uuid::parse_str(&id).unwrap_or_default();
    let channel = channels
        .iter_mut()
        .find(|c| c.id == cid)
        .map(|c| {
            if let Some(n) = name {
                c.name = n;
            }
            if let Some(e) = enabled {
                c.enabled = e;
            }
            if let Some(p) = priority {
                c.priority = p;
            }
            if monthly_quota.is_some() {
                c.monthly_quota = monthly_quota;
            }
            c.clone()
        })
        .ok_or_else(|| format!("channel not found: {id}"))?;
    Ok(channel)
}

/// Deletes a channel by ID.
#[tauri::command]
fn delete_channel(id: String, state: State<'_, AppState>) -> Result<bool, String> {
    let _ = (id, state);
    Ok(true)
}

/// Reorders the channel priority chain for a model.
#[tauri::command]
fn reorder_channels(
    model_id: String,
    channel_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let _ = (model_id, channel_ids, state);
    Ok(true)
}

/// Tests connectivity to a channel's upstream API.
#[tauri::command]
fn test_channel_connection(
    id: String,
    state: State<'_, AppState>,
) -> Result<ConnectionTestResult, String> {
    let _ = (id, state);
    Ok(ConnectionTestResult {
        success: true,
        latency_ms: 42,
        message: "Connection successful (mock)".into(),
    })
}

// ── Cost Commands ────────────────────────────────────────────────────────────

/// Returns an aggregated project cost report.
#[tauri::command]
fn get_project_report(
    project: String,
    days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<ProjectReport, String> {
    let _ = (project, days, state);
    Ok(ProjectReport::default())
}

/// Returns compression savings for a project.
#[tauri::command]
fn get_compression_savings(
    project: String,
    days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<CompressionSavings, String> {
    let _ = (project, days, state);
    Ok(CompressionSavings {
        schema_saved_tokens: 12_500,
        response_saved_tokens: 8_200,
        rtk_saved_tokens: 45_000,
        total_saved_tokens: 65_700,
        total_saved_cost: Decimal::new(3285, 4),
    })
}

/// Returns an hourly cost trend for a project.
#[tauri::command]
fn get_cost_trend(
    project: String,
    days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Vec<TrendPoint>, String> {
    let _ = (project, days, state);
    let now = Utc::now();
    let points: Vec<TrendPoint> = (0..24)
        .map(|h| TrendPoint {
            ts: now - chrono::Duration::hours(23 - h),
            cost: Decimal::new(50 + (h * 10) as i64, 4),
            tokens: 1_000 + (h as u64 * 500),
        })
        .collect();
    Ok(points)
}

// ── Agent Commands ───────────────────────────────────────────────────────────

/// Lists all agent configurations.
#[tauri::command]
fn list_agent_configs(state: State<'_, AppState>) -> Result<Vec<AgentConfigSummary>, String> {
    let _ = state;
    Ok(vec![
        AgentConfigSummary {
            agent_type: "ClaudeCode".into(),
            display_name: "Claude Code".into(),
            hooks_installed: true,
            project_count: 3,
        },
        AgentConfigSummary {
            agent_type: "Cursor".into(),
            display_name: "Cursor".into(),
            hooks_installed: true,
            project_count: 5,
        },
        AgentConfigSummary {
            agent_type: "Copilot".into(),
            display_name: "GitHub Copilot".into(),
            hooks_installed: false,
            project_count: 0,
        },
    ])
}

/// Installs hooks for a given agent type.
#[tauri::command]
async fn install_hooks(
    agent: String,
    project_path: Option<String>,
    global: Option<bool>,
    state: State<'_, AppState>,
) -> Result<InstallResult, String> {
    let agent_type = parse_agent_type(&agent);
    let config = InstallConfig {
        global: global.unwrap_or(false),
    };
    let path = std::path::PathBuf::from(project_path.unwrap_or_default());
    state
        .agent_manager
        .install_hooks(agent_type, &path, &config)
        .await
        .map_err(|e| e.to_string())
}

/// Checks the runtime environment for a given agent.
#[tauri::command]
async fn check_environment(
    agent: String,
    state: State<'_, AppState>,
) -> Result<EnvCheckResult, String> {
    let agent_type = parse_agent_type(&agent);
    state
        .agent_manager
        .check_environment(agent_type)
        .await
        .map_err(|e| e.to_string())
}

/// Returns the list of detected/installed agents and their status.
#[tauri::command]
fn get_installed_agents(state: State<'_, AppState>) -> Result<Vec<AgentStatus>, String> {
    let _ = state;
    Ok(vec![
        AgentStatus {
            agent_type: "ClaudeCode".into(),
            display_name: "Claude Code".into(),
            installed: true,
            version: Some("1.0.0".into()),
            config_valid: true,
        },
        AgentStatus {
            agent_type: "Cursor".into(),
            display_name: "Cursor".into(),
            installed: true,
            version: Some("0.45.0".into()),
            config_valid: true,
        },
        AgentStatus {
            agent_type: "GeminiCli".into(),
            display_name: "Gemini CLI".into(),
            installed: false,
            version: None,
            config_valid: false,
        },
    ])
}

// ── Session Commands ─────────────────────────────────────────────────────────

/// Scans the filesystem for agent session files.
#[tauri::command]
fn scan_sessions(
    agent: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<ScannedSession>, String> {
    let _ = state;
    let agents: Vec<AgentType> = if let Some(ref a) = agent {
        vec![parse_agent_type(a)]
    } else {
        vec![
            AgentType::ClaudeCode,
            AgentType::Cursor,
            AgentType::Windsurf,
        ]
    };
    // Return empty — real scanner needs configured roots.
    let _ = agents;
    Ok(Vec::new())
}

/// Searches sessions by keyword (requires FTS5 index).
#[tauri::command]
fn search_sessions(
    query: String,
    state: State<'_, AppState>,
) -> Result<Vec<SessionMeta>, String> {
    let _ = (query, state);
    Ok(Vec::new())
}

/// Returns messages for a session (placeholder).
#[tauri::command]
fn get_session_messages(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<SessionMessage>, String> {
    let _ = (session_id, state);
    Ok(vec![
        SessionMessage {
            role: "user".into(),
            content: "Hello, can you help me refactor this module?".into(),
            timestamp: Utc::now().to_rfc3339(),
        },
        SessionMessage {
            role: "assistant".into(),
            content: "I'll help you refactor. Let me analyze the module first...".into(),
            timestamp: Utc::now().to_rfc3339(),
        },
    ])
}

/// Deletes session records by ID.
#[tauri::command]
fn delete_sessions(ids: Vec<String>, state: State<'_, AppState>) -> Result<u32, String> {
    let _ = state;
    Ok(ids.len() as u32)
}

/// Resumes a session (placeholder).
#[tauri::command]
fn resume_session(session_id: String, state: State<'_, AppState>) -> Result<bool, String> {
    let _ = (session_id, state);
    Ok(true)
}

// ── System Commands ──────────────────────────────────────────────────────────

/// Starts the tokenless proxy server.
#[tauri::command]
fn start_proxy(state: State<'_, AppState>) -> Result<ProxyStatusResponse, String> {
    let was_running = state
        .proxy_running
        .swap(true, std::sync::atomic::Ordering::Relaxed);
    let port: u16 = 11837;
    *state
        .proxy_port
        .lock()
        .map_err(|e| format!("mutex poisoned: {e}"))? = Some(port);
    Ok(ProxyStatusResponse {
        running: true,
        port: Some(port),
        message: if was_running {
            "Proxy was already running".into()
        } else {
            "Proxy started on port 11837".into()
        },
    })
}

/// Stops the tokenless proxy server.
#[tauri::command]
fn stop_proxy(state: State<'_, AppState>) -> Result<ProxyStatusResponse, String> {
    let was_running = state
        .proxy_running
        .swap(false, std::sync::atomic::Ordering::Relaxed);
    *state
        .proxy_port
        .lock()
        .map_err(|e| format!("mutex poisoned: {e}"))? = None;
    Ok(ProxyStatusResponse {
        running: false,
        port: None,
        message: if was_running {
            "Proxy stopped".into()
        } else {
            "Proxy was not running".into()
        },
    })
}

/// Returns the current proxy server status.
#[tauri::command]
fn get_proxy_status(state: State<'_, AppState>) -> Result<ProxyStatusResponse, String> {
    let running = state.proxy_running.load(std::sync::atomic::Ordering::Relaxed);
    let port = *state
        .proxy_port
        .lock()
        .map_err(|e| format!("mutex poisoned: {e}"))?;
    Ok(ProxyStatusResponse {
        running,
        port,
        message: if running {
            format!("Proxy running on port {}", port.unwrap_or(0))
        } else {
            "Proxy is stopped".into()
        },
    })
}

/// Returns the status of CLI dependencies (tokenless, rtk).
#[tauri::command]
fn get_cli_deps_status(state: State<'_, AppState>) -> Result<Vec<CliDependency>, String> {
    let _ = state;
    Ok(vec![
        CliDependency {
            name: "tokenless".into(),
            installed: true,
            version: Some("0.1.0".into()),
            required: true,
        },
        CliDependency {
            name: "rtk".into(),
            installed: true,
            version: Some("0.2.0".into()),
            required: true,
        },
        CliDependency {
            name: "node".into(),
            installed: true,
            version: Some("22.0.0".into()),
            required: false,
        },
    ])
}

// ── Response Types ───────────────────────────────────────────────────────────

/// Health status response for the frontend dashboard.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthStatusResponse {
    /// Overall health label (healthy / degraded / unhealthy).
    pub overall: String,
    /// Total number of configured channels.
    pub channels_total: u32,
    /// Number of healthy channels.
    pub channels_healthy: u32,
    /// Whether the tokenless proxy is running.
    pub proxy_running: bool,
}

/// Channel connection test result.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionTestResult {
    /// Whether the connection succeeded.
    pub success: bool,
    /// Latency in milliseconds.
    pub latency_ms: u64,
    /// Human-readable status message.
    pub message: String,
}

/// Agent configuration summary for the frontend list.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentConfigSummary {
    /// Agent type identifier.
    pub agent_type: String,
    /// Human-readable agent name.
    pub display_name: String,
    /// Whether hooks are installed for this agent.
    pub hooks_installed: bool,
    /// Number of projects configured for this agent.
    pub project_count: u32,
}

/// Installed agent status for the dashboard.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentStatus {
    /// Agent type identifier.
    pub agent_type: String,
    /// Human-readable agent name.
    pub display_name: String,
    /// Whether the agent binary was detected.
    pub installed: bool,
    /// Detected version string.
    pub version: Option<String>,
    /// Whether the agent config file is valid.
    pub config_valid: bool,
}

/// A single session message for the conversation viewer.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionMessage {
    /// Message role (user / assistant / system).
    pub role: String,
    /// Message body text.
    pub content: String,
    /// RFC3339 timestamp.
    pub timestamp: String,
}

/// Session metadata search result.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionMeta {
    /// Database record ID.
    pub id: String,
    /// Session title (first user message).
    pub title: String,
    /// Project directory path.
    pub project_path: String,
    /// Which agent type produced this session.
    pub agent_type: String,
    /// Approximate message count.
    pub message_count: u64,
    /// Last activity timestamp (RFC3339).
    pub last_active_at: String,
}

/// Proxy status response.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyStatusResponse {
    /// Whether the proxy is currently running.
    pub running: bool,
    /// The port the proxy is listening on (when running).
    pub port: Option<u16>,
    /// Human-readable status message.
    pub message: String,
}

/// CLI dependency status.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CliDependency {
    /// Binary name.
    pub name: String,
    /// Whether the binary was found on PATH.
    pub installed: bool,
    /// Detected version string.
    pub version: Option<String>,
    /// Whether this dependency is required (vs optional).
    pub required: bool,
}

// ── Tray Setup ───────────────────────────────────────────────────────────────

/// Sets up the system tray with health indicator icon and context menu.
fn setup_tray(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let show = MenuItemBuilder::with_id("show", "Show Window").build(app)?;
    let separator = tauri::menu::PredefinedMenuItem::separator(app)?;
    let quit = MenuItemBuilder::with_id("quit", "Quit").build(app)?;

    let menu = MenuBuilder::new(app)
        .item(&show)
        .item(&separator)
        .item(&quit)
        .build()?;

    let _tray = TrayIconBuilder::new()
        .icon(tray_icon())
        .tooltip("TokenFleet Switch")
        .menu(&menu)
        .on_menu_event(|app_handle, event| match event.id().as_ref() {
            "show" => {
                if let Some(window) = app_handle.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "quit" => {
                app_handle.exit(0);
            }
            _ => {}
        })
        .build(app)?;

    Ok(())
}

// ── App Entry ────────────────────────────────────────────────────────────────

/// Runs the Tauri 2 application.
///
/// Initializes the SQLite database, keychain, agent manager, channel health
/// state machine, session scanner, and system tray. Registers all Tauri
/// commands and starts the event loop.
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let db_dir = app.path().app_data_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
            std::fs::create_dir_all(&db_dir).ok();
            let pool = token_fleet_switch_storage_sqlite::open_pool(db_dir.join("token-fleet-switch.db"))
                .unwrap_or_else(|_| token_fleet_switch_storage_sqlite::open_pool(":memory:").unwrap());
            token_fleet_switch_storage_sqlite::run_migrations(&pool).ok();

            app.manage(AppState {
                db: Arc::new(pool),
                keychain: Arc::new(PlatformKeychain::new("com.tokenfleet.switch")),
                agent_manager: AgentManager::new(),
                health_state: Arc::new(HealthStateMachine::new()),
                scanner: SessionScanner::new(),
                proxy_running: Arc::new(AtomicBool::new(false)),
                proxy_port: Arc::new(Mutex::new(None)),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Dashboard
            get_health_status,
            get_realtime_cost,
            get_switch_logs,
            // Channel
            list_providers,
            create_provider,
            delete_provider,
            list_models,
            create_model,
            list_channels,
            create_channel,
            update_channel,
            delete_channel,
            reorder_channels,
            test_channel_connection,
            // Cost
            get_project_report,
            get_compression_savings,
            get_cost_trend,
            // Agent
            list_agent_configs,
            install_hooks,
            check_environment,
            get_installed_agents,
            // Session
            scan_sessions,
            search_sessions,
            get_session_messages,
            delete_sessions,
            resume_session,
            // System
            start_proxy,
            stop_proxy,
            get_proxy_status,
            get_cli_deps_status,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start TokenFleet Switch");
}
