//! Backend-agnostic storage traits for `TokenFleet` proxy.
//!
//! Defines the [`Storage`] trait and [`SeedManager`] trait.
//! Implementations depend on `Box<dyn Storage>` injected at construction time,
//! and never know whether the backend is `SQLite`, `PostgreSQL`, or an in-memory mock.

use std::fmt::Debug;

use async_trait::async_trait;
use secrecy::SecretString;

use crate::{
    error::Error,
    types::{
        AvailableChannelInfo, Channel, CostAggregate, CostFilter, CostGroupBy, CostRecord, Model,
        ModelAlias, ModelAliasRequest, ModelMapping, Provider, SeedStatus, SubscriptionFee,
        SwitchLog, TimeRange,
    },
};

/// Backend-agnostic storage for providers, models, channels, and cost records.
///
/// Every method except [`max_connections`](Self::max_connections) is async and
/// returns `Result<T, Error>`. Implementations must be `Send + Sync`
/// so the trait object can be shared across Tokio tasks behind an `Arc`.
#[async_trait]
pub trait Storage: Send + Sync + Debug {
    // ── Provider ────────────────────────────────────────────

    /// List all providers.
    async fn list_providers(&self) -> Result<Vec<Provider>, Error>;

    /// Get a single provider by ID.
    async fn get_provider(&self, id: &str) -> Result<Option<Provider>, Error>;

    /// Create a new provider.
    async fn create_provider(&self, name: &str) -> Result<Provider, Error>;

    /// Update a provider's name.
    async fn update_provider(&self, id: &str, name: &str) -> Result<Provider, Error>;

    /// Delete a provider by ID.
    async fn delete_provider(&self, id: &str) -> Result<(), Error>;

    // ── Model ───────────────────────────────────────────────

    /// List models, optionally filtered by provider.
    async fn list_models(&self, provider_id: Option<&str>) -> Result<Vec<Model>, Error>;

    /// Get a single model by ID.
    async fn get_model(&self, id: &str) -> Result<Option<Model>, Error>;

    /// Create a new model for a provider.
    async fn create_model(&self, provider_id: &str, client_name: &str) -> Result<Model, Error>;

    /// Update model fields. Returns the updated model.
    #[allow(clippy::too_many_arguments, reason = "model has many optional fields")]
    async fn update_model(
        &self,
        id: &str,
        client_name: Option<&str>,
        price_input: Option<f64>,
        price_output: Option<f64>,
        currency: Option<&str>,
        context_window: Option<u64>,
    ) -> Result<Model, Error>;

    /// Delete a model by ID.
    async fn delete_model(&self, id: &str) -> Result<(), Error>;

    // ── Channel ─────────────────────────────────────────────

    /// List all channels, optionally filtered by model ID.
    async fn list_channels(&self, model_id: Option<&str>) -> Result<Vec<Channel>, Error>;

    /// Get a single channel by ID.
    async fn get_channel(&self, id: &str) -> Result<Option<Channel>, Error>;

    /// Insert or replace a channel (upsert).
    async fn upsert_channel(&self, channel: &Channel) -> Result<(), Error>;

    /// Toggle a channel enabled/disabled.
    async fn set_channel_enabled(&self, id: &str, enabled: bool) -> Result<(), Error>;

    /// Update just the API key for a channel.
    async fn set_channel_api_key(&self, id: &str, key: &SecretString) -> Result<(), Error>;

