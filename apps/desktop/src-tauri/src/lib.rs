//! `TokenFleet` Switch Desktop — Tauri 2 backend.
//!
//! Provides a system tray indicator, health status, and all Tauri commands
//! for the `TokenFleet` Switch desktop application.

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]
// These lints are allowed because this Tauri backend has pervasive patterns
// that cannot be trivially fixed without architectural changes:
// - Casts: SQLite stores integers as i64; cost-tracking maps them to u64/u32. Casts are guarded by
//   domain knowledge (token counts are non-negative).
// - unwrap/expect: Mutex::lock() poisoning is unrecoverable in a Tauri context. App setup panics
//   are acceptable (the app cannot start without DB/keychain).
// - disallowed: std::fs is used for reading settings files in non-hot paths; std::process::Command
//   is used for pbcopy (macOS clipboard, one-shot).
// - too_many_*: Tauri command signatures match the frontend contract and cannot be changed without
//   a coordinated API update.
#![allow(
    clippy::cast_sign_loss,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::too_many_arguments,
    clippy::too_many_lines
)]

pub mod admin_client;
pub mod sidecar;

use std::{
    collections::{BTreeMap, HashMap},
    io::Write,
    sync::{Arc, Mutex},
};

use chrono::Utc;
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use serde::{Deserialize, Serialize};
use tauri::{Manager, State};
use token_fleet_switch_agent_config::{
    AgentManager, ClaudeConfigMode, ClaudeConfigResponse, ClaudeSettingsError, EnvCheckResult,
    codex_config::{write_codex_direct, write_codex_proxy},
    generate_auth_token, get_config_paths, read_claude_settings, write_claude_settings,
};
use token_fleet_switch_core::{
    AgentType, BillingType, Channel, Crud, HealthStatus, Protocol, QuotaPolicy, SessionMeta,
    SessionMetaRepo,
    cost_analyzer::{ChannelRatio, ModelCostSummary, ProjectReport, RealtimeCost, TrendPoint},
    session_scanner::{AgentRoot, ScannedSession, SessionScanner},
};
use token_fleet_switch_storage::{SqliteAgentConfigRepo, SqliteChannelRepo, SqliteSessionMetaRepo};
use uuid::Uuid;

use crate::sidecar::{SidecarConfig, SidecarManager};
// ── App State ────────────────────────────────────────────────────────────────

/// Shared application state managed by Tauri.
#[derive(Debug)]
#[allow(missing_debug_implementations)]
pub struct AppState {
    /// `SQLite` connection pool.
    pub db: Arc<Pool<SqliteConnectionManager>>,
    /// Platform keychain for API key storage.
    /// Agent configuration manager.
    pub agent_manager: AgentManager,
    /// Session file scanner.
    pub scanner: SessionScanner,
    /// Sidecar lifecycle manager (health checks, restart, cooldown).
    pub sidecar: Arc<SidecarManager>,
    /// Cancel sender for the health monitoring loop.
    pub health_monitor_cancel: Arc<Mutex<Option<tokio::sync::oneshot::Sender<()>>>>,
    /// Base URL for agent-proxy-rust Admin API (derived from sidecar config).
    pub admin_base_url: String,
    /// Admin API key for authenticating with the proxy sidecar.
    pub admin_key: String,
    /// HTTP client for calling the proxy Admin API.
    pub http: reqwest::Client,
    /// In-memory cache for frequent queries (reduces DB load on page navigation).
    pub data_cache: Arc<DataCache>,
}

/// Lightweight cache with 30-second TTL for listing queries.
#[derive(Debug, Default)]
pub struct DataCache {
    providers_json: std::sync::Mutex<Option<(serde_json::Value, std::time::Instant)>>,
    channels_json: std::sync::Mutex<Option<(serde_json::Value, std::time::Instant)>>,
}

/// Returns true if a cached JSON value should be treated as empty (stale/invalidated).
fn is_cache_empty(v: &serde_json::Value) -> bool {
    v.is_null() || v.as_array().is_some_and(std::vec::Vec::is_empty)
}

impl DataCache {
    const TTL: std::time::Duration = std::time::Duration::from_secs(30);

    fn get_providers_json(&self) -> Option<serde_json::Value> {
        self.providers_json.lock().unwrap().as_ref().and_then(|e| {
            if e.1.elapsed() < Self::TTL && !is_cache_empty(&e.0) {
                Some(e.0.clone())
            } else {
                None
            }
        })
    }
    fn set_providers_json(&self, v: serde_json::Value) {
        *self.providers_json.lock().unwrap() = Some((v, std::time::Instant::now()));
    }
    fn invalidate_providers_cache(&self) {
        *self.providers_json.lock().unwrap() = None;
    }
    fn get_channels_json(&self) -> Option<serde_json::Value> {
        self.channels_json.lock().unwrap().as_ref().and_then(|e| {
            if e.1.elapsed() < Self::TTL && !is_cache_empty(&e.0) {
                Some(e.0.clone())
            } else {
                None
            }
        })
    }
    fn set_channels_json(&self, v: serde_json::Value) {
        *self.channels_json.lock().unwrap() = Some((v, std::time::Instant::now()));
    }
    fn invalidate_channels_cache(&self) {
        *self.channels_json.lock().unwrap() = None;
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
    /// JSON array of protocol configs from the proxy, e.g.
    /// `[{"protocol":"anthropic_messages","baseUrl":"..."}]`.
    protocols: Option<serde_json::Value>,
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
            protocols: a.protocols.map(|v| v.to_string()).unwrap_or_default(),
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
/// Field names match agent-proxy-rust `CostRecord` JSON (`snake_case`).
#[derive(Debug, Clone, Serialize, Deserialize)]
struct AdminCostRecord {
    id: String,
    channel_id: String,
    #[serde(default)]
    upstream_channel: String,
    #[serde(default)]
    upstream_model: String,
    #[serde(default)]
    request_time_ms: i64,
    project: String,
    user_id: String,
    agent_type: String,
    input_tokens: i64,
    output_tokens: i64,
    #[serde(default)]
    cache_write_tokens: i64,
    #[serde(default)]
    cache_read_tokens: i64,
    #[serde(default)]
    thinking_tokens: i64,
    cost: f64,
    #[serde(default)]
    schema_saved_tokens: i64,
    #[serde(default)]
    response_saved_tokens: i64,
    #[serde(default)]
    rtk_saved_tokens: i64,
    #[serde(default)]
    pre_compress_tokens: i64,
    #[serde(default)]
    post_compress_tokens: i64,
    #[serde(default)]
    compression_tokens_saved: i64,
    #[serde(default)]
    unit: String,
    #[serde(default)]
    pricing_snapshot_json: String,
    timestamp: String,
    #[serde(default)]
    session_id: Option<String>,
    #[serde(default)]
    before_tokens: i64,
    #[serde(default)]
    after_tokens: i64,
    #[serde(default)]
    tokens_saved: i64,
    #[serde(default)]
    compression_breakdown_json: String,
}

/// Cost aggregate DTO from Admin API GET /admin/cost-records/report.
/// Field names match agent-proxy-rust `CostAggregate` JSON (`snake_case`).
#[derive(Debug, Clone, Serialize, Deserialize)]
struct AdminCostAggregate {
    group_key: String,
    total_input_tokens: i64,
    total_output_tokens: i64,
    total_actual_cost: f64,
    total_compression_tokens_saved: i64,
    request_count: i64,
}

/// Compression savings DTO from Admin API GET /admin/cost-records/savings.
/// This endpoint returns camelCase (`CompressionSavingsReport` uses `rename_all`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_field_names)]
struct AdminCompressionSavings {
    schema_saved_tokens: i64,
    response_saved_tokens: i64,
    rtk_saved_tokens: i64,
    total_saved_tokens: i64,
}

// ── Agent helper ─────────────────────────────────────────────────────────────

/// Parses a string to an [`AgentType`], returning [`AgentType::ClaudeCode`] on failure.
fn parse_agent_type(s: &str) -> AgentType {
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
#[allow(dead_code)]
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
                let h = channels
                    .iter()
                    .filter(|c| c.enabled && c.health_status == HealthStatus::Healthy)
                    .count() as u32;
                (t, h)
            }
            Err(_) => (0, 0),
        }
    } else {
        (0, 0)
    };
    Ok(ProxyStatus {
        running: db_ok,
        port: Some(state.sidecar.config.port),
        pid: state.sidecar.current_pid().await,
        uptime_secs: state.sidecar.uptime_secs().await,
        healthy_channels: healthy,
        total_channels: total,
    })
}

/// Returns real-time cost snapshot for a project via Admin API.
#[tauri::command]
async fn get_realtime_cost(
    project: String,
    state: State<'_, AppState>,
) -> Result<RealtimeCost, String> {
    let today = fetch_cost_report(&state, &project, 1).await?;
    let month = fetch_cost_report(&state, &project, 30).await?;
    let today_cost =
        rust_decimal::Decimal::from_f64_retain(today.iter().map(|a| a.total_actual_cost).sum())
            .unwrap_or(rust_decimal::Decimal::ZERO);
    let month_cost =
        rust_decimal::Decimal::from_f64_retain(month.iter().map(|a| a.total_actual_cost).sum())
            .unwrap_or(rust_decimal::Decimal::ZERO);
    Ok(RealtimeCost {
        session_cost: rust_decimal::Decimal::ZERO,
        today_cost,
        month_cost,
    })
}

/// Returns recent channel switch event logs via Admin API.
#[tauri::command]
async fn get_switch_logs(
    limit: Option<u32>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let limit = limit.unwrap_or(20).min(100);
    let url = format!("{}/admin/switch-logs?limit={limit}", state.admin_base_url,);
    state
        .http
        .get(&url)
        .header("x-admin-key", &state.admin_key)
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?
        .json::<serde_json::Value>()
        .await
        .map_err(|e| format!("JSON parse: {e}"))
}

// ── Channel Commands ─────────────────────────────────────────────────────────

