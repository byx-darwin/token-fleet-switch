# 项目合并设计文档：agent-proxy-rust 合并到 token-fleet-switch

**日期：** 2026-07-10
**状态：** 草案
**方案：** 功能重组方案（方案 C）

---

## 1. 背景与目标

### 1.1 当前状况

**token-fleet-switch**
- Tauri 桌面应用（React 前端 + Rust 后端）
- 提供 AI 代理的控制面板
- 通过 git 依赖使用 agent-proxy-rust v1.2.1 的 crate
- 自有 crate：core, storage, agent-config

**agent-proxy-rust**
- 独立的 Rust 中间件代理服务器
- 处理路由、协议转换、压缩、成本跟踪
- crate：core, storage, storage-sqlite, model-router, cost, bridge, compress, resilience

**当前关系**
- token-fleet-switch 通过 git 依赖引入 agent-proxy-rust
- 两个项目独立维护，版本需要手动同步

### 1.2 合并目标

1. **统一代码库** - 消除 git 依赖，单一 workspace 管理
2. **统一进程模型** - 代理服务器嵌入 Tauri 应用
3. **功能整合** - 统一数据存储，共享业务逻辑
4. **减少维护负担** - 单一仓库，简化发布流程

### 1.3 合并决策

| 决策项 | 选择 |
|--------|------|
| 合并方式 | 完全合并为一个项目 |
| 项目名称 | token-fleet-switch（保留） |
| 代理功能 | 嵌入到 Tauri 应用 |
| 数据存储 | 统一数据库 |
| 执行方式 | 一次性迁移 |
| 仓库管理 | 单一仓库，归档 agent-proxy-rust |
| 数据迁移 | 不做，从零开始 |

---

## 2. 新的 crate 结构

### 2.1 结构概览

```
crates/
├── proxy-core/           # 代理核心：中间件、服务器、转发
├── proxy-storage/        # 统一存储层：traits + SQLite 实现
├── proxy-router/         # 模型路由、通道选择、故障转移
├── proxy-bridge/         # 协议转换（Anthropic ↔ OpenAI）
├── proxy-compress/       # Token 压缩
├── proxy-cost/           # 成本跟踪
├── proxy-resilience/     # 弹性中间件（限流、重试、断路器）
├── desktop-core/         # 桌面应用核心：领域实体、服务层
├── desktop-config/       # 代理配置管理、环境检查
└── desktop-gui/          # GUI 逻辑（可选）
```

### 2.2 crate 合并映射

| 新 crate | 来源 | 说明 |
|---------|------|------|
| `proxy-core` | agent-proxy-rust-core + token-fleet-switch-core 的代理相关部分 | 统一代理核心逻辑 |
| `proxy-storage` | 两个 storage + storage-sqlite 合并 | 统一的存储层 |
| `proxy-router` | agent-proxy-rust-model-router | 保持独立 |
| `proxy-bridge` | agent-proxy-rust-bridge | 保持独立 |
| `proxy-compress` | agent-proxy-rust-compress | 保持独立 |
| `proxy-cost` | agent-proxy-rust-cost + token-fleet-switch-core 的成本分析 | 统一成本功能 |
| `proxy-resilience` | agent-proxy-rust-resilience | 保持独立 |
| `desktop-core` | token-fleet-switch-core 的桌面应用部分 | 桌面应用核心 |
| `desktop-config` | token-fleet-switch-agent-config | 保持独立 |

### 2.3 依赖关系

```
desktop-core
    ├── proxy-core
    ├── proxy-storage
    └── desktop-config

proxy-cost
    ├── proxy-core
    ├── proxy-storage
    └── proxy-router

proxy-router
    ├── proxy-core
    └── proxy-storage

proxy-bridge
    └── proxy-core

proxy-compress
    └── proxy-core

proxy-resilience
    └── proxy-core

apps/desktop (Tauri)
    ├── desktop-core
    ├── desktop-gui
    ├── proxy-core (启动代理)
    └── proxy-storage
```

---

## 3. 数据库统一方案

