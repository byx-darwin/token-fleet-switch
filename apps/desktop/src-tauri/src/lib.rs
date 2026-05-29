//! TokenFleet Switch Desktop — Tauri 2 backend.
//!
//! Provides a system tray indicator, health status, and all Tauri commands
//! for the TokenFleet Switch desktop application.

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use tauri::{Manager, State};
use uuid::Uuid;

use token_fleet_switch_agent_config::{
    generate_auth_token, read_claude_settings, write_claude_settings, AgentManager, ClaudeConfigMode,
    ClaudeConfigResponse, ClaudeSettingsError, EnvCheckResult, InstallConfig, InstallResult,
};
use token_fleet_switch_core::{
    AgentConfig, AgentType, BillingType, Channel, ChannelRepo, CostRecordRepo, Crud,
    HealthStatus, KeychainRepo, Model, ModelRepo, Protocol, Provider, QuotaPolicy, SessionMeta, SessionMetaRepo,
    SwitchLog, SwitchLogRepo, TimeRange,
};
use token_fleet_switch_cost_analyzer::{CostAnalyzer, ProjectReport, RealtimeCost, TrendPoint};
use token_fleet_switch_keychain::PlatformKeychain;
use token_fleet_switch_session_scanner::{AgentRoot, ScannedSession, SessionScanner};
use token_fleet_switch_storage_sqlite::{
    SqliteAgentConfigRepo, SqliteChannelRepo, SqliteCostRecordRepo, SqliteModelRepo,
    SqliteProviderRepo, SqliteSessionMetaRepo, SqliteSwitchLogRepo,
};
// ── App State ────────────────────────────────────────────────────────────────

/// Shared application state managed by Tauri.
#[derive(Debug)]
#[allow(missing_debug_implementations)]
pub struct AppState {
    /// SQLite connection pool.
    pub db: Arc<Pool<SqliteConnectionManager>>,
    /// Platform keychain for API key storage.
    pub keychain: Arc<PlatformKeychain>,
    /// Agent configuration manager.
    pub agent_manager: AgentManager,
    /// Session file scanner.
    pub scanner: SessionScanner,
    /// Proxy listen port when running.
    pub proxy_port: Arc<Mutex<Option<u16>>>,
    /// Base URL for agent-proxy-rust Admin API.
    pub admin_base_url: String,
    /// In-memory cache for frequent queries (reduces DB load on page navigation).
    pub data_cache: Arc<DataCache>,
}

/// Lightweight cache with 30-second TTL for listing queries.
#[derive(Debug, Default)]
pub struct DataCache {
    providers: std::sync::Mutex<Option<(Vec<Provider>, std::time::Instant)>>,
    models: std::sync::Mutex<std::collections::HashMap<String, (Vec<Model>, std::time::Instant)>>,
    channels: std::sync::Mutex<Option<(Vec<Channel>, std::time::Instant)>>,
    channel_models: std::sync::Mutex<Option<(Vec<ChannelModelBinding>, std::time::Instant)>>,
}

impl DataCache {
    const TTL: std::time::Duration = std::time::Duration::from_secs(30);