/// Lists all AI model providers via Admin API.
#[tauri::command]
async fn list_providers(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    if let Some(cached) = state.data_cache.get_providers_json() {
        return Ok(cached);
    }
    let url = format!("{}/admin/providers", state.admin_base_url);
    let resp = state
        .http
        .get(&url)
        .header("x-admin-key", &state.admin_key)
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?;
    let body: serde_json::Value = resp.json().await.map_err(|e| format!("JSON: {e}"))?;
    state.data_cache.set_providers_json(body.clone());
    Ok(body)
}

/// Creates a new AI model provider via Admin API.
#[tauri::command]
async fn create_provider(
    name: String,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/providers", state.admin_base_url);
    let resp = state
        .http
        .post(&url)
        .header("x-admin-key", &state.admin_key)
        .json(&serde_json::json!({"name": name}))
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    state.data_cache.invalidate_providers_cache(); // invalidate cache
    resp.json().await.map_err(|e| format!("JSON: {e}"))
}

/// Deletes a provider by ID via Admin API.
#[tauri::command]
async fn delete_provider(id: String, state: State<'_, AppState>) -> Result<bool, String> {
    let url = format!("{}/admin/providers/{id}", state.admin_base_url);
    state
        .http
        .delete(&url)
        .header("x-admin-key", &state.admin_key)
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    state.data_cache.invalidate_providers_cache();
    Ok(true)
}

/// Creates a new AI model under a provider via Admin API.
#[tauri::command(rename_all = "camelCase")]
async fn create_model(
    client_name: String,
    provider_id: String,
    price_input: Option<f64>,
    price_output: Option<f64>,
    context_window: Option<u64>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/models", state.admin_base_url);
    let resp = state
        .http
        .post(&url)
        .header("x-admin-key", &state.admin_key)
        .json(&serde_json::json!({
            "clientName": client_name,
            "providerId": provider_id,
            "priceInput": price_input,
            "priceOutput": price_output,
            "contextWindow": context_window,
        }))
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    resp.json().await.map_err(|e| format!("JSON: {e}"))
}

/// Deletes a model by ID via Admin API.
#[tauri::command]
async fn delete_model(id: String, state: State<'_, AppState>) -> Result<bool, String> {
    let url = format!("{}/admin/models/{id}", state.admin_base_url);
    state
        .http
        .delete(&url)
        .header("x-admin-key", &state.admin_key)
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    Ok(true)
}

/// Lists AI models via Admin API, optionally filtered by provider.
///
/// When `available_only` is true, returns only models that have at least one
/// channel binding in `model_mappings` (i.e., actually usable for routing).
#[tauri::command(rename_all = "camelCase")]
async fn list_models(
    provider_id: Option<String>,
    available_only: Option<bool>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let base = &state.admin_base_url;
    let key = &state.admin_key;
    let mut url = format!("{base}/admin/models");
    if let Some(ref pid) = provider_id {
        let _ = std::fmt::Write::write_fmt(&mut url, format_args!("?provider_id={pid}"));
    }

    if available_only == Some(true) {
        // Fetch both models and mappings, cross-reference
        // Fetch models, mappings, and channels in parallel
        let (models_resp, mappings_resp, channels_resp) = tokio::join!(
            state.http.get(&url).header("x-admin-key", key).send(),
            state
                .http
                .get(format!("{base}/admin/model-mappings"))
                .header("x-admin-key", key)
                .send(),
            state
                .http
                .get(format!("{base}/admin/channels"))
                .header("x-admin-key", key)
                .send(),
        );

        let models: Vec<serde_json::Value> = models_resp
            .map_err(|e| format!("Admin API: {e}"))?
            .json()
            .await
            .unwrap_or_default();
        let mappings: Vec<serde_json::Value> = mappings_resp
            .map_err(|e| format!("Admin API: {e}"))?
            .json()
            .await
            .unwrap_or_default();
        let channels: Vec<serde_json::Value> = channels_resp
            .map_err(|e| format!("Admin API: {e}"))?
            .json()
            .await
            .unwrap_or_default();

        // Only consider enabled + healthy channels
        let healthy_channel_ids: std::collections::HashSet<String> = channels
            .iter()
            .filter(|ch| {
                ch["enabled"].as_bool().unwrap_or(true)
                    && ch["healthStatus"].as_str().unwrap_or("") == "Healthy"
            })
            .filter_map(|ch| ch["id"].as_str().map(String::from))
            .collect();

        // Collect model names bound to healthy channels
        let bound: std::collections::HashSet<String> = mappings
            .iter()
            .filter(|m| {
                m["channelId"]
                    .as_str()
                    .is_some_and(|cid| healthy_channel_ids.contains(cid))
            })
            .filter_map(|m| m["clientName"].as_str().map(String::from))
            .collect();

        let filtered: Vec<&serde_json::Value> = models
            .iter()
            .filter(|m| m["clientName"].as_str().is_some_and(|n| bound.contains(n)))
            .collect();
        Ok(serde_json::Value::Array(
            filtered.into_iter().cloned().collect(),
        ))
    } else {
        let resp = state
            .http
            .get(&url)
            .header("x-admin-key", key)
            .send()
            .await
            .map_err(|e| format!("Admin API unreachable: {e}"))?;
        resp.json().await.map_err(|e| format!("JSON: {e}"))
    }
}

/// Lists channels via Admin API, optionally filtered by model.
#[tauri::command]
async fn list_channels(
    model_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    if model_id.is_none()
        && let Some(cached) = state.data_cache.get_channels_json()
    {
        return Ok(cached);
    }
    let mut url = format!("{}/admin/channels", state.admin_base_url);
    if let Some(ref mid) = model_id {
        let _ = std::fmt::Write::write_fmt(&mut url, format_args!("?model_id={mid}"));
    }
    let resp = state
        .http
        .get(&url)
        .header("x-admin-key", &state.admin_key)
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?;
    let body: serde_json::Value = resp.json().await.map_err(|e| format!("JSON: {e}"))?;
    if model_id.is_none() {
        state.data_cache.set_channels_json(body.clone());
    }
    Ok(body)
}

/// Creates a new channel via Admin API.
#[tauri::command]
#[allow(unused_variables)]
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
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/channels", state.admin_base_url);
    let resp = state
        .http
        .post(&url)
        .header("x-admin-key", &state.admin_key)
        .json(&serde_json::json!({
            "name": name,
            "baseUrl": base_url,
            "apiKey": api_key,
            "protocol": protocol,
            "billingType": billing_type,
            "priority": priority,
            "monthlyQuota": monthly_quota,
            "quotaPolicy": quota_policy,
        }))
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    state.data_cache.invalidate_channels_cache();
    let result: serde_json::Value = resp.json().await.map_err(|e| format!("JSON: {e}"))?;

    Ok(result)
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
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/channels/{id}", state.admin_base_url);
    let body = serde_json::json!({
        "name": name,
        "enabled": enabled,
        "priority": priority,
        "monthlyQuota": monthly_quota,
        "quotaPolicy": quota_policy,
    });
    println!("[update_channel] PUT {url} body={body}");
    let resp = state
        .http
        .put(&url)
        .header("x-admin-key", &state.admin_key)
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("HTTP: {e}"))?;
    println!("[update_channel] HTTP {}", resp.status());

    // If API key provided, update it on the admin API.
    if let Some(ref ak) = api_key_ref
        && !ak.is_empty()
    {
        let key_url = format!("{}/admin/channels/{id}/api-key", state.admin_base_url);
        println!(
            "[update_channel] PUT {} (api key update, {} chars)",
            key_url,
            ak.len()
        );
        match state
            .http
            .put(&key_url)
            .header("x-admin-key", &state.admin_key)
            .json(&serde_json::json!({"apiKey": ak}))
            .send()
            .await
        {
            Ok(r) => println!("[update_channel] api-key HTTP {}", r.status()),
            Err(e) => {
                let msg = format!("api key save failed: {e}");
                println!("[update_channel] {msg}");
                return Err(msg);
            }
        }
    }

    let result: serde_json::Value = resp.json().await.map_err(|e| format!("JSON: {e}"))?;
    state.data_cache.invalidate_channels_cache(); // invalidate cache
    Ok(result)
}

/// Deletes a channel by ID via Admin API.
#[tauri::command]
async fn delete_channel(id: String, state: State<'_, AppState>) -> Result<bool, String> {
    let url = format!("{}/admin/channels/{id}", state.admin_base_url);
    state
        .http
        .delete(&url)
        .header("x-admin-key", &state.admin_key)
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    state.data_cache.invalidate_channels_cache();
    Ok(true)
}

