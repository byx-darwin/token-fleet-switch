# IPC 架构改造设计：去掉 HTTP 管理层 + 统一数据库

**日期：** 2026-07-13
**状态：** 草案

---

## 1. 当前问题

### 1.1 架构问题

```
React 前端
  │ Tauri IPC
  ▼
Tauri 命令层 (commands/*.rs)
  │ HTTP localhost:11837 + admin_key 认证
  ▼
嵌入式 Axum Server
  ├─ /admin/* 管理 API → state.storage → agent-proxy.db (代理 DB)
  │                    → local_pool    → token-fleet-switch.db (桌面 DB)
  └─ /v1/*  LLM 代理转发 (保留)
```

### 1.2 读写分离 bug

| 操作 | 写路径 | 读路径 | 结果 |
|------|--------|--------|------|
| 添加厂商 | `POST /admin/providers` → `local_pool` → **桌面 DB** | `GET /admin/providers` → `state.storage` → **代理 DB** | 写入成功但列表看不到 |
| 添加模型 | `POST /admin/models` → `local_pool` → **桌面 DB** | `GET /admin/models` → `state.storage` → **代理 DB** | 同上 |

### 1.3 双数据库 Schema 差异

两套 migration 在同一个数据库名但不同文件上创建了同名表：

| 表 | 桌面 DB (TEXT ts) | 代理 DB (INTEGER ts) | 冲突 |
|----|-------------------|---------------------|------|
| providers | id + name + created_at TEXT | id + name + created_at INTEGER | 时间戳类型 |
| models | 同上 | 同上 | 同上 |
| channels | 有 api_key_ref, base_url | 有 api_key, force_protocol | 列不兼容 |
| channel_models | upstream_name, protocols, price... | 只有 channel_id + model_id + is_enabled | 完全不同的表 |
| cost_records | 简化版 | 完整版 20+ 列 | 列数不同 |
| agent_configs | agent_type + project_path... | agent_name + config_type... | 完全不同 |

---

## 2. 目标架构

```
React 前端
  │ Tauri IPC
  ▼
Tauri 命令层 ──→ Arc<dyn Storage> ──→ token-fleet-switch.db (单一数据库)
                      │
                      │ (同一个 Storage 实例)
                      ▼
               嵌入式 Axum Server
                 └─ /v1/* LLM 代理转发 (保留)
                    middleware: compress → alias → route → bridge → cost
```

---

## 3. 核心决策

| 决策 | 选择 | 理由 |
|------|------|------|
| 数据库 | 单一 `token-fleet-switch.db` | 消除读写分离 |
| 通信 | IPC 直接调用 Storage trait | 去掉同进程 HTTP 开销 |
| Admin 层 | 完全删除 admin.rs + admin_client.rs + admin_auth.rs | 不再需要 |
| Migration | 全部合并到 V1 | 无历史用户，不需要增量迁移 |
| 时间戳 | 统一为 TEXT (RFC3339) | 桌面端不变，代理端改 row parser |
| Storage trait | 扩展 provider/model 写入方法 | 统一 CRUD 入口 |

---

## 4. Migration 合并方案

将所有表统一到 `crates/proxy-storage/migrations/001_init.sql`：

```sql
-- 来源: 代理 V1 (001_init.sql) + 代理 V2 (002_model_aliases.sql) + 代理 V3 + 桌面 V1/V5/V6

-- providers: created_at 改为 TEXT
CREATE TABLE IF NOT EXISTS providers (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL
);

-- models: created_at 改为 TEXT
CREATE TABLE IF NOT EXISTS models (
    id TEXT PRIMARY KEY,
    provider_id TEXT NOT NULL REFERENCES providers(id) ON DELETE CASCADE,
    client_name TEXT NOT NULL UNIQUE,
    price_input REAL NOT NULL DEFAULT 0,
    price_output REAL NOT NULL DEFAULT 0,
    currency TEXT NOT NULL DEFAULT 'USD',
    context_window INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

-- channels: 合并两套列
CREATE TABLE IF NOT EXISTS channels (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    -- 桌面列
    api_key_ref TEXT NOT NULL DEFAULT '',
    base_url TEXT NOT NULL DEFAULT '',
    -- 代理列
    api_key TEXT NOT NULL DEFAULT '',
    is_builtin BOOLEAN DEFAULT 0,
    updated_at TEXT NOT NULL DEFAULT '',
    force_protocol TEXT,
    -- 共享列
    protocol TEXT NOT NULL,
    protocols TEXT NOT NULL DEFAULT '[]',
    enabled BOOLEAN DEFAULT 1,
    created_at TEXT NOT NULL,
    health_status TEXT NOT NULL DEFAULT 'Healthy',
    cooldown_until TEXT,
    consecutive_failures INTEGER NOT NULL DEFAULT 0,
    billing_type TEXT NOT NULL DEFAULT 'metered',
    monthly_quota INTEGER,
    quota_policy TEXT NOT NULL DEFAULT 'fallback',
    priority INTEGER NOT NULL DEFAULT 0
);

-- model_mappings: 代理原样
CREATE TABLE IF NOT EXISTS model_mappings (...);

-- model_aliases: 代理 V2
CREATE TABLE IF NOT EXISTS model_aliases (...);

-- channel_models: 桌面完整版 + is_enabled
CREATE TABLE IF NOT EXISTS channel_models (
    channel_id TEXT NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
    model_id TEXT NOT NULL REFERENCES models(id) ON DELETE CASCADE,
    upstream_name TEXT NOT NULL DEFAULT '',
    protocols TEXT NOT NULL DEFAULT '[]',
    price_input REAL NOT NULL DEFAULT 0,
    price_output REAL NOT NULL DEFAULT 0,
    currency TEXT NOT NULL DEFAULT 'USD',
    is_enabled BOOLEAN DEFAULT 1,
    PRIMARY KEY (channel_id, model_id)
);

-- cost_records: 代理完整版
-- cost_records_daily: 代理原样
-- switch_logs: 代理原样
-- auth_keys: 代理原样
-- subscription_fees: 代理原样
-- seed_metadata: 代理原样
-- agent_configs: 桌面 schema
-- sessions + sessions_fts + triggers: 桌面 schema
-- settings: 桌面 schema
```

