//! `TokenFleet` Switch core library.
//!
//! Provides domain types, error handling, and Repository traits.

#![forbid(unsafe_code)]
#![warn(missing_docs, missing_debug_implementations)]

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use secrecy::SecretString;
use std::path::PathBuf;
use thiserror::Error;
use uuid::Uuid;

// ── Error Types ──────────────────────────────────────────────────────────

/// Core error type for all domain and repository operations.
#[derive(Debug, Error)]
pub enum CoreError {
    /// Entity not found.
    #[error("entity not found: {0}")]
    NotFound(String),

    /// Invalid input data.
    #[error("invalid input: {0}")]
    InvalidInput(String),

    /// Storage backend error.
    #[error("storage error: {0}")]
    Storage(String),

    /// Channel selection failed — no healthy channel available.
    #[error("no channel available for model: {0}")]
    NoChannelAvailable(String),
}

/// Core result type alias.
pub type Result<T> = std::result::Result<T, CoreError>;

// ── Enums ─────────────────────────────────────────────────────────────────

/// Channel billing type. `FlatFee` (subscription/Coding Plan) is preferred over Metered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BillingType {
    /// Subscription-based, quota-limited.
    FlatFee,
    /// Pay-per-use.
    Metered,
}

/// Channel health status.
///
/// UI color mapping: Healthy=green, Degraded=yellow, Cooldown=yellow, Unavailable=red.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HealthStatus {
    /// Operating normally.
    Healthy,
    /// 1-2 consecutive failures, still usable.
    Degraded,
    /// Temporarily excluded (in 60s cooldown after 3rd failure).
    Cooldown,
    /// Hard down (5xx error or manually disabled).
    Unavailable,
}

/// Action when a `FlatFee` channel's quota is exhausted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum QuotaPolicy {
    /// Fall back to Metered channels.
    FallbackToMetered,
    /// Block the request entirely.
    Block,
}

/// Upstream API protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Protocol {
    /// Anthropic Messages API.
    AnthropicMessages,
    /// `OpenAI` Chat Completions API.
    OpenaiChat,
    /// `OpenAI` Responses API.
    OpenaiResponses,
}

/// AI coding agent type. Used for hook installation, session scanning, and cost attribution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum AgentType {
    /// Claude Code (Anthropic).
    ClaudeCode,
    /// Cursor IDE.
    Cursor,
    /// Windsurf IDE.
    Windsurf,
    /// Cline (VS Code extension).
    Cline,
    /// Kilo Code.
    KiloCode,
    /// Antigravity.
    Antigravity,
    /// Augment Code.
    Augment,
    /// Gemini CLI (Google).
    GeminiCli,
    /// GitHub Copilot.
    Copilot,
    /// `OpenCode` CLI.
    OpenCode,
    /// Hermes agent.
    Hermes,
    /// Pi agent.
    Pi,
    /// OpenAI Codex CLI.
    Codex,
    /// OpenClaw agent.
    Openclaw,
}

impl AgentType {
    /// Maps this agent type to the argument expected by `tokenless init --agent <name>`.
    #[must_use]
    pub fn to_tokenless_arg(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude",
            Self::Cursor => "cursor",
            Self::Windsurf => "windsurf",
            Self::Cline => "cline",
            Self::KiloCode => "kilo-code",
            Self::Antigravity => "antigravity",
            Self::Augment => "augment",
            Self::GeminiCli => "gemini",
            Self::Copilot => "copilot",
            Self::OpenCode => "opencode",
            Self::Hermes => "hermes",
            Self::Pi => "pi",
            Self::Codex => "codex",
            Self::Openclaw => "openclaw",
        }
    }

    /// Returns the expected CLI binary name for this agent type.
    #[must_use]
    pub fn to_binary_name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude",
            Self::Cursor => "cursor",
            Self::Windsurf => "windsurf",
            Self::Cline => "cline",
            Self::KiloCode => "kilo-code",
            Self::Antigravity => "antigravity",
            Self::Augment => "augment",
            Self::GeminiCli => "gemini",
            Self::Copilot => "copilot",
            Self::OpenCode => "opencode",
            Self::Hermes => "hermes",
            Self::Pi => "pi",
            Self::Codex => "codex",
            Self::Openclaw => "openclaw",
        }
    }
}

