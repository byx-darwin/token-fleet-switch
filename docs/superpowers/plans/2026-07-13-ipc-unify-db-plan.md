# IPC 架构改造 + 统一数据库 实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 消除 HTTP Admin API 层，Tauri 命令直接调用 Storage trait，统一为单一 token-fleet-switch.db。

**Architecture:** Tauri 命令层通过 `Arc<dyn Storage>` 直接操作数据库，嵌入式代理只保留 `/v1/*` LLM 转发路由。所有 migration 合并到 `proxy-storage/migrations/001_init.sql` V1。

**Tech Stack:** Rust 2024, SQLite (rusqlite + r2d2), Axum, Tauri 2, proxy-storage trait

## Global Constraints

- Rust 2024 edition, pinned toolchain in `rust-toolchain.toml`
- `cargo clippy --all-targets --all-features -- -D warnings -W clippy::pedantic` 零警告
- `cargo build --workspace` 编译通过
- `cargo test --workspace` 全部通过
- 不改前端代码（invoke.ts 返回类型保持兼容）
- 保留 `/v1/*` LLM 代理转发功能

---

## File Structure

| 文件 | 操作 | 职责 |
|------|------|------|
| `crates/proxy-storage/migrations/001_init.sql` | 重写 | 所有表的统一 schema |
| `crates/proxy-storage/migrations/002_model_aliases.sql` | 删除 | 合并到 001_init.sql |
| `crates/proxy-storage/src/sqlite/migrations.rs` | 简化 | 只运行 V1 |
| `crates/proxy-storage/src/sqlite/mod.rs` | 修改 | 加 from_pool()、改 row parser、实现 provider/model 写 |
| `crates/proxy-storage/src/repository.rs` | 修改 | 扩展 Storage trait 加 provider/model 写入方法 |
| `crates/storage/src/migrations.rs` | 修改 | 删除重复表（providers/models/channels/cost_records/switch_logs/channel_models），只保留 sessions/settings/agent_configs |
| `apps/desktop/src-tauri/src/state.rs` | 修改 | AppState 加减字段 |
| `apps/desktop/src-tauri/src/commands/channel.rs` | 修改 | HTTP → Storage trait |
| `apps/desktop/src-tauri/src/commands/cost.rs` | 修改 | HTTP → Storage trait |
| `apps/desktop/src-tauri/src/commands/config.rs` | 修改 | HTTP → Storage trait |
| `apps/desktop/src-tauri/src/commands/dashboard.rs` | 修改 | HTTP → Storage trait |
| `apps/desktop/src-tauri/src/commands/system.rs` | 修改 | HTTP → Storage trait |
| `apps/desktop/src-tauri/src/embedded_server.rs` | 修改 | 去 admin 路由，简化签名 |
| `apps/desktop/src-tauri/src/app.rs` | 修改 | 改初始化流程 |
| `apps/desktop/src-tauri/src/proxy.rs` | 修改 | 删 resolve_proxy_db_path() |
| `apps/desktop/src-tauri/src/lib.rs` | 修改 | 删 admin 模块声明 |
| `apps/desktop/src-tauri/src/admin.rs` | **删除** | |
| `apps/desktop/src-tauri/src/admin_client.rs` | **删除** | |
| `apps/desktop/src-tauri/src/admin_auth.rs` | **删除** | |
| `apps/desktop/src-tauri/tests/admin_provider_model.rs` | **删除** | |

---

### Task 1: 合并所有 migration 到 V1

**Files:**
- Create: `crates/proxy-storage/migrations/001_init.sql` (重写)
- Delete: `crates/proxy-storage/migrations/002_model_aliases.sql`
- Modify: `crates/proxy-storage/src/sqlite/migrations.rs`

**Interfaces:**
- Produces: 统一 `providers`, `models`, `channels` (TEXT created_at + merged columns), `model_mappings`, `model_aliases`, `cost_records`, `cost_records_daily`, `switch_logs`, `auth_keys`, `subscription_fees`, `seed_metadata`, `channel_models` (完整版 + is_enabled), `agent_configs` (桌面 schema), `sessions` (含 FTS5), `settings`

- [ ] **Step 1: 写新的 001_init.sql**

将所有表的 CREATE TABLE 合并到一个文件。关键 schema：