### 3.1 设计原则

- **不做数据迁移** - 从零开始，全新数据库
- **统一存储** - 单一 SQLite 文件
- **优化设计** - 根据合并后的需求重新设计表结构

### 3.2 表结构设计

```sql
-- 厂商/供应商
CREATE TABLE providers (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    created_at INTEGER NOT NULL
);

-- 通道配置
CREATE TABLE channels (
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
CREATE TABLE models (
    id TEXT PRIMARY KEY,
    provider_id TEXT NOT NULL REFERENCES providers(id),
    client_name TEXT NOT NULL UNIQUE,
    price_input REAL NOT NULL DEFAULT 0,
    price_output REAL NOT NULL DEFAULT 0,
    currency TEXT NOT NULL DEFAULT 'USD',
    context_window INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);
CREATE INDEX idx_models_provider ON models(provider_id);

-- 通道-模型关联
CREATE TABLE channel_models (
    channel_id TEXT NOT NULL REFERENCES channels(id),
    model_id TEXT NOT NULL REFERENCES models(id),
    is_enabled BOOLEAN DEFAULT 1,
    PRIMARY KEY (channel_id, model_id)
);

-- 模型映射（用于协议转换）
CREATE TABLE model_mappings (
    id TEXT PRIMARY KEY,
    source_model TEXT NOT NULL,
    target_model TEXT NOT NULL,
    target_channel TEXT NOT NULL REFERENCES channels(id),
    priority INTEGER NOT NULL
);

-- 成本记录
CREATE TABLE cost_records (
    id TEXT PRIMARY KEY,
    session_id TEXT,
    project TEXT,
    agent_name TEXT,
    model TEXT NOT NULL,
    input_tokens INTEGER NOT NULL,
    output_tokens INTEGER NOT NULL,
    cost_total REAL NOT NULL,
    compression_saved INTEGER,
    created_at INTEGER NOT NULL
);

-- 代理配置
CREATE TABLE agent_configs (
    id TEXT PRIMARY KEY,
    agent_name TEXT NOT NULL,
    config_type TEXT NOT NULL,
    config_data TEXT NOT NULL,  -- JSON
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

-- 系统设置
CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
```

### 3.3 Repository 设计

```rust
// proxy-storage 提供统一的 Repository traits
#[async_trait]
pub trait ChannelRepository {
    async fn list(&self) -> Result<Vec<Channel>>;
    async fn get(&self, id: &str) -> Result<Option<Channel>>;
    async fn create(&self, channel: &Channel) -> Result<()>;
    async fn update(&self, channel: &Channel) -> Result<()>;
    async fn delete(&self, id: &str) -> Result<()>;
}

#[async_trait]
pub trait CostRepository {
    async fn record(&self, record: &CostRecord) -> Result<()>;
    async fn query(&self, filter: CostFilter) -> Result<Vec<CostRecord>>;
    async fn aggregate(&self, group_by: GroupBy) -> Result<CostSummary>;
}
```

---

## 4. Tauri 嵌入代理服务器

### 4.1 架构设计

```
┌─────────────────────────────────────────┐
│         React Frontend (TypeScript)      │
│   Dashboard / Channels / Cost / Agents   │
└──────────────────┬──────────────────────┘
                   │ Tauri IPC
┌──────────────────▼──────────────────────┐
│          Tauri Backend (Rust)            │
│  ┌─────────────────────────────────┐    │
│  │  AppState                        │    │
│  │  ├── proxy_server: ProxyServer   │    │
│  │  ├── db: Database               │    │
│  │  └── config: AppConfig          │    │
│  └─────────────────────────────────┘    │
│  ┌─────────────────────────────────┐    │
│  │  Commands                        │    │
│  │  ├── start_proxy()              │    │
│  │  ├── stop_proxy()               │    │
│  │  └── proxy_status()             │    │
│  └─────────────────────────────────┘    │
└──────────────────┬──────────────────────┘
                   │
┌──────────────────▼──────────────────────┐
│     Proxy Server (embedded)             │
│  compress → route → bridge → cost       │
└──────────────────┬──────────────────────┘
                   │ HTTPS
┌──────────────────▼──────────────────────┐
│   Upstream APIs (Anthropic, OpenAI, ..) │
└─────────────────────────────────────────┘
```