    fn get_providers(&self) -> Option<Vec<Provider>> {
        self.providers.lock().unwrap().as_ref().and_then(|e| {
            if e.1.elapsed() < Self::TTL { Some(e.0.clone()) } else { None }
        })
    }
    fn set_providers(&self, v: Vec<Provider>) {
        *self.providers.lock().unwrap() = Some((v, std::time::Instant::now()));
    }
    fn get_models(&self, key: &str) -> Option<Vec<Model>> {
        self.models.lock().unwrap().get(key).and_then(|e| {
            if e.1.elapsed() < Self::TTL { Some(e.0.clone()) } else { None }
        })
    }
    fn set_models(&self, key: &str, v: Vec<Model>) {
        self.models.lock().unwrap().insert(key.into(), (v, std::time::Instant::now()));
    }
    fn get_channels(&self) -> Option<Vec<Channel>> {
        self.channels.lock().unwrap().as_ref().and_then(|e| {
            if e.1.elapsed() < Self::TTL { Some(e.0.clone()) } else { None }
        })
    }
    fn set_channels(&self, v: Vec<Channel>) {
        *self.channels.lock().unwrap() = Some((v, std::time::Instant::now()));
    }
    fn get_channel_models(&self) -> Option<Vec<ChannelModelBinding>> {
        self.channel_models.lock().unwrap().as_ref().and_then(|e| {
            if e.1.elapsed() < Self::TTL { Some(e.0.clone()) } else { None }
        })
    }
    fn set_channel_models(&self, v: Vec<ChannelModelBinding>) {
        *self.channel_models.lock().unwrap() = Some((v, std::time::Instant::now()));
    }
}

/// Proxy process status returned to frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProxyStatus {
    running: bool,
    port: Option<u16>,
    pid: Option<u32>,
    uptime_secs: Option<u64>,
    healthy_channels: u32,
    total_channels: u32,
}

// ── Admin API DTO types (match agent-proxy-rust JSON responses) ────────

/// Channel DTO from Admin API GET /admin/channels.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AdminChannel {
    id: String,
    name: String,
    url: String,
    protocol: String,
    enabled: bool,
    health_status: Option<String>,
    cooldown_until: Option<String>,
    consecutive_failures: Option<u32>,
    billing_type: Option<String>,
    monthly_quota: Option<u64>,
}

impl From<AdminChannel> for Channel {
    fn from(a: AdminChannel) -> Self {
        Self {
            id: uuid::Uuid::parse_str(&a.id).unwrap_or_default(),
            name: a.name,
            api_key_ref: String::new(),
            base_url: a.url,
            protocol: match a.protocol.as_str() {
                "openai_chat" | "openai_responses" => Protocol::OpenaiResponses,
                _ => Protocol::AnthropicMessages,
            },
            protocols: String::new(),
            billing_type: match a.billing_type.as_deref() {
                Some("flatfee") => BillingType::FlatFee,
                _ => BillingType::Metered,
            },
            priority: 0,
            enabled: a.enabled,
            health_status: match a.health_status.as_deref() {
                Some("Degraded") => HealthStatus::Degraded,
                Some("Cooldown") => HealthStatus::Cooldown,
                Some("Unavailable") => HealthStatus::Unavailable,
                _ => HealthStatus::Healthy,
            },
            cooldown_until: a
                .cooldown_until
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                .map(|d| d.with_timezone(&chrono::Utc)),
            consecutive_failures: a.consecutive_failures.unwrap_or(0),
            monthly_quota: a.monthly_quota,
            quota_policy: QuotaPolicy::FallbackToMetered,
            created_at: chrono::Utc::now(),
        }
    }
}

/// Health DTO from Admin API GET /admin/health.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct AdminHealth {
    healthy: bool,
}

/// Cost record DTO from Admin API GET /admin/cost-records.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AdminCostRecord {
    project_path: Option<String>,
    model_name: Option<String>,
    input_tokens: u64,
    output_tokens: u64,
    actual_cost: f64,
    timestamp: i64,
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
        "codex" => AgentType::Codex,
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
        AgentType::Codex => "Codex",
        AgentType::Openclaw => "Openclaw",
    }
}