```sql
PRAGMA journal_mode=WAL;
PRAGMA busy_timeout=5000;
PRAGMA foreign_keys=ON;

-- providers: TEXT created_at
CREATE TABLE IF NOT EXISTS providers (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL
);

-- models: TEXT created_at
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
CREATE INDEX IF NOT EXISTS idx_models_provider ON models(provider_id);

-- channels: 两套列合并
CREATE TABLE IF NOT EXISTS channels (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    api_key_ref TEXT NOT NULL DEFAULT '',
    base_url TEXT NOT NULL DEFAULT '',
    api_key TEXT NOT NULL DEFAULT '',
    protocol TEXT NOT NULL,
    protocols TEXT NOT NULL DEFAULT '[]',
    is_builtin BOOLEAN DEFAULT 0,
    enabled BOOLEAN DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT '',
    health_status TEXT NOT NULL DEFAULT 'Healthy',
    cooldown_until TEXT,
    consecutive_failures INTEGER NOT NULL DEFAULT 0,
    billing_type TEXT NOT NULL DEFAULT 'metered',
    monthly_quota INTEGER,
    quota_policy TEXT NOT NULL DEFAULT 'fallback',
    priority INTEGER NOT NULL DEFAULT 0,
    force_protocol TEXT
);
CREATE INDEX IF NOT EXISTS idx_channels_health ON channels(enabled, health_status);

-- model_mappings
CREATE TABLE IF NOT EXISTS model_mappings (
    id TEXT PRIMARY KEY,
    channel_id TEXT NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
    client_name TEXT NOT NULL,
    upstream_name TEXT NOT NULL,
    billing TEXT NOT NULL,
    pricing_json TEXT NOT NULL,
    weight INTEGER DEFAULT 100,
    enabled BOOLEAN DEFAULT 1,
    protocols TEXT NOT NULL DEFAULT '[]'
);
CREATE INDEX IF NOT EXISTS idx_mappings_channel ON model_mappings(channel_id);

-- model_aliases (from V2)
CREATE TABLE IF NOT EXISTS model_aliases (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    alias_name TEXT NOT NULL UNIQUE,
    target_model TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_model_aliases_alias_name ON model_aliases(alias_name);
CREATE INDEX IF NOT EXISTS idx_model_aliases_enabled ON model_aliases(enabled);

-- Seed aliases
INSERT OR IGNORE INTO model_aliases (alias_name, target_model) VALUES ('gpt-5.5', '');
INSERT OR IGNORE INTO model_aliases (alias_name, target_model) VALUES ('gpt-5.4', '');
INSERT OR IGNORE INTO model_aliases (alias_name, target_model) VALUES ('gpt-5.4-mini', '');
INSERT OR IGNORE INTO model_aliases (alias_name, target_model) VALUES ('gpt-5.3-codex', '');
INSERT OR IGNORE INTO model_aliases (alias_name, target_model) VALUES ('gpt-5.2', '');

-- cost_records (代理完整版, 保留所有列)
CREATE TABLE IF NOT EXISTS cost_records (
    id TEXT PRIMARY KEY,
    channel_id TEXT NOT NULL DEFAULT '',
    upstream_channel TEXT NOT NULL DEFAULT '',
    upstream_model TEXT NOT NULL DEFAULT '',
    request_time_ms INTEGER NOT NULL DEFAULT 0,
    project TEXT NOT NULL DEFAULT '',
    user_id TEXT NOT NULL DEFAULT '',
    agent_type TEXT NOT NULL DEFAULT '',
    input_tokens INTEGER NOT NULL DEFAULT 0,
    output_tokens INTEGER NOT NULL DEFAULT 0,
    cache_write_tokens INTEGER NOT NULL DEFAULT 0,
    cache_read_tokens INTEGER NOT NULL DEFAULT 0,
    thinking_tokens INTEGER NOT NULL DEFAULT 0,
    cost REAL NOT NULL DEFAULT 0.0,
    schema_saved_tokens INTEGER NOT NULL DEFAULT 0,
    response_saved_tokens INTEGER NOT NULL DEFAULT 0,
    rtk_saved_tokens INTEGER NOT NULL DEFAULT 0,
    pre_compress_tokens INTEGER NOT NULL DEFAULT 0,
    post_compress_tokens INTEGER NOT NULL DEFAULT 0,
    compression_tokens_saved INTEGER NOT NULL DEFAULT 0,
    unit TEXT NOT NULL DEFAULT 'USD',
    pricing_snapshot_json TEXT NOT NULL DEFAULT '',
    timestamp TEXT NOT NULL,
    session_id TEXT,
    before_tokens INTEGER NOT NULL DEFAULT 0,
    after_tokens INTEGER NOT NULL DEFAULT 0,
    tokens_saved INTEGER NOT NULL DEFAULT 0,
    compression_breakdown_json TEXT NOT NULL DEFAULT '[]'
);
CREATE INDEX IF NOT EXISTS idx_cost_records_channel ON cost_records(channel_id);
CREATE INDEX IF NOT EXISTS idx_cost_records_project ON cost_records(project);
CREATE INDEX IF NOT EXISTS idx_cost_records_user ON cost_records(user_id);
CREATE INDEX IF NOT EXISTS idx_cost_records_time ON cost_records(timestamp);
CREATE INDEX IF NOT EXISTS idx_cost_session ON cost_records(session_id);

-- cost_records_daily
CREATE TABLE IF NOT EXISTS cost_records_daily (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    date TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    project TEXT NOT NULL,
    agent_type TEXT NOT NULL,
    total_input_tokens INTEGER NOT NULL,
    total_output_tokens INTEGER NOT NULL,
    total_cache_write_tokens INTEGER NOT NULL,
    total_cache_read_tokens INTEGER NOT NULL,
    total_thinking_tokens INTEGER NOT NULL,
    total_cost REAL NOT NULL,
    total_compression_tokens_saved INTEGER NOT NULL,
    request_count INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_cost_daily_date ON cost_records_daily(date);

-- switch_logs
CREATE TABLE IF NOT EXISTS switch_logs (
    id TEXT PRIMARY KEY,
    from_channel_id TEXT NOT NULL,
    to_channel_id TEXT NOT NULL,
    reason TEXT NOT NULL,
    cost_record_id TEXT,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_switch_logs_time ON switch_logs(created_at);

-- auth_keys
CREATE TABLE IF NOT EXISTS auth_keys (
    key_hash TEXT PRIMARY KEY,
    role TEXT NOT NULL,
    agent_type TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    last_used_at INTEGER,
    revoked INTEGER DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_auth_keys_role ON auth_keys(role);

-- subscription_fees
CREATE TABLE IF NOT EXISTS subscription_fees (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    channel_name TEXT NOT NULL,
    month TEXT NOT NULL,
    monthly_price REAL NOT NULL,
    currency TEXT NOT NULL DEFAULT 'USD'
);
CREATE INDEX IF NOT EXISTS idx_sub_fees_channel_month ON subscription_fees(channel_name, month);

-- seed_metadata
CREATE TABLE IF NOT EXISTS seed_metadata (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
INSERT OR IGNORE INTO seed_metadata (key, value, updated_at) VALUES
    ('version', '0', strftime('%s', 'now')),
    ('source', 'pending', strftime('%s', 'now'));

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

-- agent_configs: 桌面 schema
CREATE TABLE IF NOT EXISTS agent_configs (
    id TEXT PRIMARY KEY,
    agent_type TEXT NOT NULL,
    project_path TEXT NOT NULL DEFAULT '',
    hooks_installed INTEGER NOT NULL DEFAULT 0,
    model_mapping TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL,
    UNIQUE(agent_type, project_path)
);

-- sessions + FTS5
CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY,
    agent_type TEXT NOT NULL,
    external_id TEXT NOT NULL,
    title TEXT NOT NULL DEFAULT '',
    project_path TEXT NOT NULL DEFAULT '',
    file_path TEXT NOT NULL DEFAULT '',
    message_count INTEGER NOT NULL DEFAULT 0,
    last_active_at TEXT NOT NULL,
    summary TEXT NOT NULL DEFAULT '',
    total_tokens INTEGER NOT NULL DEFAULT 0,
    tags TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_sessions_agent ON sessions(agent_type, last_active_at);
CREATE VIRTUAL TABLE IF NOT EXISTS sessions_fts USING fts5(title, summary, content='sessions', content_rowid='rowid');

CREATE TRIGGER IF NOT EXISTS sessions_fts_ai AFTER INSERT ON sessions BEGIN
    INSERT INTO sessions_fts(rowid, title, summary) VALUES (new.rowid, new.title, new.summary);
END;
CREATE TRIGGER IF NOT EXISTS sessions_fts_ad AFTER DELETE ON sessions BEGIN
    INSERT INTO sessions_fts(sessions_fts, rowid, title, summary) VALUES('delete', old.rowid, old.title, old.summary);
END;
CREATE TRIGGER IF NOT EXISTS sessions_fts_au AFTER UPDATE ON sessions BEGIN
    INSERT INTO sessions_fts(sessions_fts, rowid, title, summary) VALUES('delete', old.rowid, old.title, old.summary);
    INSERT INTO sessions_fts(rowid, title, summary) VALUES (new.rowid, new.title, new.summary);
END;

-- settings
CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);
```

