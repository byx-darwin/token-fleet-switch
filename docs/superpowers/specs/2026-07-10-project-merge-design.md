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
-- 存储 LLM 服务提供商的基本信息
CREATE TABLE providers (
    id TEXT PRIMARY KEY,              -- 厂商唯一标识，如 'anthropic', 'openai'
    name TEXT NOT NULL UNIQUE,        -- 厂商显示名称，如 'Anthropic', 'OpenAI'
    created_at INTEGER NOT NULL       -- 创建时间戳
);

-- 通道配置
-- 存储 API 通道的配置信息，包括认证、协议、健康状态等
CREATE TABLE channels (
    id TEXT PRIMARY KEY,                  -- 通道唯一标识
    name TEXT NOT NULL,                   -- 通道显示名称
    url TEXT NOT NULL,                    -- API 基础 URL
    api_key TEXT NOT NULL,                -- API 密钥（加密存储）
    protocol TEXT NOT NULL,               -- 主协议类型，如 'anthropic', 'openai'
    protocols TEXT NOT NULL DEFAULT '[]', -- 支持的协议列表，JSON 数组
    is_builtin BOOLEAN DEFAULT 0,         -- 是否为内置通道
    enabled BOOLEAN DEFAULT 1,            -- 是否启用
    health_status TEXT NOT NULL DEFAULT 'Healthy',  -- 健康状态：Healthy/Unhealthy/Degraded
    cooldown_until TEXT,                  -- 冷却截止时间（故障转移后）
    consecutive_failures INTEGER NOT NULL DEFAULT 0, -- 连续失败次数
    billing_type TEXT NOT NULL DEFAULT 'metered',    -- 计费类型：metered/subscription
    monthly_quota INTEGER,              -- 月度配额（订阅类型）
    quota_policy TEXT NOT NULL DEFAULT 'fallback',   -- 配额策略：fallback/stop
    priority INTEGER NOT NULL DEFAULT 0,             -- 优先级（数值越大优先级越高）
    created_at INTEGER NOT NULL,        -- 创建时间戳
    updated_at INTEGER NOT NULL         -- 更新时间戳
);

-- 模型定义
-- 存储可用模型的配置，包括价格、上下文窗口等
CREATE TABLE models (
    id TEXT PRIMARY KEY,                              -- 模型唯一标识
    provider_id TEXT NOT NULL REFERENCES providers(id), -- 所属厂商 ID
    model_id TEXT NOT NULL UNIQUE,                    -- 模型标识符（用于 API 调用）
    price_input REAL NOT NULL DEFAULT 0,              -- 输入价格（每百万 token）
    price_output REAL NOT NULL DEFAULT 0,             -- 输出价格（每百万 token）
    currency TEXT NOT NULL DEFAULT 'USD',             -- 货币单位
    context_window INTEGER NOT NULL DEFAULT 0,        -- 上下文窗口大小（token 数）
    created_at INTEGER NOT NULL                       -- 创建时间戳
);
CREATE INDEX idx_models_provider ON models(provider_id);

-- 通道-模型关联
-- 存储通道与模型的多对多关系
CREATE TABLE channel_models (
    channel_id TEXT NOT NULL REFERENCES channels(id),  -- 通道 ID
    model_id TEXT NOT NULL REFERENCES models(id),      -- 模型 ID
    is_enabled BOOLEAN DEFAULT 1,                      -- 是否启用
    PRIMARY KEY (channel_id, model_id)
);

-- 模型映射（用于协议转换）
-- 存储源模型到目标模型的映射规则
CREATE TABLE model_mappings (
    id TEXT PRIMARY KEY,                              -- 映射唯一标识
    source_model TEXT NOT NULL,                       -- 源模型名称（客户端请求）
    target_model TEXT NOT NULL,                       -- 目标模型名称（实际调用）
    target_channel TEXT NOT NULL REFERENCES channels(id), -- 目标通道 ID
    priority INTEGER NOT NULL                         -- 优先级（数值越大优先级越高）
);

