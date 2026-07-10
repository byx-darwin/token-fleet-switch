# 项目合并实施计划：agent-proxy-rust 合并到 token-fleet-switch

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 将 agent-proxy-rust 完全合并到 token-fleet-switch，形成统一的代码库和进程模型

**Architecture:** 功能重组方案，创建 10 个新 crate（proxy-* 和 desktop-*），统一数据库 schema，将代理服务器嵌入 Tauri 应用

**Tech Stack:** Rust 2024, Tauri 2, SQLite, Axum, Tokio

## Global Constraints

- Rust 2024 edition，toolchain 1.96.0
- 禁止 `unsafe` 代码（`#![forbid(unsafe_code)]`）
- 禁止 `unwrap()`、`expect()`、`todo!()`
- 所有 public items 需要文档
- 使用 `thiserror` 定义错误类型
- 测试命名：`test_should_...`
- 使用 `tracing` 日志，禁止 `println!`

---

### Task 1: 创建新的 crate 结构骨架

**Files:**
- Create: `crates/proxy-core/Cargo.toml`
- Create: `crates/proxy-core/src/lib.rs`
- Create: `crates/proxy-storage/Cargo.toml`
- Create: `crates/proxy-storage/src/lib.rs`
- Create: `crates/proxy-router/Cargo.toml`
- Create: `crates/proxy-router/src/lib.rs`
- Create: `crates/proxy-bridge/Cargo.toml`
- Create: `crates/proxy-bridge/src/lib.rs`
- Create: `crates/proxy-compress/Cargo.toml`
- Create: `crates/proxy-compress/src/lib.rs`
- Create: `crates/proxy-cost/Cargo.toml`
- Create: `crates/proxy-cost/src/lib.rs`
- Create: `crates/proxy-resilience/Cargo.toml`
- Create: `crates/proxy-resilience/src/lib.rs`
- Create: `crates/desktop-core/Cargo.toml`
- Create: `crates/desktop-core/src/lib.rs`
- Create: `crates/desktop-config/Cargo.toml`
- Create: `crates/desktop-config/src/lib.rs`
- Modify: `Cargo.toml:1-70`

**Interfaces:**
- Consumes: 无（初始骨架）
- Produces: 10 个新 crate 的空壳结构

- [ ] **Step 1: 更新 workspace Cargo.toml**

修改根目录 `Cargo.toml`，添加新的 crate 到 workspace members：

```toml
[workspace]
members = [
    "crates/core",
    "crates/storage",
    "crates/agent-config",
    "crates/proxy-core",
    "crates/proxy-storage",
    "crates/proxy-router",
    "crates/proxy-bridge",
    "crates/proxy-compress",
    "crates/proxy-cost",
    "crates/proxy-resilience",
    "crates/desktop-core",
    "crates/desktop-config",
    "apps/desktop/src-tauri",
    "apps/server",
]
```

- [ ] **Step 2: 创建 proxy-core crate**

创建 `crates/proxy-core/Cargo.toml`：

```toml
[package]
name = "proxy-core"
description = "Core middleware trait, axum server engine, upstream forwarding, and auth for TokenFleet proxy"
version.workspace = true
authors.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
repository.workspace = true
homepage.workspace = true

[dependencies]
serde.workspace = true
serde_json.workspace = true
thiserror.workspace = true
tokio.workspace = true
tracing.workspace = true
async-trait.workspace = true
axum = { workspace = true }
```

创建 `crates/proxy-core/src/lib.rs`：

```rust
//! Core middleware trait and server engine for TokenFleet proxy.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(missing_debug_implementations)]

/// Proxy core error types.
pub mod error;

/// Middleware trait definition.
pub mod middleware;

/// Server engine.
pub mod server;

/// Authentication utilities.
pub mod auth;

/// Request extensions.
pub mod extensions;

/// Configuration types.
pub mod config;

/// Core types.
pub mod types;

pub use error::{Error, Result};
```

- [ ] **Step 3: 创建其他 proxy-* crate 骨架**

为每个 crate 创建 `Cargo.toml` 和 `src/lib.rs`，结构类似 `proxy-core`。