// ── Domain Entities ───────────────────────────────────────────────────────

/// An AI model provider (vendor label). Used for UI filtering and grouping.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Provider {
    /// Unique identifier.
    pub id: Uuid,
    /// Display name (e.g. "Anthropic", "`OpenAI`").
    pub name: String,
    /// When this provider was added.
    pub created_at: DateTime<Utc>,
}

impl Provider {
    /// Creates a new [`Provider`] with the given name.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::InvalidInput`] if `name` is empty.
    pub fn new(name: impl Into<String>) -> Result<Self> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(CoreError::InvalidInput(
                "provider name must not be empty".into(),
            ));
        }
        Ok(Self {
            id: Uuid::now_v7(),
            name,
            created_at: Utc::now(),
        })
    }
}

/// An AI model definition. Belongs to a [`Provider`].
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    /// Unique identifier.
    pub id: Uuid,
    /// Parent provider.
    pub provider_id: Uuid,
    /// Client-facing unified model name (e.g. "claude-sonnet").
    pub client_name: String,
    /// Reference input price per 1M tokens (default, may be overridden per channel).
    pub price_input: Decimal,
    /// Reference output price per 1M tokens (default, may be overridden per channel).
    pub price_output: Decimal,
    /// Currency code: "USD" or "CNY".
    pub currency: String,
    /// Maximum context window size in tokens.
    pub context_window: u64,
    /// When this model was added.
    pub created_at: DateTime<Utc>,
}

impl Model {
    /// Creates a new [`Model`] with the given client name and provider.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::InvalidInput`] if `client_name` is empty.
    pub fn new(client_name: impl Into<String>, provider_id: Uuid) -> Result<Self> {
        let client_name = client_name.into();
        if client_name.trim().is_empty() {
            return Err(CoreError::InvalidInput(
                "client_name must not be empty".into(),
            ));
        }
        Ok(Self {
            id: Uuid::now_v7(),
            provider_id,
            client_name,
            price_input: Decimal::ZERO,
            price_output: Decimal::ZERO,
            currency: "USD".into(),
            context_window: 0,
            created_at: Utc::now(),
        })
    }
}

/// A model-to-channel binding stored in [`AgentConfig`].
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ChannelMapping {
    /// Client-side model name.
    pub client_model: String,
    /// Upstream model name for this channel.
    pub upstream_name: String,
    /// Channel identifier.
    pub channel_id: Uuid,
}

/// An API channel — the actual connection configuration.
///
/// A channel binds a model to a specific API endpoint with credentials and billing.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Channel {
    /// Unique identifier.
    pub id: Uuid,
    /// Human-readable channel name.
    pub name: String,
    /// Keychain reference handle (not the raw key).
    pub api_key_ref: String,
    /// API base URL.
    pub base_url: String,
    /// API protocol.
    pub protocol: Protocol,
    /// Supported protocols JSON: `[{"protocol":"...","path":"..."}]`.
    /// `path` is appended to `base_url` to form the full request URL.
    pub protocols: String,
    /// Billing type.
    pub billing_type: BillingType,
    /// Priority in the channel chain (lower = higher priority).
    pub priority: u32,
    /// Whether this channel is enabled.
    pub enabled: bool,
    /// Current health status.
    pub health_status: HealthStatus,
    /// When the cooldown period ends (for [`HealthStatus::Cooldown`]).
    pub cooldown_until: Option<DateTime<Utc>>,
    /// Number of consecutive failures.
    pub consecutive_failures: u32,
    /// Monthly quota limit in tokens (`FlatFee` only).
    pub monthly_quota: Option<u64>,
    /// Action when quota is exhausted (`FlatFee` only).
    pub quota_policy: QuotaPolicy,
    /// When this channel was added.
    pub created_at: DateTime<Utc>,
}