- [ ] **Step 2: 删除 002_model_aliases.sql**

```bash
rm crates/proxy-storage/migrations/002_model_aliases.sql
```

- [ ] **Step 3: 简化 migrations.rs 只运行 V1**

Replace `crates/proxy-storage/src/sqlite/migrations.rs`:

```rust
//! Database migrations for TokenFleet unified database.
//! V1 creates all tables in a single migration.

use rusqlite::Connection;
use tracing::info;

const MIGRATION_V1: &str = include_str!("../../migrations/001_init.sql");

/// Run all migrations based on the current `user_version` pragma.
pub fn run_migrations(conn: &Connection) -> Result<(), rusqlite::Error> {
    let version: i64 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap_or(0);

    info!(version, "checking pending database migrations");

    if version < 1 {
        conn.execute_batch(MIGRATION_V1)?;
    }

    conn.pragma_update(None, "user_version", 1)?;
    info!("All database migrations up to date");
    Ok(())
}
```

- [ ] **Step 4: 编译验证**

```bash
cargo build -p proxy-storage 2>&1
```

Expected: 编译通过

- [ ] **Step 5: Commit**

```bash
git add crates/proxy-storage/migrations/001_init.sql crates/proxy-storage/src/sqlite/migrations.rs
git rm crates/proxy-storage/migrations/002_model_aliases.sql
git commit -m "refactor(proxy-storage): merge V1+V2+V3 migrations into single V1 with unified schema"
```