示例 `crates/proxy-storage/Cargo.toml`：

```toml
[package]
name = "proxy-storage"
description = "Backend-agnostic storage trait and SQLite implementation for TokenFleet proxy"
version.workspace = true
authors.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
repository.workspace = true
homepage.workspace = true

[dependencies]
proxy-core = { workspace = true }
async-trait.workspace = true
chrono.workspace = true
serde.workspace = true
serde_json.workspace = true
thiserror.workspace = true
rusqlite = { workspace = true }
```

示例 `crates/proxy-storage/src/lib.rs`：

```rust
//! Storage traits and SQLite implementation for TokenFleet proxy.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(missing_debug_implementations)]

/// Storage error types.
pub mod error;

/// Repository traits.
pub mod repository;

/// SQLite implementation.
pub mod sqlite;

/// Data types.
pub mod types;

pub use error::{Error, Result};
```

对其他 crate 重复此步骤：
- `proxy-router`
- `proxy-bridge`
- `proxy-compress`
- `proxy-cost`
- `proxy-resilience`

- [ ] **Step 4: 创建 desktop-* crate 骨架**

创建 `crates/desktop-core/Cargo.toml` 和 `crates/desktop-core/src/lib.rs`，类似上面的结构。

创建 `crates/desktop-config/Cargo.toml` 和 `crates/desktop-config/src/lib.rs`。

- [ ] **Step 5: 添加 workspace 依赖**

在根 `Cargo.toml` 的 `[workspace.dependencies]` 中添加新 crate：

```toml
# New proxy crates
proxy-core = { path = "crates/proxy-core" }
proxy-storage = { path = "crates/proxy-storage" }
proxy-router = { path = "crates/proxy-router" }
proxy-bridge = { path = "crates/proxy-bridge" }
proxy-compress = { path = "crates/proxy-compress" }
proxy-cost = { path = "crates/proxy-cost" }
proxy-resilience = { path = "crates/proxy-resilience" }

# New desktop crates
desktop-core = { path = "crates/desktop-core" }
desktop-config = { path = "crates/desktop-config" }
```

- [ ] **Step 6: 验证能编译**

运行：`cargo check`
预期：编译成功（虽然都是空 crate）

- [ ] **Step 7: 提交**

```bash
git add crates/ Cargo.toml
git commit -m "chore: create new crate structure skeleton"
```

---

### Task 2: 迁移 proxy-core 核心代码

**Files:**
- Copy: `../agent-proxy-rust/crates/core/src/*` → `crates/proxy-core/src/`
- Modify: `crates/proxy-core/src/lib.rs`
- Create: `crates/proxy-core/src/error.rs`
- Create: `crates/proxy-core/src/middleware.rs`
- Create: `crates/proxy-core/src/server.rs`
- Create: `crates/proxy-core/src/auth.rs`
- Create: `crates/proxy-core/src/extensions.rs`
- Create: `crates/proxy-core/src/config.rs`
- Create: `crates/proxy-core/src/types.rs`

**Interfaces:**
- Consumes: Task 1 的骨架
- Produces: `proxy-core` 完整实现

- [ ] **Step 1: 复制 agent-proxy-rust core 代码**

```bash
cp -r ../agent-proxy-rust/crates/core/src/* crates/proxy-core/src/
```

- [ ] **Step 2: 更新模块导出**

修改 `crates/proxy-core/src/lib.rs`，确保所有模块正确导出：

```rust
//! Core middleware trait and server engine for TokenFleet proxy.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(missing_debug_implementations)]

pub mod error;
pub mod middleware;
pub mod server;
pub mod auth;
pub mod extensions;
pub mod config;
pub mod types;
pub mod compression;
pub mod report;
pub mod testing;

pub use error::{Error, Result};
pub use middleware::Middleware;
pub use server::ProxyServer;
pub use config::ProxyConfig;
pub use types::*;
```

- [ ] **Step 3: 更新依赖导入**

修改所有源文件中的 `agent-proxy-rust-core` 引用为 `proxy-core`：

```bash
find crates/proxy-core/src -name "*.rs" -exec sed -i '' 's/agent-proxy-rust-core/proxy-core/g' {} \;
```