impl Channel {
    /// Creates a new [`Channel`] with defaults.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::InvalidInput`] if validation fails.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        name: impl Into<String>,
        base_url: impl Into<String>,
        protocol: Protocol,
        billing_type: BillingType,
        priority: u32,
    ) -> Result<Self> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(CoreError::InvalidInput(
                "channel name must not be empty".into(),
            ));
        }
        let base_url = base_url.into();
        if base_url.trim().is_empty() {
            return Err(CoreError::InvalidInput("base_url must not be empty".into()));
        }
        Ok(Self {
            id: Uuid::now_v7(),
            name,
            api_key_ref: String::new(),
            base_url,
            protocol,
            protocols: String::new(),
            billing_type,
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

    /// Returns `true` if the channel is `FlatFee`.
    #[must_use]
    pub fn is_flat_fee(&self) -> bool {
        self.billing_type == BillingType::FlatFee
    }

    /// Returns `true` if the channel is Metered.
    #[must_use]
    pub fn is_metered(&self) -> bool {
        self.billing_type == BillingType::Metered
    }
}

/// A cost record for a single API request.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CostRecord {
    /// Unique identifier.
    pub id: Uuid,
    /// Channel used for this request.
    pub channel_id: Uuid,
    /// Project path.
    pub project: String,
    /// User identifier.
    pub user_id: String,
    /// Agent type that initiated the request.
    pub agent_type: AgentType,
    /// Input tokens consumed.
    pub input_tokens: u64,
    /// Output tokens produced.
    pub output_tokens: u64,
    /// Actual cost in USD.
    pub cost: Decimal,
    /// Tokens saved by schema compression.
    pub schema_saved_tokens: u64,
    /// Tokens saved by response compression.
    pub response_saved_tokens: u64,
    /// Tokens saved by rtk command rewriting.
    pub rtk_saved_tokens: u64,
    /// When this record was created.
    pub timestamp: DateTime<Utc>,
}

/// A channel switch event log entry.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SwitchLog {
    /// Unique identifier.
    pub id: Uuid,
    /// Channel switched from.
    pub from_channel_id: Uuid,
    /// Channel switched to.
    pub to_channel_id: Uuid,
    /// Reason code (e.g. "`429_rate_limit`", "`5xx_error`", "`quota_exhausted`").
    pub reason: String,
    /// Optional associated cost record.
    pub cost_record_id: Option<Uuid>,
    /// When this switch occurred.
    pub created_at: DateTime<Utc>,
}

/// Agent hook and model configuration.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AgentConfig {
    /// Unique identifier.
    pub id: Uuid,
    /// Agent type.
    pub agent_type: AgentType,
    /// Project path (empty for global config).
    pub project_path: String,
    /// Whether tokenless hooks are installed.
    pub hooks_installed: bool,
    /// Model-to-channel mappings for this agent.
    pub model_mapping: Vec<ChannelMapping>,
    /// When this config was created.
    pub created_at: DateTime<Utc>,
}

/// Metadata for a local agent session file.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionMeta {
    /// Unique identifier (agent-native session UUID).
    pub id: Uuid,
    /// Which agent type.
    pub agent_type: AgentType,
    /// Agent-native session ID (from the .jsonl file).
    pub external_id: String,
    /// Session title (first user message, truncated).
    pub title: String,
    /// Brief summary generated from the conversation.
    pub summary: String,
    /// Project directory path.
    pub project_path: String,
    /// Filesystem path to the session file.
    pub file_path: String,
    /// Approximate message count.
    pub message_count: u64,
    /// Total tokens consumed in this session.
    pub total_tokens: u64,
    /// JSON array of tags (e.g. `["debug","refactor"]`).
    pub tags: String,
    /// Timestamp of the last message.
    pub last_active_at: DateTime<Utc>,
    /// When this session record was first created in the database.
    pub created_at: DateTime<Utc>,
}

// ── Aggregation Types ─────────────────────────────────────────────────────

/// Aggregation dimension for cost queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CostDimension {
    /// Group by project.
    Project,
    /// Group by user.
    User,
    /// Group by agent type.
    Agent,
    /// Group by channel.
    Channel,
}

