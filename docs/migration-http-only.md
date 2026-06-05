# token-fleet-switch → agent-proxy-rust 全 HTTP 化迁移方案

> **状态**: 标记文档，不动代码
> **日期**: 2026-06-04
> **原则**: 渠道/模型/厂商/成本全部走 HTTP Admin API，删除 token-fleet-switch 侧相关 SQLite 操作

---

## 1. 前端实际调用情况

### ChannelPage 实际 import（`apps/desktop/src/pages/ChannelPage.tsx:14-24`）

| 函数 | 类型 | 当前实现 |
|------|------|----------|
| `listProviders` | 读 | ✅ 已走 Admin API |
| `listModels` | 读 | ✅ 已走 Admin API |
| `listChannels` | 读 | ✅ 已走 Admin API |
| `listChannelModels` | 读 | ✅ 已走 Admin API |
| `updateChannel` | 更新 | ✅ 已走 Admin API |
| `createChannelModel` | 创建绑定 | ❌ 直连 SQLite |
| `updateChannelModel` | 更新绑定 | ❌ 直连 SQLite |
| `deleteChannelModel` | 删除绑定 | ❌ 直连 SQLite |
| `testChannelConnection` | 测试 | ❌ 假实现（mock） |

### CostPage 实际 import（`apps/desktop/src/pages/CostPage.tsx:15-16`）

| 函数 | 类型 | 当前实现 |
|------|------|----------|
| `getProjectReport` | 读 | ❌ 直连 SQLite |
| `getCompressionSavings` | 读 | ❌ 直连 SQLite |
| `getModelCostRecords` | 读 | ❌ 直连 SQLite |

### Dashboard 实际 import（`apps/desktop/src/pages/Dashboard.tsx:13-14`）

| 函数 | 类型 | 当前实现 |
|------|------|----------|
| `getHealthStatus` | 读 | ❌ 直连 SQLite |
| `getRealtimeCost` | 读 | ❌ 直连 SQLite |

### SettingsPage / AgentConfigPage

| 函数 | 当前实现 |
|------|----------|
| `applyDirectConfig` | ❌ 直连 SQLite（读 channel.base_url） |
| `listAvailableChannels` | ❌ 直连 SQLite |
| Agent 配置 / Session | 🟢 保留（桌面端独有） |

### 🗑️ 死代码 — 注册了但前端从未调用

这些 Tauri command 在 `lib.rs` 中注册，但所有页面都没有 import：

| 函数 | 说明 |
|------|------|
| `create_provider` | 无页面调用 |
| `delete_provider` | 无页面调用 |
| `create_model` | 无页面调用 |
| `delete_model` | 无页面调用 |
| `create_channel` | 无页面调用 |
| `delete_channel` | 无页面调用 |
| `reorder_channels` | 无页面调用 |

---

## 2. SQLite 表 → 迁移计划

### 🔴 要迁走的（全走 HTTP）

| 表名 | 当前 Repo | 前端操作 | 迁移到 |
|------|----------|----------|--------|
| `providers` | `SqliteProviderRepo` | 只有 list | `GET /admin/providers`（✅ 已有） |
| `models` | `SqliteModelRepo` | 只有 list | `GET /admin/models`（✅ 已有） |
| `channels` | `SqliteChannelRepo` | list + update + api-key | `GET/PUT /admin/channels`（✅ 已有） |
| `channel_models` | lib.rs 直接 SQL | CRUD 绑定 | `GET/POST/PUT/DELETE /admin/model-mappings` |
| `cost_records` | `SqliteCostRecordRepo` | 各种查询 | `/admin/cost-records*` |
| `switch_logs` | `SqliteSwitchLogRepo` | 查询 | `GET /admin/switch-logs` |

### 🟢 保留（桌面端独有）

| 表名 | 保留原因 |
|------|----------|
| `sessions` + `sessions_fts` | 会话扫描是桌面端独有功能 |
| `agent_configs` | Agent hooks 配置 |
| `settings` | 桌面端本地设置 |

---

## 3. agent-proxy-rust 需要新增的端点

### ✅ 已有（无需改动）