---

### Task 2: SqliteStorage 改造 — from_pool() + row parser + provider/model 写入

**Files:**
- Modify: `crates/proxy-storage/src/sqlite/mod.rs`
- Modify: `crates/proxy-storage/src/repository.rs`

**Interfaces:**
- Consumes: Task 1 的统一 schema (TEXT created_at)
- Produces: `SqliteStorage::from_pool(pool) -> Self`, 修正的 row parser, `create_provider/update_provider/delete_provider/create_model/update_model/delete_model`

- [ ] **Step 1: 加 from_pool() 构造函数**

In `crates/proxy-storage/src/sqlite/mod.rs`, after `new_in_memory()` (line 79):

```rust
/// Wraps an existing `r2d2` pool. The caller is responsible for
/// opening the file, setting pragmas, and running migrations.
#[must_use]
pub fn from_pool(pool: Pool<SqliteConnectionManager>) -> Self {
    debug!("SQLite storage wrapping existing pool");
    Self { pool }
}
```

- [ ] **Step 2: 改 provider row parser — 读 TEXT created_at**

In `crates/proxy-storage/src/sqlite/mod.rs`, `list_providers` row closure (line 139-155):

```rust
// 改前: row.get::<_, i64>(2).map_or_else(...)
// 改后:
Ok(Provider {
    id: row.get(0)?,
    name: row.get(1)?,
    created_at: row.get::<_, String>(2).unwrap_or_default(),
})
```

Same pattern in `get_provider` row closure (line 177-194).

- [ ] **Step 3: 改 model row parser — 读 TEXT created_at**

In `list_models` and `get_model` row closures:

```rust
// 改前:
created_at: row.get::<_, i64>(7).map(|ts| { ... }).unwrap_or_default(),

// 改后:
created_at: row.get::<_, String>(7).unwrap_or_default(),
```

- [ ] **Step 4: 扩展 Storage trait**

In `crates/proxy-storage/src/repository.rs`, add after `get_provider`:

```rust
/// Create a new provider.
async fn create_provider(&self, name: &str) -> Result<Provider, Error>;

/// Update a provider's name.
async fn update_provider(&self, id: &str, name: &str) -> Result<Provider, Error>;

/// Delete a provider by ID.
async fn delete_provider(&self, id: &str) -> Result<(), Error>;
```

After `get_model`:

```rust
/// Input for creating a new model.
async fn create_model(&self, provider_id: &str, client_name: &str) -> Result<Model, Error>;

/// Update model fields.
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
```

- [ ] **Step 5: 实现 provider 写入方法**

In `crates/proxy-storage/src/sqlite/mod.rs`, add to `impl Storage for SqliteStorage`:

```rust
async fn create_provider(&self, name: &str) -> Result<Provider, Error> {
    let id = uuid::Uuid::now_v7().to_string();
    let created_at = chrono::Utc::now().to_rfc3339();
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(Error::InvalidInput("provider name must not be empty".into()));
    }
    let pool = self.get_pool();
    let id_clone = id.clone();
    let name_clone = name.clone();
    let created_at_clone = created_at.clone();
    tokio::task::spawn_blocking(move || {
        let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
        conn.execute(
            "INSERT INTO providers (id, name, created_at) VALUES (?1, ?2, ?3)",
            params![id_clone, name_clone, created_at_clone],
        ).map_err(|e| Error::Backend(e.to_string()))?;
        Ok(())
    }).await.map_err(|e| Error::Backend(format!("join error: {e}")))??;
    Ok(Provider { id, name, created_at })
}

async fn update_provider(&self, id: &str, name: &str) -> Result<Provider, Error> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(Error::InvalidInput("provider name must not be empty".into()));
    }
    let pool = self.get_pool();
    let id_owned = id.to_string();
    let name_clone = name.clone();
    tokio::task::spawn_blocking(move || {
        let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
        let affected = conn.execute(
            "UPDATE providers SET name=?1 WHERE id=?2",
            params![name_clone, id_owned],
        ).map_err(|e| Error::Backend(e.to_string()))?;
        if affected == 0 {
            return Err(Error::NotFound(format!("provider not found: {id_owned}")));
        }
        Ok(())
    }).await.map_err(|e| Error::Backend(format!("join error: {e}")))??;
    self.get_provider(id).await?.ok_or_else(|| Error::NotFound(format!("provider not found: {id}")))
}

async fn delete_provider(&self, id: &str) -> Result<(), Error> {
    let pool = self.get_pool();
    let id_owned = id.to_string();
    tokio::task::spawn_blocking(move || {
        let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
        conn.execute("DELETE FROM providers WHERE id=?1", params![id_owned])
            .map_err(|e| Error::Backend(e.to_string()))?;
        Ok(())
    }).await.map_err(|e| Error::Backend(format!("join error: {e}")))?
}
```

- [ ] **Step 6: 实现 model 写入方法**