/// Aggregated cost summary row.
#[derive(Debug, Clone)]
pub struct CostSummary {
    /// The value of the grouping dimension.
    pub dimension_value: String,
    /// Total cost.
    pub total_cost: Decimal,
    /// Total tokens.
    pub total_tokens: u64,
    /// Number of requests.
    pub count: u64,
}

/// Time range for queries.
#[derive(Debug, Clone)]
pub struct TimeRange {
    /// Start of range (inclusive).
    pub start: DateTime<Utc>,
    /// End of range (exclusive).
    pub end: DateTime<Utc>,
}

/// Batch health update entry.
#[derive(Debug, Clone)]
pub struct HealthUpdate {
    /// Channel to update.
    pub channel_id: Uuid,
    /// New health status.
    pub status: HealthStatus,
    /// Updated consecutive failure count.
    pub consecutive_failures: u32,
    /// When cooldown ends (if applicable).
    pub cooldown_until: Option<DateTime<Utc>>,
}

// ── Repository Traits ─────────────────────────────────────────────────────

/// Generic CRUD operations for domain entities.
#[async_trait]
pub trait Crud<T>: Send + Sync {
    /// Creates a new entity.
    async fn create(&self, entity: T) -> Result<T>;
    /// Finds an entity by ID.
    async fn find_by_id(&self, id: Uuid) -> Result<Option<T>>;
    /// Updates an existing entity.
    async fn update(&self, entity: T) -> Result<T>;
    /// Deletes an entity by ID.
    async fn delete(&self, id: Uuid) -> Result<()>;
    /// Lists all entities.
    async fn list_all(&self) -> Result<Vec<T>>;
}

/// Platform-adaptive keychain operations.
///
/// # Security
///
/// API keys are stored in the OS keychain (macOS Keychain / Windows DPAPI)
/// and never persisted to `SQLite` or log files.
#[async_trait]
pub trait KeychainRepo: Send + Sync {
    /// Stores a secret under the given reference handle.
    async fn store(&self, key_ref: &str, secret: SecretString) -> Result<()>;
    /// Resolves a reference handle to the actual secret.
    async fn resolve(&self, key_ref: &str) -> Result<SecretString>;
    /// Deletes a secret from the keychain.
    async fn delete(&self, key_ref: &str) -> Result<()>;
}

/// Provider repository.
#[async_trait]
pub trait ProviderRepo: Crud<Provider> {
    /// Finds providers by name (fuzzy match for preset import dedup).
    async fn find_by_name(&self, name: &str) -> Result<Vec<Provider>>;
}

/// Model repository.
#[async_trait]
pub trait ModelRepo: Crud<Model> {
    /// Lists models belonging to a provider.
    async fn list_by_provider(&self, provider_id: Uuid) -> Result<Vec<Model>>;
    /// Finds a model by its unique client name.
    async fn find_by_client_name(&self, name: &str) -> Result<Option<Model>>;
}

/// Channel repository.
#[async_trait]
pub trait ChannelRepo: Crud<Channel> {
    /// Lists the channel chain for a model, sorted by priority (ascending).
    async fn list_chain(&self, model_id: Uuid) -> Result<Vec<Channel>>;
    /// Batch-updates channel health state (atomic operation).
    async fn batch_update_health(&self, updates: &[HealthUpdate]) -> Result<()>;
    /// Counts enabled channels for a model.
    async fn count_enabled_by_model(&self, model_id: Uuid) -> Result<u32>;
}

/// Cost record repository.
#[async_trait]
pub trait CostRecordRepo: Crud<CostRecord> {
    /// Aggregates costs by a dimension and time range.
    async fn aggregate(
        &self,
        group_by: CostDimension,
        range: &TimeRange,
    ) -> Result<Vec<CostSummary>>;
    /// Returns aggregated compression savings.
    async fn compression_savings(
        &self,
        project: &str,
        range: &TimeRange,
    ) -> Result<CompressionSavings>;
}