```
GET  /admin/providers
GET  /admin/providers/{id}
GET  /admin/models
GET  /admin/models/{id}
GET  /admin/channels
GET  /admin/channels/{id}
PUT  /admin/channels/{id}
DELETE /admin/channels/{id}
PUT  /admin/channels/{id}/api-key
POST /admin/channels/{id}/healthy
POST /admin/channels/{id}/failure
GET  /admin/cost-records
GET  /admin/model-mappings
GET  /admin/health
```

### 🔴 需要新增

| 端点 | 方法 | 说明 | 优先级 |
|------|------|------|--------|
| `/admin/model-mappings` | **POST** | 创建渠道-模型绑定 | P0 |
| `/admin/model-mappings/{id}` | **PUT** | 更新绑定（定价/上游名/协议） | P0 |
| `/admin/model-mappings/{id}` | **DELETE** | 删除绑定 | P0 |
| `/admin/switch-logs` | GET | 查询切换日志（支持 ?limit=） | P1 |
| `/admin/cost-records/report` | GET | 聚合项目报告（?project=&days=） | P1 |
| `/admin/cost-records/savings` | GET | 压缩节省（?project=&days=） | P1 |
| `/admin/cost-records/trend` | GET | 成本趋势（?project=&days=） | P1 |
| `/admin/available-channels` | GET | 可用渠道+绑定模型（Claude 直连用） | P0 |
| `/admin/channels/{id}/test` | POST | 测试渠道连通性 | P2 |

---

## 4. 代码变更标记

### 4.1 `apps/desktop/src-tauri/src/lib.rs`

#### 🗑️ 删除（改为 HTTP 调用 Admin API）

| 函数 | 行号 | 替换为 |
|------|------|--------|
| `get_realtime_cost` + `get_realtime_cost_legacy` | L280-298 | `GET /admin/cost-records` 实时聚合 |
| `get_switch_logs` + `get_switch_logs_legacy` | L304-321 | `GET /admin/switch-logs` |
| `build_cost_analyzer` | L799-814 | 删除（移到 agent-proxy-rust） |
| `get_project_report` | L817-831 | `GET /admin/cost-records/report` |
| `get_compression_savings` | L835-850 | `GET /admin/cost-records/savings` |
| `get_model_cost_records` | L853-908 | `GET /admin/cost-records?project=&model=` |
| `get_cost_trend` | L911-926 | `GET /admin/cost-records/trend` |
| `update_channel_model` | L662-726 | `PUT /admin/model-mappings/{id}` |
| `delete_channel_model` | L730-742 | `DELETE /admin/model-mappings/{id}` |
| `create_channel_model` | L746-780 | `POST /admin/model-mappings` |
| `test_channel_connection` | L783-794 | `POST /admin/channels/{id}/test` |
| `list_available_channels` | L1786-1845 | `GET /admin/available-channels` |

#### 🗑️ 死代码直接删除

| 函数 | 行号 | 原因 |
|------|------|------|
| `create_provider` | L346-351 | 无前端调用 |
| `delete_provider` | L354-359 | 无前端调用 |
| `create_model` | L379-407 | 无前端调用 |
| `delete_model` | L538-543 | 无前端调用 |
| `create_channel` | L441-491 | 无前端调用 |
| `delete_channel` | L548-561 | 无前端调用 |
| `reorder_channels` | L563-582 | 无前端调用 |

#### ✏️ 渠道重构影响

| 行号 | 变更 |
|------|------|
| L115-126 | `AdminChannel` 删 `url` 字段 |
| L128-162 | `From<AdminChannel>` 删 `base_url: a.url` |
| L1751-1768 | `apply_direct_config` 的 base_url+path 拼接改为从 protocols JSON 解析 |
| L1626-1631 | `AvailableChannel` 结构体删 `base_url` |
| L1838 | `base_url: ch.base_url` 删除 |

### 4.2 `apps/desktop/src-tauri/src/admin_client.rs`

| 行号 | 变更 |
|------|------|
| L134 | `pub base_url: String` → 删除 |
| L140 | `AdminChannel` 删 `base_url` 字段 |
| L249-256 | 测试用例 JSON 更新 |

### 4.3 `apps/desktop/src/invoke.ts`

