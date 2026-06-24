//! HTTP client for the agent-proxy-rust Admin API.
//!
//! Wraps all `/admin/*` endpoints so Tauri commands can query the proxy
//! sidecar instead of reading `SQLite` directly.

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

/// An HTTP client for the agent-proxy-rust Admin API.
#[derive(Debug, Clone)]
pub struct AdminClient {
    /// Base URL of the sidecar (e.g. `http://127.0.0.1:11837`).
    base_url: String,
    /// Admin API key for the `x-admin-key` header.
    admin_key: String,
}

impl AdminClient {
    /// Creates a new admin client.
    #[must_use]
    pub fn new(base_url: impl Into<String>, admin_key: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            admin_key: admin_key.into(),
        }
    }

    /// Returns the full URL for an admin endpoint.
    #[must_use]
    pub fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base_url)
    }

    // ── Providers ────────────────────────────────────────────

    /// `GET /admin/providers`
    #[must_use]
    pub fn providers_url(&self) -> String {
        self.url("/admin/providers")
    }

    /// `GET /admin/providers/{id}`
    #[must_use]
    pub fn provider_url(&self, id: &str) -> String {
        self.url(&format!("/admin/providers/{id}"))
    }

    // ── Models ───────────────────────────────────────────────

    /// `GET /admin/models`
    #[must_use]
    pub fn models_url(&self) -> String {
        self.url("/admin/models")
    }

    /// `GET /admin/models?provider_id=X`
    #[must_use]
    pub fn models_by_provider_url(&self, provider_id: &str) -> String {
        self.url(&format!("/admin/models?provider_id={provider_id}"))
    }

    // ── Channels ─────────────────────────────────────────────

    /// `GET /admin/channels`
    #[must_use]
    pub fn channels_url(&self) -> String {
        self.url("/admin/channels")
    }

    /// `GET /admin/channels?model_id=X`
    #[must_use]
    pub fn channels_by_model_url(&self, model_id: &str) -> String {
        self.url(&format!("/admin/channels?model_id={model_id}"))
    }

    /// `GET /admin/channels/{id}`
    #[must_use]
    pub fn channel_url(&self, id: &str) -> String {
        self.url(&format!("/admin/channels/{id}"))
    }

    /// `POST /admin/channels/{id}/probe`
    #[must_use]
    pub fn channel_probe_url(&self, id: &str) -> String {
        self.url(&format!("/admin/channels/{id}/probe"))
    }

    // ── Cost ─────────────────────────────────────────────────

    /// `GET /admin/cost-records`
    #[must_use]
    pub fn cost_records_url(&self) -> String {
        self.url("/admin/cost-records")
    }

    /// `GET /admin/cost-records?project=X&limit=N`
    #[must_use]
    pub fn cost_records_filtered_url(&self, project: Option<&str>, limit: Option<u32>) -> String {
        let mut url = self.url("/admin/cost-records?");
        if let Some(p) = project {
            let _ = write!(url, "project={p}&");
        }
        if let Some(l) = limit {
            let _ = write!(url, "limit={l}&");
        }
        url
    }

    // ── Health ───────────────────────────────────────────────

    /// `GET /admin/health`
    #[must_use]
    pub fn health_url(&self) -> String {
        self.url("/admin/health")
    }

    // ── HTTP helpers ─────────────────────────────────────────

    /// Returns the value for the `x-admin-key` header.
    #[must_use]
    pub fn admin_key(&self) -> &str {
        &self.admin_key
    }
}

/// A provider from the Admin API response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminProvider {
    /// Provider ID.
    pub id: String,
    /// Display name.
    pub name: String,
}

/// A model from the Admin API response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminModel {
    /// Model ID.
    pub id: String,
    /// Parent provider ID.
    pub provider_id: String,
    /// Client-facing model name.
    pub client_name: String,
    /// Currency code.
    pub currency: String,
}

/// A channel from the Admin API response (subset of fields the UI needs).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminChannel {
    /// Channel ID.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Base URL.
    pub base_url: String,
    /// Protocol.
    pub protocol: String,
    /// Whether enabled.
    pub enabled: bool,
    /// Health status.
    pub health_status: String,
    /// Billing type.
    pub billing_type: String,
    /// Priority.
    pub priority: u32,
    /// Monthly quota.
    pub monthly_quota: Option<u64>,
    /// Quota policy.
    pub quota_policy: String,
    /// Consecutive failures.
    pub consecutive_failures: u32,
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code uses expect/unwrap/panic for assertions"
)]
mod tests {
    use super::*;

    fn test_client() -> AdminClient {
        AdminClient::new("http://127.0.0.1:11837", "test-key")
    }

    #[test]
    fn test_base_url() {
        let client = test_client();
        assert_eq!(
            client.url("/admin/health"),
            "http://127.0.0.1:11837/admin/health"
        );
    }

    #[test]
    fn test_providers_url() {
        assert_eq!(
            test_client().providers_url(),
            "http://127.0.0.1:11837/admin/providers"
        );
    }

    #[test]
    fn test_provider_by_id_url() {
        assert_eq!(
            test_client().provider_url("anthropic"),
            "http://127.0.0.1:11837/admin/providers/anthropic"
        );
    }

    #[test]
    fn test_models_url() {
        assert_eq!(
            test_client().models_url(),
            "http://127.0.0.1:11837/admin/models"
        );
    }

    #[test]
    fn test_models_by_provider_url() {
        let url = test_client().models_by_provider_url("anthropic");
        assert!(url.contains("/admin/models"));
        assert!(url.contains("provider_id=anthropic"));
    }

    #[test]
    fn test_channels_url() {
        assert_eq!(
            test_client().channels_url(),
            "http://127.0.0.1:11837/admin/channels"
        );
    }

    #[test]
    fn test_channels_by_model_url() {
        let url = test_client().channels_by_model_url("claude-sonnet-4-6");
        assert!(url.contains("/admin/channels"));
        assert!(url.contains("model_id=claude-sonnet-4-6"));
    }

    #[test]
    fn test_cost_records_url() {
        assert_eq!(
            test_client().cost_records_url(),
            "http://127.0.0.1:11837/admin/cost-records"
        );
    }

    #[test]
    fn test_cost_records_filtered_url() {
        let url = test_client().cost_records_filtered_url(Some("/my-project"), Some(50));
        assert!(url.contains("project=/my-project"));
        assert!(url.contains("limit=50"));
    }

    #[test]
    fn test_admin_key() {
        assert_eq!(test_client().admin_key(), "test-key");
    }

    #[test]
    fn test_admin_provider_deserialize() {
        let json = r#"{"id":"anthropic","name":"Anthropic"}"#;
        let p: AdminProvider = serde_json::from_str(json).unwrap();
        assert_eq!(p.id, "anthropic");
        assert_eq!(p.name, "Anthropic");
    }

    #[test]
    fn test_admin_channel_deserialize() {
        let json = r#"{"id":"anthropic-official","name":"Anthropic Official","baseUrl":"https://api.anthropic.com","protocol":"anthropic_messages","enabled":true,"healthStatus":"Healthy","billingType":"metered","priority":1,"monthlyQuota":null,"quotaPolicy":"FallbackToMetered","consecutiveFailures":0}"#;
        let ch: AdminChannel = serde_json::from_str(json).unwrap();
        assert_eq!(ch.id, "anthropic-official");
        assert_eq!(ch.name, "Anthropic Official");
        assert_eq!(ch.health_status, "Healthy");
        assert!(ch.enabled);
    }
}
