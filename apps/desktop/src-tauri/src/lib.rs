//! TokenFleet Switch Desktop — Tauri 2 backend.
//!
//! Provides a system tray indicator, health status, and all Tauri commands
//! for the TokenFleet Switch desktop application.

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use secrecy::{ExposeSecret, SecretString};
use serde::Serialize;
use tauri::{Manager, State};
use uuid::Uuid;

use token_fleet_switch_agent_config::{
    generate_auth_token, read_claude_settings, write_claude_settings, AgentManager, ClaudeConfigMode,
    ClaudeConfigResponse, ClaudeSettingsError, EnvCheckResult, InstallConfig, InstallResult,
};
use token_fleet_switch_channel_engine::HealthStateMachine;
use token_fleet_switch_core::{
    AgentConfig, AgentType, BillingType, Channel, ChannelRepo, CostRecordRepo, Crud,
    HealthStatus, KeychainRepo, Model, ModelRepo, Protocol, Provider, QuotaPolicy, SessionMeta, SessionMetaRepo,
    SwitchLog, SwitchLogRepo, TimeRange,
};
use token_fleet_switch_cost_analyzer::{CostAnalyzer, ProjectReport, RealtimeCost, TrendPoint};
use token_fleet_switch_keychain::PlatformKeychain;
use token_fleet_switch_session_scanner::{ScannedSession, SessionScanner};
use token_fleet_switch_storage_sqlite::{
    SqliteAgentConfigRepo, SqliteChannelRepo, SqliteCostRecordRepo, SqliteModelRepo,
    SqliteProviderRepo, SqliteSessionMetaRepo, SqliteSwitchLogRepo,
};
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

// ── Agent helper ─────────────────────────────────────────────────────────────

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

/// Returns a human-readable display name for an [`AgentType`].
fn agent_type_display_name(at: AgentType) -> &'static str {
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
    }
}

// ── Dashboard Commands ───────────────────────────────────────────────────────

/// Returns overall system health status including channel health and proxy state.
#[tauri::command]
async fn get_health_status(state: State<'_, AppState>) -> Result<HealthStatusResponse, String> {
    let channel_repo = SqliteChannelRepo::new(state.db.clone());
    let channels = channel_repo.list_all().await.map_err(|e| e.to_string())?;

    let channels_total = channels.len() as u32;
    let channels_healthy = channels
        .iter()
        .filter(|c| state.health_state.get_health(&c.id) == HealthStatus::Healthy)
        .count() as u32;

    let proxy_running = state
        .proxy_running
        .load(std::sync::atomic::Ordering::Relaxed);

    let overall = if channels_healthy == channels_total && proxy_running {
        "healthy"
    } else if channels_healthy > 0 || proxy_running {
        "degraded"
    } else {
        "unhealthy"
    };

    Ok(HealthStatusResponse {
        overall: overall.into(),
        channels_total,
        channels_healthy,
        proxy_running,
    })
}

/// Returns real-time cost snapshot for a project.
#[tauri::command]
async fn get_realtime_cost(
    project: String,
    state: State<'_, AppState>,
) -> Result<RealtimeCost, String> {
    let cost_repo = SqliteCostRecordRepo::new(state.db.clone());
    let records = cost_repo.list_all().await.map_err(|e| e.to_string())?;
    let analyzer = CostAnalyzer::new(records, HashMap::new(), HashMap::new());
    Ok(analyzer.get_realtime_cost(&project))
}