### 4.2 生命周期管理

```rust
#[tauri::command]
async fn start_proxy(state: State<'_, AppState>) -> Result<(), Error> {
    let mut server = state.proxy_server.lock().await;
    if server.is_running() {
        return Ok(());
    }

    let config = ProxyConfig {
        port: state.config.proxy_port,
        db: state.db.clone(),
    };

    server.start(config).await?;
    Ok(())
}

#[tauri::command]
async fn stop_proxy(state: State<'_, AppState>) -> Result<(), Error> {
    let mut server = state.proxy_server.lock().await;
    server.stop().await?;
    Ok(())
}

#[tauri::command]
async fn proxy_status(state: State<'_, AppState>) -> Result<ProxyStatus, Error> {
    let server = state.proxy_server.lock().await;
    Ok(ProxyStatus {
        running: server.is_running(),
        port: server.port(),
        uptime: server.uptime(),
    })
}
```

### 4.3 配置项

```yaml
# 应用配置（通过 UI 或配置文件）
proxy:
  port: 8787
  auto_start: true
  bind_address: "127.0.0.1"

database:
  path: "~/.local/share/token-fleet-switch/token-fleet.db"

ui:
  theme: "system"
  language: "zh-CN"
```

---

## 5. 迁移执行策略

### 5.1 执行计划

| 阶段 | 任务 | 预估时间 | 验证标准 |
|------|------|----------|----------|
| 1 | 创建新的 crate 结构（空壳） | 0.5 天 | 能编译 |
| 2 | 迁移 agent-proxy-rust 代码 | 1-2 天 | 所有测试通过 |
| 3 | 迁移 token-fleet-switch 代码 | 1 天 | 所有测试通过 |
| 4 | 统一数据库 schema | 1 天 | 能连接数据库 |
| 5 | 修改 Tauri 嵌入代理 | 1 天 | 代理能启动 |
| 6 | 修复编译错误、调试 | 1-2 天 | 功能正常 |
| 7 | 清理旧代码、依赖 | 0.5 天 | 无死代码 |

**总预估：** 5-8 天

### 5.2 风险控制

1. **worktree 隔离** - 在独立 worktree 中工作，不影响 main
2. **频繁提交** - 每个阶段完成后提交，便于回滚
3. **渐进验证** - 先保证编译，再保证功能
4. **测试覆盖** - 保持现有测试，添加集成测试

### 5.3 回滚策略

如果迁移失败：
1. 放弃当前 worktree
2. main 分支不受影响
3. 分析失败原因，调整方案后重试

---

## 6. 后续工作

### 6.1 短期（合并完成后）

1. 更新 README 和文档
2. 更新 CI/CD 配置
3. 发布合并后的第一个版本
4. 归档 agent-proxy-rust 仓库

### 6.2 中期（1-3 个月）

1. 优化代理性能
2. 完善 UI 功能
3. 添加更多监控指标
4. 实现高级路由策略

### 6.3 长期（3-6 个月）

1. 支持更多 AI 代理
2. 团队协作功能
3. 云端同步配置
4. 插件系统

---

## 7. 成功标准

- [ ] 所有代码在一个 workspace 中
- [ ] 代理服务器嵌入 Tauri 应用
- [ ] 统一的数据库存储
- [ ] 所有现有功能正常工作
- [ ] 测试覆盖率不低于合并前
- [ ] 文档完整更新
- [ ] CI/CD 正常工作

---

## 附录 A：相关文档

- [agent-proxy-rust README](../../agent-proxy-rust/README.md)
- [token-fleet-switch README](../README.md)
- [CLAUDE.md](../CLAUDE.md)

## 附录 B：参考代码

- [现有 crate 结构](../crates/)
- [agent-proxy-rust crate 结构](../../agent-proxy-rust/crates/)
