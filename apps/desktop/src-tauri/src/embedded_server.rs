//! 嵌入式 axum server — 替代独立 sidecar 进程。
//!
//! 在 Tauri 应用内通过 `tokio::spawn` 启动，监听 `127.0.0.1:{port}`。
//! 端口由 `TOKENFLEET_PROXY_PORT` 环境变量控制，默认 `11837`。
//! 将 `agent-proxy-rust` 的代理中间件栈和 admin API 合并为单一 axum 应用，
//! 实现单进程、单二进制部署。
//!
//! 启动时自动生成两组随机密钥：
//! - `x-admin-key` — 保护 `/admin/*` 管理接口
//! - `x-api-key`  — 保护 `/v1/*` 代理转发接口

use std::{collections::HashMap, sync::Arc};

use agent_proxy_rust_bridge::BridgeMiddleware;
use agent_proxy_rust_compress::CompressMiddleware;
use agent_proxy_rust_core::{
    AgentProxyBuilder, ProxyConfig, config::AuthKeyEntry, middleware::ModelAliasMiddleware,
};
use agent_proxy_rust_cost::CostMiddleware;
use agent_proxy_rust_model_router::ModelRouterMiddleware;
use agent_proxy_rust_storage::{SeedManager, Storage};
use agent_proxy_rust_storage_sqlite::SqliteStorage;
use r2d2::Pool;
use r2d2_sqlite::SqliteConnectionManager;

use crate::admin::admin_routes;

/// 嵌入式服务器的启动结果。
#[derive(Debug)]
pub struct EmbeddedServer {
    /// axum 服务任务的句柄，`.abort()` 可停止。
    pub handle: tokio::task::JoinHandle<()>,
    /// 随机生成的 admin key，用于 `x-admin-key` 头访问 `/admin/*`。
    pub admin_key: String,
    /// 随机生成的代理 key，用于 `x-api-key` 头访问 `/v1/*`。
    pub proxy_key: String,
}

/// 生成一个 32 字节的随机 hex 字符串。
#[must_use]
pub fn generate_key() -> String {
    use std::fmt::Write;
    let mut key = String::with_capacity(64);
    for _ in 0..32 {
        write!(key, "{:02x}", rand::random::<u8>()).expect("write to String is infallible");
    }
    key
}

/// Key file name stored alongside the proxy database.
const PROXY_KEY_FILE: &str = ".proxy-key";

/// Reads the persisted proxy key, or generates and persists a new one.
///
/// Key file is stored next to `agent-proxy.db` with `0o600` permissions.
#[must_use]
pub fn load_or_create_proxy_key(db_dir: &std::path::Path) -> String {
    let key_path = db_dir.join(PROXY_KEY_FILE);

    // Try to read existing key
    if let Ok(key) = std::fs::read_to_string(&key_path) {
        let key = key.trim().to_string();
        if !key.is_empty() {
            eprintln!("[proxy-key] reusing stored key");
            return key;
        }
    }

    // Generate new key and persist
    let key = generate_key();
    if let Err(e) = std::fs::write(&key_path, &key) {
        eprintln!("[proxy-key] failed to persist key: {e}");
    } else {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&key_path, std::fs::Permissions::from_mode(0o600));
        }
        eprintln!("[proxy-key] generated and stored new key");
    }
    key
}

