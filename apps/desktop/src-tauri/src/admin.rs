//! Admin API handlers for provider/model/channel management.
//!
//! These endpoints let token-fleet-switch manage configuration via HTTP
//! instead of direct `SQLite` access.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use agent_proxy_rust_model_router::{ChannelState, ResolvedChannel, reload_channels_from_storage};
use agent_proxy_rust_storage::{
    AvailableChannelInfo, Channel, CompressionSavingsReport, CostAggregate, CostFilter,
    CostGroupBy, CostRecord, Model, ModelMapping, ProtocolEntry, Provider, SeedManager, SeedStatus,
    Storage, StorageError, SwitchLog, TimeRange,
};
use arc_swap::ArcSwap;
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, post, put},
};
use dashmap::DashMap;
use r2d2_sqlite::rusqlite;
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use token_fleet_switch_core::Crud;
use tower_http::cors::{Any, CorsLayer};

/// Shared state for admin handlers.
#[derive(Clone)]
pub struct AdminState {
    /// Storage backend for all admin CRUD operations.
    pub storage: Arc<dyn Storage>,
    /// In-memory channel health map shared with the model router.
    pub health_map: Arc<DashMap<String, ChannelState>>,
    /// In-memory API key overrides shared with the model router.
    pub api_key_map: Arc<DashMap<String, secrecy::SecretString>>,
    /// Seed data manager for remote updates.
    pub seed: Arc<dyn SeedManager>,
    /// Shared toggle for `CompressMiddleware` on/off.
    pub compress_enabled: Arc<AtomicBool>,
    /// Channel list shared with the model router, atomically swapped on reload.
    pub channels_swap: Arc<ArcSwap<Vec<ResolvedChannel>>>,
    /// Local DB pool for provider/model CRUD (agent-proxy Storage doesn't support these).
    pub local_pool: Arc<r2d2::Pool<r2d2_sqlite::SqliteConnectionManager>>,
}

impl std::fmt::Debug for AdminState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminState")
            .field("storage", &"<dyn Storage>")
            .field("health_map", &self.health_map.len())
            .field("api_key_map", &self.api_key_map.len())
            .field("seed", &"<dyn SeedManager>")
            .field(
                "compress_enabled",
                &self.compress_enabled.load(Ordering::Relaxed),
            )
            .field("channels_swap", &"<ArcSwap<Vec<ResolvedChannel>>>")
            .field("local_pool", &"<Pool>")
            .finish()
    }
}

impl AdminState {
    /// Triggers a hot-reload of the channel list from storage so that
    /// priority, enabled, protocol, and mapping changes take effect
    /// immediately without requiring a proxy restart.
    async fn reload_channels(&self) {
        if let Err(e) =
            reload_channels_from_storage(self.storage.as_ref(), &self.channels_swap).await
        {
            tracing::error!(error = %e, "failed to reload channels after mutation");
        }
    }
}

/// Builds the admin API router with auth middleware.
///
/// If `admin_key` is `Some`, all `/admin/*` routes are protected by
/// the `x-admin-key` header check.
pub fn admin_routes(
    storage: Arc<dyn Storage>,
    seed: Arc<dyn SeedManager>,
    admin_key: Option<String>,
    health_map: Arc<DashMap<String, ChannelState>>,
    api_key_map: Arc<DashMap<String, secrecy::SecretString>>,
    compress_enabled: Arc<AtomicBool>,
    channels_swap: Arc<ArcSwap<Vec<ResolvedChannel>>>,
    local_pool: Arc<r2d2::Pool<r2d2_sqlite::SqliteConnectionManager>>,
) -> Router {
    use axum::middleware;

    use crate::admin_auth::{AdminAuthLayer, admin_auth_middleware};

    let state = AdminState {
        storage,
        health_map,
        api_key_map,
        seed,
        compress_enabled,
        channels_swap,
        local_pool,
    };
    let mut router = Router::new()
        // Providers
        .route("/admin/providers", get(list_providers))
        .route("/admin/providers", post(create_provider))
        .route("/admin/providers/{id}", get(get_provider))
        .route("/admin/providers/{id}", put(update_provider))
        .route("/admin/providers/{id}", delete(delete_provider))
        // Models
        .route("/admin/models", get(list_models))
        .route("/admin/models", post(create_model_handler))
        .route("/admin/models/{id}", get(get_model))
        .route("/admin/models/{id}", put(update_model_handler))
        .route("/admin/models/{id}", delete(delete_model_handler))
        // Channels
        .route("/admin/channels", get(list_channels))
        .route("/admin/channels", post(create_channel_handler))
        .route("/admin/channels/{id}", get(get_channel))
        .route("/admin/channels/{id}", put(update_channel))
        .route("/admin/channels/{id}", delete(delete_channel))
        .route("/admin/channels/{id}/healthy", post(mark_channel_healthy))
        .route("/admin/channels/{id}/failure", post(record_channel_failure))
        .route("/admin/channels/{id}/api-key", put(set_channel_api_key))
        .route("/admin/channels/{id}/protocols", get(get_channel_protocols))
        .route("/admin/channels/{id}/probe", post(probe_channel))
        // Cost
        .route("/admin/cost-records", get(query_cost_records))
        .route("/admin/cost-records/report", get(cost_report))
        .route("/admin/cost-records/savings", get(cost_savings))
        .route("/admin/cost-records/trend", get(cost_trend))
        .route(
            "/admin/cost-records/prune",
            post(prune_cost_records_handler),
        )
        // Model Mappings
        .route("/admin/model-mappings", get(list_model_mappings))
        .route("/admin/model-mappings", post(create_model_mapping))
        .route("/admin/model-mappings/{id}", put(update_model_mapping))
        .route("/admin/model-mappings/{id}", delete(delete_model_mapping))
        // Model aliases
        .route("/admin/model-aliases", get(list_model_aliases))
        .route("/admin/model-aliases", post(create_model_alias))
        .route(
            "/admin/model-aliases/{id}",
            delete(delete_model_alias_handler),
        )
        // Available Channels (for token-fleet-switch direct-connect mode)
        .route(
            "/admin/available-channels",
            get(list_available_channels_handler),
        )
        // Projects (cost data)
        .route("/admin/projects", get(list_projects_handler))
        // Switch Logs
        .route("/admin/switch-logs", get(query_switch_logs_handler))
        // Health
        .route("/admin/health", get(admin_health))
        // Seed Data
        .route("/admin/seed/status", get(seed_status_handler))
        .route("/admin/seed/refresh", post(seed_refresh_handler))
        // Compress toggle
        .route("/admin/compress/status", get(compress_status))
        .route("/admin/compress/toggle", post(compress_toggle))
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        )
        .with_state(state);

    if let Some(key) = admin_key {
        let auth_layer = AdminAuthLayer::new(key);
        router = router.layer(middleware::from_fn_with_state(
            auth_layer,
            admin_auth_middleware,
        ));
    }

    router
}

// ── Types ────────────────────────────────────────────────────────────────────

/// Query params for model listing.
#[derive(Debug, Deserialize)]
struct ModelsQuery {
    provider_id: Option<String>,
}

/// Query params for channel listing.
#[derive(Debug, Deserialize)]
struct ChannelsQuery {
    model_id: Option<String>,
}

/// Update channel request body.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateChannelBody {
    name: Option<String>,
    enabled: Option<bool>,
    priority: Option<u32>,
    monthly_quota: Option<u64>,
    quota_policy: Option<String>,
    protocols: Option<String>,
    force_protocol: Option<String>,
    /// Upstream base URL, persisted to the local `token-fleet-switch` store.
    base_url: Option<String>,
    /// Billing type (`"Metered"` or `"FlatFee"`), persisted to the local store.
    billing_type: Option<String>,
}