/// Helper: fetches JSON from the Admin API.
async fn admin_get<T: serde::de::DeserializeOwned>(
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

// ── Dashboard Commands ───────────────────────────────────────────────────────

/// Returns overall system health status including channel health and proxy state.
#[tauri::command]
async fn get_health_status(state: State<'_, AppState>) -> Result<ProxyStatus, String> {
    // Check SQLite connectivity and channel availability
    let db_ok = state.db.get().is_ok();
    let (total, healthy) = if db_ok {
        let repo = SqliteChannelRepo::new(state.db.clone());
        match repo.list_all().await {
            Ok(channels) => {
                let t = channels.len() as u32;
                let h = channels.iter().filter(|c| c.enabled && c.health_status == HealthStatus::Healthy).count() as u32;
                (t, h)
            }
            Err(_) => (0, 0),
        }
    } else {
        (0, 0)
    };
    Ok(ProxyStatus {
        running: db_ok,
        port: state.proxy_port.lock().unwrap().clone(),
        pid: None,
        uptime_secs: None,
        healthy_channels: healthy,
        total_channels: total,
    })
}

/// Returns real-time cost snapshot for a project.
#[tauri::command]
async fn get_realtime_cost(
    project: String,
    state: State<'_, AppState>,
) -> Result<RealtimeCost, String> {
    // SQLite direct (Admin API disabled until sidecar is running)
    get_realtime_cost_legacy(project, state).await
}

/// Legacy cost fetch — kept for reference during migration.
#[allow(dead_code)]
async fn get_realtime_cost_legacy(
    project: String,
    state: State<'_, AppState>,
) -> Result<RealtimeCost, String> {
    let cost_repo = SqliteCostRecordRepo::new(state.db.clone());
    let records = cost_repo.list_all().await.map_err(|e| e.to_string())?;
    let analyzer = CostAnalyzer::new(records, HashMap::new(), HashMap::new());
    Ok(analyzer.get_realtime_cost(&project))
}

/// Returns recent channel switch event logs.
///
/// Falls back to the legacy SQLite implementation until the Admin API
/// `/admin/switch-logs` endpoint is ready.
#[tauri::command]
async fn get_switch_logs(
    limit: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Vec<SwitchLog>, String> {
    get_switch_logs_legacy(limit, state).await
}

/// Legacy switch logs fetch — kept for reference during migration.
#[allow(dead_code)]
async fn get_switch_logs_legacy(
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
    if let Some(cached) = state.data_cache.get_providers() {
        return Ok(cached);
    }
    let repo = SqliteProviderRepo::new(state.db.clone());
    let providers = repo.list_all().await.map_err(|e| e.to_string())?;
    state.data_cache.set_providers(providers.clone());
    Ok(providers)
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
    let cache_key: String = provider_id.clone().unwrap_or_else(|| "all".to_string());
    if let Some(cached) = state.data_cache.get_models(&cache_key) {
        return Ok(cached);
    }
    let repo = SqliteModelRepo::new(state.db.clone());
    let models = if let Some(pid) = provider_id {
        let uid = Uuid::parse_str(&pid).map_err(|e| format!("invalid UUID: {e}"))?;
        repo.list_by_provider(uid).await.map_err(|e| e.to_string())?
    } else {
        repo.list_all().await.map_err(|e| e.to_string())?
    };
    state.data_cache.set_models(&cache_key, models.clone());
    Ok(models)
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
    // SQLite direct (Admin API fallback disabled until agent-proxy-rust sidecar is running)
    // TODO: Re-enable Admin API when sidecar lifecycle is implemented (Step 12)
    // match admin_get::<Vec<AdminChannel>>(&state, &path).await { ... }
    list_channels_legacy(model_id, state).await
}

/// Legacy channel listing implementation — kept for reference during migration.
#[allow(dead_code)]
async fn list_channels_legacy(
    model_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<Channel>, String> {
    let filter_model = model_id.is_some();
    if !filter_model {
        if let Some(cached) = state.data_cache.get_channels() {
            return Ok(cached);
        }
    }
    let repo = SqliteChannelRepo::new(state.db.clone());
    let channels = if let Some(mid) = model_id {
        let uid = Uuid::parse_str(&mid).map_err(|e| format!("invalid UUID: {e}"))?;
        repo.list_chain(uid).await.map_err(|e| e.to_string())?
    } else {
        repo.list_all().await.map_err(|e| e.to_string())?
    };
    if !filter_model {
        state.data_cache.set_channels(channels.clone());
    }
    Ok(channels)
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
    // Cache: only cache the unfiltered "all" query (filtered queries are rare)
    let cache_key = channel_id.as_deref().unwrap_or("all");
    if channel_id.is_none() {
        if let Some(cached) = state.data_cache.get_channel_models() {
            return Ok(cached);
        }
    }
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

    let is_all = channel_id.is_none();
    let result = if let Some(cid) = channel_id {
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
        }).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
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
        }).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
    };
    if is_all {
        state.data_cache.set_channel_models(result.clone());
    }
    Ok(result)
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
    let scanned = tokio::task::spawn_blocking(move || scanner.scan(&agents))
        .await
        .map_err(|e| format!("scan task panicked: {e}"))?
        .map_err(|e| e.to_string())?;

    // Persist scanned sessions to SQLite
    let repo = SqliteSessionMetaRepo::new(state.db.clone());
    for s in &scanned {
        let mut meta = SessionMeta {
            id: uuid::Uuid::parse_str(&s.external_id).unwrap_or_else(|_| uuid::Uuid::now_v7()),
            agent_type: s.agent_type,
            external_id: s.external_id.clone(),
            title: s.title.clone(),
            project_path: s.project_path.clone(),
            file_path: s.file_path.to_string_lossy().to_string(),
            message_count: s.message_count,
            summary: String::new(),
            total_tokens: 0,
            tags: "[]".to_string(),
            last_active_at: s.last_active_at,
            created_at: chrono::Utc::now(),
        };

        // Generate summary stub for new sessions with enough messages
        if meta.message_count > 1 {
            if let Ok(content) = std::fs::read_to_string(&meta.file_path) {
                let lines: Vec<&str> = content.lines().take(200).collect();
                let msg_sample: Vec<String> = lines
                    .iter()
                    .take(10)
                    .chain(lines.iter().rev().take(5))
                    .filter_map(|l| {
                        serde_json::from_str::<serde_json::Value>(l).ok().and_then(|v| {
                            v.get("message")
                                .and_then(|m| m.get("content"))
                                .and_then(|c| {
                                    c.as_str().or_else(|| {
                                        c.get(0)
                                            .and_then(|b| b.get("text").and_then(|t| t.as_str()))
                                    })
                                })
                                .map(String::from)
                        })
                    })
                    .filter(|s| !s.is_empty())
                    .take(5)
                    .collect();
                if !msg_sample.is_empty() {
                    if let Ok(conn) = state.db.get() {
                        let auto: String = conn.query_row("SELECT value FROM settings WHERE key='ai.auto_summary'", [], |r| r.get(0)).unwrap_or_default();
                        if auto != "true" { continue; }
                        let sample_text = msg_sample.join("\n");
                        let lang: String = conn.query_row("SELECT value FROM settings WHERE key='ai.summary_lang'", [], |r| r.get(0)).unwrap_or_else(|_| "zh".into());
                        let lang_hint = if lang == "en" { "(in English)" } else { "(用中文)" };
                        let prompt = format!("Summarize this session in ONE short sentence {lang_hint}. State what was done, not the topic:\n{sample_text}");
                        let base_url: String = conn.query_row("SELECT value FROM settings WHERE key='ai.base_url'", [], |r| r.get(0)).unwrap_or_else(|_| "https://api.deepseek.com/anthropic".into());
                        let api_key: String = conn.query_row("SELECT value FROM settings WHERE key='ai.api_key'", [], |r| r.get(0)).unwrap_or_default();
                        let model: String = conn.query_row("SELECT value FROM settings WHERE key='ai.default_model'", [], |r| r.get(0)).unwrap_or_else(|_| "deepseek-chat".into());
                        if !api_key.is_empty() {
                            let ai = AiClient::new();
                            let summary_text = ai.chat(&base_url, &api_key, &model, &prompt).await.unwrap_or_default();
                            meta.summary = summary_text;

                            // Auto-tag from summary
                            let tag = ai.classify(&base_url, &api_key, &model, &meta.summary).await.unwrap_or_default();
                            meta.tags = serde_json::to_string(&[&tag]).unwrap_or_else(|_| "[]".to_string());
                        }
                    }
                }
            }
        }

        // Upsert: ignore if already exists (by file_path)
        if repo.find_by_id(meta.id).await.ok().flatten().is_none() {
            let _ = repo.create(meta).await;
        }
    }
    tracing::info!("Scanned {} sessions, persisted to DB", scanned.len());

    Ok(scanned)
}