```rust
async fn create_model(&self, provider_id: &str, client_name: &str) -> Result<Model, Error> {
    let id = uuid::Uuid::now_v7().to_string();
    let created_at = chrono::Utc::now().to_rfc3339();
    let client_name = client_name.trim().to_string();
    if client_name.is_empty() {
        return Err(Error::InvalidInput("client_name must not be empty".into()));
    }
    let pool = self.get_pool();
    let id_clone = id.clone();
    let provider_id_owned = provider_id.to_string();
    let client_name_clone = client_name.clone();
    let created_at_clone = created_at.clone();
    tokio::task::spawn_blocking(move || {
        let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
        conn.execute(
            "INSERT INTO models (id, provider_id, client_name, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![id_clone, provider_id_owned, client_name_clone, created_at_clone],
        ).map_err(|e| Error::Backend(e.to_string()))?;
        Ok(())
    }).await.map_err(|e| Error::Backend(format!("join error: {e}")))??;
    Ok(Model {
        id,
        provider_id: provider_id.to_string(),
        client_name,
        price_input: 0.0,
        price_output: 0.0,
        currency: "USD".into(),
        context_window: 0,
        created_at,
        channel_count: 0,
    })
}

async fn update_model(&self, id: &str, client_name: Option<&str>, price_input: Option<f64>, price_output: Option<f64>, currency: Option<&str>, context_window: Option<u64>) -> Result<Model, Error> {
    let mut sets: Vec<String> = Vec::new();
    let mut params: Vec<Box<dyn rusqlite::types::ToSql>> = Vec::new();
    if let Some(v) = client_name {
        sets.push("client_name = ?".into());
        params.push(Box::new(v.to_string()));
    }
    if let Some(v) = price_input {
        sets.push("price_input = ?".into());
        params.push(Box::new(v));
    }
    if let Some(v) = price_output {
        sets.push("price_output = ?".into());
        params.push(Box::new(v));
    }
    if let Some(v) = currency {
        sets.push("currency = ?".into());
        params.push(Box::new(v.to_string()));
    }
    if let Some(v) = context_window {
        sets.push("context_window = ?".into());
        params.push(Box::new(v as i64));
    }
    if sets.is_empty() {
        return self.get_model(id).await?.ok_or_else(|| Error::NotFound(format!("model not found: {id}")));
    }
    params.push(Box::new(id.to_string()));
    let sql = format!("UPDATE models SET {} WHERE id = ?", sets.join(", "));
    let pool = self.get_pool();
    tokio::task::spawn_blocking(move || {
        let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
        conn.execute(&sql, rusqlite::params_from_iter(params.iter()))
            .map_err(|e| Error::Backend(e.to_string()))?;
        Ok(())
    }).await.map_err(|e| Error::Backend(format!("join error: {e}")))??;
    self.get_model(id).await?.ok_or_else(|| Error::NotFound(format!("model not found: {id}")))
}

async fn delete_model(&self, id: &str) -> Result<(), Error> {
    let pool = self.get_pool();
    let id_owned = id.to_string();
    tokio::task::spawn_blocking(move || {
        let conn = pool.get().map_err(|e| Error::Connection(e.to_string()))?;
        conn.execute("DELETE FROM models WHERE id=?1", params![id_owned])
            .map_err(|e| Error::Backend(e.to_string()))?;
        Ok(())
    }).await.map_err(|e| Error::Backend(format!("join error: {e}")))?
}
```

- [ ] **Step 7: 编译验证**

```bash
cargo build -p proxy-storage 2>&1
```

- [ ] **Step 8: Commit**

```bash
git add crates/proxy-storage/src/sqlite/mod.rs crates/proxy-storage/src/repository.rs
git commit -m "feat(proxy-storage): add from_pool(), TEXT row parsers, provider/model write methods"
```

---

### Task 3: 精简桌面 migration

**Files:**
- Modify: `crates/storage/src/migrations.rs`

- [ ] **Step 1: 删除与代理 migration 重复的表**

`MIGRATIONS[0]` 中删除 `providers`, `models`, `channels`, `channel_models`, `cost_records`, `switch_logs` 的 CREATE TABLE。只保留：