桌面 `crates/storage/src/migrations.rs` 精简为只创建 sessions/settings 等桌面独有表（或全部移除，因为已合并到代理 migration）。

---

## 5. SqliteStorage 改造

### 5.1 新增 from_pool()

```rust
impl SqliteStorage {
    pub fn from_pool(pool: Pool<SqliteConnectionManager>) -> Self {
        Self { pool }
    }
}
```

### 5.2 row parser 改为读 TEXT 时间戳

```rust
// 改前 (读 INTEGER)
created_at: row.get::<_, i64>(2).map_or_else(|_| String::new(), |ts| {
    DateTime::from_timestamp(ts, 0).map_or_else(
        || { warn!(...); String::new() },
        |dt| dt.to_rfc3339(),
    )
})

// 改后 (读 TEXT)
created_at: row.get::<_, String>(2).unwrap_or_default()
```

Provider/Model 的 `created_at` 字段已经是 `String` 类型，下游无需改动。

---

## 6. Storage trait 扩展

```rust
#[async_trait]
pub trait Storage: Send + Sync + Debug {
    // 现有方法...
    async fn list_providers(&self) -> Result<Vec<Provider>, Error>;
    async fn get_provider(&self, id: &str) -> Result<Option<Provider>, Error>;

    // 新增 provider 写入
    async fn create_provider(&self, name: &str) -> Result<Provider, Error>;
    async fn update_provider(&self, id: &str, name: &str) -> Result<Provider, Error>;
    async fn delete_provider(&self, id: &str) -> Result<(), Error>;

    // 现有 model 读取...
    // 新增 model 写入
    async fn create_model(&self, input: CreateModelInput) -> Result<Model, Error>;
    async fn update_model(&self, id: &str, input: UpdateModelInput) -> Result<Model, Error>;
    async fn delete_model(&self, id: &str) -> Result<(), Error>;

    // channels, mappings, cost, aliases... (已有)
}
```

---

## 7. AppState 改造

```rust
pub struct AppState {
    pub db: Arc<Pool<SqliteConnectionManager>>,     // 保留
    pub storage: Arc<dyn proxy_storage::Storage>,    // 新增
    pub channels_swap: Arc<ArcSwap<Vec<ResolvedChannel>>>, // 新增
    pub port: u16,                                   // 保留
    pub proxy_key: String,                           // 保留
    pub server_handle: Arc<Mutex<Option<EmbeddedServer>>>, // 保留
    pub agent_manager: AgentManager,                 // 保留
    pub scanner: SessionScanner,                     // 保留
    // 删除: admin_base_url, admin_key, http, data_cache
}
```

---

## 8. embedded_server 简化

```rust
// 改前
pub async fn start_embedded_server(
    db_path: &Path, port: u16, admin_key: String,
    local_pool: Arc<Pool<SqliteConnectionManager>>,
) -> Result<EmbeddedServer>

// 改后
pub async fn start_embedded_server(
    db_dir: &Path,   // 仅用于 proxy-key 文件
    port: u16,
    storage: Arc<dyn Storage>,
) -> Result<EmbeddedServer>
```

EmbeddedServer 结构体去掉 `admin_key`，新增 `channels_swap`。不再合并 admin router，只返回 proxy router。

---

## 9. Tauri 命令改造（27 个 HTTP → Storage）

| 文件 | 命令数 | 改动 |
|------|--------|------|
| channel.rs | ~20 | provider/model/channel/mapping CRUD → `state.storage.xxx()` |
| cost.rs | ~5 | cost query → `state.storage.query_cost_records()` |
| config.rs | ~4 | alias CRUD → `state.storage.list_model_aliases()` |
| dashboard.rs | ~2 | cost/swtich_logs → `state.storage.xxx()` |
| system.rs | ~1 | proxy_status → `state.storage.health_check()` |

Channel/mapping mutation 后调 `reload_channels_from_storage()` 热重载。

---

## 10. 文件操作

### 删除
- `admin.rs`, `admin_client.rs`, `admin_auth.rs`
- `tests/admin_provider_model.rs`

### 修改
- `embedded_server.rs` — 去 admin 路由
- `app.rs` — 改初始化，删 `resolve_proxy_db_path()`
- `state.rs` — AppState 加减字段
- `proxy.rs` — 删 `resolve_proxy_db_path()`
- `lib.rs` — 删模块声明
- `commands/*.rs` — HTTP → Storage

---

## 11. 验证

1. `cargo build --workspace`
2. `cargo test --workspace`
3. `cargo clippy --all-targets --all-features -- -D warnings -W clippy::pedantic`
4. 添加厂商 → 列表刷新正常
5. LLM 代理转发正常