// ── AI Client ─────────────────────────────────────────────────────────────────

/// Simple AI client for summary generation.
struct AiClient {
    client: reqwest::Client,
}

impl AiClient {
    fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
        }
    }

    async fn chat(
        &self,
        base_url: &str,
        api_key: &str,
        model: &str,
        prompt: &str,
    ) -> Result<String, String> {
        let url = format!("{}/v1/messages", base_url.trim_end_matches('/'));
        let body = serde_json::json!({
            "model": model,
            "max_tokens": 100,
            "messages": [
                {"role": "user", "content": prompt}
            ]
        });
        let resp = self
            .client
            .post(&url)
            .header("x-api-key", api_key)
            .header("anthropic-version", "2023-06-01")
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("HTTP error: {e}"))?;
        let status = resp.status();
        let json: serde_json::Value = resp.json().await.map_err(|e| format!("JSON error: {e}"))?;
        tracing::debug!("AI response status={status} body={json}");
        // Try OpenAI format: choices[0].message.content
        if let Some(s) = json["choices"][0]["message"]["content"].as_str() {
            return Ok(s.to_string());
        }
        // Try Anthropic format: content[0].text
        if let Some(s) = json["content"][0]["text"].as_str() {
            return Ok(s.to_string());
        }
        // Try simple content field
        if let Some(s) = json["content"].as_str() {
            return Ok(s.to_string());
        }
        Err(format!("no content in response: {json}"))
    }

    async fn classify(
        &self,
        base_url: &str,
        api_key: &str,
        model: &str,
        summary: &str,
    ) -> Result<String, String> {
        let prompt = format!("Classify this coding session into ONE category. Reply with exactly ONE word: bug-fix, feature, refactor, discussion, or debug.\n\nSession: {summary}\n\nCategory:");
        self.chat(base_url, api_key, model, &prompt)
            .await
            .map(|s| s.trim().to_lowercase())
    }
}

