//! `TokenFleet` Switch Desktop — Tauri 2 application entry point.
//!
//! The proxy server is embedded via [`token_fleet_switch_desktop::proxy`].
//! Database path resolution follows the `TOKEN_FLEET_DB_PATH` environment
//! variable (default: `~/.tokenfleet-ai/token-fleet-switch/agent-proxy.db`).
//!
//! Full application setup (state management, command registration,
//! auto-start of the embedded proxy) is delegated to
//! [`token_fleet_switch_desktop::run`].

#![forbid(unsafe_code)]

fn main() {
    // Database path is resolved inside `run()` via `TOKEN_FLEET_DB_PATH`
    // environment variable, with a fallback to the default location.
    // See [`token_fleet_switch_desktop::proxy::resolve_proxy_db_path`].
    token_fleet_switch_desktop::run();
}