/// Request body for `POST /admin/channels`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateChannelBody {
    name: String,
    base_url: String,
    api_key: Option<String>,
    protocol: String,
    #[serde(default)]
    protocols: Option<String>,
    billing_type: String,
    priority: u32,
    monthly_quota: Option<u64>,
    #[serde(default = "default_quota_policy")]
    quota_policy: String,
}

/// Default quota policy for new channels: fall back to metered billing when
/// the monthly quota is exhausted.
fn default_quota_policy() -> String {
    "fallback".to_string()
}

/// Cost records query params.
#[derive(Debug, Deserialize)]
struct CostRecordsQuery {
    project: Option<String>,
    model_name: Option<String>,
    channel_name: Option<String>,
    days: Option<u32>,
    limit: Option<u32>,
    offset: Option<u32>,
    /// Local timezone offset in minutes east of UTC (e.g. `480` for UTC+8).
    #[serde(default)]
    tz_offset: Option<i32>,
}

/// Wire result type.
type ApiResult<T> = Result<Json<T>, AppError>;

/// Unified error response.
#[derive(Debug, Serialize)]
struct ErrorBody {
    error: String,
}

struct AppError {
    status: StatusCode,
    message: String,
}

impl IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        (
            self.status,
            Json(ErrorBody {
                error: self.message,
            }),
        )
            .into_response()
    }
}

impl From<StorageError> for AppError {
    fn from(e: StorageError) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: e.to_string(),
        }
    }
}

// ── Providers ────────────────────────────────────────────────────────────────

async fn list_providers(State(state): State<AdminState>) -> ApiResult<Vec<Provider>> {
    let providers = state.storage.list_providers().await?;
    Ok(Json(providers))
}

async fn get_provider(
    State(state): State<AdminState>,
    Path(id): Path<String>,
) -> ApiResult<Provider> {
    match state.storage.get_provider(&id).await? {
        Some(p) => Ok(Json(p)),
        None => Err(AppError {
            status: StatusCode::NOT_FOUND,
            message: format!("provider not found: {id}"),
        }),
    }
}

async fn create_provider(
    State(state): State<AdminState>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let Some(name) = body.get("name").and_then(serde_json::Value::as_str) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "name is required"})),
        )
            .into_response();
    };
    if name.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "name is required"})),
        )
            .into_response();
    }
    let repo = token_fleet_switch_storage::SqliteProviderRepo::new(state.local_pool.clone());
    let provider = match token_fleet_switch_core::Provider::new(name) {
        Ok(p) => p,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": e.to_string()})),
            )
                .into_response();
        }
    };
    match token_fleet_switch_core::Crud::create(&repo, provider).await {
        Ok(p) => (
            StatusCode::CREATED,
            Json(serde_json::to_value(&p).unwrap_or_default()),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e.to_string()})),
        )
            .into_response(),
    }
}

async fn update_provider(
    State(state): State<AdminState>,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let name = body
        .get("name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    if name.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "name is required"})),
        )
            .into_response();
    }
    let Ok(uuid) = uuid::Uuid::parse_str(&id) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": format!("invalid UUID: {id}")})),
        )
            .into_response();
    };
    let repo = token_fleet_switch_storage::SqliteProviderRepo::new(state.local_pool.clone());
    match repo.find_by_id(uuid).await {
        Ok(Some(mut p)) => {
            p.name = name.to_string();
            match token_fleet_switch_core::Crud::update(&repo, p).await {
                Ok(updated) => (
                    StatusCode::OK,
                    Json(serde_json::to_value(&updated).unwrap_or_default()),
                )
                    .into_response(),
                Err(e) => (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({"error": e.to_string()})),
                )
                    .into_response(),
            }
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "not found"})),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e.to_string()})),
        )
            .into_response(),
    }
}

async fn delete_provider(
    State(state): State<AdminState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let Ok(uuid) = uuid::Uuid::parse_str(&id) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": format!("invalid UUID: {id}")})),
        )
            .into_response();
    };
    let repo = token_fleet_switch_storage::SqliteProviderRepo::new(state.local_pool.clone());
    match token_fleet_switch_core::Crud::delete(&repo, uuid).await {
        Ok(()) => (StatusCode::OK, Json(serde_json::json!({"ok": true}))).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e.to_string()})),
        )
            .into_response(),
    }
}

// ── Models ───────────────────────────────────────────────────────────────────

async fn list_models(
    State(state): State<AdminState>,
    Query(query): Query<ModelsQuery>,
) -> ApiResult<Vec<Model>> {
    let models = state
        .storage
        .list_models(query.provider_id.as_deref())
        .await?;
    Ok(Json(models))
}

async fn get_model(State(state): State<AdminState>, Path(id): Path<String>) -> ApiResult<Model> {
    match state.storage.get_model(&id).await? {
        Some(m) => Ok(Json(m)),
        None => Err(AppError {
            status: StatusCode::NOT_FOUND,
            message: format!("model not found: {id}"),
        }),
    }
}

async fn create_model_handler(
    State(state): State<AdminState>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let client_name = body
        .get("clientName")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let provider_id = body
        .get("providerId")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    if client_name.trim().is_empty() || provider_id.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "clientName and providerId are required"})),
        )
            .into_response();
    }
    let Ok(pid) = uuid::Uuid::parse_str(provider_id) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": format!("invalid providerId UUID: {provider_id}")})),
        )
            .into_response();
    };
    let repo = token_fleet_switch_storage::SqliteModelRepo::new(state.local_pool.clone());
    let mut m = match token_fleet_switch_core::Model::new(client_name, pid) {
        Ok(m) => m,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": e.to_string()})),
            )
                .into_response();
        }
    };
    if let Some(v) = body.get("priceInput").and_then(serde_json::Value::as_f64) {
        m.price_input = rust_decimal::Decimal::from_f64_retain(v).unwrap_or_default();
    }
    if let Some(v) = body.get("priceOutput").and_then(serde_json::Value::as_f64) {
        m.price_output = rust_decimal::Decimal::from_f64_retain(v).unwrap_or_default();
    }
    if let Some(v) = body.get("currency").and_then(serde_json::Value::as_str) {
        m.currency = v.to_string();
    }
    if let Some(v) = body
        .get("contextWindow")
        .and_then(serde_json::Value::as_u64)
    {
        m.context_window = v;
    }
    match token_fleet_switch_core::Crud::create(&repo, m).await {
        Ok(created) => (
            StatusCode::CREATED,
            Json(serde_json::to_value(&created).unwrap_or_default()),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e.to_string()})),
        )
            .into_response(),
    }
}

async fn update_model_handler(
    State(state): State<AdminState>,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let repo = token_fleet_switch_storage::SqliteModelRepo::new(state.local_pool.clone());
    let Ok(uuid) = uuid::Uuid::parse_str(&id) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": format!("invalid UUID: {id}")})),
        )
            .into_response();
    };
    let existing = match repo.find_by_id(uuid).await {
        Ok(Some(m)) => m,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({"error": "not found"})),
            )
                .into_response();
        }
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": e.to_string()})),
            )
                .into_response();
        }
    };
    let mut updated = existing;
    if let Some(v) = body.get("clientName").and_then(serde_json::Value::as_str) {
        updated.client_name = v.to_string();
    }
    if let Some(v) = body.get("priceInput").and_then(serde_json::Value::as_f64) {
        updated.price_input = rust_decimal::Decimal::from_f64_retain(v).unwrap_or_default();
    }
    if let Some(v) = body.get("priceOutput").and_then(serde_json::Value::as_f64) {
        updated.price_output = rust_decimal::Decimal::from_f64_retain(v).unwrap_or_default();
    }
    if let Some(v) = body.get("currency").and_then(serde_json::Value::as_str) {
        updated.currency = v.to_string();
    }
    if let Some(v) = body
        .get("contextWindow")
        .and_then(serde_json::Value::as_u64)
    {
        updated.context_window = v;
    }
    match token_fleet_switch_core::Crud::update(&repo, updated).await {
        Ok(u) => (
            StatusCode::OK,
            Json(serde_json::to_value(&u).unwrap_or_default()),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e.to_string()})),
        )
            .into_response(),
    }
}