| 行号 | 变更 |
|------|------|
| L86-102 | `Channel` 接口: 删 `baseUrl`，加 `forceProtocol?: string` |
| L409-414 | `createChannel`: 删 `baseUrl` 参数（死代码但类型要同步） |
| L628-634 | `AvailableChannel`: 删 `baseUrl` |
| L620-625 | `ChannelModelInfo.protocols` 格式变为含 `base_url` + `rewrite_path` |

### 4.4 `apps/desktop/src/pages/ChannelPage.tsx`

| 行号 | 当前 | 变更 |
|------|------|------|
| L413 | `{ch.baseUrl}` | 从 `ch.protocols` JSON 解析第一个 base_url |
| L510-514 | bindingEditForm 中 `path` | 改为 `rewritePath` |
| L552 | `selectedChannel.baseUrl` | 从 protocols 解析 |
| L664 | `selectedChannel.baseUrl` | 同上 |
| L745 | `selectedChannel.baseUrl` | 同上 |
| L850 | 复制 `selectedChannel.baseUrl` | 改为复制解析出的 URL |
| L1111 | `{c.baseUrl}` | 同上 |

### 4.5 `apps/desktop/src/i18n/en.ts` 和 `zh.ts`

| 变更 |
|------|
| `channels.baseUrl` → `channels.upstreamUrl` 或直接删 |
| 新增 `channels.rewritePath` |
| 新增 `channels.forceProtocol` |

---

## 5. 删除的文件/模块（token-fleet-switch）

| 文件 | 操作 |
|------|------|
| `crates/storage/src/provider_repo.rs` | 🗑️ 删除 |
| `crates/storage/src/model_repo.rs` | 🗑️ 删除 |
| `crates/storage/src/channel_repo.rs` | 🗑️ 删除 |
| `crates/storage/src/cost_record_repo.rs` | 🗑️ 删除 |
| `crates/storage/src/switch_log_repo.rs` | 🗑️ 删除 |
| `crates/storage/src/seed.sql` | 🗑️ 删除（种子数据在 agent-proxy-rust） |
| `crates/storage/src/lib.rs` | ✏️ 移除上述 5 个 `pub use` |
| `crates/storage/src/migrations.rs` | ✏️ 删 providers/models/channels/channel_models/cost_records/switch_logs 的 CREATE TABLE |

### agent-proxy-rust 同样清理

| 文件 | 操作 |
|------|------|
| `apps/cli/` | 🗑️ 删除目录（无用的 CLI 骨架） |

---

## 6. 渠道重构同步

### `Channel` 最终结构

```rust
pub struct Channel {
    pub id: String,
    pub name: String,
    // ❌ pub base_url: String,
    pub api_key: SecretString,
    pub protocol: String,                    // 默认上游协议
    pub protocols: String,                   // [{"protocol","base_url","rewrite_path"}]
    pub force_protocol: Option<String>,      // 新增: 强制协议转换
    // ... 其余字段不变
}
```

### `protocols` JSON

```json
[
  {
    "protocol": "openai_chat",
    "base_url": "https://api.deepseek.com",
    "rewrite_path": "/chat/completions"
  }
]
```

- `rewrite_path`: 填写则覆盖请求 path，不填则透传原始 path
- `force_protocol`: 设置后强制转换为指定协议（测试桥接用）

---

## 7. 实施顺序

### Phase 1: agent-proxy-rust
1. 渠道重构: 删 `base_url`、加 `rewrite_path`、`force_protocol`
2. 新增 `POST/PUT/DELETE /admin/model-mappings`
3. 新增成本聚合端点 (report/savings/trend)
4. 新增 `GET /admin/available-channels`
5. 新增 `GET /admin/switch-logs`
6. 删除 `apps/cli/`

### Phase 2: token-fleet-switch
1. 删除 5 个 Sqlite*Repo + seed.sql
2. 所有 Tauri Command 改为 HTTP 调用
3. 删除死代码（create/delete provider/model/channel）
4. 更新 TypeScript 类型 + ChannelPage UI
5. 更新 i18n

### Phase 3: 清理
1. 简化 migrations.rs
2. 端到端测试