/// Searches sessions by keyword.
#[tauri::command]
async fn search_sessions(
    query: String,
    state: State<'_, AppState>,
) -> Result<Vec<SessionMeta>, String> {
    let repo = SqliteSessionMetaRepo::new(state.db.clone());
    repo.search(&query, 100).await.map_err(|e| e.to_string())
}

/// Returns messages for a session by reading the underlying `.jsonl` file.
#[tauri::command(rename_all = "camelCase")]
async fn get_session_messages(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<SessionMessage>, String> {
    let sid = uuid::Uuid::parse_str(&session_id).map_err(|e| format!("invalid id: {e}"))?;
    let repo = SqliteSessionMetaRepo::new(state.db.clone());
    let mut meta = repo.find_by_id(sid).await.map_err(|e| e.to_string())?
        .ok_or_else(|| "session not found".to_string())?;

    // Lazy summary: if empty and auto_summary is on, generate in background
    if meta.summary.is_empty() && meta.message_count > 1 {
        let auto: String = state.db.get().ok().and_then(|c| c.query_row("SELECT value FROM settings WHERE key='ai.auto_summary'", [], |r| r.get(0)).ok()).unwrap_or_default();
        if auto == "true" {
            let file_path = meta.file_path.clone();
            let sid2 = meta.id;
            let db2 = state.db.clone();
            tokio::spawn(async move {
                if let Ok(content) = std::fs::read_to_string(&file_path) {
                    let sample: String = content.lines().take(10).filter_map(|l| {
                        serde_json::from_str::<serde_json::Value>(l).ok().and_then(|v| {
                            let m = v.get("message")?;
                            let c = m.get("content")?;
                            c.as_str().map(String::from)
                                .or_else(|| c.get(0)?.get("text")?.as_str().map(String::from))
                        })
                    }).take(5).collect::<Vec<_>>().join("\n");
                    if !sample.is_empty() {
                        if let Ok(conn) = db2.get() {
                            let lang: String = conn.query_row("SELECT value FROM settings WHERE key='ai.summary_lang'", [], |r| r.get(0)).unwrap_or_else(|_| "zh".into());
                            let lang_hint = if lang == "en" { "(in English)" } else { "(用中文)" };
                            let prompt = format!("Summarize this session in ONE short sentence {lang_hint}. State what was done, not the topic:\n{sample}");
                            let base_url: String = conn.query_row("SELECT value FROM settings WHERE key='ai.base_url'", [], |r| r.get(0)).unwrap_or_else(|_| "https://api.deepseek.com/anthropic".into());
                            let api_key: String = conn.query_row("SELECT value FROM settings WHERE key='ai.api_key'", [], |r| r.get(0)).unwrap_or_default();
                            let model: String = conn.query_row("SELECT value FROM settings WHERE key='ai.default_model'", [], |r| r.get(0)).unwrap_or_else(|_| "deepseek-chat".into());
                            if !api_key.is_empty() {
                                let ai = AiClient::new();
                                if let Ok(s) = ai.chat(&base_url, &api_key, &model, &prompt).await {
                                    let _ = conn.execute("UPDATE sessions SET summary=?1 WHERE id=?2", r2d2_sqlite::rusqlite::params![s, sid2.to_string()]);
                                    tracing::info!("Lazy summary generated: {s}");

                                    // Also update tags
                                    if let Ok(tag) = ai.classify(&base_url, &api_key, &model, &s).await {
                                        let tags_json = serde_json::to_string(&[&tag]).unwrap_or_else(|_| "[]".to_string());
                                        let _ = conn.execute("UPDATE sessions SET tags=?1 WHERE id=?2", r2d2_sqlite::rusqlite::params![tags_json, sid2.to_string()]);
                                    }
                                }
                            }
                        }
                    }
                }
            });
        }
    }

    let db = state.db.clone();
    tokio::task::spawn_blocking(move || {
        let content = std::fs::read_to_string(&meta.file_path)
            .map_err(|e| format!("failed to read session file {}: {e}", meta.file_path))?;
        let mut messages = Vec::new();
        for line in content.lines().take(500) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                let msg = v.get("message");
                let role = msg.and_then(|m| m.get("role").and_then(|r| r.as_str())).unwrap_or("");
                if role.is_empty() { continue; }
                let body = msg.and_then(|m| m.get("content"));
                let text = if let Some(s) = body.and_then(|c| c.as_str()) {
                    s.to_string()
                } else if let Some(arr) = body.and_then(|c| c.as_array()) {
                    arr.iter().filter_map(|b| b.get("text").and_then(|t| t.as_str())).collect::<Vec<_>>().join("\n")
                } else { String::new() };
                if text.is_empty() { continue; }
                let ts = msg.and_then(|m| m.get("timestamp").and_then(|t| t.as_str())).unwrap_or("");
                messages.push(SessionMessage { role: role.to_string(), content: text, timestamp: ts.to_string() });
            }
        }
        Ok(messages)
    }).await.map_err(|e| format!("task panicked: {e}"))?
}