async fn delete_model_handler(
    State(state): State<AdminState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let repo = token_fleet_switch_storage::SqliteModelRepo::new(state.local_pool.clone());
    let Ok(uuid) = uuid::Uuid::parse_str(&id) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": format!("invalid UUID: {id}")})),
        )
            .into_response();
    };
    match token_fleet_switch_core::Crud::delete(&repo, uuid).await {
        Ok(()) => (StatusCode::OK, Json(serde_json::json!({"ok": true}))).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e.to_string()})),
        )
            .into_response(),
    }
}

// ── Channels ─────────────────────────────────────────────────────────────────

async fn list_channels(
    State(state): State<AdminState>,
    Query(query): Query<ChannelsQuery>,
) -> ApiResult<Vec<Channel>> {
    let channels = state
        .storage
        .list_channels(query.model_id.as_deref())
        .await?;
    Ok(Json(channels))
}

async fn get_channel(
    State(state): State<AdminState>,
    Path(id): Path<String>,
) -> ApiResult<Channel> {
    match state.storage.get_channel(&id).await? {
        Some(c) => Ok(Json(c)),
        None => Err(AppError {
            status: StatusCode::NOT_FOUND,
            message: format!("channel not found: {id}"),
        }),
    }
}

async fn update_channel(
    State(state): State<AdminState>,
    Path(id): Path<String>,
    Json(body): Json<UpdateChannelBody>,
) -> ApiResult<Channel> {
    // Validate force_protocol against channel's protocols
    if let Some(ref fp) = body.force_protocol {
        // Determine which protocols to validate against:
        // use the new protocols if also being updated, otherwise fetch current
        let protocols_json = if let Some(ref new_protocols) = body.protocols {
            new_protocols.clone()
        } else {
            let current = state
                .storage
                .get_channel(&id)
                .await
                .map_err(AppError::from)?
                .ok_or_else(|| AppError {
                    status: StatusCode::NOT_FOUND,
                    message: format!("channel not found: {id}"),
                })?;
            current.protocols
        };

        let entries: Vec<ProtocolEntry> =
            serde_json::from_str(&protocols_json).map_err(|e| AppError {
                status: StatusCode::BAD_REQUEST,
                message: format!("invalid protocols JSON: {e}"),
            })?;

        if !entries.iter().any(|e| e.protocol == *fp) {
            let supported: Vec<&str> = entries.iter().map(|e| e.protocol.as_str()).collect();
            return Err(AppError {
                status: StatusCode::BAD_REQUEST,
                message: format!(
                    "force_protocol '{fp}' not found in channel protocols. Supported: \
                     {supported:?}"
                ),
            });
        }
    }

    let mut updated = state
        .storage
        .update_channel(
            &id,
            body.name.as_deref(),
            body.enabled,
            body.priority,
            body.monthly_quota,
            body.quota_policy.as_deref(),
            body.protocols.as_deref(),
            body.force_protocol.as_deref(),
        )
        .await
        .map_err(|e| match &e {
            StorageError::NotFound(_) => AppError {
                status: StatusCode::NOT_FOUND,
                message: format!("channel not found: {id}"),
            },
            _ => AppError::from(e),
        })?;

    // `base_url` and `billing_type` live in the local `token-fleet-switch`
    // store, which the proxy `Storage` trait cannot update. Apply them directly
    // via `local_pool` and mirror the change onto the returned channel.
    if body.base_url.is_some() || body.billing_type.is_some() {
        if let Some(ref billing_type) = body.billing_type
            && !matches!(billing_type.as_str(), "Metered" | "FlatFee")
        {
            return Err(AppError {
                status: StatusCode::BAD_REQUEST,
                message: format!("invalid billingType: {billing_type}"),
            });
        }

        let conn = state.local_pool.get().map_err(|e| AppError {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: format!("db connection error: {e}"),
        })?;

        let mut sets: Vec<&str> = Vec::new();
        let mut params: Vec<Box<dyn rusqlite::types::ToSql>> = Vec::new();
        if let Some(ref base_url) = body.base_url {
            sets.push("base_url = ?");
            params.push(Box::new(base_url.trim().to_string()));
        }
        if let Some(ref billing_type) = body.billing_type {
            sets.push("billing_type = ?");
            params.push(Box::new(billing_type.clone()));
        }
        params.push(Box::new(id.clone()));

        let sql = format!("UPDATE channels SET {} WHERE id = ?", sets.join(", "));
        conn.execute(&sql, rusqlite::params_from_iter(params.iter()))
            .map_err(|e| AppError {
                status: StatusCode::INTERNAL_SERVER_ERROR,
                message: format!("db update error: {e}"),
            })?;

        if let Some(billing_type) = body.billing_type {
            updated.billing_type = billing_type;
        }
    }

    state.reload_channels().await;
    Ok(Json(updated))
}

async fn delete_channel(
    State(state): State<AdminState>,
    Path(id): Path<String>,
) -> ApiResult<serde_json::Value> {
    state
        .storage
        .delete_channel(&id)
        .await
        .map_err(|e| match &e {
            StorageError::NotFound(_) => AppError {
                status: StatusCode::NOT_FOUND,
                message: format!("channel not found: {id}"),
            },
            _ => AppError::from(e),
        })?;
    state.reload_channels().await;
    Ok(Json(serde_json::json!({"deleted": true})))
}

/// `POST /admin/channels`
///
/// Creates a new channel and returns it with status 201. If an API key is
/// provided, it is persisted via [`Storage::set_channel_api_key`] and the
/// channel health map is updated.
async fn create_channel_handler(
    State(state): State<AdminState>,
    Json(body): Json<CreateChannelBody>,
) -> impl IntoResponse {
    // Validate required fields
    if body.name.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "name is required"})),
        )
            .into_response();
    }
    if body.base_url.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "baseUrl is required"})),
        )
            .into_response();
    }

    // Normalise protocol name: the API accepts both PascalCase and
    // snake_case, but the database and router use snake_case.
    let (protocol_key, _default_path) = match body.protocol.as_str() {
        "AnthropicMessages" | "anthropic_messages" => ("anthropic_messages", "/v1/messages"),
        "OpenaiChat" | "openai_chat" => ("openai_chat", "/v1/chat/completions"),
        "OpenaiResponses" | "openai_responses" => ("openai_responses", "/v1/responses"),
        other => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": format!("invalid protocol: {other}")})),
            )
                .into_response();
        }
    };

    // Validate billing_type
    let billing_type = match body.billing_type.as_str() {
        "Metered" | "FlatFee" => body.billing_type.clone(),
        other => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": format!("invalid billingType: {other}")})),
            )
                .into_response();
        }
    };

    // Validate quota_policy (accept PascalCase or lowercase, normalize to lowercase)
    let quota_policy = match body.quota_policy.as_str().to_lowercase().as_str() {
        "fallback" | "fallbacktometered" | "block" => {
            // Normalize "FallbackToMetered" → "fallback"
            if body.quota_policy.as_str().to_lowercase() == "fallbacktometered" {
                "fallback".to_string()
            } else {
                body.quota_policy.to_lowercase()
            }
        }
        other => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": format!("invalid quotaPolicy: {other}")})),
            )
                .into_response();
        }
    };

    // Build protocols JSON if not explicitly provided.
    let protocols_json = body.protocols.unwrap_or_else(|| {
        serde_json::to_string(&[serde_json::json!({
            "protocol": protocol_key,
            "baseUrl": body.base_url.trim(),
        })])
        .unwrap_or_else(|_| "[]".to_string())
    });

    let id = uuid::Uuid::now_v7();
    let now_ts = chrono::Utc::now().timestamp();
    let health_status = "Healthy";

    let channel = Channel {
        id: id.to_string(),
        name: body.name.trim().to_string(),
        api_key: SecretString::new(String::new().into_boxed_str()),
        protocol: protocol_key.to_string(),
        protocols: protocols_json,
        is_builtin: false,
        enabled: true,
        created_at: now_ts,
        updated_at: now_ts,
        health_status: health_status.to_string(),
        cooldown_until: None,
        consecutive_failures: 0,
        billing_type,
        monthly_quota: body.monthly_quota,
        quota_policy,
        priority: body.priority,
        force_protocol: None,
    };

    // Upsert the channel into the agent-proxy storage.
    eprintln!(
        "[create_channel] upserting channel id={id} name={}",
        body.name.trim()
    );
    if let Err(e) = state.storage.upsert_channel(&channel).await {
        eprintln!("[create_channel] upsert FAILED for {id}: {e}");
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e.to_string()})),
        )
            .into_response();
    }

    // Persist API key if provided.
    if let Some(ref api_key) = body.api_key
        && !api_key.is_empty()
    {
        let secret = SecretString::new(api_key.clone().into_boxed_str());
        if let Err(e) = state
            .storage
            .set_channel_api_key(&id.to_string(), &secret)
            .await
        {
            tracing::warn!(error = %e, channel_id = %id, "failed to set API key for new channel");
        }
    }

    // Fetch the created channel so the response reflects persisted state.
    let created = match state.storage.get_channel(&id.to_string()).await {
        Ok(Some(c)) => c,
        Ok(None) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(
                    serde_json::json!({"error": format!("channel not found after creation: {id}")}),
                ),
            )
                .into_response();
        }
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": e.to_string()})),
            )
                .into_response();
        }
    };

    state.reload_channels().await;
    (StatusCode::CREATED, Json(created)).into_response()
}