- [ ] **Step 4: 验证编译**

运行：`cargo check -p proxy-core`
预期：编译成功

- [ ] **Step 5: 运行测试**

运行：`cargo test -p proxy-core`
预期：所有测试通过

- [ ] **Step 6: 提交**

```bash
git add crates/proxy-core/
git commit -m "feat: migrate proxy-core from agent-proxy-rust"
```

---

### Task 3: 迁移 proxy-storage 代码

**Files:**
- Copy: `../agent-proxy-rust/crates/storage/src/*` → `crates/proxy-storage/src/`
- Copy: `../agent-proxy-rust/crates/storage-sqlite/src/*` → `crates/proxy-storage/src/sqlite/`
- Modify: `crates/proxy-storage/src/lib.rs`

**Interfaces:**
- Consumes: `proxy-core` 的类型
- Produces: `proxy-storage` 完整实现

- [ ] **Step 1: 复制 storage 代码**

```bash
cp -r ../agent-proxy-rust/crates/storage/src/* crates/proxy-storage/src/
mkdir -p crates/proxy-storage/src/sqlite
cp -r ../agent-proxy-rust/crates/storage-sqlite/src/* crates/proxy-storage/src/sqlite/
```

- [ ] **Step 2: 更新模块结构**

修改 `crates/proxy-storage/src/lib.rs`：

```rust
//! Storage traits and SQLite implementation for TokenFleet proxy.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(missing_debug_implementations)]

pub mod error;
pub mod repository;
pub mod sqlite;
pub mod types;

pub use error::{Error, Result};
pub use repository::*;
pub use types::*;
```

- [ ] **Step 3: 更新依赖导入**

```bash
find crates/proxy-storage/src -name "*.rs" -exec sed -i '' 's/agent-proxy-rust-storage/proxy-storage/g' {} \;
find crates/proxy-storage/src -name "*.rs" -exec sed -i '' 's/agent-proxy-rust-core/proxy-core/g' {} \;
```

- [ ] **Step 4: 验证编译**

运行：`cargo check -p proxy-storage`
预期：编译成功

- [ ] **Step 5: 运行测试**

运行：`cargo test -p proxy-storage`
预期：所有测试通过

- [ ] **Step 6: 提交**

```bash
git add crates/proxy-storage/
git commit -m "feat: migrate proxy-storage from agent-proxy-rust"
```

---

### Task 4: 迁移其他 proxy-* crate

**Files:**
- Copy: `../agent-proxy-rust/crates/model-router/src/*` → `crates/proxy-router/src/`
- Copy: `../agent-proxy-rust/crates/bridge/src/*` → `crates/proxy-bridge/src/`
- Copy: `../agent-proxy-rust/crates/compress/src/*` → `crates/proxy-compress/src/`
- Copy: `../agent-proxy-rust/crates/cost/src/*` → `crates/proxy-cost/src/`
- Copy: `../agent-proxy-rust/crates/resilience/src/*` → `crates/proxy-resilience/src/`

**Interfaces:**
- Consumes: `proxy-core` 和 `proxy-storage`
- Produces: 所有 proxy-* crate 完整实现

- [ ] **Step 1: 迁移 proxy-router**

```bash
cp -r ../agent-proxy-rust/crates/model-router/src/* crates/proxy-router/src/
find crates/proxy-router/src -name "*.rs" -exec sed -i '' 's/agent-proxy-rust-core/proxy-core/g' {} \;
find crates/proxy-router/src -name "*.rs" -exec sed -i '' 's/agent-proxy-rust-storage/proxy-storage/g' {} \;
find crates/proxy-router/src -name "*.rs" -exec sed -i '' 's/agent-proxy-rust-model-router/proxy-router/g' {} \;
```

验证：`cargo check -p proxy-router && cargo test -p proxy-router`

- [ ] **Step 2: 迁移 proxy-bridge**

```bash
cp -r ../agent-proxy-rust/crates/bridge/src/* crates/proxy-bridge/src/
find crates/proxy-bridge/src -name "*.rs" -exec sed -i '' 's/agent-proxy-rust-core/proxy-core/g' {} \;
find crates/proxy-bridge/src -name "*.rs" -exec sed -i '' 's/agent-proxy-rust-bridge/proxy-bridge/g' {} \;
```