/// Deletes session records by ID.
#[tauri::command]
async fn delete_sessions(
    ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let repo = SqliteSessionMetaRepo::new(state.db.clone());
    for id in &ids {
        let uid = Uuid::parse_str(id).map_err(|e| format!("invalid id: {e}"))?;
        // Delete the JSONL file first (prevent re-import on next scan)
        if let Ok(Some(meta)) = repo.find_by_id(uid).await {
            let _ = std::fs::remove_file(&meta.file_path);
        }
        repo.delete(uid).await.map_err(|e| e.to_string())?;
    }
    Ok(true)
}

/// Opens a terminal and resumes a Claude Code session.
#[tauri::command]
async fn resume_session(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let uid = Uuid::parse_str(&session_id).map_err(|e| format!("invalid id: {e}"))?;
    let repo = SqliteSessionMetaRepo::new(state.db.clone());
    let meta = repo.find_by_id(uid).await.map_err(|e| e.to_string())?
        .ok_or_else(|| "session not found".to_string())?;

    let agent_bin = match meta.agent_type {
        AgentType::ClaudeCode => "claude",
        _ => return Err(format!("resume not supported for {:?}", meta.agent_type)),
    };

    let script = format!(
        "cd \"{}\" && {} --resume {}",
        meta.project_path, agent_bin, meta.external_id
    );

    // Copy resume command to clipboard
    std::process::Command::new("pbcopy")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to spawn pbcopy: {e}"))?
        .stdin
        .take()
        .ok_or_else(|| "failed to open pbcopy stdin".to_string())?
        .write_all(script.as_bytes())
        .map_err(|e| format!("failed to write to pbcopy: {e}"))?;

    tracing::info!("Resume command copied to clipboard: {script}");

    Ok(true)
}