/// Response for `GET /admin/channels/{id}/protocols`.
#[derive(Debug, Serialize)]
struct ChannelProtocolsResponse {
    channel_id: String,
    channel_name: String,
    /// The parsed list of protocol entries supported by this channel.
    protocols: Vec<ProtocolEntry>,
}

async fn get_channel_protocols(
    State(state): State<AdminState>,
    Path(id): Path<String>,
) -> ApiResult<ChannelProtocolsResponse> {
    let channel = state
        .storage
        .get_channel(&id)
        .await
        .map_err(AppError::from)?
        .ok_or_else(|| AppError {
            status: StatusCode::NOT_FOUND,
            message: format!("channel not found: {id}"),
        })?;

    let protocols: Vec<ProtocolEntry> =
        serde_json::from_str(&channel.protocols).map_err(|e| AppError {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: format!("failed to parse protocols JSON: {e}"),
        })?;

    Ok(Json(ChannelProtocolsResponse {
        channel_id: channel.id,
        channel_name: channel.name,
        protocols,
    }))
}

async fn mark_channel_healthy(
    State(state): State<AdminState>,
    Path(id): Path<String>,
) -> ApiResult<serde_json::Value> {
    state.storage.mark_channel_healthy(&id).await?;
    Ok(Json(serde_json::json!({"status": "ok"})))
}

async fn record_channel_failure(
    State(state): State<AdminState>,
    Path(id): Path<String>,
) -> ApiResult<serde_json::Value> {
    state.storage.record_channel_failure(&id).await?;
    Ok(Json(serde_json::json!({"status": "ok"})))
}

/// 健康探测 — 向渠道上游发送最小 API 请求以验证连通性和 API key。
async fn probe_channel(
    State(state): State<AdminState>,
    Path(id): Path<String>,
) -> ApiResult<serde_json::Value> {
    let channel = state
        .storage
        .get_channel(&id)
        .await
        .map_err(AppError::from)?
        .ok_or_else(|| AppError {
            status: StatusCode::NOT_FOUND,
            message: format!("channel {id}"),
        })?;

    // 解析协议
    let protocols: Vec<ProtocolEntry> =
        serde_json::from_str(&channel.protocols).unwrap_or_default();
    let Some(first) = protocols.first() else {
        return Ok(Json(serde_json::json!({
            "result": "no_protocols",
            "model": "",
            "latencyMs": 0,
            "httpStatus": 0,
        })));
    };

    // 查找最便宜的绑定模型
    let mappings = state.storage.list_mappings(&id).await.unwrap_or_default();
    let enabled: Vec<_> = mappings.iter().filter(|m| m.enabled).collect();
    if enabled.is_empty() {
        return Ok(Json(serde_json::json!({
            "result": "no_models",
            "model": "",
            "latencyMs": 0,
            "httpStatus": 0,
        })));
    }
    let all_models = state.storage.list_models(None).await.unwrap_or_default();
    let cheapest = enabled
        .iter()
        .filter_map(|mapping| {
            all_models
                .iter()
                .find(|m| m.client_name == mapping.client_name)
                .map(|model| {
                    (
                        model.price_input + model.price_output,
                        mapping.upstream_name.as_str(),
                    )
                })
        })
        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let Some((_cost, upstream_name)) = cheapest else {
        return Ok(Json(serde_json::json!({
            "result": "no_models",
            "model": "",
            "latencyMs": 0,
            "httpStatus": 0,
        })));
    };

    // 构建探测请求
    let base_url = first.base_url.trim_end_matches('/');
    let protocol_str = first.protocol.as_str();
    let (url, body) = match protocol_str {
        "openai_chat" => (
            format!("{base_url}/v1/chat/completions"),
            &serde_json::json!({"model": upstream_name, "max_tokens": 1, "messages": [{"role": "user", "content": "hi"}]}),
        ),
        "anthropic_messages" => (
            format!("{base_url}/v1/messages"),
            &serde_json::json!({"model": upstream_name, "max_tokens": 1, "messages": [{"role": "user", "content": "hi"}]}),
        ),
        "openai_responses" => (
            format!("{base_url}/v1/responses"),
            &serde_json::json!({"model": upstream_name, "input": "hi"}),
        ),
        _ => {
            return Ok(Json(serde_json::json!({
                "result": "unsupported_protocol",
                "model": upstream_name,
                "latencyMs": 0,
                "httpStatus": 0,
            })));
        }
    };

    // 发送探测请求
    let api_key = channel.api_key.expose_secret().to_string();
    let start = std::time::Instant::now();
    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(5))
        .read_timeout(std::time::Duration::from_secs(10))
        .http1_only()
        .build()
        .map_err(|e| AppError {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: format!("failed to build probe client: {e}"),
        })?;

    let mut req = client
        .post(&url)
        .header("Content-Type", "application/json")
        .body(body.to_string());

    if !api_key.is_empty() {
        if protocol_str == "anthropic_messages" {
            req = req
                .header("x-api-key", &api_key)
                .header("anthropic-version", "2023-06-01");
        } else {
            req = req.header("Authorization", format!("Bearer {api_key}"));
        }
    }

    let (result, http_status, latency_ms) = if let Ok(resp) = req.send().await {
        let status = resp.status().as_u16();
        let latency = start.elapsed().as_millis() as u64;
        let probe_result = match status {
            200..=299 => "healthy",
            401 | 403 => "invalid_key",
            429 => "rate_limited",
            _ => "unknown",
        };
        (probe_result, status, latency)
    } else {
        let latency = start.elapsed().as_millis() as u64;
        ("unreachable", 0u16, latency)
    };

    Ok(Json(serde_json::json!({
        "result": result,
        "model": upstream_name,
        "latencyMs": latency_ms,
        "httpStatus": http_status,
    })))
}

// ── Cost ─────────────────────────────────────────────────────────────────────

async fn query_cost_records(
    State(state): State<AdminState>,
    Query(query): Query<CostRecordsQuery>,
) -> ApiResult<Vec<CostRecord>> {
    let time_range = query.days.map(|days| {
        let now = chrono::Utc::now();
        compute_time_range(now, days, query.tz_offset, None)
    });
    let filter = CostFilter {
        project_path: query.project,
        model_name: query.model_name,
        channel_name: query.channel_name,
        time_range,
        limit: query.limit,
        offset: query.offset,
    };
    let records = state.storage.query_cost_records(filter).await?;
    Ok(Json(records))
}

