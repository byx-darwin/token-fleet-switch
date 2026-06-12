# Git Dependency 集成方案

## 概述

将 `agent-proxy-rust` 的 axum server 通过 Cargo git dependency 嵌入 `token-fleet-switch` 桌面应用，废弃独立 sidecar
进程模式，实现单进程、单二进制部署。

## 当前架构（模式1：独立进程）

```
┌─────────────────────┐         HTTP localhost:11837        ┌──────────────────────┐
│  TokenFleet Switch   │ ──────────────────────────────────→ │  agent-proxy-rust     │
│  (Tauri GUI)         │                                     │  (独立 axum server)   │
│                      │                                     │                      │
│  sidecar.rs (400行)  │ ← 进程管理: spawn/health/restart    │  /admin/* API         │
│  6级二进制查找链      │                                     │  代理中间件栈          │
│  远程下载回退         │                                     │  agent-proxy.db       │
└─────────────────────┘                                     └──────────────────────┘
     token-fleet-switch.db                                      agent-proxy.db
```

### 问题

- 两个二进制、两个进程 → 部署复杂
- 400 行进程管理代码（health check、cooldown、restart）
- 6 级路径查找链
- GitHub Releases 下载 → 国内慢
- 两个独立 DB 文件

## 目标架构（模式2：git dependency）

```
┌─────────────────────────────────────────────┐
│  TokenFleet Switch (Tauri GUI)              │
│                                             │
│  ┌───────────────────────────────────────┐  │
│  │  axum server (tokio::spawn)           │  │
│  │  - /admin/* API                       │  │
│  │  - 代理中间件栈                        │  │
│  │  - 监听 127.0.0.1:11837               │  │
│  └───────────────────────────────────────┘  │
│                                             │
│  Cargo.toml:                                │
│    agent-proxy-rust-core = { git = "..." }   │
│    agent-proxy-rust-storage = { git = "..." }│
│    agent-proxy-rust-storage-sqlite = {...}   │
│    agent-proxy-rust-resilience = { git="..." }│
│    agent-proxy-rust-cost = { git = "..." }   │
│    agent-proxy-rust-model-router = {...}     │
│    agent-proxy-rust-bridge = { git = "..." } │
│    agent-proxy-rust-compress = { git = "..." }│
└─────────────────────────────────────────────┘
```

## Cargo.toml 配置

```toml
# token-fleet-switch/Cargo.toml

[workspace.dependencies]
# agent-proxy-rust crates — 通过 git dependency 嵌入
agent-proxy-rust-core = { git = "https://github.com/TokenFleet-AI/agent-proxy-rust", tag = "v1.0.0" }
agent-proxy-rust-storage = { git = "https://github.com/TokenFleet-AI/agent-proxy-rust", tag = "v1.0.0" }
agent-proxy-rust-storage-sqlite = { git = "https://github.com/TokenFleet-AI/agent-proxy-rust", tag = "v1.0.0" }
agent-proxy-rust-resilience = { git = "https://github.com/TokenFleet-AI/agent-proxy-rust", tag = "v1.0.0" }
agent-proxy-rust-cost = { git = "https://github.com/TokenFleet-AI/agent-proxy-rust", tag = "v1.0.0" }
agent-proxy-rust-model-router = { git = "https://github.com/TokenFleet-AI/agent-proxy-rust", tag = "v1.0.0" }
agent-proxy-rust-bridge = { git = "https://github.com/TokenFleet-AI/agent-proxy-rust", tag = "v1.0.0" }
agent-proxy-rust-compress = { git = "https://github.com/TokenFleet-AI/agent-proxy-rust", tag = "v1.0.0" }
```

## 代码改动

### 新增：`apps/desktop/src-tauri/src/embedded_server.rs`