```rust
const MIGRATIONS: &[&str] = &[
    // V1: Desktop-only tables (shared tables are in proxy-storage V1)
    "CREATE TABLE IF NOT EXISTS agent_configs (
        id TEXT PRIMARY KEY, agent_type TEXT NOT NULL, project_path TEXT NOT NULL DEFAULT '',
        hooks_installed INTEGER NOT NULL DEFAULT 0,
        model_mapping TEXT NOT NULL DEFAULT '[]', created_at TEXT NOT NULL,
        UNIQUE(agent_type, project_path)
    );
    CREATE TABLE IF NOT EXISTS sessions (
        id TEXT PRIMARY KEY, agent_type TEXT NOT NULL, external_id TEXT NOT NULL,
        title TEXT NOT NULL DEFAULT '', project_path TEXT NOT NULL DEFAULT '',
        file_path TEXT NOT NULL DEFAULT '', message_count INTEGER NOT NULL DEFAULT 0,
        last_active_at TEXT NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_sessions_agent ON sessions(agent_type, last_active_at);
    CREATE VIRTUAL TABLE IF NOT EXISTS sessions_fts USING fts5(title, content='sessions', content_rowid='rowid');
    ",
    // V5: sessions 扩展列 + FTS5 重建
    "ALTER TABLE sessions ADD COLUMN summary TEXT NOT NULL DEFAULT '';
    ALTER TABLE sessions ADD COLUMN total_tokens INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE sessions ADD COLUMN tags TEXT NOT NULL DEFAULT '[]';
    ALTER TABLE sessions ADD COLUMN created_at TEXT NOT NULL DEFAULT (datetime('now'));
    DROP TABLE IF EXISTS sessions_fts;
    CREATE VIRTUAL TABLE IF NOT EXISTS sessions_fts USING fts5(title, summary, content='sessions', content_rowid='rowid');
    INSERT INTO sessions_fts(sessions_fts) VALUES('rebuild');
    CREATE TRIGGER IF NOT EXISTS sessions_fts_ai AFTER INSERT ON sessions BEGIN
        INSERT INTO sessions_fts(rowid, title, summary) VALUES (new.rowid, new.title, new.summary);
    END;
    CREATE TRIGGER IF NOT EXISTS sessions_fts_ad AFTER DELETE ON sessions BEGIN
        INSERT INTO sessions_fts(sessions_fts, rowid, title, summary) VALUES('delete', old.rowid, old.title, old.summary);
    END;
    CREATE TRIGGER IF NOT EXISTS sessions_fts_au AFTER UPDATE ON sessions BEGIN
        INSERT INTO sessions_fts(sessions_fts, rowid, title, summary) VALUES('delete', old.rowid, old.title, old.summary);
        INSERT INTO sessions_fts(rowid, title, summary) VALUES (new.rowid, new.title, new.summary);
    END;
    ",
    // V6: Settings
    "CREATE TABLE IF NOT EXISTS settings (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL DEFAULT '',
        updated_at TEXT NOT NULL DEFAULT (datetime('now'))
    );",
];
```

注意：V1 中的 `settings` 也去掉了（已在代理 migration 中创建），V6 的 settings 因为 `IF NOT EXISTS` 会跳过。

- [ ] **Step 2: 编译验证**

```bash
cargo build -p token-fleet-switch-storage 2>&1
```

- [ ] **Step 3: Commit**

```bash
git add crates/storage/src/migrations.rs
git commit -m "refactor(storage): remove duplicate table creation, proxy-storage V1 handles shared tables"
```

---

### Task 4: AppState 改造

**Files:**
- Modify: `apps/desktop/src-tauri/src/state.rs`

- [ ] **Step 1: 重写 AppState**

```rust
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
pub struct AppState {
    /// SQLite connection pool.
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
```

删除: `admin_base_url`, `admin_key`, `http`, `data_cache` 字段，`DataCache` 结构体，`active_admin_key()` 方法。

- [ ] **Step 2: 编译**

```bash
cargo build -p token-fleet-switch-desktop 2>&1
```

Expected: 大量编译错误（commands 还在引用旧字段）— 属于预期，Task 5-6 会修复。

- [ ] **Step 3: Commit**

```bash
git add apps/desktop/src-tauri/src/state.rs
git commit -m "refactor(state): replace HTTP admin fields with Storage trait and channels_swap"
```

---

### Task 5: Tauri 命令改造 — channel.rs

**Files:**
- Modify: `apps/desktop/src-tauri/src/commands/channel.rs`

**Pattern for all read commands:**

```rust
// 改前
pub async fn list_providers(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    if let Some(cached) = state.data_cache.get_providers_json() { return Ok(cached); }
    let url = format!("{}/admin/providers", state.admin_base_url);
    let resp = state.http.get(&url).header("x-admin-key", &state.active_admin_key()).send().await?;
    let body: serde_json::Value = resp.json().await?;
    state.data_cache.set_providers_json(body.clone());
    Ok(body)
}

// 改后
#[tauri::command]
pub async fn list_providers(state: State<'_, AppState>) -> Result<Vec<serde_json::Value>, String> {
    let providers = state.storage.list_providers().await.map_err(|e| e.to_string())?;
    Ok(providers.iter().map(|p| serde_json::json!({
        "id": p.id,
        "name": p.name,
        "createdAt": p.created_at,
    })).collect())
}
```

**Pattern for mutation commands (带 channel reload):**