async fn set_channel_api_key(
    State(state): State<AdminState>,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> ApiResult<serde_json::Value> {
    let key_str = body
        .get("apiKey")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let secret = secrecy::SecretString::new(key_str.to_string().into_boxed_str());

    // Persist to DB
    state.storage.set_channel_api_key(&id, &secret).await?;
    state.storage.mark_channel_healthy(&id).await?;

    // Update in-memory shared maps so the router picks up the new key
    // and health status without a restart.
    if key_str.is_empty() {
        state.api_key_map.remove(&id);
        // Mark unhealthy in memory: no key → can't authenticate
        state
            .health_map
            .entry(id.clone())
            .or_default()
            .mark_unhealthy();
    } else {
        state.api_key_map.insert(id.clone(), secret);
        // Mark healthy in memory: user just provided a valid key
        state.health_map.remove(&id);
    }

    Ok(Json(serde_json::json!({"status": "ok"})))
}

// ── Model Mappings ────────────────────────────────────────────────────────────

async fn list_model_mappings(
    State(state): State<AdminState>,
) -> ApiResult<Vec<agent_proxy_rust_storage::ModelMapping>> {
    let mappings = state.storage.list_all_mappings().await?;
    Ok(Json(mappings))
}

// ── Health ───────────────────────────────────────────────────────────────────

async fn admin_health(State(state): State<AdminState>) -> ApiResult<serde_json::Value> {
    let healthy = state.storage.health_check().await.unwrap_or(false);
    let channels = state.storage.list_channels(None).await.unwrap_or_default();
    let healthy_channels = u32::try_from(
        channels
            .iter()
            .filter(|c| c.enabled && c.health_status == "Healthy")
            .count(),
    )
    .unwrap_or(u32::MAX);
    let total_channels = u32::try_from(channels.len()).unwrap_or(u32::MAX);
    Ok(Json(serde_json::json!({
        "healthy": healthy,
        "healthyChannels": healthy_channels,
        "totalChannels": total_channels,
    })))
}

// ── Seed Data ────────────────────────────────────────────────────────────────

/// Query params for seed status.
#[derive(Debug, Deserialize)]
struct SeedStatusQuery {
    #[serde(default)]
    remote: bool,
}

/// `GET /admin/seed/status`
///
/// Returns local seed data status. Use `?remote=true` to also check the
/// remote manifest for updates (does not apply changes).
async fn seed_status_handler(
    State(state): State<AdminState>,
    Query(query): Query<SeedStatusQuery>,
) -> ApiResult<SeedStatus> {
    if query.remote {
        let status = state.seed.seed_check_remote(None).await?;
        Ok(Json(status))
    } else {
        let status = state.seed.seed_status().await?;
        Ok(Json(status))
    }
}

/// Request body for `POST /admin/seed/refresh`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeedRefreshBody {
    url: Option<String>,
}

/// Response for `POST /admin/seed/refresh`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SeedRefreshResponse {
    success: bool,
    previous_version: u32,
    new_version: u32,
    source: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    errors: Vec<String>,
}

/// `POST /admin/seed/refresh`
///
/// Triggers a remote seed data refresh. Optionally accepts `{"url":"..."}`
/// to override the remote URL.
async fn seed_refresh_handler(
    State(state): State<AdminState>,
    Json(body): Json<SeedRefreshBody>,
) -> ApiResult<SeedRefreshResponse> {
    let previous = state.seed.seed_status().await?;
    let previous_version = previous.local_version;

    let status = state.seed.seed_refresh(body.url.as_deref()).await?;

    let response = SeedRefreshResponse {
        success: status.last_error.is_none(),
        previous_version,
        new_version: status.local_version,
        source: status.source,
        errors: status.last_error.into_iter().collect(),
    };

    Ok(Json(response))
}

// ── Model Mappings CRUD ────────────────────────────────────────────────────

/// Create a new model mapping.
async fn create_model_mapping(
    State(state): State<AdminState>,
    Json(body): Json<ModelMapping>,
) -> ApiResult<ModelMapping> {
    state.storage.upsert_mapping(&body).await?;
    state.reload_channels().await;
    Ok(Json(body))
}

