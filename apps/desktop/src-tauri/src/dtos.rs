//! DTO and response types for the Tauri backend.

use serde::{Deserialize, Serialize};
use token_fleet_switch_core::{BillingType, Channel, HealthStatus, Protocol, QuotaPolicy};

/// Proxy process status returned to frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyStatus {
    /// Whether the proxy is currently running.
    pub running: bool,
    /// The port the proxy is listening on.
    pub port: Option<u16>,
    /// The proxy process ID.
    pub pid: Option<u32>,
    /// Uptime in seconds.
    pub uptime_secs: Option<u64>,
    /// Number of healthy channels.
    pub healthy_channels: u32,
    /// Total number of configured channels.
    pub total_channels: u32,
    /// The proxy API key for `/v1/*` forwarding requests.
    pub proxy_key: Option<String>,
}

/// Channel DTO from Admin API GET /admin/channels.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminChannel {
    /// Channel ID.
    pub id: String,
    /// Channel name.
    pub name: String,
    /// Upstream API base URL.
    pub url: String,
    /// Protocol name.
    pub protocol: String,
    /// Whether the channel is enabled.
    pub enabled: bool,
    /// Health status string.
    pub health_status: Option<String>,
    /// Cooldown expiry timestamp.
    pub cooldown_until: Option<String>,
    /// Consecutive failure count.
    pub consecutive_failures: Option<u32>,
    /// Billing type string.
    pub billing_type: Option<String>,
    /// Monthly quota limit.
    pub monthly_quota: Option<u64>,
    /// JSON array of protocol configs from the proxy.
    pub protocols: Option<serde_json::Value>,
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
pub struct AdminHealth {
    /// Whether the proxy is healthy.
    pub healthy: bool,
}

/// Cost record DTO from Admin API GET /admin/cost-records.
/// Field names match agent-proxy-rust `CostRecord` JSON (`snake_case`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminCostRecord {
    /// Unique record identifier.
    pub id: String,
    /// Channel UUID.
    pub channel_id: String,
    /// Upstream channel name.
    #[serde(default)]
    pub upstream_channel: String,
    /// Upstream model name.
    #[serde(default)]
    pub upstream_model: String,
    /// Request time in milliseconds.
    #[serde(default)]
    pub request_time_ms: i64,
    /// Project path.
    pub project: String,
    /// User identifier.
    pub user_id: String,
    /// Agent type name.
    pub agent_type: String,
    /// Input tokens consumed.
    pub input_tokens: i64,
    /// Output tokens produced.
    pub output_tokens: i64,
    /// Cache write tokens.
    #[serde(default)]
    pub cache_write_tokens: i64,
    /// Cache read tokens.
    #[serde(default)]
    pub cache_read_tokens: i64,
    /// Thinking tokens.
    #[serde(default)]
    pub thinking_tokens: i64,
    /// Actual cost in USD.
    pub cost: f64,
    /// Tokens saved by schema compression.
    #[serde(default)]
    pub schema_saved_tokens: i64,
    /// Tokens saved by response compression.
    #[serde(default)]
    pub response_saved_tokens: i64,
    /// Tokens saved by rtk rewriting.
    #[serde(default)]
    pub rtk_saved_tokens: i64,
    /// Tokens before compression.
    #[serde(default)]
    pub pre_compress_tokens: i64,
    /// Tokens after compression.
    #[serde(default)]
    pub post_compress_tokens: i64,
    /// Compression tokens saved.
    #[serde(default)]
    pub compression_tokens_saved: i64,
    /// Unit string.
    #[serde(default)]
    pub unit: String,
    /// Pricing snapshot JSON.
    #[serde(default)]
    pub pricing_snapshot_json: String,
    /// Timestamp.
    pub timestamp: String,
    /// Session ID.
    #[serde(default)]
    pub session_id: Option<String>,
    /// Tokens before request.
    #[serde(default)]
    pub before_tokens: i64,
    /// Tokens after request.
    #[serde(default)]
    pub after_tokens: i64,
    /// Tokens saved.
    #[serde(default)]
    pub tokens_saved: i64,
    /// Compression breakdown JSON.
    #[serde(default)]
    pub compression_breakdown_json: String,
}