/// 构建并启动嵌入式 axum server。
///
/// 在 `127.0.0.1:{port}` 上监听，合并代理中间件栈和 admin API 路由。
/// `port` 由调用方从 `TOKENFLEET_PROXY_PORT` 环境变量读取后传入，默认 `11837`。
///
/// # Errors
///
/// 当数据库初始化、中间件构建或端口绑定失败时返回错误。
pub async fn start_embedded_server(
    db_path: &std::path::Path,
    port: u16,
    admin_key: String,
    local_pool: Arc<Pool<SqliteConnectionManager>>,
) -> anyhow::Result<EmbeddedServer> {
    let db_dir = db_path.parent().unwrap_or(std::path::Path::new("."));
    if db_dir != std::path::Path::new(".") {
        #[allow(
            clippy::disallowed_methods,
            reason = "DB directory creation is a necessary side effect"
        )]
        std::fs::create_dir_all(db_dir)?;
    }

    // ── 使用传入的密钥 ───────────────────────────────────────────
    let proxy_key = load_or_create_proxy_key(db_dir);

    eprintln!("╔══════════════════════════════════════════════════════════╗");
    eprintln!("║  嵌入式代理密钥 (Embedded Proxy Keys)                   ║");
    eprintln!("╠══════════════════════════════════════════════════════════╣");
    eprintln!("║  x-admin-key: {admin_key:<44}║");
    if proxy_key.len() == 64 {
        eprintln!("║  x-api-key:   {proxy_key:<44}║");
    } else {
        eprintln!("║  x-api-key:   {proxy_key:<44} (stored) ║");
    }
    eprintln!("╚══════════════════════════════════════════════════════════╝");

    let db_storage = SqliteStorage::new(db_path)?;
    db_storage.migrate().await?;
    match db_storage.seed_init().await {
        Ok(status) => tracing::info!(
            version = status.local_version,
            source = %status.source,
            "seed data initialized"
        ),
        Err(e) => {
            tracing::warn!(error = %e, "seed data initialization failed, continuing with DB schema only");
        }
    }

    let storage: Arc<dyn Storage> = Arc::new(db_storage.clone());
    let seed: Arc<dyn SeedManager> = Arc::new(db_storage);
    let model_router = ModelRouterMiddleware::from_storage(storage.clone()).await?;

    let health_map = Arc::clone(model_router.health_map());
    let api_key_map = Arc::clone(model_router.api_key_map());
    let channels_swap = model_router.channels_swap();

    let compress = CompressMiddleware::new();
    let compress_enabled = compress.enabled_flag();

    let admin = admin_routes(
        storage.clone(),
        seed,
        Some(admin_key.clone()),
        health_map,
        api_key_map,
        compress_enabled,
        channels_swap,
        local_pool,
    );

    let listen_addr = proxy_listen_addr(port);
    let config = ProxyConfig {
        listen: listen_addr,
        proxy_auth_keys: HashMap::from([(
            proxy_key.clone(),
            AuthKeyEntry {
                role: "proxy".into(),
            },
        )]),
        ..Default::default()
    };

    let cost_middleware = Arc::new(CostMiddleware::new(
        storage.clone(),
        "switch-gui".to_string(),
    ));

    // Build model alias map from DB (only enabled aliases)
    let aliases = storage.list_model_aliases().await.unwrap_or_default();
    let alias_map: std::collections::HashMap<String, String> = aliases
        .into_iter()
        .filter(|a| a.enabled)
        .map(|a| (a.alias_name, a.target_model))
        .collect();
    let model_alias = ModelAliasMiddleware::new(alias_map);

    let proxy = AgentProxyBuilder::default()
        .config(config)
        .cost_recorder(cost_middleware)
        .middleware(compress)
        .middleware(model_alias)
        .middleware(model_router)
        .middleware(BridgeMiddleware::new())
        .build()?
        .into_router()?;

    let app = admin.merge(proxy);
    let listener = tokio::net::TcpListener::bind(listen_addr).await?;

    let handle = tokio::spawn(async move {
        tracing::info!("embedded proxy server listening on {listen_addr}");
        if let Err(e) = axum::serve(listener, app).await {
            tracing::error!("embedded proxy server exited: {e}");
        }
    });

    Ok(EmbeddedServer {
        handle,
        admin_key,
        proxy_key,
    })
}

/// Parses port into a loopback `SocketAddr` for binding the embedded proxy server.
///
/// # Panics
///
/// Panics only if `port` is combined with the loopback address into an
/// unparsable socket address, which cannot happen for valid `u16` values.
#[must_use]
pub fn proxy_listen_addr(port: u16) -> std::net::SocketAddr {
    format!("127.0.0.1:{port}")
        .parse()
        .expect("127.0.0.1:{port} is always a valid SocketAddr for u16")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_should_build_default_port_address() {
        let addr = proxy_listen_addr(11837);
        assert_eq!(addr.ip().to_string(), "127.0.0.1");
        assert_eq!(addr.port(), 11837);
    }

    #[test]
    fn test_should_build_isolated_dev_port_address() {
        let addr = proxy_listen_addr(11838);
        assert_eq!(addr.port(), 11838);
        assert!(addr.ip().is_loopback());
    }

    #[test]
    fn test_should_build_custom_port_address() {
        let addr = proxy_listen_addr(9999);
        assert_eq!(addr.port(), 9999);
        assert_eq!(addr.to_string(), "127.0.0.1:9999");
    }
}