/// Compression savings aggregate.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct CompressionSavings {
    /// Tokens saved by schema compression.
    pub schema_saved_tokens: u64,
    /// Tokens saved by response compression.
    pub response_saved_tokens: u64,
    /// Tokens saved by rtk command rewriting.
    pub rtk_saved_tokens: u64,
    /// Total tokens saved (sum of above).
    pub total_saved_tokens: u64,
    /// Estimated cost savings in USD.
    pub total_saved_cost: Decimal,
}

/// Switch log repository.
#[async_trait]
pub trait SwitchLogRepo: Crud<SwitchLog> {
    /// Lists the most recent switch events.
    async fn list_recent(&self, limit: u32) -> Result<Vec<SwitchLog>>;
    /// Lists switch events for a specific channel.
    async fn list_by_channel(&self, channel_id: Uuid) -> Result<Vec<SwitchLog>>;
}

/// Agent config repository.
#[async_trait]
pub trait AgentConfigRepo: Crud<AgentConfig> {
    /// Finds config by agent type and project path.
    async fn find_by_type_path(&self, agent: AgentType, path: &str) -> Result<Option<AgentConfig>>;
    /// Lists all configs for a given agent type.
    async fn list_by_agent(&self, agent: AgentType) -> Result<Vec<AgentConfig>>;
}

/// Session metadata repository.
#[async_trait]
pub trait SessionMetaRepo: Crud<SessionMeta> {
    /// Full-text search by title and summary (requires FTS5 index).
    async fn search(&self, query: &str, limit: u32) -> Result<Vec<SessionMeta>>;
    /// Lists sessions for an agent, paginated.
    async fn list_by_agent(
        &self,
        agent: AgentType,
        limit: u32,
        offset: u32,
    ) -> Result<Vec<SessionMeta>>;
    /// Cleans up orphaned records whose files no longer exist.
    async fn cleanup_orphans(&self, existing_paths: &[PathBuf]) -> Result<()>;
}

// ── Tests ─────────────────────────────────────────────────────────────────

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::unwrap_in_result,
    clippy::panic,
    clippy::pedantic
)]
mod tests {
    use super::*;

    // ── Provider tests ────────────────────────────────────────────────

    #[test]
    fn test_provider_new_valid() -> Result<()> {
        let p = Provider::new("Anthropic")?;
        assert_eq!(p.name, "Anthropic");
        assert!(!p.id.is_nil());
        Ok(())
    }

    #[test]
    fn test_provider_new_empty_name_fails() {
        let result = Provider::new("");
        assert!(matches!(result, Err(CoreError::InvalidInput(_))));
    }

    #[test]
    fn test_provider_new_whitespace_name_fails() {
        let result = Provider::new("   ");
        assert!(matches!(result, Err(CoreError::InvalidInput(_))));
    }

    // ── Model tests ───────────────────────────────────────────────────

    #[test]
    fn test_model_new_valid() -> Result<()> {
        let pid = Uuid::now_v7();
        let m = Model::new("claude-sonnet", pid)?;
        assert_eq!(m.client_name, "claude-sonnet");
        assert_eq!(m.provider_id, pid);
        assert!(m.upstream_mappings.is_empty());
        Ok(())
    }

    #[test]
    fn test_model_new_empty_name_fails() {
        let result = Model::new("", Uuid::now_v7());
        assert!(matches!(result, Err(CoreError::InvalidInput(_))));
    }

    // ── Channel tests ─────────────────────────────────────────────────

    #[test]
    fn test_channel_new_valid() -> Result<()> {
        let ch = Channel::new(
            Uuid::now_v7(),
            "Anthropic Direct",
            "claude-sonnet-4-7",
            "https://api.anthropic.com",
            Protocol::AnthropicMessages,
            BillingType::Metered,
            1,
        )?;
        assert_eq!(ch.name, "Anthropic Direct");
        assert!(ch.enabled);
        assert_eq!(ch.health_status, HealthStatus::Healthy);
        assert_eq!(ch.billing_type, BillingType::Metered);
        Ok(())
    }