```rust
//! 嵌入式 axum server — 替代独立 sidecar 进程。
//!
//! 在 Tauri 应用内通过 tokio::spawn 启动，监听 127.0.0.1:11837。

use std::sync::Arc;

use agent_proxy_rust_core::{AgentProxyBuilder, ProxyConfig};
use agent_proxy_rust_storage::Storage;
use agent_proxy_rust_storage_sqlite::SqliteStorage;
use agent_proxy_rust_cost::CostMiddleware;
use agent_proxy_rust_model_router::ModelRouterMiddleware;
use agent_proxy_rust_bridge::BridgeMiddleware;
use agent_proxy_rust_compress::CompressMiddleware;

/// 构建并启动嵌入式 axum server。
///
/// 返回一个 `tokio::task::JoinHandle`，调用方可以 `.abort()` 来停止。
pub async fn start_embedded_server(
    db_path: &std::path::Path,
    admin_key: &str,
) -> anyhow::Result<tokio::task::JoinHandle<()>> {
    let db_storage = SqliteStorage::new(db_path)?;
    db_storage.migrate().await?;

    let storage: Arc<dyn Storage> = Arc::new(db_storage.clone());
    let model_router = ModelRouterMiddleware::from_storage(storage.clone()).await?;

    let health_map = Arc::clone(model_router.health_map());
    let api_key_map = Arc::clone(model_router.api_key_map());
    let channels_swap = model_router.channels_swap();

    let compress = CompressMiddleware::new();
    let compress_enabled = compress.enabled_flag();

    // admin API routes（从 agent-proxy-rust 的 admin 模块导入）
    // 注意：需要 agent-proxy-rust 把 admin 模块发布为 library crate 或
    // 直接在这里构造 axum Router。
    let admin = build_admin_routes(
        storage.clone(),
        Some(admin_key.to_string()),
        health_map,
        api_key_map,
        compress_enabled,
        channels_swap,
    );

    let cost_middleware = Arc::new(CostMiddleware::new(storage.clone(), "switch-gui".to_string()));

    let config = ProxyConfig {
        listen: "127.0.0.1:11837".parse()?,
        ..Default::default()
    };

    let proxy = AgentProxyBuilder::default()
        .config(config)
        .cost_recorder(cost_middleware)
        .middleware(compress)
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
```

### 修改：`lib.rs` — Tauri setup

```rust
// 废弃 resolve_sidecar_binary() 和 6 级查找链
// 废弃 sidecar.rs 的 SidecarManager
// 替换为：

.setup(|app| {
    // ... DB 初始化 ...

    // 启动嵌入式 server
    let db_path = db_dir.join("agent-proxy.db");
    let admin_key = "token-fleet-switch-dev-key".to_string();
    let server_handle = tokio::spawn(async move {
        embedded_server::start_embedded_server(&db_path, &admin_key).await
    });

    app.manage(AppState {
        // ...
        server_handle: Arc::new(Mutex::new(Some(server_handle))),
        // 废弃: sidecar, health_monitor_cancel, admin_base_url
    });
})
```

### 删除

- `sidecar.rs` — 整个文件（400行），进程管理代码全部废弃
- `resolve_sidecar_binary()` — 6 级查找链
- `target_triple()` — 仅 sidecar 使用
- `download_sidecar_binary` Tauri command — 不需要下载了
- `SidecarConfig` / `SidecarManager` / `SidecarHealth` / `SidecarAction`

### 简化后保留

- `start_proxy` / `stop_proxy` Tauri commands → 改为控制 `server_handle`
- `get_proxy_status` → 检查 axum server 是否存活
- `admin_client.rs` → 不变（仍通过 HTTP localhost 通信）
- Admin API DTO 类型 → 不变

## 关键设计决策

### 1. admin 路由集成方式

**问题**：`agent-proxy-rust/apps/server/src/admin.rs` 是 binary crate 内部的模块，不能直接 `use`。

**选项**：