// ── System Commands ──────────────────────────────────────────────────────────

/// Starts the tokenless proxy sidecar process.
#[tauri::command]
async fn start_proxy(
    _db_path: Option<String>,
    _app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<ProxyStatus, String> {
    // Stub: real sidecar spawning is deferred to Step 12 full integration.
    // Currently returns static status — all channel/cost data comes from direct SQLite.
    let port = *state.proxy_port.lock().unwrap();
    Ok(ProxyStatus {
        running: true,
        port,
        pid: None,
        uptime_secs: None,
        healthy_channels: 0,
        total_channels: 0,
    })
}

/// Stops the proxy (stub — no real process management yet).
#[tauri::command]
async fn stop_proxy(state: State<'_, AppState>) -> Result<bool, String> {
    tracing::info!("stop_proxy called (stub mode)");
    *state.proxy_port.lock().unwrap() = None;
    Ok(true)
}

/// Returns the current proxy sidecar status.
#[tauri::command]
async fn get_proxy_status(state: State<'_, AppState>) -> Result<ProxyStatus, String> {
    Ok(ProxyStatus {
        running: true,
        port: *state.proxy_port.lock().unwrap(),
        pid: None,
        uptime_secs: None,
        healthy_channels: 0,
        total_channels: 0,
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

// ── Settings Commands ─────────────────────────────────────────────────────

/// Gets a setting value by key.
#[tauri::command]
async fn get_setting(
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
#[tauri::command]
async fn set_setting(
    key: String,
    value: String,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let conn = state.db.get().map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, datetime('now')) \
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = datetime('now')",
        r2d2_sqlite::rusqlite::params![key, value],
    )
    .map_err(|e| e.to_string())?;
    Ok(true)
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
                scanner: {
                    let home = std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default());
                    SessionScanner::new()
                        .with_root(AgentType::ClaudeCode, AgentRoot::new(
                            home.join(".claude/projects"),
                            vec!["jsonl".to_string()],
                        ))
                },
                proxy_port: Arc::new(Mutex::new(None)),
                admin_base_url: format!("http://127.0.0.1:{}", 11837),
                data_cache: Arc::new(DataCache::default()),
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
            // Settings
            get_setting,
            set_setting,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start TokenFleet Switch");
}
