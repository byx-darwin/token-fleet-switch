//! Shared application state and caching.

use std::sync::{Arc, Mutex};

use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;
use token_fleet_switch_agent_config::AgentManager;
use token_fleet_switch_core::session_scanner::SessionScanner;

/// Shared application state managed by Tauri.
#[derive(Debug)]
#[allow(
    missing_debug_implementations,
    reason = "DataCache contains Mutex which cannot implement Debug"
)]
pub struct AppState {
    /// `SQLite` connection pool.
    pub db: Arc<Pool<SqliteConnectionManager>>,
    /// Agent configuration manager.
    pub agent_manager: AgentManager,
    /// Session file scanner.
    pub scanner: SessionScanner,
    /// Embedded server handle (replaces sidecar process).
    pub server_handle: Arc<Mutex<Option<crate::embedded_server::EmbeddedServer>>>,
    /// Port the embedded proxy server listens on.
    pub port: u16,
    /// Base URL for agent-proxy-rust Admin API (derived from port).
    pub admin_base_url: String,
    /// Admin API key for authenticating with the proxy.
    pub admin_key: String,
    /// Proxy API key for `/v1/*` forwarding requests.
    pub proxy_key: String,
    /// HTTP client for calling the proxy Admin API.
    pub http: reqwest::Client,
    /// In-memory cache for frequent queries.
    pub data_cache: Arc<DataCache>,
}

/// Lightweight cache with 30-second TTL for listing queries.
#[derive(Debug, Default)]
pub struct DataCache {
    providers_json: std::sync::Mutex<Option<(serde_json::Value, std::time::Instant)>>,
    channels_json: std::sync::Mutex<Option<(serde_json::Value, std::time::Instant)>>,
}

fn is_cache_empty(v: &serde_json::Value) -> bool {
    v.is_null() || v.as_array().is_some_and(std::vec::Vec::is_empty)
}

impl AppState {
    /// Returns the active admin key for calling the embedded proxy's admin API.
    ///
    /// Prefers the key from the live [`EmbeddedServer`] if available;
    /// falls back to the startup-configured key.
    #[must_use]
    pub fn active_admin_key(&self) -> String {
        let lock_result = self.server_handle.lock().ok();
        let from_handle = lock_result
            .as_ref()
            .and_then(|lock| lock.as_ref().map(|es| es.admin_key.clone()));
        match &from_handle {
            Some(key) => {
                eprintln!(
                    "[active_admin_key] from EmbeddedServer handle, len={}",
                    key.len()
                );
                key.clone()
            }
            None => {
                let fallback = self.admin_key.clone();
                eprintln!(
                    "[active_admin_key] fallback to AppState.admin_key, len={}",
                    fallback.len()
                );
                fallback
            }
        }
    }

    /// Returns the active proxy key for `/v1/*` forwarding requests.
    ///
    /// Reads from the live [`EmbeddedServer`] if available.
    #[must_use]
    pub fn active_proxy_key(&self) -> String {
        self.server_handle
            .lock()
            .ok()
            .and_then(|lock| lock.as_ref().map(|es| es.proxy_key.clone()))
            .unwrap_or_default()
    }
}

impl DataCache {
    const TTL: std::time::Duration = std::time::Duration::from_secs(30);

    /// Returns the cached providers JSON if valid and not expired.
    ///
    /// # Panics
    ///
    /// Panics if the providers cache mutex is poisoned.
    pub fn get_providers_json(&self) -> Option<serde_json::Value> {
        self.providers_json.lock().unwrap().as_ref().and_then(|e| {
            if e.1.elapsed() < Self::TTL && !is_cache_empty(&e.0) {
                Some(e.0.clone())
            } else {
                None
            }
        })
    }
    /// Stores a JSON value in the providers cache.
    ///
    /// # Panics
    ///
    /// Panics if the providers cache mutex is poisoned.
    pub fn set_providers_json(&self, v: serde_json::Value) {
        *self.providers_json.lock().unwrap() = Some((v, std::time::Instant::now()));
    }
    /// Clears the providers cache.
    ///
    /// # Panics
    ///
    /// Panics if the providers cache mutex is poisoned.
    pub fn invalidate_providers_cache(&self) {
        *self.providers_json.lock().unwrap() = None;
    }
    /// Returns the cached channels JSON if valid and not expired.
    ///
    /// # Panics
    ///
    /// Panics if the channels cache mutex is poisoned.
    pub fn get_channels_json(&self) -> Option<serde_json::Value> {
        self.channels_json.lock().unwrap().as_ref().and_then(|e| {
            if e.1.elapsed() < Self::TTL && !is_cache_empty(&e.0) {
                Some(e.0.clone())
            } else {
                None
            }
        })
    }
    /// Stores a JSON value in the channels cache.
    ///
    /// # Panics
    ///
    /// Panics if the channels cache mutex is poisoned.
    pub fn set_channels_json(&self, v: serde_json::Value) {
        *self.channels_json.lock().unwrap() = Some((v, std::time::Instant::now()));
    }
    /// Clears the channels cache.
    ///
    /// # Panics
    ///
    /// Panics if the channels cache mutex is poisoned.
    pub fn invalidate_channels_cache(&self) {
        *self.channels_json.lock().unwrap() = None;
    }
}