验证：`cargo check -p proxy-bridge && cargo test -p proxy-bridge`

- [ ] **Step 3: 迁移 proxy-compress**

```bash
cp -r ../agent-proxy-rust/crates/compress/src/* crates/proxy-compress/src/
find crates/proxy-compress/src -name "*.rs" -exec sed -i '' 's/agent-proxy-rust-core/proxy-core/g' {} \;
find crates/proxy-compress/src -name "*.rs" -exec sed -i '' 's/agent-proxy-rust-compress/proxy-compress/g' {} \;
```

验证：`cargo check -p proxy-compress && cargo test -p proxy-compress`

- [ ] **Step 4: 迁移 proxy-cost**

```bash
cp -r ../agent-proxy-rust/crates/cost/src/* crates/proxy-cost/src/
find crates/proxy-cost/src -name "*.rs" -exec sed -i '' 's/agent-proxy-rust-core/proxy-core/g' {} \;
find crates/proxy-cost/src -name "*.rs" -exec sed -i '' 's/agent-proxy-rust-storage/proxy-storage/g' {} \;
find crates/proxy-cost/src -name "*.rs" -exec sed -i '' 's/agent-proxy-rust-cost/proxy-cost/g' {} \;
```

验证：`cargo check -p proxy-cost && cargo test -p proxy-cost`

- [ ] **Step 5: 迁移 proxy-resilience**

```bash
cp -r ../agent-proxy-rust/crates/resilience/src/* crates/proxy-resilience/src/
find crates/proxy-resilience/src -name "*.rs" -exec sed -i '' 's/agent-proxy-rust-core/proxy-core/g' {} \;
find crates/proxy-resilience/src -name "*.rs" -exec sed -i '' 's/agent-proxy-rust-resilience/proxy-resilience/g' {} \;
```

验证：`cargo check -p proxy-resilience && cargo test -p proxy-resilience`

- [ ] **Step 6: 提交所有迁移**

```bash
git add crates/proxy-router/ crates/proxy-bridge/ crates/proxy-compress/ crates/proxy-cost/ crates/proxy-resilience/
git commit -m "feat: migrate remaining proxy-* crates from agent-proxy-rust"
```

---

### Task 5: 重构 desktop-* crate

**Files:**
- Modify: `crates/desktop-core/src/lib.rs`
- Modify: `crates/desktop-config/src/lib.rs`
- Move: `crates/core/src/*` → `crates/desktop-core/src/`
- Move: `crates/agent-config/src/*` → `crates/desktop-config/src/`

**Interfaces:**
- Consumes: 现有 `core` 和 `agent-config` crate
- Produces: 重构后的 `desktop-core` 和 `desktop-config`

- [ ] **Step 1: 迁移 core 到 desktop-core**

```bash
cp -r crates/core/src/* crates/desktop-core/src/
find crates/desktop-core/src -name "*.rs" -exec sed -i '' 's/token-fleet-switch-core/desktop-core/g' {} \;
```

- [ ] **Step 2: 迁移 agent-config 到 desktop-config**

```bash
cp -r crates/agent-config/src/* crates/desktop-config/src/
find crates/desktop-config/src -name "*.rs" -exec sed -i '' 's/token-fleet-switch-agent-config/desktop-config/g' {} \;
```

- [ ] **Step 3: 更新依赖**

修改 `crates/desktop-core/Cargo.toml` 和 `crates/desktop-config/Cargo.toml`，添加对 proxy-* crate 的依赖。

- [ ] **Step 4: 验证编译**

运行：`cargo check`
预期：所有 crate 编译成功

- [ ] **Step 5: 运行所有测试**

运行：`cargo test`
预期：所有测试通过

- [ ] **Step 6: 提交**

```bash
git add crates/desktop-core/ crates/desktop-config/
git commit -m "feat: refactor desktop-core and desktop-config crates"
```

---

### Task 6: 更新数据库 schema