/// Reorders channels via Admin API (batch priority update).
#[tauri::command(rename_all = "camelCase")]
async fn reorder_channels(
    _model_id: String,
    channel_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let base = &state.admin_base_url;
    let key = &state.admin_key;
    for (i, cid) in channel_ids.iter().enumerate() {
        let url = format!("{base}/admin/channels/{cid}");
        let _ = state
            .http
            .put(&url)
            .header("x-admin-key", key)
            .json(&serde_json::json!({"priority": i}))
            .send()
            .await;
    }
    state.data_cache.invalidate_channels_cache();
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
#[tauri::command]
async fn list_channel_models(
    channel_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<ChannelModelBinding>, String> {
    // Fetch both model-mappings and models to build correct bindings.
    let base = &state.admin_base_url;
    let key = &state.admin_key;
    println!("[list_channel_models] fetching mappings + models");

    let mappings_resp = state
        .http
        .get(format!("{base}/admin/model-mappings"))
        .header("x-admin-key", key)
        .send()
        .await;
    let models_resp = state
        .http
        .get(format!("{base}/admin/models"))
        .header("x-admin-key", key)
        .send()
        .await;

    let (mappings, models) = match (mappings_resp, models_resp) {
        (Ok(mr), Ok(mer)) => {
            let m: Vec<serde_json::Value> = mr.json().await.unwrap_or_default();
            let mo: Vec<serde_json::Value> = mer.json().await.unwrap_or_default();
            (m, mo)
        }
        _ => return Ok(Vec::new()),
    };

    // Build clientName -> modelId map
    let mut name_to_id: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    for model in &models {
        let id = model["id"].as_str().unwrap_or("").to_string();
        let name = model["clientName"].as_str().unwrap_or("").to_string();
        if !id.is_empty() && !name.is_empty() {
            name_to_id.insert(name, id);
        }
    }

    let bindings: Vec<ChannelModelBinding> = mappings
        .iter()
        .filter_map(|m| {
            let ch_id = m["channelId"].as_str().unwrap_or("");
            let client_name = m["clientName"].as_str().unwrap_or("");
            if ch_id.is_empty() || client_name.is_empty() {
                return None;
            }
            if let Some(ref cid) = channel_id
                && ch_id != cid.as_str()
            {
                return None;
            }
            let model_id = name_to_id
                .get(client_name)
                .cloned()
                .unwrap_or_else(|| format!("unknown:{client_name}"));
            // Look up actual pricing from models
            let model = models
                .iter()
                .find(|mo| mo["clientName"].as_str() == Some(client_name));
            let price_input = model
                .and_then(|mo| mo["priceInput"].as_f64())
                .unwrap_or(0.0);
            let price_output = model
                .and_then(|mo| mo["priceOutput"].as_f64())
                .unwrap_or(0.0);
            let currency = model
                .and_then(|mo| mo["currency"].as_str())
                .unwrap_or("CNY")
                .to_string();
            Some(ChannelModelBinding {
                channel_id: ch_id.to_string(),
                model_id,
                upstream_name: m["upstreamName"].as_str().unwrap_or("").to_string(),
                protocols: m["protocols"].as_str().unwrap_or("[]").to_string(),
                price_input,
                price_output,
                currency,
            })
        })
        .collect();

    println!("[list_channel_models] {} bindings", bindings.len());
    Ok(bindings)
}

/// Updates a channel-model binding via Admin API.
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
) -> Result<serde_json::Value, String> {
    let url = format!(
        "{}/admin/model-mappings/{}/{}",
        state.admin_base_url, channel_id, model_id
    );
    let resp = state
        .http
        .put(&url)
        .header("x-admin-key", &state.admin_key)
        .json(&serde_json::json!({
            "priceInput": price_input,
            "priceOutput": price_output,
            "currency": currency,
            "protocols": protocols,
            "upstreamName": upstream_name,
        }))
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    resp.json().await.map_err(|e| format!("JSON: {e}"))
}

/// Deletes a channel-model binding via Admin API.
#[tauri::command(rename_all = "camelCase")]
async fn delete_channel_model(
    channel_id: String,
    model_id: String,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let url = format!(
        "{}/admin/model-mappings/{}/{}",
        state.admin_base_url, channel_id, model_id
    );
    state
        .http
        .delete(&url)
        .header("x-admin-key", &state.admin_key)
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    Ok(true)
}

/// Creates a new channel-model binding via Admin API.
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
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/model-mappings", state.admin_base_url);
    let resp = state
        .http
        .post(&url)
        .header("x-admin-key", &state.admin_key)
        .json(&serde_json::json!({
            "channelId": channel_id,
            "modelId": model_id,
            "upstreamName": upstream_name,
            "priceInput": price_input,
            "priceOutput": price_output,
            "currency": currency,
            "protocols": protocols,
        }))
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    resp.json().await.map_err(|e| format!("JSON: {e}"))
}

/// Tests connectivity to a channel's upstream API by sending an actual HTTP request.
#[tauri::command(rename_all = "camelCase")]
async fn test_channel_connection(
    id: String,
    state: State<'_, AppState>,
) -> Result<ConnectionTestResult, String> {
    let cid = Uuid::parse_str(&id).map_err(|e| format!("invalid channel ID: {e}"))?;
    let channel_repo = token_fleet_switch_storage::SqliteChannelRepo::new(state.db.clone());
    let channel = channel_repo
        .find_by_id(cid)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "channel not found".to_string())?;

    if !channel.enabled {
        return Ok(ConnectionTestResult {
            success: false,
            latency_ms: 0,
            message: "Channel is disabled".into(),
        });
    }

    let start = std::time::Instant::now();
    let result = state
        .http
        .get(&channel.base_url)
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await;
    let latency_ms = start.elapsed().as_millis() as u64;

    match result {
        Ok(resp) => {
            let status = resp.status();
            if status.is_success() || status.is_redirection() {
                Ok(ConnectionTestResult {
                    success: true,
                    latency_ms,
                    message: format!("HTTP {status} — reachable"),
                })
            } else {
                Ok(ConnectionTestResult {
                    success: false,
                    latency_ms,
                    message: format!("HTTP {status} — unexpected response"),
                })
            }
        }
        Err(e) => Ok(ConnectionTestResult {
            success: false,
            latency_ms,
            message: format!("Connection failed: {e}"),
        }),
    }
}

// ── Cost Commands ────────────────────────────────────────────────────────────

/// Returns the local timezone offset in minutes east of UTC (e.g. `480` for
/// UTC+8 / Beijing).  Falls back to `0` (UTC) when the OS cannot provide it.
fn local_tz_offset_minutes() -> i32 {
    chrono::Local::now().offset().local_minus_utc() / 60
}

/// Helper: fetches cost report aggregates from Admin API.
async fn fetch_cost_report(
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
        .header("x-admin-key", &state.admin_key)
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?
        .json::<Vec<AdminCostAggregate>>()
        .await
        .map_err(|e| format!("JSON parse: {e}"))
}