```rust
#[tauri::command]
pub async fn create_channel(
    name: String, base_url: String, api_key: Option<String>,
    protocol: String, protocols: Option<String>, billing_type: String,
    priority: u32, monthly_quota: Option<u64>, quota_policy: Option<String>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let channel = Channel {
        id: uuid::Uuid::now_v7().to_string(),
        name: name.trim().to_string(),
        api_key: secrecy::SecretString::new(api_key.unwrap_or_default().into_boxed_str()),
        // ... 其他字段
        created_at: chrono::Utc::now().timestamp(),
        updated_at: chrono::Utc::now().timestamp(),
    };
    state.storage.upsert_channel(&channel).await.map_err(|e| e.to_string())?;
    // 热重载
    proxy_router::reload_channels_from_storage(
        state.storage.as_ref(), &state.channels_swap
    ).await.map_err(|e| format!("reload: {e}"))?;
    // 返回创建的 channel
    // ...
}
```

具体需要改造的命令（完整列表见设计文档 Section 9）。

- [ ] **Step 1: 改造所有 20 个命令**

逐个改造，确保返回格式与前端 `invoke.ts` 的类型兼容。

- [ ] **Step 2: 编译**

```bash
cargo build -p token-fleet-switch-desktop 2>&1
```

- [ ] **Step 3: Commit**

```bash
git add apps/desktop/src-tauri/src/commands/channel.rs
git commit -m "refactor(commands): rewrite channel.rs from HTTP admin API to Storage trait"
```

---

### Task 6: Tauri 命令改造 — cost.rs, config.rs, dashboard.rs, system.rs

**Files:**
- Modify: `apps/desktop/src-tauri/src/commands/cost.rs`
- Modify: `apps/desktop/src-tauri/src/commands/config.rs`
- Modify: `apps/desktop/src-tauri/src/commands/dashboard.rs`
- Modify: `apps/desktop/src-tauri/src/commands/system.rs`

同样的模式 — 所有 `state.http.xxx()` + `state.admin_base_url` 替换为 `state.storage.xxx()`。

- [ ] **Step 1: cost.rs — 改 ~5 个命令**

- [ ] **Step 2: config.rs — 改 ~4 个命令**

- [ ] **Step 3: dashboard.rs — 改 ~2 个命令**

- [ ] **Step 4: system.rs — 改 proxy_status**

```rust
// 改前
let resp = state.http.get(format!("{}/admin/health", state.admin_base_url))
    .header("x-admin-key", &state.active_admin_key()).send().await?;

// 改后
let healthy = state.storage.health_check().await.unwrap_or(false);
let channels = state.storage.list_channels(None).await.unwrap_or_default();
```

- [ ] **Step 5: 编译通过**

```bash
cargo build -p token-fleet-switch-desktop 2>&1
```

- [ ] **Step 6: Commit**

```bash
git add apps/desktop/src-tauri/src/commands/
git commit -m "refactor(commands): rewrite cost/config/dashboard/system from HTTP to Storage trait"
```

---

### Task 7: 简化 embedded_server.rs

**Files:**
- Modify: `apps/desktop/src-tauri/src/embedded_server.rs`

- [ ] **Step 1: 改签名，去掉 admin 参数**

```rust
pub async fn start_embedded_server(
    db_dir: &std::path::Path,
    port: u16,
    storage: Arc<dyn Storage>,
) -> anyhow::Result<EmbeddedServer> {
    let proxy_key = load_or_create_proxy_key(db_dir);
    // ... log proxy_key ...

    let model_router = ModelRouterMiddleware::from_storage(storage.clone()).await?;
    let channels_swap = model_router.channels_swap();

    let compress = CompressMiddleware::new();
    let cost = Arc::new(CostMiddleware::new(storage.clone(), "switch-gui".into()));

    // Build alias map
    let aliases = storage.list_model_aliases().await.unwrap_or_default();
    let alias_map: HashMap<String, String> = aliases
        .into_iter().filter(|a| a.enabled).map(|a| (a.alias_name, a.target_model)).collect();

    let proxy = AgentProxyBuilder::default()
        .config(ProxyConfig {
            listen: proxy_listen_addr(port),
            proxy_auth_keys: HashMap::from([(proxy_key.clone(), AuthKeyEntry { role: "proxy".into() })]),
            ..Default::default()
        })
        .cost_recorder(cost)
        .middleware(compress)
        .middleware(ModelAliasMiddleware::new(alias_map))
        .middleware(model_router)
        .middleware(BridgeMiddleware::new())
        .build()?
        .into_router()?;

    let listener = tokio::net::TcpListener::bind(proxy_listen_addr(port)).await?;

    let handle = tokio::spawn(async move {
        tracing::info!("proxy server listening on {}", proxy_listen_addr(port));
        if let Err(e) = axum::serve(listener, proxy).await {
            tracing::error!("proxy server exited: {e}");
        }
    });

    Ok(EmbeddedServer { handle, proxy_key, channels_swap })
}
```

- [ ] **Step 2: 简化 EmbeddedServer**

```rust
pub struct EmbeddedServer {
    pub handle: tokio::task::JoinHandle<()>,
    pub proxy_key: String,
    pub channels_swap: Arc<ArcSwap<Vec<ResolvedChannel>>>,
}
```

删除 `admin_key` 字段。

- [ ] **Step 3: 去掉不再需要的 imports**