    #[test]
    fn test_channel_new_empty_name_fails() {
        let result = Channel::new(
            Uuid::now_v7(),
            "",
            "claude-sonnet-4-7",
            "https://api.anthropic.com",
            Protocol::AnthropicMessages,
            BillingType::Metered,
            1,
        );
        assert!(matches!(result, Err(CoreError::InvalidInput(_))));
    }

    #[test]
    fn test_channel_new_empty_url_fails() {
        let result = Channel::new(
            Uuid::now_v7(),
            "test",
            "claude-sonnet-4-7",
            "",
            Protocol::AnthropicMessages,
            BillingType::Metered,
            1,
        );
        assert!(matches!(result, Err(CoreError::InvalidInput(_))));
    }

    #[test]
    fn test_channel_is_flat_fee() -> Result<()> {
        let ch = Channel::new(
            Uuid::now_v7(),
            "Copilot",
            "claude-sonnet-4-7",
            "https://api.github.com",
            Protocol::AnthropicMessages,
            BillingType::FlatFee,
            0,
        )?;
        assert!(ch.is_flat_fee());
        assert!(!ch.is_metered());
        Ok(())
    }

    #[test]
    fn test_channel_is_metered() -> Result<()> {
        let ch = Channel::new(
            Uuid::now_v7(),
            "OpenRouter",
            "anthropic/claude-sonnet-4-7",
            "https://openrouter.ai/api",
            Protocol::AnthropicMessages,
            BillingType::Metered,
            2,
        )?;
        assert!(ch.is_metered());
        assert!(!ch.is_flat_fee());
        Ok(())
    }

    // ── AgentType tests ───────────────────────────────────────────────

    #[test]
    fn test_agent_type_to_tokenless_arg() {
        assert_eq!(AgentType::ClaudeCode.to_tokenless_arg(), "claude");
        assert_eq!(AgentType::Cursor.to_tokenless_arg(), "cursor");
        assert_eq!(AgentType::GeminiCli.to_tokenless_arg(), "gemini");
        assert_eq!(AgentType::Copilot.to_tokenless_arg(), "copilot");
    }

    // ── HealthStatus UI mapping ──────────────────────────────────────

    #[test]
    fn test_health_status_is_serializable() {
        let healthy = serde_json::to_string(&HealthStatus::Healthy).unwrap();
        assert_eq!(healthy, r#""Healthy""#);
        let degraded = serde_json::to_string(&HealthStatus::Degraded).unwrap();
        assert_eq!(degraded, r#""Degraded""#);
    }

    // ── CostRecord compression fields ─────────────────────────────────

    #[test]
    fn test_cost_record_three_compression_fields() {
        let record = CostRecord {
            id: Uuid::now_v7(),
            channel_id: Uuid::now_v7(),
            project: "/test".into(),
            user_id: "dev1".into(),
            agent_type: AgentType::ClaudeCode,
            input_tokens: 1000,
            output_tokens: 500,
            cost: Decimal::new(3, 2), // 0.03
            schema_saved_tokens: 100,
            response_saved_tokens: 200,
            rtk_saved_tokens: 50,
            timestamp: Utc::now(),
        };
        assert_eq!(record.schema_saved_tokens, 100);
        assert_eq!(record.response_saved_tokens, 200);
        assert_eq!(record.rtk_saved_tokens, 50);
    }

    // ── AgentConfig uses structured ChannelMapping ────────────────────

    #[test]
    fn test_agent_config_structured_mapping() {
        let mapping = ChannelMapping {
            client_model: "claude-sonnet".into(),
            upstream_name: "claude-sonnet-4-7".into(),
            channel_id: Uuid::now_v7(),
        };
        let config = AgentConfig {
            id: Uuid::now_v7(),
            agent_type: AgentType::ClaudeCode,
            project_path: String::new(),
            hooks_installed: true,
            model_mapping: vec![mapping.clone()],
            created_at: Utc::now(),
        };
        assert_eq!(config.model_mapping.len(), 1);
        assert_eq!(config.model_mapping[0].client_model, mapping.client_model);
        assert_eq!(config.model_mapping[0].upstream_name, mapping.upstream_name);
    }
}
