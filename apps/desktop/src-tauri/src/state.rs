//! Shared application state managed by Tauri.

use std::sync::{Arc, Mutex};

use arc_swap::ArcSwap;
use desktop_config::AgentManager;
use desktop_core::session_scanner::SessionScanner;
use proxy_router::ResolvedChannel;
use proxy_storage::Storage;
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;

/// Shared application state managed by Tauri.
#[derive(Debug)]
pub struct AppState {
    /// `SQLite` connection pool.
    pub db: Arc<Pool<SqliteConnectionManager>>,
    /// Unified storage backend (replaces HTTP admin API calls).
    pub storage: Arc<dyn Storage>,
    /// Channel list for hot-reload after mutations.
    pub channels_swap: Arc<ArcSwap<Vec<ResolvedChannel>>>,
    /// Agent configuration manager.
    pub agent_manager: AgentManager,
    /// Session file scanner.
    pub scanner: SessionScanner,
    /// Embedded server handle.
    pub server_handle: Arc<Mutex<Option<crate::embedded_server::EmbeddedServer>>>,
    /// Port the embedded proxy server listens on.
    pub port: u16,
    /// Proxy API key for /v1/* forwarding requests.
    pub proxy_key: String,
}

impl AppState {
    /// Returns the active proxy key for /v1/* forwarding requests.
    #[must_use]
    pub fn active_proxy_key(&self) -> String {
        self.server_handle
            .lock()
            .ok()
            .and_then(|lock| lock.as_ref().map(|es| es.proxy_key.clone()))
            .unwrap_or_else(|| self.proxy_key.clone())
    }
}