**Files:**
- Create: `crates/proxy-storage/src/sqlite/migrations.rs`
- Modify: `crates/proxy-storage/src/sqlite/mod.rs`

**Interfaces:**
- Consumes: 设计文档中的数据库 schema
- Produces: 新的统一数据库 schema

- [ ] **Step 1: 创建 migrations 模块**

创建 `crates/proxy-storage/src/sqlite/migrations.rs`，包含所有表的创建语句：

```rust
//! Database migrations for TokenFleet unified database.

use rusqlite::Connection;
use tracing::info;

/// Run all migrations.
pub fn run_migrations(conn: &Connection) -> Result<(), rusqlite::Error> {
    info!("Running database migrations");

    conn.execute_batch(
        r#"
        -- 厂商/供应商
        CREATE TABLE IF NOT EXISTS providers (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL UNIQUE,
            created_at INTEGER NOT NULL
        );

        -- 通道配置
        CREATE TABLE IF NOT EXISTS channels (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            url TEXT NOT NULL,
            api_key TEXT NOT NULL,
            protocol TEXT NOT NULL,
            protocols TEXT NOT NULL DEFAULT '[]',
            is_builtin BOOLEAN DEFAULT 0,
            enabled BOOLEAN DEFAULT 1,
            health_status TEXT NOT NULL DEFAULT 'Healthy',
            cooldown_until TEXT,
            consecutive_failures INTEGER NOT NULL DEFAULT 0,
            billing_type TEXT NOT NULL DEFAULT 'metered',
            monthly_quota INTEGER,
            quota_policy TEXT NOT NULL DEFAULT 'fallback',
            priority INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );

        -- 模型定义
        CREATE TABLE IF NOT EXISTS models (
            id TEXT PRIMARY KEY,
            provider_id TEXT NOT NULL REFERENCES providers(id),
            model_id TEXT NOT NULL UNIQUE,
            price_input REAL NOT NULL DEFAULT 0,
            price_output REAL NOT NULL DEFAULT 0,
            currency TEXT NOT NULL DEFAULT 'USD',
            context_window INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_models_provider ON models(provider_id);

        -- 通道-模型关联
        CREATE TABLE IF NOT EXISTS channel_models (
            channel_id TEXT NOT NULL REFERENCES channels(id),
            model_id TEXT NOT NULL REFERENCES models(id),
            is_enabled BOOLEAN DEFAULT 1,
            PRIMARY KEY (channel_id, model_id)
        );

        -- 模型映射
        CREATE TABLE IF NOT EXISTS model_mappings (
            id TEXT PRIMARY KEY,
            source_model TEXT NOT NULL,
            target_model TEXT NOT NULL,
            target_channel TEXT NOT NULL REFERENCES channels(id),
            priority INTEGER NOT NULL
        );

        -- 成本记录
        CREATE TABLE IF NOT EXISTS cost_records (
            id TEXT PRIMARY KEY,
            session_id TEXT,
            project TEXT,
            agent_name TEXT,
            model TEXT NOT NULL,
            downstream_model TEXT,
            channel_id TEXT,
            protocol TEXT,
            duration_ms INTEGER,
            is_streaming BOOLEAN DEFAULT 0,
            sse_event_count INTEGER DEFAULT 0,
            sse_was_interrupted BOOLEAN DEFAULT 0,
            sse_interrupt_reason TEXT,
            sse_ttft_ms INTEGER,
            input_tokens INTEGER NOT NULL,
            output_tokens INTEGER NOT NULL,
            cache_read_tokens INTEGER DEFAULT 0,
            cache_write_tokens INTEGER DEFAULT 0,
            compression_saved INTEGER DEFAULT 0,
            cost_input REAL DEFAULT 0,
            cost_output REAL DEFAULT 0,
            cost_cache_read REAL DEFAULT 0,
            cost_cache_write REAL DEFAULT 0,
            cost_total REAL NOT NULL,
            currency TEXT NOT NULL DEFAULT 'USD',
            created_at INTEGER NOT NULL
        );

        -- 代理配置
        CREATE TABLE IF NOT EXISTS agent_configs (
            id TEXT PRIMARY KEY,
            agent_name TEXT NOT NULL,
            config_type TEXT NOT NULL,
            config_data TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );

        -- 系统设置
        CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL,
            updated_at INTEGER NOT NULL
        );
        "#,
    )?;

    info!("Database migrations completed");
    Ok(())
}
```