删除 `use crate::admin::admin_routes;`，`use proxy_storage::sqlite::SqliteStorage;` 等。

- [ ] **Step 4: 编译**

```bash
cargo build -p token-fleet-switch-desktop 2>&1
```

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src-tauri/src/embedded_server.rs
git commit -m "refactor(embedded): remove admin routes, simplify to proxy-only server"
```

---

### Task 8: 改 app.rs 初始化 + 删除 admin 文件

**Files:**
- Modify: `apps/desktop/src-tauri/src/app.rs`
- Modify: `apps/desktop/src-tauri/src/proxy.rs`
- Modify: `apps/desktop/src-tauri/src/lib.rs`
- Delete: `apps/desktop/src-tauri/src/admin.rs`
- Delete: `apps/desktop/src-tauri/src/admin_client.rs`
- Delete: `apps/desktop/src-tauri/src/admin_auth.rs`
- Delete: `apps/desktop/src-tauri/tests/admin_provider_model.rs`

- [ ] **Step 1: 重写 app.rs 初始化流**

```rust
// 1. 打开统一数据库
let pool = token_fleet_switch_storage::open_pool(db_dir.join("token-fleet-switch.db"))
    .unwrap_or_else(|_| token_fleet_switch_storage::open_pool(":memory:").unwrap());

// 2. 代理 migration (所有表)
let db_storage = proxy_storage::sqlite::SqliteStorage::from_pool(pool.clone());
db_storage.migrate().await.map_err(|e| eprintln!("[proxy-migration] FAILED: {e}")).ok();
db_storage.seed_init().await.map_err(|e| eprintln!("[proxy-seed] FAILED: {e}")).ok();

// 3. 桌面 migration (sessions/settings)
if let Err(e) = token_fleet_switch_storage::run_migrations(&pool) {
    eprintln!("[desktop-migration] FAILED: {e}");
}
if let Err(e) = token_fleet_switch_storage::run_seed(&pool) {
    eprintln!("[desktop-seed] FAILED: {e}");
}

// 4. 创建共享 storage
let storage: Arc<dyn proxy_storage::Storage> = Arc::new(db_storage);

// ... 端口读取、proxy_key 生成等 ...

// 5. AppState (不再有 admin_key, admin_base_url, http, data_cache)
app.manage(AppState {
    db: Arc::new(pool),
    storage: storage.clone(),
    channels_swap: Arc::new(ArcSwap::from_pointee(Vec::new())), // 启动后更新
    agent_manager: AgentManager::new(),
    scanner: SessionScanner::new(),
    server_handle: server_handle.clone(),
    port,
    proxy_key: String::new(),
});

// 6. 后台线程启动嵌入式代理
let storage_for_thread = storage.clone();
std::thread::spawn(move || {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    rt.block_on(async {
        let embedded = match crate::embedded_server::start_embedded_server(
            &db_dir, listen_port, storage_for_thread
        ).await {
            Ok(e) => e,
            Err(err) => { eprintln!("[embedded-server] start failed: {err}"); return; }
        };
        // 更新 AppState 中的 channels_swap
        *server_handle_for_thread.lock().unwrap() = Some(embedded);
        // 健康检查改用 GET /health (no admin auth)
        // ...
    });
});
```

- [ ] **Step 2: proxy.rs 去掉 resolve_proxy_db_path()**

删除 `resolve_proxy_db_path()` 函数和测试。`start_proxy` 改为接受 storage 参数。

- [ ] **Step 3: lib.rs 去掉 admin 模块声明**

```rust
// 删除:
// pub mod admin;
// pub mod admin_auth;
// pub mod admin_client;
```

- [ ] **Step 4: 删除 admin 文件**

```bash
git rm apps/desktop/src-tauri/src/admin.rs
git rm apps/desktop/src-tauri/src/admin_client.rs
git rm apps/desktop/src-tauri/src/admin_auth.rs
git rm apps/desktop/src-tauri/tests/admin_provider_model.rs
```

- [ ] **Step 5: 编译**

```bash
cargo build --workspace 2>&1
```

- [ ] **Step 6: Commit**

```bash
git add -A
git commit -m "refactor: remove admin HTTP layer, unify DB initialization, delete admin files"
```

---

### Task 9: 运行测试和 clippy

- [ ] **Step 1: cargo test**

```bash
cargo test --workspace 2>&1
```

修复所有失败的测试。

- [ ] **Step 2: cargo clippy（最严格）**

```bash
cargo clippy --all-targets --all-features -- -D warnings -W clippy::pedantic 2>&1
```

修复所有 clippy 警告。

- [ ] **Step 3: 最终 commit**

```bash
git add -A
git commit -m "fix: resolve test failures and clippy warnings after IPC refactor"
```

---

## Verification

1. `cargo build --workspace` ✅
2. `cargo test --workspace` ✅
3. `cargo clippy --all-targets --all-features -- -D warnings -W clippy::pedantic` ✅
4. 添加厂商 → 列表刷新正常 ✅
5. LLM 代理转发 `/v1/*` 正常 ✅