/// Returns an aggregated project cost report via Admin API.
#[tauri::command]
async fn get_project_report(
    project: String,
    days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<ProjectReport, String> {
    let days = days.unwrap_or(30);
    let aggregates = fetch_cost_report(&state, &project, days).await?;

    let total_cost = rust_decimal::Decimal::from_f64_retain(
        aggregates.iter().map(|a| a.total_actual_cost).sum(),
    )
    .unwrap_or(rust_decimal::Decimal::ZERO);

    // Build by_model from group_key: "project|model|2026-06"
    let mut model_map: HashMap<String, ModelCostSummary> = HashMap::new();
    for a in &aggregates {
        let model = extract_model_from_key(&a.group_key);
        let entry = model_map.entry(model).or_insert_with(|| ModelCostSummary {
            model: String::new(),
            cost: rust_decimal::Decimal::ZERO,
            input_tokens: 0,
            output_tokens: 0,
        });
        entry.model = extract_model_from_key(&a.group_key);
        entry.cost += rust_decimal::Decimal::from_f64_retain(a.total_actual_cost)
            .unwrap_or(rust_decimal::Decimal::ZERO);
        entry.input_tokens += a.total_input_tokens as u64;
        entry.output_tokens += a.total_output_tokens as u64;
    }
    let total_requests: u64 = aggregates.iter().map(|a| a.request_count as u64).sum();

    let mut by_model: Vec<ModelCostSummary> = model_map.into_values().collect();
    by_model.sort_by(|a, b| b.cost.cmp(&a.cost));

    let avg_cost_per_request = if total_requests > 0 {
        (total_cost / rust_decimal::Decimal::from(total_requests)).round_dp(6)
    } else {
        rust_decimal::Decimal::ZERO
    };

    // Fetch hourly trend from Admin API
    let tz = local_tz_offset_minutes();
    let trend_url = if project.is_empty() {
        format!(
            "{}/admin/cost-records/trend?days={days}&tz_offset={tz}",
            state.admin_base_url
        )
    } else {
        format!(
            "{}/admin/cost-records/trend?project={project}&days={days}&tz_offset={tz}",
            state.admin_base_url
        )
    };
    let trend: Vec<TrendPoint> = state
        .http
        .get(&trend_url)
        .header("x-admin-key", &state.admin_key)
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?
        .json::<Vec<AdminCostAggregate>>()
        .await
        .map_err(|e| format!("JSON parse: {e}"))?
        .into_iter()
        .map(|a| {
            let ts = a
                .group_key
                .split('|')
                .next_back()
                .and_then(|s| {
                    // Try hour format "2026-06-08T15" → "2026-06-08T15:00:00"
                    chrono::NaiveDateTime::parse_from_str(
                        &format!("{s}:00:00"),
                        "%Y-%m-%dT%H:%M:%S",
                    )
                    .ok()
                    // Try daily format "2026-06-09" → "2026-06-09T00:00:00"
                    .or_else(|| {
                        chrono::NaiveDateTime::parse_from_str(
                            &format!("{s}T00:00:00"),
                            "%Y-%m-%dT%H:%M:%S",
                        )
                        .ok()
                    })
                    // Try month format "2026-06" → "2026-06-01T00:00:00"
                    .or_else(|| {
                        chrono::NaiveDateTime::parse_from_str(
                            &format!("{s}-01T00:00:00"),
                            "%Y-%m-%dT%H:%M:%S",
                        )
                        .ok()
                    })
                })
                .map_or(Utc::now(), |dt| dt.and_utc());
            TrendPoint {
                ts,
                cost: rust_decimal::Decimal::from_f64_retain(a.total_actual_cost)
                    .unwrap_or(rust_decimal::Decimal::ZERO),
                tokens: (a.total_input_tokens + a.total_output_tokens) as u64,
            }
        })
        .collect();

    Ok(ProjectReport {
        total_cost,
        by_model,
        channel_ratio: ChannelRatio::default(),
        trend,
        total_requests,
        avg_cost_per_request,
    })
}

/// Extracts the model name from a `group_key` like "project|model-name|2026-06".
fn extract_model_from_key(key: &str) -> String {
    let parts: Vec<&str> = key.split('|').collect();
    if parts.len() >= 2 {
        parts[1].to_string()
    } else {
        key.to_string()
    }
}

/// Returns compression savings for a project via Admin API.
#[tauri::command]
async fn get_compression_savings(
    project: String,
    days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<token_fleet_switch_core::CompressionSavings, String> {
    let days = days.unwrap_or(30);
    let tz = local_tz_offset_minutes();
    let url = if project.is_empty() {
        format!(
            "{}/admin/cost-records/savings?days={days}&tz_offset={tz}",
            state.admin_base_url,
        )
    } else {
        format!(
            "{}/admin/cost-records/savings?project={project}&days={days}&tz_offset={tz}",
            state.admin_base_url,
        )
    };
    let resp: AdminCompressionSavings = state
        .http
        .get(&url)
        .header("x-admin-key", &state.admin_key)
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?
        .json()
        .await
        .map_err(|e| format!("JSON parse: {e}"))?;

    // Estimate saved cost: saved_tokens × (total_cost / total_tokens)
    let total_saved_cost = {
        let report = fetch_cost_report(&state, &project, days).await?;
        let total_tokens: i64 = report
            .iter()
            .map(|a| a.total_input_tokens + a.total_output_tokens)
            .sum();
        let total_cost: f64 = report.iter().map(|a| a.total_actual_cost).sum();
        if total_tokens > 0 {
            let avg_cost_per_token = total_cost / total_tokens as f64;
            rust_decimal::Decimal::from_f64_retain(
                avg_cost_per_token * resp.total_saved_tokens as f64,
            )
            .unwrap_or(rust_decimal::Decimal::ZERO)
        } else {
            rust_decimal::Decimal::ZERO
        }
    };

    Ok(token_fleet_switch_core::CompressionSavings {
        schema_saved_tokens: resp.schema_saved_tokens as u64,
        response_saved_tokens: resp.response_saved_tokens as u64,
        rtk_saved_tokens: resp.rtk_saved_tokens as u64,
        total_saved_tokens: resp.total_saved_tokens as u64,
        total_saved_cost,
    })
}

/// Returns individual cost records for a specific model in a project via Admin API.
#[tauri::command(rename_all = "camelCase")]
async fn get_model_cost_records(
    project: String,
    model: String,
    days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Vec<ModelCostRecord>, String> {
    let days = days.unwrap_or(30);
    let tz = local_tz_offset_minutes();
    let url = format!(
        "{}/admin/cost-records?project={project}&model_name={model}&days={days}&tz_offset={tz}&\
         limit=100",
        state.admin_base_url,
    );
    let records: Vec<AdminCostRecord> = state
        .http
        .get(&url)
        .header("x-admin-key", &state.admin_key)
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?
        .json()
        .await
        .map_err(|e| format!("JSON parse: {e}"))?;

    let filtered: Vec<ModelCostRecord> = records
        .into_iter()
        .map(|r| ModelCostRecord {
            id: r.id,
            channel_id: r.channel_id,
            project: r.project,
            user_id: r.user_id,
            agent_type: r.agent_type,
            upstream_channel: r.upstream_channel,
            input_tokens: r.input_tokens as u64,
            output_tokens: r.output_tokens as u64,
            before_tokens: r.before_tokens as u64,
            after_tokens: r.after_tokens as u64,
            cost: r.cost,
            schema_saved_tokens: r.schema_saved_tokens as u64,
            response_saved_tokens: r.response_saved_tokens as u64,
            rtk_saved_tokens: r.rtk_saved_tokens as u64,
            timestamp: r.timestamp,
        })
        .collect();
    Ok(filtered)
}

/// Returns a cost trend (hourly or daily) for a project via Admin API.
#[tauri::command]
async fn get_cost_trend(
    project: String,
    days: Option<u32>,
    group_by: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<TrendPoint>, String> {
    let days = days.unwrap_or(30);
    let gb = group_by.unwrap_or_else(|| "hourly".to_string());
    let tz = local_tz_offset_minutes();
    let url = if project.is_empty() {
        format!(
            "{}/admin/cost-records/trend?days={days}&group_by={gb}&tz_offset={tz}",
            state.admin_base_url,
        )
    } else {
        format!(
            "{}/admin/cost-records/trend?project={project}&days={days}&group_by={gb}&\
             tz_offset={tz}",
            state.admin_base_url,
        )
    };
    let aggregates: Vec<AdminCostAggregate> = state
        .http
        .get(&url)
        .header("x-admin-key", &state.admin_key)
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?
        .json()
        .await
        .map_err(|e| format!("JSON parse: {e}"))?;

    let trend: Vec<TrendPoint> = aggregates
        .into_iter()
        .map(|a| {
            let ts = a
                .group_key
                .split('|')
                .next_back()
                .and_then(|s| {
                    // Try hour format "2026-06-08T15" → "2026-06-08T15:00:00"
                    chrono::NaiveDateTime::parse_from_str(
                        &format!("{s}:00:00"),
                        "%Y-%m-%dT%H:%M:%S",
                    )
                    .ok()
                    // Try daily format "2026-06-09" → "2026-06-09T00:00:00"
                    .or_else(|| {
                        chrono::NaiveDateTime::parse_from_str(
                            &format!("{s}T00:00:00"),
                            "%Y-%m-%dT%H:%M:%S",
                        )
                        .ok()
                    })
                    // Try month format "2026-06" → "2026-06-01T00:00:00"
                    .or_else(|| {
                        chrono::NaiveDateTime::parse_from_str(
                            &format!("{s}-01T00:00:00"),
                            "%Y-%m-%dT%H:%M:%S",
                        )
                        .ok()
                    })
                })
                .map_or(Utc::now(), |dt| dt.and_utc());
            TrendPoint {
                ts,
                cost: rust_decimal::Decimal::from_f64_retain(a.total_actual_cost)
                    .unwrap_or(rust_decimal::Decimal::ZERO),
                tokens: (a.total_input_tokens + a.total_output_tokens) as u64,
            }
        })
        .collect();
    Ok(trend)
}

/// Lists distinct project paths that have cost records via Admin API.
#[tauri::command]
async fn list_projects(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let url = format!("{}/admin/projects", state.admin_base_url);
    state
        .http
        .get(&url)
        .header("x-admin-key", &state.admin_key)
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?
        .json::<Vec<String>>()
        .await
        .map_err(|e| format!("JSON parse: {e}"))
}

/// Prunes cost records older than N days via Admin API.
#[tauri::command]
async fn prune_cost_records(
    older_than_days: u32,
    state: State<'_, AppState>,
) -> Result<u64, String> {
    let url = format!("{}/admin/cost-records/prune", state.admin_base_url);
    let resp: serde_json::Value = state
        .http
        .post(&url)
        .header("x-admin-key", &state.admin_key)
        .json(&serde_json::json!({"olderThanDays": older_than_days}))
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?
        .json()
        .await
        .map_err(|e| format!("JSON parse: {e}"))?;
    Ok(resp["deleted"].as_u64().unwrap_or(0))
}

/// Returns the proxy auth token from local DB (saved by `apply_proxy_config`).
#[tauri::command]
async fn get_proxy_auth_token(state: State<'_, AppState>) -> Result<String, String> {
    let conn = state.db.get().map_err(|e| e.to_string())?;
    let token: String = conn
        .query_row(
            "SELECT value FROM settings WHERE key='proxy.auth_token'",
            [],
            |row| row.get(0),
        )
        .unwrap_or_default();
    if token.is_empty() {
        Ok("(not configured — apply proxy config first)".into())
    } else if token.len() > 8 {
        Ok(format!("{}***", &token[..8]))
    } else {
        Ok(token)
    }
}

/// Returns DB info for Settings About section.
#[tauri::command]
async fn get_db_info(_state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let home = std::env::var("HOME").unwrap_or_default();
    Ok(serde_json::json!({
        "dbPath": format!("{home}/Library/Application Support/com.tokenfleet.switch/token-fleet-switch.db"),
        "proxyDbPath": format!("{home}/.tokenfleet-ai/token-fleet-switch/agent-proxy.db"),
    }))
}

/// Tests the AI connection with a minimal request.
#[tauri::command(rename_all = "camelCase")]
async fn test_ai_connection(
    base_url: String,
    api_key: String,
    model: String,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let client = &state.http;
    let url = format!("{}/v1/messages", base_url.trim_end_matches('/'));
    let resp = client
        .post(&url)
        .header("x-api-key", &api_key)
        .header("anthropic-version", "2023-06-01")
        .json(&serde_json::json!({
            "model": model,
            "max_tokens": 1,
            "messages": [{"role": "user", "content": "hi"}]
        }))
        .send()
        .await
        .map_err(|e| format!("Connection failed: {e}"))?;
    let status = resp.status().as_u16();
    Ok(serde_json::json!({
        "success": status == 200,
        "status": status,
    }))
}

// ── Agent Commands ───────────────────────────────────────────────────────────

/// Lists all agent configurations. Falls back to scanning local config files
/// when the database has no records yet (first launch).
#[tauri::command]
async fn list_agent_configs(state: State<'_, AppState>) -> Result<Vec<AgentConfigSummary>, String> {
    let repo = SqliteAgentConfigRepo::new(state.db.clone());
    let configs = repo.list_all().await.map_err(|e| e.to_string())?;

    // Group DB records by agent type
    let mut type_counts: HashMap<AgentType, u32> = HashMap::new();
    let mut type_hooks: HashMap<AgentType, bool> = HashMap::new();
    for cfg in &configs {
        *type_counts.entry(cfg.agent_type).or_default() += 1;
        type_hooks
            .entry(cfg.agent_type)
            .and_modify(|v| *v = *v || cfg.hooks_installed)
            .or_insert(cfg.hooks_installed);
    }

    // If DB is empty, scan local config files to discover existing agents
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
            // Agent is "discovered" if at least one config file exists on disk
            let discovered = paths.iter().any(|p| p.exists());
            // Check if hooks are installed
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
async fn get_installed_agents(state: State<'_, AppState>) -> Result<Vec<AgentStatus>, String> {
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
    let result = tokio::task::spawn_blocking(move || scanner.scan(&agents))
        .await
        .map_err(|e| format!("scan task panicked: {e}"))?
        .map_err(|e| e.to_string())?;

    // Phase 1: Quick insert all sessions (no summary generation)
    let repo = SqliteSessionMetaRepo::new(state.db.clone());
    for s in &result {
        let meta = SessionMeta {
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

        // Upsert
        if repo.find_by_id(meta.id).await.ok().flatten().is_none() {
            let _ = repo.create(meta).await;
        }
    }
    tracing::info!("Scanned {} sessions, persisted to DB", result.len());

    // Phase 2: Background async summary generation
    let db_for_summary = state.db.clone();
    tokio::spawn(async move {
        generate_summaries_in_background(db_for_summary).await;
    });

    Ok(result)
}

/// Background task: generate summaries for sessions that don't have one yet.
async fn generate_summaries_in_background(db: Arc<r2d2::Pool<SqliteConnectionManager>>) {
    let repo = SqliteSessionMetaRepo::new(db.clone());
    let Ok(sessions) = repo.list_all().await else {
        return;
    };

    // Check if auto_summary is enabled
    let auto_enabled = db
        .get()
        .ok()
        .and_then(|c| {
            c.query_row(
                "SELECT value FROM settings WHERE key='ai.auto_summary'",
                [],
                |r| r.get::<_, String>(0),
            )
            .ok()
        })
        .unwrap_or_default()
        == "true";

    if !auto_enabled {
        return;
    }

    let proxy_token: String = db
        .get()
        .ok()
        .and_then(|c| {
            c.query_row(
                "SELECT value FROM settings WHERE key='proxy.auth_token'",
                [],
                |r| r.get(0),
            )
            .ok()
        })
        .unwrap_or_default();

    let summary_model: String = db
        .get()
        .ok()
        .and_then(|c| {
            c.query_row(
                "SELECT value FROM settings WHERE key='ai.summary_model'",
                [],
                |r| r.get(0),
            )
            .ok()
        })
        .unwrap_or_else(|| "deepseek-v4-flash".to_string());

    let summary_lang: String = db
        .get()
        .ok()
        .and_then(|c| {
            c.query_row(
                "SELECT value FROM settings WHERE key='ai.summary_lang'",
                [],
                |r| r.get(0),
            )
            .ok()
        })
        .unwrap_or_else(|| "zh".to_string());

    let base_url = "http://127.0.0.1:11837".to_string();

    for s in sessions {
        if s.summary.is_empty() && s.message_count > 1 {
            // Read file to build prompt
            if let Ok(content) = std::fs::read_to_string(&s.file_path) {
                let lines: Vec<&str> = content.lines().collect();
                let msg_sample: Vec<String> = lines
                    .iter()
                    .take(10)
                    .chain(lines.iter().rev().take(5))
                    .filter_map(|l| {
                        serde_json::from_str::<serde_json::Value>(l)
                            .ok()
                            .and_then(|v| {
                                v.get("message")
                                    .and_then(|m| m.get("content"))
                                    .and_then(|c| {
                                        c.as_str().or_else(|| {
                                            c.get(0).and_then(|b| {
                                                b.get("text").and_then(|t| t.as_str())
                                            })
                                        })
                                    })
                                    .map(String::from)
                            })
                    })
                    .filter(|s| !s.is_empty())
                    .take(5)
                    .collect();
                if !msg_sample.is_empty() {
                    let lang_hint = if summary_lang == "en" {
                        "(in English)"
                    } else {
                        "(用中文)"
                    };
                    let prompt = format!(
                        "Summarize this session in ONE short sentence {lang_hint}. State what was \
                         done, not the topic:\n{}",
                        msg_sample.join("\n")
                    );

                    if !proxy_token.is_empty() {
                        let ai = AiClient::new();
                        if let Ok(summary_text) = ai
                            .chat(&base_url, &proxy_token, &summary_model, &prompt)
                            .await
                            && !summary_text.is_empty()
                        {
                            // Save summary
                            let db_clone = db.clone();
                            let sid = s.id;
                            let summary = summary_text.clone();
                            let _ = db_clone.get().ok().and_then(|c| {
                                c.execute(
                                    "UPDATE sessions SET summary=?1 WHERE id=?2",
                                    r2d2_sqlite::rusqlite::params![summary, sid.to_string()],
                                )
                                .ok()
                            });

                            // Auto-tag
                            if let Ok(tag) = ai
                                .classify(&base_url, &proxy_token, &summary_model, &summary_text)
                                .await
                            {
                                if !tag.is_empty() {
                                    let tags_json =
                                        serde_json::to_string(&[&tag]).unwrap_or_default();
                                    let _ = db_clone.get().ok().and_then(|c| {
                                        c.execute(
                                            "UPDATE sessions SET tags=?1 WHERE id=?2",
                                            r2d2_sqlite::rusqlite::params![
                                                tags_json,
                                                sid.to_string()
                                            ],
                                        )
                                        .ok()
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    tracing::info!("Background summary generation completed");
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
        // Try Anthropic format: iterate content blocks extracting text
        if let Some(arr) = json["content"].as_array() {
            let texts: Vec<&str> = arr
                .iter()
                .filter_map(|b| b.get("text").and_then(|t| t.as_str()))
                .collect();
            if !texts.is_empty() {
                return Ok(texts.join(""));
            }
        }
        // Try simple content field (non-streaming fallback)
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
        let prompt = format!(
            "Classify this coding session into ONE category. Reply with exactly ONE word: \
             bug-fix, feature, refactor, discussion, or debug.\n\nSession: {summary}\n\nCategory:"
        );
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
    let meta = repo
        .find_by_id(sid)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "session not found".to_string())?;

    // Lazy summary: if empty and auto_summary is on, generate in background
    if meta.summary.is_empty() && meta.message_count > 1 {
        let auto: String = state
            .db
            .get()
            .ok()
            .and_then(|c| {
                c.query_row(
                    "SELECT value FROM settings WHERE key='ai.auto_summary'",
                    [],
                    |r| r.get(0),
                )
                .ok()
            })
            .unwrap_or_default();
        if auto == "true" {
            let file_path = meta.file_path.clone();
            let sid2 = meta.id;
            let db2 = state.db.clone();
            tokio::spawn(async move {
                if let Ok(content) = std::fs::read_to_string(&file_path) {
                    let sample: String = content
                        .lines()
                        .take(10)
                        .filter_map(|l| {
                            serde_json::from_str::<serde_json::Value>(l)
                                .ok()
                                .and_then(|v| {
                                    let m = v.get("message")?;
                                    let c = m.get("content")?;
                                    c.as_str().map(String::from).or_else(|| {
                                        c.get(0)?.get("text")?.as_str().map(String::from)
                                    })
                                })
                        })
                        .take(5)
                        .collect::<Vec<_>>()
                        .join("\n");
                    if !sample.is_empty() {
                        if let Ok(conn) = db2.get() {
                            let lang: String = conn
                                .query_row(
                                    "SELECT value FROM settings WHERE key='ai.summary_lang'",
                                    [],
                                    |r| r.get(0),
                                )
                                .unwrap_or_else(|_| "zh".into());
                            let lang_hint = if lang == "en" {
                                "(in English)"
                            } else {
                                "(用中文)"
                            };
                            let prompt = format!(
                                "Summarize this session in ONE short sentence {lang_hint}. State \
                                 what was done, not the topic:\n{sample}"
                            );
                            let base_url: String = conn
                                .query_row(
                                    "SELECT value FROM settings WHERE key='ai.base_url'",
                                    [],
                                    |r| r.get(0),
                                )
                                .unwrap_or_else(|_| "https://api.deepseek.com/anthropic".into());
                            let api_key: String = conn
                                .query_row(
                                    "SELECT value FROM settings WHERE key='ai.api_key'",
                                    [],
                                    |r| r.get(0),
                                )
                                .unwrap_or_default();
                            let model: String = conn
                                .query_row(
                                    "SELECT value FROM settings WHERE key='ai.default_model'",
                                    [],
                                    |r| r.get(0),
                                )
                                .unwrap_or_else(|_| "deepseek-chat".into());
                            if !api_key.is_empty() {
                                let ai = AiClient::new();
                                if let Ok(s) = ai.chat(&base_url, &api_key, &model, &prompt).await {
                                    let _ = conn.execute(
                                        "UPDATE sessions SET summary=?1 WHERE id=?2",
                                        r2d2_sqlite::rusqlite::params![s, sid2.to_string()],
                                    );
                                    tracing::info!("Lazy summary generated: {s}");

                                    // Also update tags
                                    if let Ok(tag) =
                                        ai.classify(&base_url, &api_key, &model, &s).await
                                    {
                                        let tags_json = serde_json::to_string(&[&tag])
                                            .unwrap_or_else(|_| "[]".to_string());
                                        let _ = conn.execute(
                                            "UPDATE sessions SET tags=?1 WHERE id=?2",
                                            r2d2_sqlite::rusqlite::params![
                                                tags_json,
                                                sid2.to_string()
                                            ],
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            });
        }
    }

    let _db = state.db.clone();
    tokio::task::spawn_blocking(move || {
        let content = std::fs::read_to_string(&meta.file_path)
            .map_err(|e| format!("failed to read session file {}: {e}", meta.file_path))?;
        let mut messages = Vec::new();
        for line in content.lines().take(500) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                let msg = v.get("message");
                let role = msg
                    .and_then(|m| m.get("role").and_then(|r| r.as_str()))
                    .unwrap_or("");
                if role.is_empty() {
                    continue;
                }
                let body = msg.and_then(|m| m.get("content"));
                let text = if let Some(s) = body.and_then(|c| c.as_str()) {
                    s.to_string()
                } else if let Some(arr) = body.and_then(|c| c.as_array()) {
                    let parts: Vec<String> = arr
                        .iter()
                        .filter_map(|b| {
                            // Text blocks
                            if let Some(t) = b.get("text").and_then(|t| t.as_str()) {
                                return Some(t.to_string());
                            }
                            // Tool use blocks
                            if b.get("type").and_then(|t| t.as_str()) == Some("tool_use") {
                                let name = b.get("name").and_then(|n| n.as_str()).unwrap_or("?");
                                return Some(format!("🔧 {name}"));
                            }
                            None
                        })
                        .collect();
                    parts.join("\n")
                } else {
                    String::new()
                };
                if text.is_empty() {
                    continue;
                }
                let ts = msg
                    .and_then(|m| m.get("timestamp").and_then(|t| t.as_str()))
                    .unwrap_or("");
                messages.push(SessionMessage {
                    role: role.to_string(),
                    content: text,
                    timestamp: ts.to_string(),
                });
            }
        }
        Ok(messages)
    })
    .await
    .map_err(|e| format!("task panicked: {e}"))?
}

/// Deletes session records by ID.
#[tauri::command]
async fn delete_sessions(ids: Vec<String>, state: State<'_, AppState>) -> Result<bool, String> {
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
async fn resume_session(session_id: String, state: State<'_, AppState>) -> Result<bool, String> {
    let uid = Uuid::parse_str(&session_id).map_err(|e| format!("invalid id: {e}"))?;
    let repo = SqliteSessionMetaRepo::new(state.db.clone());
    let meta = repo
        .find_by_id(uid)
        .await
        .map_err(|e| e.to_string())?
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
    let sidecar = &state.sidecar;

    // If permanently stopped, refuse to start
    if sidecar.is_stopped() {
        return Err("proxy has been permanently stopped due to repeated failures".to_string());
    }

    // If already running, return current status
    if sidecar.is_running().await {
        let port = sidecar.config.port;
        let pid = sidecar.current_pid().await;
        let uptime = sidecar.uptime_secs().await;
        return Ok(ProxyStatus {
            running: true,
            port: Some(port),
            pid,
            uptime_secs: uptime,
            healthy_channels: 0,
            total_channels: 0,
        });
    }

    // Spawn the sidecar process
    sidecar
        .spawn(&state.admin_key)
        .await
        .map_err(|e| format!("Failed to start proxy: {e}"))?;

    // Launch health monitoring loop
    let cancel_tx = sidecar.spawn_health_monitor(state.http.clone(), state.admin_key.clone());
    *state
        .health_monitor_cancel
        .lock()
        .map_err(|e| format!("mutex poisoned: {e}"))? = Some(cancel_tx);

    let port = sidecar.config.port;
    let pid = sidecar.current_pid().await;

    tracing::info!("proxy started on port {port}, pid={pid:?}");

    Ok(ProxyStatus {
        running: true,
        port: Some(port),
        pid,
        uptime_secs: Some(0),
        healthy_channels: 0,
        total_channels: 0,
    })
}

/// Stops the proxy sidecar process gracefully.
#[tauri::command]
async fn stop_proxy(state: State<'_, AppState>) -> Result<bool, String> {
    // Cancel health monitor
    if let Some(cancel_tx) = state
        .health_monitor_cancel
        .lock()
        .map_err(|e| format!("mutex poisoned: {e}"))?
        .take()
    {
        let _ = cancel_tx.send(());
    }

    state.sidecar.kill().await;
    tracing::info!("proxy stopped");
    Ok(true)
}

/// Returns the current proxy sidecar status.
#[tauri::command]
async fn get_proxy_status(state: State<'_, AppState>) -> Result<ProxyStatus, String> {
    let sidecar = &state.sidecar;

    if sidecar.is_stopped() {
        return Ok(ProxyStatus {
            running: false,
            port: None,
            pid: None,
            uptime_secs: None,
            healthy_channels: 0,
            total_channels: 0,
        });
    }

    let running = sidecar.is_running().await;
    let port = if running {
        Some(sidecar.config.port)
    } else {
        None
    };
    let pid = sidecar.current_pid().await;
    let uptime = sidecar.uptime_secs().await;

    // Query /admin/health for channel stats (best-effort)
    let (healthy, total) = if running {
        let health_result = state
            .http
            .get(&sidecar.health_url())
            .header("x-admin-key", &state.admin_key)
            .timeout(std::time::Duration::from_millis(2_000))
            .send()
            .await;
        match health_result {
            Ok(resp) => match resp.json::<serde_json::Value>().await {
                Ok(json) => {
                    let h = json["healthyChannels"].as_u64().unwrap_or(0) as u32;
                    let t = json["totalChannels"].as_u64().unwrap_or(0) as u32;
                    (h, t)
                }
                Err(_) => (0, 0),
            },
            Err(_) => (0, 0),
        }
    } else {
        (0, 0)
    };

    Ok(ProxyStatus {
        running,
        port,
        pid,
        uptime_secs: uptime,
        healthy_channels: healthy,
        total_channels: total,
    })
}

/// Returns the status of CLI dependencies (tokenless, rtk).
#[tauri::command]
async fn get_cli_deps_status(_state: State<'_, AppState>) -> Result<Vec<CliDependency>, String> {
    let deps = [("tokenless", true), ("rtk", true), ("node", false)];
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
async fn download_cli_deps(state: State<'_, AppState>) -> Result<String, String> {
    state
        .agent_manager
        .download_cli_deps()
        .await
        .map_err(|e| e.to_string())
}

/// Downloads the `agent-proxy-rust-server` sidecar binary from GitHub Releases.
///
/// Places it in `~/.tokenfleet-ai/bin/` so [`resolve_sidecar_binary`] can find it.
/// Returns the installed path on success.
#[tauri::command]
async fn download_sidecar_binary(state: State<'_, AppState>) -> Result<String, String> {
    state
        .agent_manager
        .download_sidecar()
        .await
        .map(|p| p.display().to_string())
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

    let port = state.sidecar.config.port;

    let auth_token = generate_auth_token();

    // Persist auth token to DB so Settings page can display it
    if let Ok(conn) = state.db.get() {
        let _ = conn.execute(
            "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, datetime('now')) ON \
             CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = datetime('now')",
            r2d2_sqlite::rusqlite::params!["proxy.auth_token", &auth_token],
        );
    }

    // Persist selections to DB before values are moved.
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

    // Get channel from Admin API
    let base = &state.admin_base_url;
    let key = &state.admin_key;
    let ch_url = format!("{base}/admin/channels/{channel_id}");
    let ch_resp = state
        .http
        .get(&ch_url)
        .header("x-admin-key", key)
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    let ch: serde_json::Value = ch_resp.json().await.map_err(|e| format!("JSON: {e}"))?;

    let enabled = ch["enabled"].as_bool().unwrap_or(true);
    if !enabled {
        return Err(format!(
            "channel '{}' is disabled",
            ch["name"].as_str().unwrap_or("unknown")
        ));
    }

    // Look up model mapping (binding) for this channel + model.
    let mp_url = format!("{base}/admin/model-mappings");
    let mp_resp = state
        .http
        .get(&mp_url)
        .header("x-admin-key", key)
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    let mappings: Vec<serde_json::Value> = mp_resp.json().await.unwrap_or_default();

    let binding = mappings.iter().find(|m| {
        m["channelId"].as_str() == Some(&channel_id)
            && (m["clientName"].as_str() == Some(&model)
                || m["upstreamName"].as_str() == Some(&model))
    });

    let model_name = binding
        .and_then(|m| m["upstreamName"].as_str())
        .unwrap_or(&model)
        .to_string();

    // Extract protocol name and path from the binding's protocols.
    // Binding protocols use PascalCase names (e.g. "AnthropicMessages").
    let binding_protocol = binding
        .and_then(|m| m["protocols"].as_str())
        .and_then(|p| serde_json::from_str::<serde_json::Value>(p).ok())
        .and_then(|v| v.as_array().cloned())
        .and_then(|arr| {
            arr.into_iter()
                .find(|v| v.get("protocol").and_then(|p| p.as_str()) == Some("AnthropicMessages"))
        });

    let path = binding_protocol
        .as_ref()
        .and_then(|v| v.get("path").and_then(|p| p.as_str().map(String::from)))
        .unwrap_or_default();

    let binding_proto_name = binding_protocol
        .as_ref()
        .and_then(|v| v.get("protocol").and_then(|p| p.as_str()))
        .unwrap_or("AnthropicMessages");

    // Map PascalCase → snake_case for matching against channel protocols
    // (agent-proxy-rust stores protocol names in snake_case).
    let proto_snake = protocol_pascal_to_snake(binding_proto_name);

    // Parse channel protocols (JSON array) once.
    let channel_protocols: Vec<serde_json::Value> = ch["protocols"]
        .as_str()
        .and_then(|p| serde_json::from_str::<serde_json::Value>(p).ok())
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();

    // Extract baseUrl: prefer exact protocol match, fall back to first
    // available entry with a non-empty baseUrl, then top-level legacy fields.
    let base_url = channel_protocols
        .iter()
        .find(|v| v.get("protocol").and_then(|p| p.as_str()) == Some(&proto_snake))
        .or_else(|| channel_protocols.first())
        .and_then(|v| v.get("baseUrl").and_then(|u| u.as_str()))
        .unwrap_or_default();

    let full_base_url = if base_url.is_empty() {
        // Legacy fallback: top-level baseUrl / url fields.
        let legacy = ch["baseUrl"]
            .as_str()
            .or_else(|| ch["url"].as_str())
            .unwrap_or("");
        format!("{legacy}{path}")
    } else {
        format!("{base_url}{path}")
    };

    // Extract API key directly from channel JSON (admin API returns it in apiKeyRef).
    let api_key = extract_channel_api_key(&ch)?;

    // Persist selections to DB before values are moved.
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

/// Returns the current Codex `~/.codex/config.toml` configuration.
///
/// Reads and parses the `model`, `base_url`, and `model_provider` fields.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct CodexCurrentConfig {
    /// Whether the config file exists.
    exists: bool,
    /// The `model` field from config.toml (top-level).
    model: Option<String>,
    /// The `model_provider` field (e.g. "custom").
    model_provider: Option<String>,
    /// The `base_url` from `[model_providers.custom]`.
    base_url: Option<String>,
    /// The `wire_api` value (e.g. "responses").
    wire_api: Option<String>,
    /// Whether `requires_openai_auth` is set to true.
    requires_openai_auth: bool,
    /// Raw TOML content for debugging.
    raw: String,
}

/// Reads the current Codex `~/.codex/config.toml` configuration.
#[tauri::command(rename_all = "camelCase")]
async fn get_codex_config() -> Result<CodexCurrentConfig, String> {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map_err(|_| "HOME not set".to_string())?;
    let config_path = std::path::PathBuf::from(home)
        .join(".codex")
        .join("config.toml");

    let raw = std::fs::read_to_string(&config_path).unwrap_or_default();
    if raw.is_empty() {
        return Ok(CodexCurrentConfig {
            exists: false,
            model: None,
            model_provider: None,
            base_url: None,
            wire_api: None,
            requires_openai_auth: false,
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

    Ok(CodexCurrentConfig {
        exists: true,
        model,
        model_provider,
        base_url,
        wire_api,
        requires_openai_auth,
        raw,
    })
}

/// Applies Codex configuration to `~/.codex/`.
///
/// Writes `auth.json`, `config.toml`, and syncs model aliases to Admin API.
#[tauri::command(rename_all = "camelCase")]
async fn apply_codex_config(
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

    // Sync model aliases to Admin API (replace-all strategy)
    if let Some(ref alias_list) = aliases {
        sync_model_aliases(&state, alias_list)
            .await
            .map_err(|e| format!("Failed to sync model aliases: {e}"))?;
    }

    match mode.as_str() {
        "proxy" => {
            let port = state.sidecar.config.port;
            let auth_token = generate_auth_token();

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

/// Sync model aliases to Admin API — replace-all: delete existing, create new.
async fn sync_model_aliases(state: &AppState, aliases: &[serde_json::Value]) -> Result<(), String> {
    let base = &state.admin_base_url;
    let key = &state.admin_key;

    // 1. Fetch existing aliases
    let existing: Vec<serde_json::Value> = state
        .http
        .get(format!("{base}/admin/model-aliases"))
        .header("x-admin-key", key)
        .send()
        .await
        .map_err(|e| format!("fetch aliases: {e}"))?
        .json()
        .await
        .unwrap_or_default();

    // 2. Delete all existing
    for a in &existing {
        if let Some(id) = a["id"].as_i64() {
            let _ = state
                .http
                .delete(format!("{base}/admin/model-aliases/{id}"))
                .header("x-admin-key", key)
                .send()
                .await;
        }
    }

    // 3. Create new aliases
    for a in aliases {
        let _ = state
            .http
            .post(format!("{base}/admin/model-aliases"))
            .header("x-admin-key", key)
            .header("Content-Type", "application/json")
            .json(a)
            .send()
            .await;
    }

    Ok(())
}

// ── Model Alias Commands ─────────────────────────────────────────────────

/// Fetch model aliases from the Admin API.
#[tauri::command]
async fn list_model_aliases(state: State<'_, AppState>) -> Result<Vec<serde_json::Value>, String> {
    let url = format!("{}/admin/model-aliases", state.admin_base_url);
    state
        .http
        .get(&url)
        .header("x-admin-key", &state.admin_key)
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?
        .json()
        .await
        .map_err(|e| format!("JSON parse: {e}"))
}

/// Create or update a model alias via the Admin API.
#[tauri::command(rename_all = "camelCase")]
async fn create_model_alias(
    request: serde_json::Value,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/model-aliases", state.admin_base_url);
    state
        .http
        .post(&url)
        .header("x-admin-key", &state.admin_key)
        .header("Content-Type", "application/json")
        .json(&request)
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?
        .json()
        .await
        .map_err(|e| format!("JSON parse: {e}"))
}

/// Delete a model alias by ID via the Admin API.
#[tauri::command]
async fn delete_model_alias(
    id: i64,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/model-aliases/{id}", state.admin_base_url);
    state
        .http
        .delete(&url)
        .header("x-admin-key", &state.admin_key)
        .send()
        .await
        .map_err(|e| format!("Admin API unreachable: {e}"))?
        .json()
        .await
        .map_err(|e| format!("JSON parse: {e}"))
}

// ── Settings Commands ─────────────────────────────────────────────────────

/// Gets a setting value by key.
#[tauri::command]
async fn get_setting(key: String, state: State<'_, AppState>) -> Result<Option<String>, String> {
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
fn persist_agent_config(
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

    // Save last_mode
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
/// Stores channel/model choices keyed by agent type + mode so they survive
/// app restarts and are independent per agent and per proxy/direct mode.
#[tauri::command(rename_all = "camelCase")]
async fn save_agent_config(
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

    // Always save mode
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
/// - DB hit  → returns stored selections (no file read).
/// - DB miss → reads the agent's local config file for `ClaudeCode` (e.g.
///   `~/.claude/settings.json`) and extracts the relevant env vars.
#[tauri::command(rename_all = "camelCase")]
async fn load_agent_config(
    agent_type: String,
    state: State<'_, AppState>,
) -> Result<AgentConfigState, String> {
    let conn = state.db.get().map_err(|e| e.to_string())?;

    // Check DB first — look for last_mode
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
        // DB miss — fall back to agent local config file
        return Ok(load_agent_config_from_local(&agent_type));
    };

    // DB hit — read all fields for this agent+mode
    let read_field = |field: &str| -> Result<Option<String>, String> {
        let key = agent_config_key(&agent_type, m, field);
        let mut s = conn
            .prepare("SELECT value FROM settings WHERE key = ?1")
            .map_err(|e| e.to_string())?;
        Ok(
            s.query_map(r2d2_sqlite::rusqlite::params![&key], |row| row.get(0))
                .map_err(|e| e.to_string())?
                .next()
                .transpose()
                .map_err(|e| e.to_string())?,
        )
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
///
/// For `ClaudeCode`, reads `~/.claude/settings.json` and returns the
/// `ANTHROPIC_MODEL`, `ANTHROPIC_BASE_URL`, etc. env vars as model hints.
/// The `channel_id` is NOT auto-matched here — the frontend can try to
/// match by base URL if needed.
fn load_agent_config_from_local(agent_type: &str) -> AgentConfigState {
    if agent_type != "ClaudeCode" {
        return AgentConfigState::default();
    }

    let cfg = read_claude_settings().unwrap_or_else(|_| {
        // If the file doesn't exist or is unreadable, return empty state.
        ClaudeConfigResponse {
            mode: "none".into(),
            env: BTreeMap::new(),
            proxy_port: None,
            raw_content: String::new(),
        }
    });

    if cfg.mode == "none" {
        return AgentConfigState {
            mode: Some("proxy".into()),
            ..Default::default()
        };
    }

    let mode = Some(cfg.mode);
    // Non-redacted values are not available here — env is already redacted.
    // The model names are still readable though.
    let model = cfg.env.get("ANTHROPIC_MODEL").cloned();
    let haiku_model = cfg.env.get("ANTHROPIC_DEFAULT_HAIKU_MODEL").cloned();
    let sonnet_model = cfg.env.get("ANTHROPIC_DEFAULT_SONNET_MODEL").cloned();
    let opus_model = cfg.env.get("ANTHROPIC_DEFAULT_OPUS_MODEL").cloned();

    AgentConfigState {
        mode,
        channel_id: None, // Cannot reliably match base URL back to channel
        model,
        haiku_model,
        sonnet_model,
        opus_model,
    }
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
    /// Upstream channel name (e.g. "`DeepSeek` Official").
    pub upstream_channel: String,
    /// Input tokens consumed (after compression).
    pub input_tokens: u64,
    /// Output tokens produced (after compression).
    pub output_tokens: u64,
    /// Tokens before any compression.
    pub before_tokens: u64,
    /// Tokens after compression (to upstream API).
    pub after_tokens: u64,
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

/// Resolves the `agent-proxy-rust-server` sidecar binary path.
///
/// Lookup order:
/// 1. `AGENT_PROXY_BINARY` env var (explicit override).
/// 2. `binaries/agent-proxy-rust-server-{target_triple}` under `CARGO_MANIFEST_DIR` (dev mode with
///    pre-built binary).
/// 3. Same directory as the current executable (production, where Tauri's `externalBin` places the
///    sidecar).
/// 4. Relative path from `CARGO_MANIFEST_DIR` to the `agent-proxy-rust` workspace sibling (dev
///    fallback).
pub(crate) fn resolve_sidecar_binary() -> std::path::PathBuf {
    let name = "agent-proxy-rust-server";
    let target_triple = target_triple();

    // 1. Explicit env override
    if let Ok(p) = std::env::var("AGENT_PROXY_BINARY") {
        let path = std::path::PathBuf::from(p);
        if path.exists() {
            return path;
        }
    }

    // 2. Dev: binaries/ directory (Tauri sidecar convention)
    let manifest_dir =
        std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let dev_binary = manifest_dir
        .join("binaries")
        .join(format!("{name}-{target_triple}"));
    if dev_binary.exists() {
        return dev_binary;
    }

    // 3. Production: next to the executable
    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        let prod_binary = exe_dir.join(format!("{name}-{target_triple}"));
        if prod_binary.exists() {
            return prod_binary;
        }
        // Also try without target triple suffix (Windows sometimes uses this)
        #[cfg(windows)]
        {
            let prod_binary = exe_dir.join(format!("{name}.exe"));
            if prod_binary.exists() {
                return prod_binary;
            }
        }
    }

    // 4. Dev fallback: workspace sibling
    let workspace_binary = manifest_dir
        .join("../../../../agent-proxy-rust/target/debug")
        .join(name);
    if workspace_binary.exists() {
        return workspace_binary;
    }
    // Also try release
    let workspace_release = manifest_dir
        .join("../../../../agent-proxy-rust/target/release")
        .join(name);
    if workspace_release.exists() {
        return workspace_release;
    }

    // 5. Downloaded: ~/.tokenfleet-ai/bin/ (same dir as tokenless/rtk)
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map(std::path::PathBuf::from)
        .unwrap_or_default();
    let downloaded = home.join(".tokenfleet-ai").join("bin").join(name);
    if downloaded.exists() {
        return downloaded;
    }

    // Give up and return the dev fallback so the error message is clear
    workspace_binary
}

/// Returns the Rust target triple for the current platform.
fn target_triple() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("macos", "x86_64") => "x86_64-apple-darwin",
        ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
        ("linux", "aarch64") => "aarch64-unknown-linux-gnu",
        ("windows", "x86_64") => "x86_64-pc-windows-msvc",
        ("windows", "aarch64") => "aarch64-pc-windows-msvc",
        _ => "unknown-target",
    }
}

/// Runs the Tauri 2 application.
///
/// Initializes the `SQLite` database, keychain, agent manager, channel health
/// state machine, session scanner, and system tray. Registers all Tauri
/// commands and starts the event loop.
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let db_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::path::PathBuf::from("."));
            std::fs::create_dir_all(&db_dir).ok();
            let pool = token_fleet_switch_storage::open_pool(db_dir.join("token-fleet-switch.db"))
                .unwrap_or_else(|_| token_fleet_switch_storage::open_pool(":memory:").unwrap());
            if let Err(e) = token_fleet_switch_storage::run_migrations(&pool) {
                eprintln!("[migrations] FAILED: {e}");
            }
            if let Err(e) = token_fleet_switch_storage::run_seed(&pool) {
                eprintln!("[seed] FAILED: {e}");
            }

            let sidecar_binary = resolve_sidecar_binary();

            let sidecar_config = SidecarConfig {
                port: 11837,
                // Sidecar uses its own database (schema differs from token-fleet-switch)
                db_path: db_dir.join("agent-proxy.db"),
                binary_path: sidecar_binary,
                ..SidecarConfig::default()
            };
            let admin_base_url = format!("http://127.0.0.1:{}", sidecar_config.port);
            let sidecar = Arc::new(SidecarManager::new(sidecar_config));

            let admin_key = std::env::var("AGENT_PROXY_ADMIN_KEY")
                .unwrap_or_else(|_| "token-fleet-switch-dev-key".into());

            let health_monitor_cancel: Arc<Mutex<Option<tokio::sync::oneshot::Sender<()>>>> =
                Arc::new(Mutex::new(None));
            let health_monitor_cancel_for_startup = health_monitor_cancel.clone();

            app.manage(AppState {
                db: Arc::new(pool),
                agent_manager: AgentManager::new(),
                scanner: {
                    let home = std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default());
                    SessionScanner::new().with_root(
                        AgentType::ClaudeCode,
                        AgentRoot::new(home.join(".claude/projects"), vec!["jsonl".to_string()]),
                    )
                },
                sidecar: sidecar.clone(),
                health_monitor_cancel,
                admin_base_url: admin_base_url.clone(),
                admin_key: admin_key.clone(),
                http: reqwest::Client::new(),
                data_cache: Arc::new(DataCache::default()),
            });

            // Auto-start sidecar in a dedicated thread (Tauri setup is sync, no tokio ctx)
            let sidecar_for_thread = sidecar.clone();
            let admin_key_for_thread = admin_key.clone();
            let admin_url_for_thread = admin_base_url.clone();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("tokio runtime for sidecar startup");
                rt.block_on(async {
                    eprintln!("[sidecar] auto-starting...");
                    if let Err(e) = sidecar_for_thread.spawn(&admin_key_for_thread).await {
                        eprintln!("[sidecar] auto-start failed: {e}");
                        return;
                    }
                    let http = reqwest::Client::new();
                    let health_url = format!("{admin_url_for_thread}/admin/health");
                    for i in 0..15 {
                        match http
                            .get(&health_url)
                            .header("x-admin-key", &admin_key_for_thread)
                            .timeout(std::time::Duration::from_millis(2000))
                            .send()
                            .await
                        {
                            Ok(r) if r.status().is_success() => {
                                eprintln!("[sidecar] healthy after {i}s");
                                let cancel_tx = sidecar_for_thread.spawn_health_monitor(
                                    http.clone(),
                                    admin_key_for_thread.clone(),
                                );
                                *health_monitor_cancel_for_startup.lock().unwrap() =
                                    Some(cancel_tx);
                                return;
                            }
                            _ => std::thread::sleep(std::time::Duration::from_secs(1)),
                        }
                    }
                    eprintln!("[sidecar] did not become healthy within 15s");
                });
            });

            // Auto-install missing CLI deps (tokenless, rtk) + sidecar on first launch.
            // The sidecar is only downloaded if none of the local paths resolve.
            let agent_mgr = token_fleet_switch_agent_config::AgentManager::new();
            let sidecar_found = resolve_sidecar_binary().exists();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("tokio runtime for auto-install");
                rt.block_on(async {
                    // CLI deps: always check + update if needed
                    match agent_mgr.download_cli_deps().await {
                        Ok(msg) => eprintln!("[auto-install] {msg}"),
                        Err(e) => eprintln!("[auto-install] cli-deps error: {e}"),
                    }
                    // Sidecar: only download from remote if not found locally
                    if sidecar_found {
                        eprintln!("[auto-install] sidecar already present, skipping download");
                    } else {
                        match agent_mgr.download_sidecar().await {
                            Ok(path) => {
                                eprintln!("[auto-install] sidecar downloaded to {}", path.display())
                            }
                            Err(e) => eprintln!("[auto-install] sidecar error: {e}"),
                        }
                    }
                });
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
            list_projects,
            prune_cost_records,
            get_db_info,
            test_ai_connection,
            get_proxy_auth_token,
            // Agent
            list_agent_configs,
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
            download_sidecar_binary,
            // Claude Config
            get_claude_current_settings,
            apply_proxy_config,
            apply_direct_config,
            // Codex Config
            get_codex_config,
            apply_codex_config,
            // Model Aliases
            list_model_aliases,
            create_model_alias,
            delete_model_alias,
            // Settings
            get_setting,
            set_setting,
            // Agent config persistence
            save_agent_config,
            load_agent_config,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start TokenFleet Switch");
}

// ── API Key Resolution (testable, no plaintext fallback) ──────────────

/// Resolves an API key from the platform keychain.
///
/// Unlike the previous inline logic, this function **never** falls back
/// to treating `api_key_ref` as the raw key value. If the keychain
/// lookup fails, the caller receives an error and must prompt the user
/// to re-enter the key.
///
/// Maps a `PascalCase` protocol name (used in binding protocols by the
/// desktop app) to the `snake_case` format used in channel protocols by
/// agent-proxy-rust.
fn protocol_pascal_to_snake(protocol: &str) -> String {
    match protocol {
        "AnthropicMessages" => "anthropic_messages".to_string(),
        "OpenaiChat" => "openai_chat".to_string(),
        "OpenaiResponses" => "openai_responses".to_string(),
        // Pass through unknown names — they might already be snake_case.
        other => other.to_string(),
    }
}

/// Persisted agent configuration state, keyed by agent type + mode.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct AgentConfigState {
    mode: Option<String>,
    channel_id: Option<String>,
    model: Option<String>,
    haiku_model: Option<String>,
    sonnet_model: Option<String>,
    opus_model: Option<String>,
}

/// Builds a settings-table key for agent config storage.
///
/// Format: `agent.{agent_type}.{mode}.{field}` or
/// `agent.{agent_type}.last_mode` when mode is empty.
fn agent_config_key(agent_type: &str, mode: &str, field: &str) -> String {
    if mode.is_empty() {
        format!("agent.{agent_type}.{field}")
    } else {
        format!("agent.{agent_type}.{mode}.{field}")
    }
}

/// Extracts a channel's API key directly from the admin API channel JSON.
///
/// The admin API returns the real API key in the `apiKeyRef` field
/// (agent-proxy-rust serializes `SecretString` as exposed text).
/// No keychain lookup is needed.
///
/// # Errors
///
/// Returns a user-facing error string if `apiKeyRef` is missing or empty.
fn extract_channel_api_key(
    channel_json: &serde_json::Value,
) -> std::result::Result<String, String> {
    let key = channel_json["apiKeyRef"].as_str().unwrap_or("").to_string();
    if key.is_empty() {
        return Err(
            "Channel has no API key configured. Please set an API key in Channel settings."
                .to_string(),
        );
    }
    Ok(key)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    // ── extract_channel_api_key tests ──────────────────────────────────

    #[test]
    fn test_extract_api_key_success() {
        let ch = serde_json::json!({"apiKeyRef": "sk-test-key-123"});
        let result = extract_channel_api_key(&ch);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "sk-test-key-123");
    }

    #[test]
    fn test_extract_api_key_empty() {
        let ch = serde_json::json!({"apiKeyRef": ""});
        let result = extract_channel_api_key(&ch);
        assert!(result.is_err());
    }

    #[test]
    fn test_extract_api_key_missing() {
        let ch = serde_json::json!({"name": "no-key"});
        let result = extract_channel_api_key(&ch);
        assert!(result.is_err());
    }

    #[test]
    fn test_extract_api_key_null() {
        let ch = serde_json::json!({"apiKeyRef": null});
        let result = extract_channel_api_key(&ch);
        assert!(result.is_err());
    }

    // ── Agent config persistence tests ─────────────────────────────────

    #[test]
    fn test_agent_config_key_format() {
        // Direct mode keys include channel_id
        assert_eq!(
            agent_config_key("ClaudeCode", "direct", "channel_id"),
            "agent.ClaudeCode.direct.channel_id"
        );
        assert_eq!(
            agent_config_key("ClaudeCode", "direct", "model"),
            "agent.ClaudeCode.direct.model"
        );
        // Proxy mode has no channel_id but still has models
        assert_eq!(
            agent_config_key("ClaudeCode", "proxy", "model"),
            "agent.ClaudeCode.proxy.model"
        );
        // Different agent
        assert_eq!(
            agent_config_key("Cursor", "direct", "channel_id"),
            "agent.Cursor.direct.channel_id"
        );
        // last_mode key
        assert_eq!(
            agent_config_key("Windsurf", "", "last_mode"),
            "agent.Windsurf.last_mode"
        );
    }

    #[test]
    fn test_agent_config_keys_independent_per_agent_and_mode() {
        let k1 = agent_config_key("ClaudeCode", "direct", "channel_id");
        let k2 = agent_config_key("ClaudeCode", "proxy", "model");
        let k3 = agent_config_key("Cursor", "direct", "channel_id");
        // All three keys must be different
        assert_ne!(k1, k2);
        assert_ne!(k1, k3);
        assert_ne!(k2, k3);
    }

    #[test]
    fn test_agent_config_state_serialization() {
        let state = AgentConfigState {
            mode: Some("direct".into()),
            channel_id: Some("deepseek".into()),
            model: Some("deepseek-v4-pro".into()),
            haiku_model: Some("claude-haiku-4-5".into()),
            sonnet_model: Some("deepseek-v4-pro".into()),
            opus_model: Some("deepseek-v4-pro".into()),
        };
        let json = serde_json::to_string(&state).unwrap();
        let parsed: AgentConfigState = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.mode.as_deref(), Some("direct"));
        assert_eq!(parsed.channel_id.as_deref(), Some("deepseek"));
        assert_eq!(parsed.model.as_deref(), Some("deepseek-v4-pro"));
    }

    #[test]
    fn test_agent_config_state_empty() {
        let state = AgentConfigState::default();
        assert!(state.mode.is_none());
        assert!(state.channel_id.is_none());
        assert!(state.model.is_none());
    }
}