-- 成本记录
-- 存储每次 API 调用的成本信息，包括 token 使用量和详细花费
CREATE TABLE cost_records (
    id TEXT PRIMARY KEY,                  -- 记录唯一标识
    session_id TEXT,                      -- 会话 ID（可选）
    project TEXT,                         -- 项目名称（可选）
    agent_name TEXT,                      -- 代理名称（可选）
    -- 请求信息
    model TEXT NOT NULL,                  -- 请求的模型（客户端请求）
    downstream_model TEXT,                -- 下游实际调用的模型（可能经过映射）
    channel_id TEXT,                      -- 使用的渠道 ID
    protocol TEXT,                        -- 使用的协议（如 'anthropic', 'openai'）
    duration_ms INTEGER,                  -- 请求时长（毫秒）
    is_streaming BOOLEAN DEFAULT 0,       -- 是否为流式请求（SSE）
    -- Token 使用量
    input_tokens INTEGER NOT NULL,        -- 输入 token 数（非缓存）
    output_tokens INTEGER NOT NULL,       -- 输出 token 数
    cache_read_tokens INTEGER DEFAULT 0,  -- 读缓存 token 数
    cache_write_tokens INTEGER DEFAULT 0, -- 写缓存 token 数
    compression_saved INTEGER DEFAULT 0,  -- 压缩节省的 token 数
    -- 详细花费（单位：货币单位，如 USD）
    cost_input REAL DEFAULT 0,            -- 输入花费
    cost_output REAL DEFAULT 0,           -- 输出花费
    cost_cache_read REAL DEFAULT 0,       -- 读缓存花费
    cost_cache_write REAL DEFAULT 0,      -- 写缓存花费
    cost_total REAL NOT NULL,             -- 总花费（所有花费之和）
    currency TEXT NOT NULL DEFAULT 'USD', -- 货币单位
    created_at INTEGER NOT NULL           -- 创建时间戳
);

-- SSE 事件记录
-- 存储流式请求的详细事件信息，与 cost_records 一对多关系
CREATE TABLE cost_record_events (
    id TEXT PRIMARY KEY,                              -- 事件记录唯一标识
    cost_record_id TEXT NOT NULL REFERENCES cost_records(id), -- 关联的成本记录
    event_type TEXT NOT NULL,                         -- 事件类型（如 'message_start', 'content_block_delta', 'message_stop'）
    event_sequence INTEGER NOT NULL,                  -- 事件序号（按顺序递增）
    event_data TEXT,                                  -- 事件数据（JSON 格式，可选）
    is_interrupted BOOLEAN DEFAULT 0,                 -- 是否在此事件后中断
    interrupt_reason TEXT,                            -- 中断原因（如 'timeout', 'client_disconnect', 'error'）
    created_at INTEGER NOT NULL                       -- 事件时间戳
);
CREATE INDEX idx_cost_record_events_record ON cost_record_events(cost_record_id);
CREATE INDEX idx_cost_record_events_sequence ON cost_record_events(cost_record_id, event_sequence);

-- 代理配置
-- 存储 AI 代理的配置信息
CREATE TABLE agent_configs (
    id TEXT PRIMARY KEY,                  -- 配置唯一标识
    agent_name TEXT NOT NULL,             -- 代理名称，如 'claude-code', 'cursor'
    config_type TEXT NOT NULL,            -- 配置类型，如 'hook', 'env', 'alias'
    config_data TEXT NOT NULL,            -- 配置数据，JSON 格式
    created_at INTEGER NOT NULL,          -- 创建时间戳
    updated_at INTEGER NOT NULL           -- 更新时间戳
);

-- 系统设置
-- 存储应用的全局配置
CREATE TABLE settings (
    key TEXT PRIMARY KEY,                 -- 设置键名
    value TEXT NOT NULL,                  -- 设置值
    updated_at INTEGER NOT NULL           -- 更新时间戳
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
