//! 嵌入式 axum server — 替代独立 sidecar 进程。
//!
//! 在 Tauri 应用内通过 `tokio::spawn` 启动，监听 `127.0.0.1:11837`。
//! 将 `agent-proxy-rust` 的代理中间件栈和 admin API 合并为单一 axum 应用，
//! 实现单进程、单二进制部署。

use std::sync::Arc;

use agent_proxy_rust_bridge::BridgeMiddleware;
use agent_proxy_rust_compress::CompressMiddleware;
use agent_proxy_rust_core::{AgentProxyBuilder, ProxyConfig, middleware::ModelAliasMiddleware};
use agent_proxy_rust_cost::CostMiddleware;
use agent_proxy_rust_model_router::ModelRouterMiddleware;
use agent_proxy_rust_storage::{SeedManager, Storage};
use agent_proxy_rust_storage_sqlite::SqliteStorage;

use crate::{admin::admin_routes, admin_auth::resolve_admin_key};

/// 构建并启动嵌入式 axum server。
///
/// 在 `127.0.0.1:11837` 上监听，合并代理中间件栈和 admin API 路由。
/// 返回一个 `tokio::task::JoinHandle`，调用方可以 `.abort()` 来停止。
///
/// # Errors
///
/// 当数据库初始化、中间件构建或端口绑定失败时返回错误。
pub async fn start_embedded_server(
    db_path: &std::path::Path,
) -> anyhow::Result<tokio::task::JoinHandle<()>> {
    if let Some(parent) = db_path.parent() {
        #[allow(
            clippy::disallowed_methods,
            reason = "DB directory creation is a necessary side effect"
        )]
        std::fs::create_dir_all(parent)?;
    }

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

    let admin_key = resolve_admin_key();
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
    );

    tracing::info!("embedded proxy admin key: {admin_key}");

    let config = ProxyConfig {
        listen: "127.0.0.1:11837".parse()?,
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
    let listener = tokio::net::TcpListener::bind("127.0.0.1:11837").await?;

    let handle = tokio::spawn(async move {
        tracing::info!("embedded proxy server listening on 127.0.0.1:11837");
        if let Err(e) = axum::serve(listener, app).await {
            tracing::error!("embedded proxy server exited: {e}");
        }
    });

    Ok(handle)
}