- [ ] **Step 2: 集成到 SQLite 初始化**

修改 `crates/proxy-storage/src/sqlite/mod.rs`，在初始化时运行 migrations：

```rust
use rusqlite::Connection;
use std::path::Path;

/// Initialize database connection and run migrations.
pub fn init_database(path: &Path) -> Result<Connection, rusqlite::Error> {
    let conn = Connection::open(path)?;
    crate::sqlite::migrations::run_migrations(&conn)?;
    Ok(conn)
}
```

- [ ] **Step 3: 验证**

运行：`cargo test -p proxy-storage`
预期：测试通过，数据库能正确创建

- [ ] **Step 4: 提交**

```bash
git add crates/proxy-storage/src/sqlite/migrations.rs crates/proxy-storage/src/sqlite/mod.rs
git commit -m "feat: implement unified database schema"
```

---

### Task 7: 嵌入代理服务器到 Tauri 应用

**Files:**
- Modify: `apps/desktop/src-tauri/src/main.rs`
- Modify: `apps/desktop/src-tauri/src/lib.rs`
- Create: `apps/desktop/src-tauri/src/proxy.rs`

**Interfaces:**
- Consumes: `proxy-core` 和 `proxy-storage`
- Produces: Tauri 应用嵌入代理服务器

- [ ] **Step 1: 创建代理管理模块**

创建 `apps/desktop/src-tauri/src/proxy.rs`：

```rust
//! Proxy server management for Tauri application.

use proxy_core::{ProxyConfig, ProxyServer};
use proxy_storage::sqlite::init_database;
use std::sync::Arc;
use tauri::State;
use tokio::sync::Mutex;
use tracing::{info, error};

/// Application state containing proxy server.
pub struct AppState {
    pub proxy_server: Arc<Mutex<ProxyServer>>,
    pub config: AppConfig,
}

/// Application configuration.
pub struct AppConfig {
    pub proxy_port: u16,
    pub db_path: String,
}

// 数据库路径配置：
// - 开发环境: /Users/byx/.tokenfleet-ai-dev/token-fleet-switch/token-fleet.db
// - 正式环境: /Users/byx/.tokenfleet-ai/token-fleet-switch/token-fleet.db

/// Start the embedded proxy server.
#[tauri::command]
pub async fn start_proxy(state: State<'_, AppState>) -> Result<(), String> {
    let mut server = state.proxy_server.lock().await;
    if server.is_running() {
        info!("Proxy server already running");
        return Ok(());
    }

    let config = ProxyConfig {
        port: state.config.proxy_port,
        db_path: state.config.db_path.clone(),
    };

    server.start(config).await.map_err(|e| {
        error!("Failed to start proxy server: {}", e);
        e.to_string()
    })?;

    info!("Proxy server started on port {}", state.config.proxy_port);
    Ok(())
}

/// Stop the proxy server.
#[tauri::command]
pub async fn stop_proxy(state: State<'_, AppState>) -> Result<(), String> {
    let mut server = state.proxy_server.lock().await;
    server.stop().await.map_err(|e| e.to_string())?;
    info!("Proxy server stopped");
    Ok(())
}

/// Get proxy server status.
#[tauri::command]
pub async fn proxy_status(state: State<'_, AppState>) -> Result<ProxyStatus, String> {
    let server = state.proxy_server.lock().await;
    Ok(ProxyStatus {
        running: server.is_running(),
        port: server.port(),
    })
}

/// Proxy server status.
#[derive(serde::Serialize)]
pub struct ProxyStatus {
    pub running: bool,
    pub port: u16,
}
```

- [ ] **Step 2: 集成到 Tauri 应用**

修改 `apps/desktop/src-tauri/src/main.rs`：

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use desktop_tauri::proxy::{AppState, AppConfig, start_proxy, stop_proxy, proxy_status};
use proxy_core::ProxyServer;
use std::sync::Arc;
use tokio::sync::Mutex;