/// Cost aggregate DTO from Admin API GET /admin/cost-records/report.
/// Field names match agent-proxy-rust `CostAggregate` JSON (`snake_case`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminCostAggregate {
    /// Group key.
    pub group_key: String,
    /// Total input tokens.
    pub total_input_tokens: i64,
    /// Total output tokens.
    pub total_output_tokens: i64,
    /// Total actual cost.
    pub total_actual_cost: f64,
    /// Total compression tokens saved.
    pub total_compression_tokens_saved: i64,
    /// Request count.
    pub request_count: i64,
}

/// Compression savings DTO from Admin API GET /admin/cost-records/savings.
/// This endpoint returns camelCase (`CompressionSavingsReport` uses `rename_all`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_field_names,
    reason = "these DTO field names mirror the JSON schema from agent-proxy to ensure consistent \
              serialization"
)]
pub struct AdminCompressionSavings {
    /// Schema compression savings.
    pub schema_saved_tokens: i64,
    /// Response compression savings.
    pub response_saved_tokens: i64,
    /// RTK rewriting savings.
    pub rtk_saved_tokens: i64,
    /// Total savings.
    pub total_saved_tokens: i64,
}

/// Channel-model binding with pricing and protocols.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelModelBinding {
    /// Channel ID.
    pub channel_id: String,
    /// Model ID.
    pub model_id: String,
    /// Upstream model name.
    pub upstream_name: String,
    /// JSON array of protocol configs.
    pub protocols: String,
    /// Input price per token.
    pub price_input: f64,
    /// Output price per token.
    pub price_output: f64,
    /// Currency code.
    pub currency: String,
}

/// Health status response for the frontend dashboard.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthStatusResponse {
    /// Overall health label.
    pub overall: String,
    /// Total number of configured channels.
    pub channels_total: u32,
    /// Number of healthy channels.
    pub channels_healthy: u32,
    /// Whether the proxy is running.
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
    /// Whether hooks are installed.
    pub hooks_installed: bool,
    /// Number of projects configured.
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
    /// Whether the agent config is valid.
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
    /// The port the proxy is listening on.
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
    /// Whether this dependency is required.
    pub required: bool,
}

/// Individual cost record for a model detail view.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelCostRecord {
    /// Unique identifier.
    pub id: String,
    /// Channel UUID.
    pub channel_id: String,
    /// Project path.
    pub project: String,
    /// User identifier.
    pub user_id: String,
    /// Agent type name.
    pub agent_type: String,
    /// Upstream channel name.
    pub upstream_channel: String,
    /// Input tokens consumed.
    pub input_tokens: u64,
    /// Output tokens produced.
    pub output_tokens: u64,
    /// Tokens before compression.
    pub before_tokens: u64,
    /// Tokens after compression.
    pub after_tokens: u64,
    /// Actual cost in USD.
    pub cost: f64,
    /// Tokens saved by schema compression.
    pub schema_saved_tokens: u64,
    /// Tokens saved by response compression.
    pub response_saved_tokens: u64,
    /// Tokens saved by rtk rewriting.
    pub rtk_saved_tokens: u64,
    /// Timestamp.
    pub timestamp: String,
}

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
    /// JSON array of protocol configs.
    pub protocols: String,
}

/// Status of the auth key synchronization between Codex and the proxy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthKeyStatus {
    /// No auth.json exists or no key configured.
    NotConfigured,
    /// Auth key matches the proxy's current key.
    InSync,
    /// Auth key exists but doesn't match the proxy's current key.
    OutOfSync,
    /// Proxy is not running or key is unavailable.
    ProxyUnavailable,
}

/// Current Codex configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexCurrentConfig {
    /// Whether the config file exists.
    pub exists: bool,
    /// The `model` field from config.toml.
    pub model: Option<String>,
    /// The `model_provider` field.
    pub model_provider: Option<String>,
    /// The `base_url` from `[model_providers.custom]`.
    pub base_url: Option<String>,
    /// The `wire_api` value.
    pub wire_api: Option<String>,
    /// Whether `requires_openai_auth` is set.
    pub requires_openai_auth: bool,
    /// Status of the auth key synchronization with the proxy.
    pub auth_key_status: AuthKeyStatus,
    /// Raw TOML content for debugging.
    pub raw: String,
}

/// Persisted agent configuration state, keyed by agent type + mode.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentConfigState {
    /// The mode (proxy/direct).
    pub mode: Option<String>,
    /// The channel ID.
    pub channel_id: Option<String>,
    /// The model name.
    pub model: Option<String>,
    /// Haiku model name.
    pub haiku_model: Option<String>,
    /// Sonnet model name.
    pub sonnet_model: Option<String>,
    /// Opus model name.
    pub opus_model: Option<String>,
}