| 选项 | 做法 | 改动量 |
|------|------|--------|
| A. 发布 admin 为 library | agent-proxy-rust 新增 `crates/admin-api`，暴露 `admin_routes()` | agent-proxy-rust 需发新 crate |
| B. 在 switch 侧重建 admin routes | 复制 1190 行 admin.rs，用 switch 的 repo 层替换 | 改动大，维护两份 |
| C. 保持 HTTP 调用 | admin API 仍通过 HTTP localhost 调（axum server 在进程内） | **零改动** |

**推荐 C**。axum server 虽然在同一进程，但仍通过 HTTP localhost 通信。好处：
- admin API 不需要任何改动
- `admin_client.rs` 完全复用
- 外部 Agent 仍可通过 localhost:11837 使用代理

### 2. 数据库

**现状**：两个独立 DB
- `token-fleet-switch.db` — 配置（providers, channels, models, settings）
- `agent-proxy.db` — 运行数据（switch_logs, cost_records, sessions）

**决策**：保持两个 DB 文件。原因：
- schema 职责不同，合并不带来价值
- agent-proxy-rust 的 migration/seeding 逻辑独立维护
- 每个 DB 各自管理自己的生命周期

### 3. 通信模式

```
┌───────────────────────────────────────────┐
│           同一个进程内                      │
│                                           │
│  Tauri GUI ──HTTP localhost──→ axum server │
│  (React)       127.0.0.1:11837   (tokio)  │
│                                           │
│  外部 Agent ──HTTP localhost──→ axum server │
│  (Claude等)    127.0.0.1:11837             │
└───────────────────────────────────────────┘
```

- 进程内通信：HTTP localhost（零开销，不经过网卡）
- 外部通信：同上（保持兼容）
- 不需要 admin_key（仅进程内），但可保留用于外部调用

## 风险与缓解

| 风险 | 缓解 |
|------|------|
| axum server panic 导致 GUI 崩溃 | `tokio::spawn` 隔离，panic 不传播。加 `catch_unwind` |
| agent-proxy-rust 版本升级不兼容 | `Cargo.toml` 锁定 tag，CI 验证编译通过 |
| `cargo build` 首次拉取 git dep 慢 | CI 缓存 `~/.cargo/git/` |
| git dep 在国内访问 GitHub 慢 | 同当前 tokenless 下载问题。配置 `net.git-fetch-with-cli = true` 使用 SSH 或 mirror |

## 对比总结

| | 模式1（当前） | 模式2（git dep） |
|---|---|---|
| 二进制数 | 2 | 1 |
| 进程数 | 2 | 1 |
| 进程管理代码 | 400 行 sidecar.rs | 0 行（废弃） |
| 部署 | 下载 server binary | `cargo build` 自动 |
| 国内下载 | GitHub Releases 慢 | 仅首次 build（有缓存） |
| agent-proxy-rust 源码 | 不在仓库中 | `~/.cargo/git/` (cargo 管理) |
| 版本升级 | 改 GitHub URL/tag | 改 Cargo.toml tag |
| admin API | HTTP localhost | HTTP localhost（不变） |
| DB | 两个文件 | 两个文件（不变） |
| admin_client.rs | 现有代码 | **完全复用** |
| 外部 Agent 兼容 | ✅ | ✅（仍监听 127.0.0.1:11837） |
| build-sidecar Makefile | 需要 | 废弃（cargo 自动） |

## 实施步骤

1. agent-proxy-rust 仓库不需要任何改动
2. `Cargo.toml` 添加 8 个 git dependency
3. 新增 `embedded_server.rs`（~70 行）
4. 修改 `lib.rs` setup：用 `tokio::spawn` 替代 SidecarManager
5. 删除 `sidecar.rs`
6. 删除 `resolve_sidecar_binary()`、`target_triple()`
7. 简化 `start_proxy` / `stop_proxy` 命令
8. 删除 `download_sidecar_binary` 命令
9. `cargo build` 验证
10. 代码净减少 ~350 行