fn main() {
    // 数据库路径通过环境变量配置，默认为 ~/.tokenfleet-ai/token-fleet.db
    let db_path = std::env::var("TOKEN_FLEET_DB_PATH")
        .unwrap_or_else(|_| {
            let home = dirs::home_dir().expect("Failed to get home directory");
            home.join(".tokenfleet-ai").join("token-fleet.db").to_string_lossy().to_string()
        });

    let app_state = AppState {
        proxy_server: Arc::new(Mutex::new(ProxyServer::new())),
        config: AppConfig {
            proxy_port: 8787,
            db_path,
        },
    };

    tauri::Builder::default()
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            start_proxy,
            stop_proxy,
            proxy_status,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

- [ ] **Step 3: 验证**

运行：`cargo check -p desktop-tauri`
预期：编译成功

- [ ] **Step 4: 提交**

```bash
git add apps/desktop/src-tauri/src/
git commit -m "feat: embed proxy server into Tauri application"
```

---

### Task 8: 清理旧代码和依赖

**Files:**
- Delete: `crates/core/`
- Delete: `crates/agent-config/`
- Modify: `Cargo.toml`

**Interfaces:**
- Consumes: 所有前序任务
- Produces: 清理后的代码库

- [ ] **Step 1: 删除旧 crate 目录**

```bash
rm -rf crates/core/
rm -rf crates/agent-config/
```

- [ ] **Step 2: 更新 workspace Cargo.toml**

从 `[workspace.members]` 中移除 `crates/core` 和 `crates/agent-config`。

- [ ] **Step 3: 移除 git 依赖**

从 `Cargo.toml` 中移除所有 `agent-proxy-rust-*` 的 git 依赖。

- [ ] **Step 4: 验证**

运行：`cargo build`
预期：编译成功

运行：`cargo test`
预期：所有测试通过

- [ ] **Step 5: 提交**

```bash
git add -A
git commit -m "chore: remove old crates and git dependencies"
```

---

### Task 9: 更新文档和配置

**Files:**
- Modify: `README.md`
- Modify: `CLAUDE.md`
- Modify: `Makefile`

**Interfaces:**
- Consumes: 合并后的代码库
- Produces: 更新的文档

- [ ] **Step 1: 更新 README**

修改 `README.md`，说明代理服务器已嵌入，不再需要单独运行。

- [ ] **Step 2: 更新 CLAUDE.md**

更新 crate 列表和依赖说明。

- [ ] **Step 3: 更新 Makefile**

移除对旧 crate 的引用，添加新 crate 的构建目标。

- [ ] **Step 4: 提交**

```bash
git add README.md CLAUDE.md Makefile
git commit -m "docs: update documentation for merged codebase"
```

---

### Task 10: 最终验证和集成测试

**Files:**
- Create: `tests/integration_test.rs`

**Interfaces:**
- Consumes: 完整合并的代码库
- Produces: 集成测试

- [ ] **Step 1: 创建集成测试**

创建 `tests/integration_test.rs`，测试：
1. 数据库初始化
2. 代理服务器启动
3. 基本请求转发

- [ ] **Step 2: 运行完整测试**

```bash
cargo test --all
```

预期：所有测试通过

- [ ] **Step 3: 运行 clippy**

```bash
cargo clippy --all-targets --all-features -- -D warnings -W clippy::pedantic
```

预期：无警告

- [ ] **Step 4: 运行 fmt**

```bash
cargo fmt --check
```

预期：格式正确

- [ ] **Step 5: 提交**

```bash
git add tests/
git commit -m "test: add integration tests for merged codebase"
```

---

## 执行顺序

1. Task 1: 创建骨架（0.5 天）
2. Task 2-4: 迁移 proxy-* crate（2-3 天）
3. Task 5: 重构 desktop-* crate（1 天）
4. Task 6: 更新数据库 schema（1 天）
5. Task 7: 嵌入代理服务器（1 天）
6. Task 8: 清理旧代码（0.5 天）
7. Task 9: 更新文档（0.5 天）
8. Task 10: 最终验证（1 天）

**总计：** 7-9 天