/// Update a model mapping.
async fn update_model_mapping(
    State(state): State<AdminState>,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> ApiResult<serde_json::Value> {
    // Fetch existing, update fields, upsert
    let mappings = state
        .storage
        .list_all_mappings()
        .await
        .map_err(AppError::from)?;
    let existing = mappings
        .iter()
        .find(|m| m.id == id)
        .ok_or_else(|| AppError {
            status: StatusCode::NOT_FOUND,
            message: format!("mapping not found: {id}"),
        })?;

    let mut updated = existing.clone();
    if let Some(v) = body.get("upstreamName").and_then(serde_json::Value::as_str) {
        updated.upstream_name = v.to_string();
    }
    if let Some(v) = body.get("clientName").and_then(serde_json::Value::as_str) {
        updated.client_name = v.to_string();
    }
    if let Some(v) = body.get("billing").and_then(serde_json::Value::as_str) {
        updated.billing = v.to_string();
    }
    if let Some(v) = body.get("pricingJson").and_then(serde_json::Value::as_str) {
        updated.pricing_json = v.to_string();
    }
    if let Some(v) = body.get("weight").and_then(serde_json::Value::as_u64) {
        updated.weight = u32::try_from(v).unwrap_or(0);
    }
    if let Some(v) = body.get("enabled").and_then(serde_json::Value::as_bool) {
        updated.enabled = v;
    }
    if let Some(v) = body.get("protocols").and_then(serde_json::Value::as_str) {
        updated.protocols = v.to_string();
    }

    state.storage.upsert_mapping(&updated).await?;
    state.reload_channels().await;
    Ok(Json(serde_json::json!({"status": "ok"})))
}

/// Delete a model mapping.
async fn delete_model_mapping(
    State(state): State<AdminState>,
    Path(id): Path<String>,
) -> ApiResult<serde_json::Value> {
    state
        .storage
        .delete_mapping(&id)
        .await
        .map_err(|e| match &e {
            StorageError::NotFound(_) => AppError {
                status: StatusCode::NOT_FOUND,
                message: format!("mapping not found: {id}"),
            },
            _ => AppError::from(e),
        })?;
    state.reload_channels().await;
    Ok(Json(serde_json::json!({"deleted": true})))
}

// ── Model Alias ────────────────────────────────────────────────────────────

async fn list_model_aliases(
    State(state): State<AdminState>,
) -> ApiResult<Vec<agent_proxy_rust_storage::ModelAlias>> {
    let aliases = state.storage.list_model_aliases().await?;
    Ok(Json(aliases))
}

async fn create_model_alias(
    State(state): State<AdminState>,
    Json(request): Json<agent_proxy_rust_storage::ModelAliasRequest>,
) -> ApiResult<agent_proxy_rust_storage::ModelAlias> {
    let alias = state.storage.upsert_model_alias(&request).await?;
    Ok(Json(alias))
}

async fn delete_model_alias_handler(
    State(state): State<AdminState>,
    Path(id): Path<i64>,
) -> ApiResult<serde_json::Value> {
    state
        .storage
        .delete_model_alias(id)
        .await
        .map_err(|e| match &e {
            StorageError::NotFound(_) => AppError {
                status: StatusCode::NOT_FOUND,
                message: format!("alias not found: {id}"),
            },
            _ => AppError::from(e),
        })?;
    Ok(Json(serde_json::json!({"deleted": true})))
}

// ── Available Channels ─────────────────────────────────────────────────────

/// Lists enabled channels with their bound models.
/// Used by token-fleet-switch for Claude direct-connect mode.
async fn list_available_channels_handler(
    State(state): State<AdminState>,
) -> ApiResult<Vec<AvailableChannelInfo>> {
    let channels = state.storage.list_available_channels().await?;
    Ok(Json(channels))
}

// ── Switch Logs ────────────────────────────────────────────────────────────

/// Query params for switch log listing.
#[derive(Debug, Deserialize)]
struct SwitchLogsQuery {
    limit: Option<u32>,
}

/// Queries recent channel switch logs.
async fn query_switch_logs_handler(
    State(state): State<AdminState>,
    Query(query): Query<SwitchLogsQuery>,
) -> ApiResult<Vec<SwitchLog>> {
    let logs = state.storage.query_switch_logs(query.limit).await?;
    Ok(Json(logs))
}

// ── Cost Aggregation ────────────────────────────────────────────────────────

/// Query params for cost aggregation endpoints.
#[derive(Debug, Deserialize)]
struct CostReportQuery {
    project: Option<String>,
    #[serde(default = "default_days")]
    days: u32,
    #[serde(default)]
    group_by: Option<String>,
    /// Local timezone offset in minutes east of UTC (e.g. `480` for UTC+8).
    /// When provided, `days` is interpreted as calendar days in that timezone
    /// instead of a rolling 24-hour window from UTC now.
    #[serde(default)]
    tz_offset: Option<i32>,
}

fn default_days() -> u32 {
    30
}

/// Computes a [`TimeRange`] for the given `days` count, optionally anchored to
/// calendar-day boundaries in the caller's local timezone.
///
/// When `tz_offset` is `Some(offset_minutes)`, `days = 1` means "today 00:00
/// local-time → now", `days = 2` means "yesterday 00:00 local-time → now",
/// etc.  When `None`, the range is a rolling `days × 24 h` window ending at
/// `now` (the previous behaviour, kept for backward compatibility).
fn compute_time_range(
    now: chrono::DateTime<chrono::Utc>,
    days: u32,
    tz_offset: Option<i32>,
    project: Option<String>,
) -> TimeRange {
    let end = now.timestamp();

    let start = match tz_offset {
        Some(offset_minutes) => {
            let clamped = offset_minutes.clamp(-720, 840); // ±12h + a bit
            // clamped*60 ∈ [-43200, 50400] ⊂ (-86400, 86400), so east_opt always returns Some.
            // Fall back to the input's own fixed offset (UTC, i.e. 0) if it ever didn't.
            let utc_fixed = chrono::Offset::fix(now.offset());
            let offset = chrono::FixedOffset::east_opt(clamped * 60).unwrap_or(utc_fixed);
            let local_now = now.with_timezone(&offset);
            // `NaiveTime::MIN` is midnight (00:00:00), which is always valid for any date.
            let local_today_start = local_now.date_naive().and_time(chrono::NaiveTime::MIN);
            let days_back = chrono::Duration::days(i64::from(days.saturating_sub(1)));
            let local_start = local_today_start - days_back;
            // `local_start` is a naive local-time datetime; convert to UTC by
            // subtracting the offset (local_minus_utc is in seconds).
            let utc_start =
                local_start - chrono::Duration::seconds(i64::from(offset.local_minus_utc()));
            utc_start.and_utc().timestamp()
        }
        None => now.timestamp() - i64::from(days) * 86_400,
    };

    TimeRange {
        start,
        end,
        project,
    }
}

/// Returns an aggregated project cost report.
async fn cost_report(
    State(state): State<AdminState>,
    Query(query): Query<CostReportQuery>,
) -> ApiResult<Vec<CostAggregate>> {
    let now = chrono::Utc::now();
    let range = compute_time_range(now, query.days, query.tz_offset, None);

    let group_by = if query.project.is_some() {
        CostGroupBy::ProjectModelMonth
    } else {
        CostGroupBy::Project
    };

    let mut results = state.storage.aggregate_costs(group_by, range).await?;

    // Filter by project if specified
    if let Some(ref project) = query.project {
        results.retain(|r| r.group_key.starts_with(project));
    }

    Ok(Json(results))
}

/// Returns compression savings for a project.
async fn cost_savings(
    State(state): State<AdminState>,
    Query(query): Query<CostReportQuery>,
) -> ApiResult<CompressionSavingsReport> {
    let now = chrono::Utc::now();
    let range = compute_time_range(now, query.days, query.tz_offset, query.project.clone());

    let filter = CostFilter {
        project_path: query.project,
        model_name: None,
        channel_name: None,
        time_range: Some(range),
        limit: None,
        offset: None,
    };

    let records = state.storage.query_cost_records(filter).await?;
    let report = CompressionSavingsReport {
        schema_saved_tokens: records.iter().map(|r| r.schema_saved_tokens).sum(),
        response_saved_tokens: records.iter().map(|r| r.response_saved_tokens).sum(),
        rtk_saved_tokens: records.iter().map(|r| r.rtk_saved_tokens).sum(),
        total_saved_tokens: records.iter().map(|r| r.tokens_saved).sum(),
    };

    Ok(Json(report))
}

/// Returns hourly cost trend (aggregated across all projects per hour).
async fn cost_trend(
    State(state): State<AdminState>,
    Query(query): Query<CostReportQuery>,
) -> ApiResult<Vec<CostAggregate>> {
    let now = chrono::Utc::now();
    let range = compute_time_range(now, query.days, query.tz_offset, query.project.clone());

    let group_by = match query.group_by.as_deref() {
        Some("daily") => CostGroupBy::Daily,
        _ => CostGroupBy::Hourly,
    };

    let mut results = state.storage.aggregate_costs(group_by, range).await?;
    results.sort_by(|a, b| a.group_key.cmp(&b.group_key));

    Ok(Json(results))
}

/// Request body for cost record pruning.
#[derive(Debug, Deserialize)]
struct PruneRequest {
    #[serde(default = "default_prune_days")]
    older_than_days: u32,
}

fn default_prune_days() -> u32 {
    90
}

async fn prune_cost_records_handler(
    State(state): State<AdminState>,
    Json(body): Json<PruneRequest>,
) -> ApiResult<serde_json::Value> {
    let deleted = state
        .storage
        .prune_cost_records(body.older_than_days)
        .await?;
    Ok(Json(serde_json::json!({"deleted": deleted})))
}

// ── Projects ──────────────────────────────────────────────────────────────────

/// Returns the list of distinct project paths that have cost records.
async fn list_projects_handler(State(state): State<AdminState>) -> ApiResult<Vec<String>> {
    let projects = state.storage.list_projects().await?;
    Ok(Json(projects))
}

// ── Compress Toggle ──────────────────────────────────────────────────────────

/// GET /admin/compress/status
async fn compress_status(State(state): State<AdminState>) -> ApiResult<serde_json::Value> {
    let enabled = state.compress_enabled.load(Ordering::Relaxed);
    Ok(Json(serde_json::json!({"enabled": enabled})))
}

/// POST /admin/compress/toggle
///
/// Body: `{"enabled": true}` or `{"enabled": false}`
async fn compress_toggle(
    State(state): State<AdminState>,
    Json(body): Json<serde_json::Value>,
) -> ApiResult<serde_json::Value> {
    if let Some(enabled) = body.get("enabled").and_then(serde_json::Value::as_bool) {
        state.compress_enabled.store(enabled, Ordering::Relaxed);
        Ok(Json(serde_json::json!({"enabled": enabled})))
    } else {
        Err(AppError {
            status: StatusCode::BAD_REQUEST,
            message: r#"missing required field: "enabled" (bool)"#.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        clippy::unwrap_used,
        reason = "test code uses expect/unwrap for assertions"
    )]
    use agent_proxy_rust_storage::SeedManager;
    use agent_proxy_rust_storage_sqlite::SqliteStorage;
    use axum::{
        body::Body,
        http::{Method, Request},
    };
    use serde_json::Value;
    use tempfile::TempDir;
    use tower::ServiceExt;

    use super::*;

    async fn test_app() -> Router {
        let storage = SqliteStorage::new_in_memory().unwrap();
        storage.migrate().await.unwrap();
        storage.seed_init().await.unwrap();
        let health = Arc::new(DashMap::new());
        let keys = Arc::new(DashMap::new());
        let seed: Arc<dyn SeedManager> = Arc::new(storage.clone());
        let dir = TempDir::new().unwrap();
        let local_pool =
            Arc::new(token_fleet_switch_storage::open_pool(dir.path().join("test.db")).unwrap());
        token_fleet_switch_storage::run_migrations(&local_pool).unwrap();
        // Use a known test key so auth passes
        admin_routes(
            Arc::new(storage),
            seed,
            Some("test-admin-key".into()),
            health,
            keys,
            Arc::new(AtomicBool::new(true)),
            Arc::new(ArcSwap::from_pointee(Vec::new())),
            local_pool,
        )
    }

    fn create_local_pool() -> (
        Arc<r2d2::Pool<r2d2_sqlite::SqliteConnectionManager>>,
        TempDir,
    ) {
        let dir = TempDir::new().unwrap();
        let pool =
            Arc::new(token_fleet_switch_storage::open_pool(dir.path().join("test.db")).unwrap());
        token_fleet_switch_storage::run_migrations(&pool).unwrap();
        (pool, dir)
    }

    fn make_authed_request(method: Method, uri: &str) -> Request<Body> {
        Request::builder()
            .method(method)
            .uri(uri)
            .header("x-admin-key", "test-admin-key")
            .body(Body::empty())
            .unwrap()
    }

    #[tokio::test]
    async fn test_unauthorized_without_admin_key() {
        let storage = SqliteStorage::new_in_memory().unwrap();
        storage.migrate().await.unwrap();
        let seed: Arc<dyn SeedManager> = Arc::new(storage.clone());
        let (local_pool, _dir) = create_local_pool();
        let app = admin_routes(
            Arc::new(storage),
            seed,
            Some("secret".into()),
            Arc::new(DashMap::new()),
            Arc::new(DashMap::new()),
            Arc::new(AtomicBool::new(true)),
            Arc::new(ArcSwap::from_pointee(Vec::new())),
            local_pool,
        );
        let resp = app
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/admin/providers")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn test_unauthorized_with_wrong_key() {
        let storage = SqliteStorage::new_in_memory().unwrap();
        storage.migrate().await.unwrap();
        let seed: Arc<dyn SeedManager> = Arc::new(storage.clone());
        let (local_pool, _dir) = create_local_pool();
        let app = admin_routes(
            Arc::new(storage),
            seed,
            Some("correct".into()),
            Arc::new(DashMap::new()),
            Arc::new(DashMap::new()),
            Arc::new(AtomicBool::new(true)),
            Arc::new(ArcSwap::from_pointee(Vec::new())),
            local_pool,
        );
        let resp = app
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/admin/providers")
                    .header("x-admin-key", "wrong-key")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn test_list_providers() {
        let app = test_app().await;
        let resp = app
            .oneshot(make_authed_request(Method::GET, "/admin/providers"))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let providers: Vec<Value> = serde_json::from_slice(&body).unwrap();
        assert_eq!(providers.len(), 10);
    }

    #[tokio::test]
    async fn test_list_channels() {
        let app = test_app().await;
        let resp = app
            .oneshot(make_authed_request(Method::GET, "/admin/channels"))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
            .await
            .unwrap();
        let channels: Vec<Value> = serde_json::from_slice(&body).unwrap();
        assert_eq!(channels.len(), 10);
    }

    #[tokio::test]
    async fn test_get_channel_not_found() {
        let app = test_app().await;
        let resp = app
            .oneshot(make_authed_request(
                Method::GET,
                "/admin/channels/nonexistent",
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn test_update_channel() {
        let app = test_app().await;
        let resp = app
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri("/admin/channels/deepseek")
                    .header("Content-Type", "application/json")
                    .header("x-admin-key", "test-admin-key")
                    .body(Body::from(
                        r#"{"name":"Updated","priority":99,"quotaPolicy":"Block"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_admin_health() {
        let app = test_app().await;
        let resp = app
            .oneshot(make_authed_request(Method::GET, "/admin/health"))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_list_projects_returns_array() {
        let app = test_app().await;
        let resp = app
            .oneshot(make_authed_request(Method::GET, "/admin/projects"))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let projects: Vec<String> = serde_json::from_slice(&body).unwrap();
        // After seed_init, there should be some projects (or empty array)
        // The key test: endpoint returns 200 and valid JSON array
        assert!(projects.is_empty() || !projects.is_empty()); // tautology: just verifying it's a valid array
    }

    // ── Provider / Model CRUD handler tests ────────────────────────────────

    /// Helper: send a POST request with a JSON body.
    fn make_json_request(method: Method, uri: &str, body: &serde_json::Value) -> Request<Body> {
        Request::builder()
            .method(method)
            .uri(uri)
            .header("Content-Type", "application/json")
            .header("x-admin-key", "test-admin-key")
            .body(Body::from(body.to_string()))
            .unwrap()
    }

    // ── Provider tests ─────────────────────────────────────────────────────

    #[tokio::test]
    async fn test_create_provider_returns_201() {
        let app = test_app().await;
        let resp = app
            .oneshot(make_json_request(
                Method::POST,
                "/admin/providers",
                &serde_json::json!({"name": "TestProvider"}),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::CREATED);
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let created: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(
            created.get("name").and_then(Value::as_str).unwrap(),
            "TestProvider"
        );
        assert!(
            !created
                .get("id")
                .and_then(Value::as_str)
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn test_create_provider_empty_name_returns_400() {
        let app = test_app().await;
        let resp = app
            .oneshot(make_json_request(
                Method::POST,
                "/admin/providers",
                &serde_json::json!({"name": ""}),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn test_create_provider_missing_name_returns_400() {
        let app = test_app().await;
        let resp = app
            .oneshot(make_json_request(
                Method::POST,
                "/admin/providers",
                &serde_json::json!({}),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn test_update_provider_returns_200() {
        let app = test_app().await;
        // Create a provider first
        let resp = app
            .clone()
            .oneshot(make_json_request(
                Method::POST,
                "/admin/providers",
                &serde_json::json!({"name": "ToUpdate"}),
            ))
            .await
            .unwrap();
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let created: Value = serde_json::from_slice(&body).unwrap();
        let id = created.get("id").and_then(Value::as_str).unwrap();

        // Update it
        let resp = app
            .oneshot(make_json_request(
                Method::PUT,
                &format!("/admin/providers/{id}"),
                &serde_json::json!({"name": "UpdatedName"}),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let updated: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(
            updated.get("name").and_then(Value::as_str).unwrap(),
            "UpdatedName"
        );
    }

    #[tokio::test]
    async fn test_update_provider_empty_name_returns_400() {
        let app = test_app().await;
        // Create a provider first
        let resp = app
            .clone()
            .oneshot(make_json_request(
                Method::POST,
                "/admin/providers",
                &serde_json::json!({"name": "ForEmptyTest"}),
            ))
            .await
            .unwrap();
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let created: Value = serde_json::from_slice(&body).unwrap();
        let id = created.get("id").and_then(Value::as_str).unwrap();

        // Try to update with empty name
        let resp = app
            .oneshot(make_json_request(
                Method::PUT,
                &format!("/admin/providers/{id}"),
                &serde_json::json!({"name": ""}),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn test_update_provider_invalid_uuid_returns_400() {
        let app = test_app().await;
        let resp = app
            .oneshot(make_json_request(
                Method::PUT,
                "/admin/providers/not-a-uuid",
                &serde_json::json!({"name": "ValidName"}),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn test_delete_provider_returns_200() {
        let app = test_app().await;
        // Create a provider first
        let resp = app
            .clone()
            .oneshot(make_json_request(
                Method::POST,
                "/admin/providers",
                &serde_json::json!({"name": "ToDelete"}),
            ))
            .await
            .unwrap();
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let created: Value = serde_json::from_slice(&body).unwrap();
        let id = created.get("id").and_then(Value::as_str).unwrap();

        // Delete it
        let resp = app
            .oneshot(make_authed_request(
                Method::DELETE,
                &format!("/admin/providers/{id}"),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_delete_provider_invalid_uuid_returns_400() {
        let app = test_app().await;
        let resp = app
            .oneshot(make_authed_request(
                Method::DELETE,
                "/admin/providers/not-a-uuid",
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }

    // ── Model tests ────────────────────────────────────────────────────────

    /// Helper: create a provider via the API and return its UUID string.
    async fn create_test_provider(app: &Router) -> String {
        let resp = app
            .clone()
            .oneshot(make_json_request(
                Method::POST,
                "/admin/providers",
                &serde_json::json!({"name": "ModelTestProvider"}),
            ))
            .await
            .unwrap();
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let created: Value = serde_json::from_slice(&body).unwrap();
        created
            .get("id")
            .and_then(Value::as_str)
            .unwrap()
            .to_string()
    }

    #[tokio::test]
    async fn test_create_model_returns_201() {
        let app = test_app().await;
        let provider_id = create_test_provider(&app).await;

        let resp = app
            .oneshot(make_json_request(
                Method::POST,
                "/admin/models",
                &serde_json::json!({
                    "clientName": "test-model",
                    "providerId": provider_id,
                }),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::CREATED);
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let created: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(
            created.get("clientName").and_then(Value::as_str).unwrap(),
            "test-model"
        );
        assert_eq!(
            created.get("providerId").and_then(Value::as_str).unwrap(),
            provider_id
        );
    }

    #[tokio::test]
    async fn test_create_model_invalid_provider_id_returns_400() {
        let app = test_app().await;
        let resp = app
            .oneshot(make_json_request(
                Method::POST,
                "/admin/models",
                &serde_json::json!({
                    "clientName": "test-model",
                    "providerId": "not-a-uuid",
                }),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn test_create_model_missing_fields_returns_400() {
        let app = test_app().await;
        let resp = app
            .oneshot(make_json_request(
                Method::POST,
                "/admin/models",
                &serde_json::json!({}),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn test_update_model_returns_200() {
        let app = test_app().await;
        let provider_id = create_test_provider(&app).await;

        // Create a model
        let resp = app
            .clone()
            .oneshot(make_json_request(
                Method::POST,
                "/admin/models",
                &serde_json::json!({
                    "clientName": "model-to-update",
                    "providerId": provider_id,
                }),
            ))
            .await
            .unwrap();
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let created: Value = serde_json::from_slice(&body).unwrap();
        let id = created.get("id").and_then(Value::as_str).unwrap();

        // Update it
        let resp = app
            .oneshot(make_json_request(
                Method::PUT,
                &format!("/admin/models/{id}"),
                &serde_json::json!({
                    "clientName": "updated-model-name",
                }),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let updated: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(
            updated.get("clientName").and_then(Value::as_str).unwrap(),
            "updated-model-name"
        );
    }

    #[tokio::test]
    async fn test_update_model_invalid_uuid_returns_400() {
        let app = test_app().await;
        let resp = app
            .oneshot(make_json_request(
                Method::PUT,
                "/admin/models/not-a-uuid",
                &serde_json::json!({"clientName": "test"}),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn test_delete_model_returns_200() {
        let app = test_app().await;
        let provider_id = create_test_provider(&app).await;

        // Create a model
        let resp = app
            .clone()
            .oneshot(make_json_request(
                Method::POST,
                "/admin/models",
                &serde_json::json!({
                    "clientName": "model-to-delete",
                    "providerId": provider_id,
                }),
            ))
            .await
            .unwrap();
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let created: Value = serde_json::from_slice(&body).unwrap();
        let id = created.get("id").and_then(Value::as_str).unwrap();

        // Delete it
        let resp = app
            .oneshot(make_authed_request(
                Method::DELETE,
                &format!("/admin/models/{id}"),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_delete_model_invalid_uuid_returns_400() {
        let app = test_app().await;
        let resp = app
            .oneshot(make_authed_request(
                Method::DELETE,
                "/admin/models/not-a-uuid",
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }

    // ── compute_time_range tests ─────────────────────────────────────────

    mod time_range {
        use chrono::{TimeZone, Utc};

        use super::super::compute_time_range;

        #[test]
        fn test_no_tz_offset_uses_rolling_window() {
            // 2026-06-10T12:30:00Z, days=1 → start = 2026-06-09T12:30:00Z
            let now = Utc.with_ymd_and_hms(2026, 6, 10, 12, 30, 0).unwrap();
            let range = compute_time_range(now, 1, None, None);
            let expected_start = Utc
                .with_ymd_and_hms(2026, 6, 9, 12, 30, 0)
                .unwrap()
                .timestamp();
            assert_eq!(range.start, expected_start);
            assert_eq!(range.end, now.timestamp());
            assert!(range.project.is_none());
        }

        #[test]
        fn test_tz_offset_beijing_today() {
            // now = 2026-06-10T02:00:00Z = 2026-06-10T10:00:00+08 (Beijing)
            // days=1 → start = 2026-06-10T00:00:00+08 = 2026-06-09T16:00:00Z
            let now = Utc.with_ymd_and_hms(2026, 6, 10, 2, 0, 0).unwrap();
            let range = compute_time_range(now, 1, Some(480), None);
            let expected_start = Utc
                .with_ymd_and_hms(2026, 6, 9, 16, 0, 0)
                .unwrap()
                .timestamp();
            assert_eq!(range.start, expected_start);
            assert_eq!(range.end, now.timestamp());
        }

        #[test]
        fn test_tz_offset_beijing_two_days() {
            // now = 2026-06-10T02:00:00Z = 2026-06-10T10:00:00+08
            // days=2 → start = 2026-06-09T00:00:00+08 = 2026-06-08T16:00:00Z
            let now = Utc.with_ymd_and_hms(2026, 6, 10, 2, 0, 0).unwrap();
            let range = compute_time_range(now, 2, Some(480), None);
            let expected_start = Utc
                .with_ymd_and_hms(2026, 6, 8, 16, 0, 0)
                .unwrap()
                .timestamp();
            assert_eq!(range.start, expected_start);
        }

        #[test]
        fn test_tz_offset_preserves_project_filter() {
            let now = Utc.with_ymd_and_hms(2026, 6, 10, 12, 0, 0).unwrap();
            let range = compute_time_range(now, 1, Some(480), Some("/my-project".into()));
            assert_eq!(range.project.as_deref(), Some("/my-project"));
        }

        #[test]
        fn test_tz_offset_negative_west_of_utc() {
            // now = 2026-06-10T03:00:00Z = 2026-06-09T22:00:00-05 (EST-ish)
            // days=1 → start = 2026-06-09T00:00:00-05 = 2026-06-09T05:00:00Z
            let now = Utc.with_ymd_and_hms(2026, 6, 10, 3, 0, 0).unwrap();
            let range = compute_time_range(now, 1, Some(-300), None);
            let expected_start = Utc
                .with_ymd_and_hms(2026, 6, 9, 5, 0, 0)
                .unwrap()
                .timestamp();
            assert_eq!(range.start, expected_start);
        }

        #[test]
        fn test_days_zero_means_only_current_day() {
            // now = 2026-06-10T10:00:00+08, days=0 → start = today 00:00+08
            // (days.saturating_sub(1) = 0, so no days_back)
            let now = Utc.with_ymd_and_hms(2026, 6, 10, 2, 0, 0).unwrap();
            let range = compute_time_range(now, 0, Some(480), None);
            let expected_start = Utc
                .with_ymd_and_hms(2026, 6, 9, 16, 0, 0)
                .unwrap()
                .timestamp();
            assert_eq!(range.start, expected_start);
        }
    }
}