    /// Update channel fields (name, enabled, priority, quota, protocols, `force_protocol`).
    #[allow(
        clippy::too_many_arguments,
        reason = "trait method with many channel fields"
    )]
    async fn update_channel(
        &self,
        id: &str,
        name: Option<&str>,
        enabled: Option<bool>,
        priority: Option<u32>,
        monthly_quota: Option<u64>,
        quota_policy: Option<&str>,
        protocols: Option<&str>,
        force_protocol: Option<&str>,
    ) -> Result<Channel, Error>;

    /// Delete a channel and its model mappings (cascade).
    async fn delete_channel(&self, id: &str) -> Result<(), Error>;

    /// Mark a channel as healthy (reset failures).
    async fn mark_channel_healthy(&self, id: &str) -> Result<(), Error>;

    /// Record a channel failure (increments counter, may set Degraded/Cooldown).
    async fn record_channel_failure(&self, id: &str) -> Result<(), Error>;

    // ── Model Mapping ───────────────────────────────────────

    /// List all model mappings for a channel.
    async fn list_mappings(&self, channel_id: &str) -> Result<Vec<ModelMapping>, Error>;

    /// Upsert a single model mapping.
    async fn upsert_mapping(&self, mapping: &ModelMapping) -> Result<(), Error>;

    /// Sync the `billing` field of all mappings belonging to a channel.
    ///
    /// Called when the parent channel's `billing_type` changes so that
    /// `model_mappings.billing` stays consistent with `channels.billing_type`.
    /// The router reads `model_mappings.billing` to partition candidates into
    /// `FlatFee` / `Metered` buckets — inconsistency breaks `FlatFee` priority.
    async fn sync_mappings_billing(&self, channel_id: &str, billing: &str) -> Result<(), Error>;

    /// Toggle a model mapping enabled/disabled.
    async fn set_mapping_enabled(&self, id: &str, enabled: bool) -> Result<(), Error>;

    /// Delete a model mapping.
    async fn delete_mapping(&self, id: &str) -> Result<(), Error>;

    /// List all model mappings.
    async fn list_all_mappings(&self) -> Result<Vec<ModelMapping>, Error>;

    // ── Model Alias ──────────────────────────────────────────

    /// List all model alias mappings.
    async fn list_model_aliases(&self) -> Result<Vec<ModelAlias>, Error>;

    /// Get the target model for an alias name (if enabled).
    async fn get_model_alias_target(&self, alias_name: &str) -> Result<Option<String>, Error>;

    /// Create or update a model alias mapping.
    async fn upsert_model_alias(&self, request: &ModelAliasRequest) -> Result<ModelAlias, Error>;

    /// Delete a model alias mapping by ID.
    async fn delete_model_alias(&self, id: i64) -> Result<(), Error>;

    /// Enable or disable a model alias mapping.
    async fn set_model_alias_enabled(&self, id: i64, enabled: bool) -> Result<(), Error>;

    // ── Cost Records ────────────────────────────────────────

    /// Record a completed request.
    async fn insert_cost_record(&self, record: &CostRecord) -> Result<(), Error>;

    /// Query cost records with optional filters.
    async fn query_cost_records(&self, filter: CostFilter) -> Result<Vec<CostRecord>, Error>;

    /// Aggregate costs grouped by the given dimension within a time range.
    async fn aggregate_costs(
        &self,
        group_by: CostGroupBy,
        range: TimeRange,
    ) -> Result<Vec<CostAggregate>, Error>;

    /// Delete records older than N days, returning the count of deleted rows.
    async fn prune_cost_records(&self, older_than_days: u32) -> Result<u64, Error>;

    /// List distinct project paths from cost records, sorted alphabetically.
    async fn list_projects(&self) -> Result<Vec<String>, Error>;

    // ── Switch Log ──────────────────────────────────────────

    /// Record a channel switch event.
    async fn insert_switch_log(&self, log: &SwitchLog) -> Result<(), Error>;

    /// Query recent switch logs, optionally limited.
    async fn query_switch_logs(&self, limit: Option<u32>) -> Result<Vec<SwitchLog>, Error>;

    // ── Available Channels ───────────────────────────────────

    /// List all enabled channels with their bound models.
    /// Used by token-fleet-switch for Claude direct-connect mode.
    async fn list_available_channels(&self) -> Result<Vec<AvailableChannelInfo>, Error>;

    // ── Subscription Fees ───────────────────────────────────

    /// Record a monthly subscription fee.
    async fn insert_subscription_fee(&self, fee: &SubscriptionFee) -> Result<(), Error>;

    /// Query subscription fees optionally filtered by channel and/or month.
    async fn query_subscription_fees(
        &self,
        channel: Option<&str>,
        month: Option<&str>,
    ) -> Result<Vec<SubscriptionFee>, Error>;

    // ── Lifecycle ───────────────────────────────────────────

    /// Run migrations / schema init. Idempotent — safe to call on every startup.
    async fn migrate(&self) -> Result<(), Error>;

    /// Health check — returns `true` if the backend is reachable.
    async fn health_check(&self) -> Result<bool, Error>;

    /// Maximum number of concurrent connections this backend supports.
    fn max_connections(&self) -> usize;
}

/// Seed data manager — initializes and refreshes reference data.
///
/// Seed data includes providers, models, channels, and model mappings
/// with pricing. It is versioned separately from schema migrations so
/// it can be hot-updated without redeploying.
#[async_trait]
pub trait SeedManager: Send + Sync {
    /// Initialize seed data from the embedded fallback (compile-time JSON).
    ///
    /// Idempotent — safe to call on every startup. Only inserts when the
    /// local database has no seed data yet (version = 0).
    async fn seed_init(&self) -> Result<SeedStatus, Error>;

    /// Fetch and apply seed data from a remote URL.
    ///
    /// `url` is the base URL to the seed directory (e.g.
    /// `"https://raw.githubusercontent.com/.../refs/tags/seed-v3/crates/storage-sqlite/seed/"`).
    /// When `None`, tries the environment variable `AGENT_PROXY_SEED_URL`,
    /// then falls back to the last-used URL stored in `seed_metadata`.
    async fn seed_refresh(&self, url: Option<&str>) -> Result<SeedStatus, Error>;

    /// Query the current seed data status without fetching.
    async fn seed_status(&self) -> Result<SeedStatus, Error>;

    /// Fetch the remote manifest and compare with local status, but do NOT
    /// apply any changes. Used by the admin API `?remote=true` query parameter.
    async fn seed_check_remote(&self, url: Option<&str>) -> Result<SeedStatus, Error>;
}