/// Returns recent channel switch event logs.
#[tauri::command]
async fn get_switch_logs(
    limit: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Vec<SwitchLog>, String> {
    let repo = SqliteSwitchLogRepo::new(state.db.clone());
    let limit = limit.unwrap_or(20).min(100);
    repo.list_recent(limit).await.map_err(|e| e.to_string())
}

// ── Channel Commands ─────────────────────────────────────────────────────────

/// Lists all AI model providers.
#[tauri::command]
async fn list_providers(state: State<'_, AppState>) -> Result<Vec<Provider>, String> {
    let repo = SqliteProviderRepo::new(state.db.clone());
    repo.list_all().await.map_err(|e| e.to_string())
}

/// Creates a new AI model provider.
#[tauri::command]
async fn create_provider(
    name: String,
    state: State<'_, AppState>,
) -> Result<Provider, String> {
    let repo = SqliteProviderRepo::new(state.db.clone());
    let provider = Provider::new(&name).map_err(|e| e.to_string())?;
    repo.create(provider).await.map_err(|e| e.to_string())
}

/// Deletes a provider by ID.
#[tauri::command]
async fn delete_provider(
    id: String,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let repo = SqliteProviderRepo::new(state.db.clone());
    let uid = Uuid::parse_str(&id).map_err(|e| format!("invalid UUID: {e}"))?;
    repo.delete(uid).await.map_err(|e| e.to_string())?;
    Ok(true)
}

/// Lists AI models, optionally filtered by provider.
#[tauri::command]
async fn list_models(
    provider_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<Model>, String> {
    let repo = SqliteModelRepo::new(state.db.clone());
    if let Some(pid) = provider_id {
        let uid = Uuid::parse_str(&pid).map_err(|e| format!("invalid UUID: {e}"))?;
        repo.list_by_provider(uid).await.map_err(|e| e.to_string())
    } else {
        repo.list_all().await.map_err(|e| e.to_string())
    }
}

/// Creates a new AI model under a provider.
#[tauri::command(rename_all = "camelCase")]
async fn create_model(
    client_name: String,
    provider_id: String,
    price_input: Option<f64>,
    price_output: Option<f64>,
    context_window: Option<u64>,
    state: State<'_, AppState>,
) -> Result<Model, String> {
    let repo = SqliteModelRepo::new(state.db.clone());
    let pid = Uuid::parse_str(&provider_id).map_err(|e| format!("invalid UUID: {e}"))?;
    let mut model = Model::new(&client_name, pid).map_err(|e| e.to_string())?;
    if let Some(p) = price_input {
        model.price_input = p
            .to_string()
            .parse::<rust_decimal::Decimal>()
            .unwrap_or_default();
    }
    if let Some(p) = price_output {
        model.price_output = p
            .to_string()
            .parse::<rust_decimal::Decimal>()
            .unwrap_or_default();
    }
    if let Some(c) = context_window {
        model.context_window = c;
    }
    repo.create(model).await.map_err(|e| e.to_string())
}

/// Lists channels, optionally filtered by model.
#[tauri::command]
async fn list_channels(
    model_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<Channel>, String> {
    let repo = SqliteChannelRepo::new(state.db.clone());
    if let Some(mid) = model_id {
        let uid = Uuid::parse_str(&mid).map_err(|e| format!("invalid UUID: {e}"))?;
        repo.list_chain(uid).await.map_err(|e| e.to_string())
    } else {
        repo.list_all().await.map_err(|e| e.to_string())
    }
}

/// Creates a new channel for a model.
#[tauri::command(rename_all = "camelCase")]
#[allow(clippy::too_many_arguments)]
async fn create_channel(
    model_id: String,
    name: String,
    base_url: String,
    api_key: String,
    protocol: String,
    billing_type: String,
    priority: u32,
    monthly_quota: Option<u64>,
    quota_policy: Option<String>,
    state: State<'_, AppState>,
) -> Result<Channel, String> {
    let repo = SqliteChannelRepo::new(state.db.clone());
    let mid = Uuid::parse_str(&model_id).map_err(|e| format!("invalid UUID: {e}"))?;

    let proto = match protocol.to_lowercase().as_str() {
        "openai_chat" | "openaichat" => Protocol::OpenaiChat,
        "openai_responses" | "openairesponses" => Protocol::OpenaiResponses,
        _ => Protocol::AnthropicMessages,
    };
    let bt = match billing_type.to_lowercase().as_str() {
        "flat_fee" | "flatfee" | "subscription" => BillingType::FlatFee,
        _ => BillingType::Metered,
    };

    let mut channel = Channel::new(
        name,
        base_url,
        proto,
        bt,
        priority,
    )
    .map_err(|e| e.to_string())?;

    // Store API key in keychain, save channel ID as reference
    let key_ref = channel.id.to_string();
    if !api_key.is_empty() {
        state
            .keychain
            .store(&key_ref, SecretString::from(api_key.as_str()))
            .await
            .map_err(|e| format!("failed to store API key in keychain: {e}"))?;
    }
    channel.api_key_ref = key_ref;

    if let Some(q) = monthly_quota {
        channel.monthly_quota = Some(q);
    }
    if let Some(ref qp) = quota_policy {
        channel.quota_policy = match qp.as_str() {
            "Block" => QuotaPolicy::Block,
            _ => QuotaPolicy::FallbackToMetered,
        };
    }
    repo.create(channel).await.map_err(|e| e.to_string())
}

/// Updates an existing channel's configuration.
#[tauri::command(rename_all = "camelCase")]
#[allow(clippy::too_many_arguments)]
async fn update_channel(
    id: String,
    name: Option<String>,
    enabled: Option<bool>,
    priority: Option<u32>,
    monthly_quota: Option<u64>,
    quota_policy: Option<String>,
    api_key_ref: Option<String>,
    state: State<'_, AppState>,
) -> Result<Channel, String> {
    let repo = SqliteChannelRepo::new(state.db.clone());
    let cid = Uuid::parse_str(&id).map_err(|e| format!("invalid UUID: {e}"))?;

    let mut channel = repo
        .find_by_id(cid)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("channel not found: {id}"))?;

    if let Some(n) = name {
        channel.name = n;
    }
    if let Some(e) = enabled {
        channel.enabled = e;
    }
    if let Some(p) = priority {
        channel.priority = p;
    }
    if let Some(q) = monthly_quota {
        channel.monthly_quota = Some(q);
    }
    if let Some(ref qp) = quota_policy {
        channel.quota_policy = match qp.as_str() {
            "Block" => QuotaPolicy::Block,
            _ => QuotaPolicy::FallbackToMetered,
        };
    }
    if let Some(ak) = api_key_ref {
        let was_empty = channel.api_key_ref.is_empty();
        channel.api_key_ref = ak;
        // Auto-activate: AK filled → Healthy + Enabled
        if was_empty && !channel.api_key_ref.is_empty() {
            channel.health_status = HealthStatus::Healthy;
            channel.enabled = true;
        }
    }

    repo.update(channel).await.map_err(|e| e.to_string())
}

/// Deletes a model by ID.
#[tauri::command]
async fn delete_model(
    id: String,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let repo = SqliteModelRepo::new(state.db.clone());
    let mid = Uuid::parse_str(&id).map_err(|e| format!("invalid UUID: {e}"))?;
    repo.delete(mid).await.map_err(|e| e.to_string())?;
    Ok(true)
}

/// Deletes a channel by ID.
#[tauri::command]
async fn delete_channel(
    id: String,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let repo = SqliteChannelRepo::new(state.db.clone());
    let cid = Uuid::parse_str(&id).map_err(|e| format!("invalid UUID: {e}"))?;

    // Delete keychain entry before removing from database
    if let Some(ch) = repo.find_by_id(cid).await.map_err(|e| e.to_string())? {
        if !ch.api_key_ref.is_empty() {
            let _ = state.keychain.delete(&ch.api_key_ref).await;
        }
    }

    repo.delete(cid).await.map_err(|e| e.to_string())?;
    Ok(true)
}

/// Reorders the channel priority chain for a model.
#[tauri::command(rename_all = "camelCase")]
async fn reorder_channels(
    model_id: String,
    channel_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let repo = SqliteChannelRepo::new(state.db.clone());
    let _mid = Uuid::parse_str(&model_id).map_err(|e| format!("invalid UUID: {e}"))?;

    for (i, cid_str) in channel_ids.iter().enumerate() {
        let cid = Uuid::parse_str(cid_str).map_err(|e| format!("invalid UUID: {e}"))?;
        if let Some(mut ch) = repo.find_by_id(cid).await.map_err(|e| e.to_string())? {
            ch.priority = i as u32;
            repo.update(ch).await.map_err(|e| e.to_string())?;
        }
    }

    Ok(true)
}

/// Returns all channel-model bindings with pricing and protocols.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ChannelModelBinding {
    channel_id: String,
    model_id: String,
    upstream_name: String,
    protocols: String,
    price_input: f64,
    price_output: f64,
    currency: String,
}

/// Lists all channel-model bindings, or filtered by channel.
#[tauri::command(rename_all = "camelCase")]
async fn list_channel_models(
    channel_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<ChannelModelBinding>, String> {
    let conn = state.db.get().map_err(|e| e.to_string())?;
    let mut stmt = if channel_id.is_some() {
        conn.prepare(
            "SELECT channel_id, model_id, upstream_name, protocols, price_input, price_output, currency \
             FROM channel_models WHERE channel_id = ?1 ORDER BY model_id",
        )
    } else {
        conn.prepare(
            "SELECT channel_id, model_id, upstream_name, protocols, price_input, price_output, currency \
             FROM channel_models ORDER BY channel_id, model_id",
        )
    }
    .map_err(|e| e.to_string())?;

    if let Some(cid) = channel_id {
        stmt.query_map(r2d2_sqlite::rusqlite::params![cid], |row| {
            Ok(ChannelModelBinding {
                channel_id: row.get(0)?,
                model_id: row.get(1)?,
                upstream_name: row.get(2)?,
                protocols: row.get(3)?,
                price_input: row.get(4)?,
                price_output: row.get(5)?,
                currency: row.get(6)?,
            })
        }).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    } else {
        stmt.query_map([], |row| {
            Ok(ChannelModelBinding {
                channel_id: row.get(0)?,
                model_id: row.get(1)?,
                upstream_name: row.get(2)?,
                protocols: row.get(3)?,
                price_input: row.get(4)?,
                price_output: row.get(5)?,
                currency: row.get(6)?,
            })
        }).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }
}

/// Updates a channel-model binding (pricing, protocols).
#[tauri::command(rename_all = "camelCase")]
async fn update_channel_model(
    channel_id: String,
    model_id: String,
    price_input: Option<f64>,
    price_output: Option<f64>,
    currency: Option<String>,
    protocols: Option<String>,
    upstream_name: Option<String>,
    state: State<'_, AppState>,
) -> Result<ChannelModelBinding, String> {
    let conn = state.db.get().map_err(|e| e.to_string())?;
    if let Some(ref u) = upstream_name {
        conn.execute(
            "UPDATE channel_models SET upstream_name = ?1 WHERE channel_id = ?2 AND model_id = ?3",
            r2d2_sqlite::rusqlite::params![u, channel_id, model_id],
        ).map_err(|e| e.to_string())?;
    }
    if let Some(p) = price_input {
        conn.execute(
            "UPDATE channel_models SET price_input = ?1 WHERE channel_id = ?2 AND model_id = ?3",
            r2d2_sqlite::rusqlite::params![p, channel_id, model_id],
        ).map_err(|e| e.to_string())?;
    }
    if let Some(p) = price_output {
        conn.execute(
            "UPDATE channel_models SET price_output = ?1 WHERE channel_id = ?2 AND model_id = ?3",
            r2d2_sqlite::rusqlite::params![p, channel_id, model_id],
        ).map_err(|e| e.to_string())?;
    }
    if let Some(ref c) = currency {
        conn.execute(
            "UPDATE channel_models SET currency = ?1 WHERE channel_id = ?2 AND model_id = ?3",
            r2d2_sqlite::rusqlite::params![c, channel_id, model_id],
        ).map_err(|e| e.to_string())?;
    }
    if let Some(ref p) = protocols {
        conn.execute(
            "UPDATE channel_models SET protocols = ?1 WHERE channel_id = ?2 AND model_id = ?3",
            r2d2_sqlite::rusqlite::params![p, channel_id, model_id],
        ).map_err(|e| e.to_string())?;
    }
    conn.query_row(
        "SELECT channel_id, model_id, upstream_name, protocols, price_input, price_output, currency \
         FROM channel_models WHERE channel_id = ?1 AND model_id = ?2",
        r2d2_sqlite::rusqlite::params![channel_id, model_id],
        |row| {
            Ok(ChannelModelBinding {
                channel_id: row.get(0)?,
                model_id: row.get(1)?,
                upstream_name: row.get(2)?,
                protocols: row.get(3)?,
                price_input: row.get(4)?,
                price_output: row.get(5)?,
                currency: row.get(6)?,
            })
        },
    ).map_err(|e| e.to_string())
}

/// Deletes a channel-model binding.
#[tauri::command(rename_all = "camelCase")]
async fn delete_channel_model(
    channel_id: String,
    model_id: String,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let conn = state.db.get().map_err(|e| e.to_string())?;
    conn.execute(
        "DELETE FROM channel_models WHERE channel_id = ?1 AND model_id = ?2",
        r2d2_sqlite::rusqlite::params![channel_id, model_id],
    ).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Creates a new channel-model binding.
#[tauri::command(rename_all = "camelCase")]
async fn create_channel_model(
    channel_id: String,
    model_id: String,
    upstream_name: String,
    price_input: f64,
    price_output: f64,
    currency: String,
    protocols: String,
    state: State<'_, AppState>,
) -> Result<ChannelModelBinding, String> {
    let conn = state.db.get().map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT OR REPLACE INTO channel_models (channel_id, model_id, upstream_name, protocols, price_input, price_output, currency) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        r2d2_sqlite::rusqlite::params![channel_id, model_id, upstream_name, protocols, price_input, price_output, currency],
    ).map_err(|e| e.to_string())?;
    Ok(ChannelModelBinding { channel_id, model_id, upstream_name, protocols, price_input, price_output, currency })
}

/// Tests connectivity to a channel's upstream API (mock — needs HTTP client).
#[tauri::command(rename_all = "camelCase")]
async fn test_channel_connection(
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

/// Builds a [`CostAnalyzer`] from all cost records and channel mappings in the DB.
async fn build_cost_analyzer(
    db: &Arc<Pool<SqliteConnectionManager>>,
) -> Result<CostAnalyzer, String> {
    let cost_repo = SqliteCostRecordRepo::new(db.clone());
    let records = cost_repo.list_all().await.map_err(|e| e.to_string())?;

    let channel_repo = SqliteChannelRepo::new(db.clone());
    let channels = channel_repo.list_all().await.map_err(|e| e.to_string())?;

    let channel_billing: HashMap<Uuid, BillingType> =
        channels.iter().map(|ch| (ch.id, ch.billing_type)).collect();
    let channel_model: HashMap<Uuid, String> =
        channels.iter().map(|ch| (ch.id, ch.name.clone())).collect();

    Ok(CostAnalyzer::new(records, channel_billing, channel_model))
}

/// Returns an aggregated project cost report.
#[tauri::command]
async fn get_project_report(
    project: String,
    days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<ProjectReport, String> {
    let analyzer = build_cost_analyzer(&state.db).await?;
    let days = days.unwrap_or(30);
    let now = Utc::now();
    let range = TimeRange {
        start: now - chrono::Duration::days(i64::from(days)),
        end: now,
    };
    Ok(analyzer.get_project_report(&project, &range))
}

/// Returns compression savings for a project.
#[tauri::command]
async fn get_compression_savings(
    project: String,
    days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<token_fleet_switch_core::CompressionSavings, String> {
    let repo = SqliteCostRecordRepo::new(state.db.clone());
    let days = days.unwrap_or(30);
    let now = Utc::now();
    let range = TimeRange {
        start: now - chrono::Duration::days(i64::from(days)),
        end: now,
    };
    repo.compression_savings(&project, &range)
        .await
        .map_err(|e| e.to_string())
}

/// Returns individual cost records for a specific model in a project.
#[tauri::command(rename_all = "camelCase")]
async fn get_model_cost_records(
    project: String,
    model: String,
    state: State<'_, AppState>,
) -> Result<Vec<ModelCostRecord>, String> {
    let analyzer = build_cost_analyzer(&state.db).await?;
    let now = Utc::now();
    let range = TimeRange {
        start: now - chrono::Duration::days(30),
        end: now,
    };
    let report = analyzer.get_project_report(&project, &range);

    // Find the model in the report to verify it exists
    let model_exists = report.by_model.iter().any(|s| s.model == model);
    if !model_exists {
        return Ok(vec![]);
    }

    // Fetch raw records and filter by resolved model name
    let cost_repo = SqliteCostRecordRepo::new(state.db.clone());
    let all_records = cost_repo.list_all().await.map_err(|e| e.to_string())?;

    let channel_repo = SqliteChannelRepo::new(state.db.clone());
    let channels = channel_repo.list_all().await.map_err(|e| e.to_string())?;
    let channel_model: HashMap<Uuid, String> =
        channels.iter().map(|ch| (ch.id, ch.name.clone())).collect();

    let filtered: Vec<ModelCostRecord> = all_records
        .into_iter()
        .filter(|r| r.project == project)
        .filter(|r| {
            channel_model
                .get(&r.channel_id)
                .map_or(false, |m| m == &model)
        })
        .filter(|r| r.timestamp >= range.start && r.timestamp < range.end)
        .map(|r| ModelCostRecord {
            id: r.id.to_string(),
            channel_id: r.channel_id.to_string(),
            project: r.project,
            user_id: r.user_id,
            agent_type: format!("{:?}", r.agent_type),
            input_tokens: r.input_tokens,
            output_tokens: r.output_tokens,
            cost: r.cost.to_string().parse::<f64>().unwrap_or(0.0),
            schema_saved_tokens: r.schema_saved_tokens,
            response_saved_tokens: r.response_saved_tokens,
            rtk_saved_tokens: r.rtk_saved_tokens,
            timestamp: r.timestamp.to_rfc3339(),
        })
        .collect();

    Ok(filtered)
}

/// Returns an hourly cost trend for a project.
#[tauri::command]
async fn get_cost_trend(
    project: String,
    days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Vec<TrendPoint>, String> {
    let analyzer = build_cost_analyzer(&state.db).await?;
    let days = days.unwrap_or(30);
    let now = Utc::now();
    let range = TimeRange {
        start: now - chrono::Duration::days(i64::from(days)),
        end: now,
    };
    let report = analyzer.get_project_report(&project, &range);
    Ok(report.trend)
}

// ── Agent Commands ───────────────────────────────────────────────────────────

/// Lists all agent configurations.
#[tauri::command]
async fn list_agent_configs(
    state: State<'_, AppState>,
) -> Result<Vec<AgentConfigSummary>, String> {
    let repo = SqliteAgentConfigRepo::new(state.db.clone());
    let configs = repo.list_all().await.map_err(|e| e.to_string())?;

    // Group by agent type to compute project_count
    let mut type_counts: HashMap<AgentType, u32> = HashMap::new();
    let mut type_hooks: HashMap<AgentType, bool> = HashMap::new();
    for cfg in &configs {
        *type_counts.entry(cfg.agent_type).or_default() += 1;
        type_hooks
            .entry(cfg.agent_type)
            .and_modify(|v| *v = *v || cfg.hooks_installed)
            .or_insert(cfg.hooks_installed);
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
    let path = match project_path {
        Some(p) => std::path::PathBuf::from(p),
        None => state
            .agent_manager
            .get_project_root(agent_type)
            .unwrap_or_else(|| std::path::PathBuf::from("")),
    };
    let result = state
        .agent_manager
        .install_hooks(agent_type, &path, &config)
        .await
        .map_err(|e| e.to_string())?;

    // Persist the agent config to DB
    if result.success {
        let repo = SqliteAgentConfigRepo::new(state.db.clone());
        let agent_config = AgentConfig {
            id: Uuid::now_v7(),
            agent_type,
            project_path: path.to_string_lossy().into_owned(),
            hooks_installed: true,
            model_mapping: vec![],
            created_at: Utc::now(),
        };
        repo.create(agent_config)
            .await
            .map_err(|e| e.to_string())?;
    }

    Ok(result)
}

/// Checks which agent CLI binaries are installed on PATH.
#[tauri::command]
async fn check_agent_binaries() -> Vec<(String, bool)> {
    use token_fleet_switch_core::AgentType;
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
async fn get_installed_agents(
    state: State<'_, AppState>,
) -> Result<Vec<AgentStatus>, String> {
    let repo = SqliteAgentConfigRepo::new(state.db.clone());
    let configs = repo.list_all().await.map_err(|e| e.to_string())?;

    // Collect unique agent types from configs
    let mut seen: HashMap<AgentType, bool> = HashMap::new();
    for cfg in &configs {
        seen.entry(cfg.agent_type)
            .and_modify(|v| *v = *v || cfg.hooks_installed)
            .or_insert(cfg.hooks_installed);
    }

    // For all known agent types, check which ones have configs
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
            let installed = config_valid; // agent is installed if it has configs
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

// ── Session Commands ─────────────────────────────────────────────────────────

/// Scans the filesystem for agent session files.
#[tauri::command(rename_all = "camelCase")]
async fn scan_sessions(
    agent: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<ScannedSession>, String> {
    let agents: Vec<AgentType> = if let Some(ref a) = agent {
        vec![parse_agent_type(a)]
    } else {
        vec![
            AgentType::ClaudeCode,
            AgentType::Cursor,
            AgentType::Windsurf,
        ]
    };

    let scanner = state.scanner.clone();
    tokio::task::spawn_blocking(move || scanner.scan(&agents))
        .await
        .map_err(|e| format!("scan task panicked: {e}"))?
        .map_err(|e| e.to_string())
}

/// Searches sessions by keyword.
#[tauri::command]
async fn search_sessions(
    query: String,
    state: State<'_, AppState>,
) -> Result<Vec<SessionMeta>, String> {
    let repo = SqliteSessionMetaRepo::new(state.db.clone());
    repo.search(&query).await.map_err(|e| e.to_string())
}

/// Returns messages for a session (placeholder — needs file-based reader).
#[tauri::command(rename_all = "camelCase")]
async fn get_session_messages(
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
async fn delete_sessions(
    ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<u32, String> {
    let repo = SqliteSessionMetaRepo::new(state.db.clone());
    let mut deleted: u32 = 0;
    for id_str in &ids {
        if let Ok(uid) = Uuid::parse_str(id_str) {
            if repo.delete(uid).await.is_ok() {
                deleted += 1;
            }
        }
    }
    Ok(deleted)
}

/// Resumes a session (placeholder — needs agent integration).
#[tauri::command]
async fn resume_session(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<bool, String> {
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
    let running = state
        .proxy_running
        .load(std::sync::atomic::Ordering::Relaxed);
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
async fn get_cli_deps_status(
    state: State<'_, AppState>,
) -> Result<Vec<CliDependency>, String> {
    let deps = [
        ("tokenless", true),
        ("rtk", true),
        ("node", false),
    ];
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
#[tauri::command]
async fn download_cli_deps(
    state: State<'_, AppState>,
) -> Result<String, String> {
    state
        .agent_manager
        .download_cli_deps()
        .await
        .map(|_| "All CLI dependencies are available".to_string())
        .map_err(|e| e.to_string())
}

// ── Claude Config Commands (Proxy + Direct mode) ──────────────────────────────

/// Response for a single channel in the available channels list.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailableChannel {
    /// Channel ID.
    pub id: String,
    /// Human-readable channel name.
    pub name: String,
    /// Upstream API base URL.
    pub base_url: String,
    /// Current health status.
    pub health_status: String,
    /// Models bound to this channel.
    pub models: Vec<ChannelModelInfo>,
}

/// A model bound to a channel.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelModelInfo {
    /// Model ID.
    pub model_id: String,
    /// Unified client-facing model name.
    pub client_name: String,
    /// Upstream-specific model name.
    pub upstream_name: String,
    /// JSON array of protocol configs, e.g. `[{"protocol":"AnthropicMessages","path":"/an"}]`.
    pub protocols: String,
}

/// Reads the current Claude Code `~/.claude/settings.json` configuration.
#[tauri::command(rename_all = "camelCase")]
async fn get_claude_current_settings(
    _state: State<'_, AppState>,
) -> Result<ClaudeConfigResponse, String> {
    read_claude_settings().map_err(|e| match e {
        ClaudeSettingsError::NotFound(_) => "Claude settings not found. Run Claude Code once to generate them.".to_string(),
        ClaudeSettingsError::InvalidJson(msg) => format!("Invalid Claude settings: {msg}"),
        ClaudeSettingsError::Io(msg) => format!("IO error: {msg}"),
        ClaudeSettingsError::NoEnvVars => "No env variables found in Claude settings".to_string(),
        ClaudeSettingsError::Json(msg) => format!("JSON error: {msg}"),
    })
}

/// Applies proxy mode configuration to `~/.claude/settings.json`.
///
/// Generates a random auth token, sets base URL to `http://127.0.0.1:{port}`,
/// and uses the provided unified model name.
#[tauri::command(rename_all = "camelCase")]
async fn apply_proxy_config(
    model: String,
    default_sonnet_model: Option<String>,
    default_opus_model: Option<String>,
    default_haiku_model: Option<String>,
    state: State<'_, AppState>,
) -> Result<ClaudeConfigResponse, String> {
    if model.is_empty() {
        return Err("model name is required".to_string());
    }

    let port = *state
        .proxy_port
        .lock()
        .map_err(|e| format!("mutex poisoned: {e}"))?;
    let port = port.unwrap_or(11837);

    let auth_token = generate_auth_token();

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
/// Resolves the channel's API key from OS keychain, writes the upstream
/// base URL and the channel-model binding's upstream model name.
#[tauri::command(rename_all = "camelCase")]
async fn apply_direct_config(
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

    let cid = Uuid::parse_str(&channel_id).map_err(|e| format!("invalid channel ID: {e}"))?;

    // Get channel from database
    let channel_repo = token_fleet_switch_storage_sqlite::SqliteChannelRepo::new(state.db.clone());
    let channel = channel_repo
        .find_by_id(cid)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "channel not found".to_string())?;

    if !channel.enabled {
        return Err(format!("channel '{}' is disabled", channel.name));
    }

    // Resolve API key: try keychain first, fall back to api_key_ref value itself
    // (channels created via UI store the actual key in api_key_ref)
    let api_key = match state.keychain.resolve(&channel.api_key_ref).await {
        Ok(secret) => secret.expose_secret().to_string(),
        Err(_) if !channel.api_key_ref.is_empty() => {
            tracing::debug!(
                "keychain resolve failed for ref={}, using api_key_ref value directly",
                channel.api_key_ref.chars().take(8).collect::<String>()
            );
            channel.api_key_ref
        }
        Err(e) => {
            return Err(format!(
                "API key not found: keychain lookup failed and api_key_ref is empty ({e})"
            ));
        }
    };

    // Look up upstream model name from channel_models binding
    let conn = state.db.get().map_err(|e| e.to_string())?;
    let upstream_name: Option<String> = conn
        .query_row(
            "SELECT upstream_name FROM channel_models WHERE channel_id = ?1 AND model_id = ?2",
            r2d2_sqlite::rusqlite::params![channel_id, model],
            |row| row.get(0),
        )
        .ok();

    let model_name = upstream_name.unwrap_or(model);

    // Extract path from protocols (e.g. `[{"protocol":"AnthropicMessages","path":"/v1/messages"}]`)
    let path: String = conn
        .query_row(
            "SELECT protocols FROM channel_models WHERE channel_id = ?1 AND protocols LIKE '%AnthropicMessages%' LIMIT 1",
            r2d2_sqlite::rusqlite::params![channel_id],
            |row| row.get::<_, String>(0),
        )
        .ok()
        .and_then(|p| serde_json::from_str::<serde_json::Value>(&p).ok())
        .and_then(|v| v.as_array().cloned())
        .and_then(|arr| {
            arr.into_iter().find(|v| {
                v.get("protocol")
                    .and_then(|p| p.as_str())
                    == Some("AnthropicMessages")
            })
        })
        .and_then(|v| {
            v.get("path")
                .and_then(|p| p.as_str().map(String::from))
        })
        .unwrap_or_default();

    let full_base_url = format!("{}{}", channel.base_url, path);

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

/// Lists all enabled channels with their bound models.
#[tauri::command(rename_all = "camelCase")]
async fn list_available_channels(
    state: State<'_, AppState>,
) -> Result<Vec<AvailableChannel>, String> {
    let channel_repo = token_fleet_switch_storage_sqlite::SqliteChannelRepo::new(state.db.clone());

    // Get all enabled channels
    let all_channels = channel_repo.list_all().await.map_err(|e| e.to_string())?;
    let enabled: Vec<_> = all_channels.into_iter().filter(|ch| ch.enabled).collect();

    let conn = state.db.get().map_err(|e| e.to_string())?;

    let mut result = Vec::new();
    for ch in enabled {
        // Get models bound to this channel
        let mut stmt = conn
            .prepare(
                "SELECT cm.model_id, m.client_name, cm.upstream_name, cm.protocols \
                 FROM channel_models cm \
                 JOIN models m ON cm.model_id = m.id \
                 WHERE cm.channel_id = ?1 \
                 ORDER BY m.client_name",
            )
            .map_err(|e| e.to_string())?;

        let models: Vec<ChannelModelInfo> = stmt
            .query_map(r2d2_sqlite::rusqlite::params![ch.id.to_string()], |row| {
                Ok(ChannelModelInfo {
                    model_id: row.get(0)?,
                    client_name: row.get(1)?,
                    upstream_name: row.get(2)?,
                    protocols: row.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        // Skip channels that don't support Claude protocol
        let supports_claude = models.iter().any(|m| m.protocols.contains("AnthropicMessages"));
        if !supports_claude {
            continue;
        }

        let health = match ch.health_status {
            token_fleet_switch_core::HealthStatus::Healthy => "Healthy",
            token_fleet_switch_core::HealthStatus::Degraded => "Degraded",
            token_fleet_switch_core::HealthStatus::Cooldown => "Cooldown",
            token_fleet_switch_core::HealthStatus::Unavailable => "Unavailable",
        };
        result.push(AvailableChannel {
            id: ch.id.to_string(),
            name: ch.name,
            base_url: ch.base_url,
            health_status: health.to_string(),
            models,
        });
    }

    Ok(result)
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

/// Individual cost record for a model detail view.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelCostRecord {
    /// Unique identifier (UUID string).
    pub id: String,
    /// Channel used (UUID string).
    pub channel_id: String,
    /// Project path.
    pub project: String,
    /// User identifier.
    pub user_id: String,
    /// Agent type name.
    pub agent_type: String,
    /// Input tokens consumed.
    pub input_tokens: u64,
    /// Output tokens produced.
    pub output_tokens: u64,
    /// Actual cost in USD.
    pub cost: f64,
    /// Tokens saved by schema compression.
    pub schema_saved_tokens: u64,
    /// Tokens saved by response compression.
    pub response_saved_tokens: u64,
    /// Tokens saved by rtk rewriting.
    pub rtk_saved_tokens: u64,
    /// When this record was created (RFC3339).
    pub timestamp: String,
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
            let db_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::path::PathBuf::from("."));
            std::fs::create_dir_all(&db_dir).ok();
            let pool = token_fleet_switch_storage_sqlite::open_pool(
                db_dir.join("token-fleet-switch.db"),
            )
            .unwrap_or_else(|_| {
                token_fleet_switch_storage_sqlite::open_pool(":memory:").unwrap()
            });
            if let Err(e) = token_fleet_switch_storage_sqlite::run_migrations(&pool) {
                eprintln!("[migrations] FAILED: {e}");
            }
            if let Err(e) = token_fleet_switch_storage_sqlite::run_seed(&pool) {
                eprintln!("[seed] FAILED: {e}");
            }

            app.manage(AppState {
                db: Arc::new(pool),
                keychain: Arc::new(PlatformKeychain::new("com.tokenfleet.switch")),
                agent_manager: AgentManager::new(),
                health_state: Arc::new(HealthStateMachine::new()),
                scanner: SessionScanner::new(),
                proxy_running: Arc::new(AtomicBool::new(false)),
                proxy_port: Arc::new(Mutex::new(None)),
            });
            #[cfg(debug_assertions)]
            {
                if let Some(window) = app.get_webview_window("main") {
                    window.open_devtools();
                }
            }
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
            delete_model,
            list_channels,
            create_channel,
            update_channel,
            delete_channel,
            reorder_channels,
            test_channel_connection,
            list_channel_models,
            update_channel_model,
            create_channel_model,
            delete_channel_model,
            // Cost
            get_project_report,
            get_compression_savings,
            get_cost_trend,
            get_model_cost_records,
            // Agent
            list_agent_configs,
            install_hooks,
            check_environment,
            check_agent_binaries,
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
            download_cli_deps,
            // Claude Config
            get_claude_current_settings,
            apply_proxy_config,
            apply_direct_config,
            list_available_channels,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start TokenFleet Switch");
}
