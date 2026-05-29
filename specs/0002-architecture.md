# 0002 - 架构设计

## 1. 整体架构

```
┌─────────────────────────────────────────────────────────────┐
│                    React Frontend (TS)                       │
│  shadcn/ui + TailwindCSS                                    │
│  仪表盘 │ 渠道管理 │ 成本报表 │ Agent配置 │ 会话管理        │
└────────────────────────┬────────────────────────────────────┘
                         │ Tauri IPC (invoke/event)
┌────────────────────────▼────────────────────────────────────┐
│                   Tauri Backend (Rust)                       │
│  ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌───────────────┐  │
│  │ commands │ │ tray     │ │ session  │ │ deep_link     │  │
│  └──────────┘ └──────────┘ └──────────┘ └───────────────┘  │
│  ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌───────────────┐  │
│  │ channel  │ │ cost     │ │ agent_cfg│ │ proxy_bridge  │  │
│  │(AdminAPI)│ │(AdminAPI)│ └──────────┘ └───────────────┘  │
│  └──────────┘ └──────────┘                                  │
│  ┌──────────────────────────────────────────────────────┐   │
│  │  SQLite (providers/models/agent_configs/sessions)    │   │
│  │  channel/cost 数据通过 agent-proxy-rust Admin API     │   │
│  └──────────────────────────────────────────────────────┘   │
│  ┌──────────────────────────────────────────────────────┐   │
│  │              keychain (macOS Keychain / DPAPI)        │   │
│  └──────────────────────────────────────────────────────┘   │
└──────┬──────────────────┬────────────────────┬──────────────┘
       │ HTTP Admin API   │ Sidecar (子进程)    │ 外部工具调用
       │ (渠道/成本 CRUD)  │                    │
┌──────▼──────────────────▼────────┐  ┌─────────▼─────────────┐
│   agent-proxy-rust (bin)         │  │ tokenless CLI + rtk    │
│   localhost:PORT                 │  │ 一次性执行，不常驻      │
│   • Admin API (渠道/成本/健康)    │  │ • Hook 安装            │
│   • model-router (渠道选择+切换)  │  │ • 命令重写             │
│   • bridge (协议转换)            │  │ • 环境就绪检测         │
│   • compress (压缩)              │  └───────────────────────┘
│   • cost (成本记录)              │
│   • SQLite (channels/            │
│     cost_records/switch_logs)    │
└──────────┬────────────────┘
           │ HTTPS only
┌──────────▼────────────────────────────────────────────────┐
│          上游 API (Anthropic / OpenAI / Google / ...)       │
└───────────────────────────────────────────────────────────┘
```

## 2. 核心数据流

```
Agent CLI ──HTTP──> agent-proxy-rust (sidecar, 127.0.0.1:PORT)
   │                    │
   │                    ├─ 1. 解析请求，提取 model 名称
   │                    ├─ 2. 查渠道策略链（FlatFee优先 → Metered兜底）
   │                    ├─ 3. 健康渠道选择，自动跳过冷却/禁用渠道
   │                    ├─ 4. bridge 协议转换（Anthropic ↔ OpenAI）
   │                    ├─ 5. compress 压缩 request/response
   │                    ├─ 6. cost 记录（渠道、模型、token 数）
   │                    ├─ 7. 失败 → 记录 health event，触发冷却/切换
   │                    └─ 8. 成功 → 响应原路返回 Agent CLI
   │
   └──────────HTTPS──────────> 上游 API
```

Agent CLI 配置环境变量指向 `127.0.0.1:PORT`，模型名不变，渠道切换对 Agent 透明。

## 3. Workspace 结构

```
token-fleet-switch/
├── Cargo.toml                    # workspace (resolver = 3)
├── crates/
│   ├── core/                     # Domain 实体 + Repository Trait
│   ├── keychain/                 # 平台密钥链抽象 (macOS/Windows)
│   ├── storage-sqlite/           # SQLite 仓库实现 + migrations
│   ├── channel-engine/           # 健康探测 + 故障转移状态机
│   ├── cost-analyzer/            # 多维消费聚合 + 压缩节省量化
│   ├── session-scanner/          # 会话文件扫描 + 全文搜索
│   └── agent-config/            # tokenless/rtk 管理 + Hook 安装
├── apps/
│   └── desktop/                  # Tauri 2 后端 binary + React 前端
├── specs/                        # 规格与架构文档
└── docs/                         # 开发文档
```

外部 workspace 依赖（通过 path 或 git）:
- `agent-proxy-rust` (model-router, cost, compress, bridge)
- `tokenless` (tokenless-schema, tokenless-stats, tokenless-cli)

### Crate 职责

| Crate | 职责 | 依赖 |
|-------|------|------|
| `core` | Domain 实体、Repository Trait，零 IO | 无 |
| `keychain` | 平台密钥存储（macOS Keychain / Windows DPAPI / Linux libsecret） | core |
| `storage-sqlite` | SQLite 仓库实现，migrations（仅 providers/models/agent_configs/sessions） | core + keychain |
| `channel-engine` | **[废弃]** 健康探测、故障转移 — 已迁移至 agent-proxy-rust model-router | — |
| `cost-analyzer` | 多维消费聚合、压缩节省量化 — 数据来源改为 Admin API | core |
| `session-scanner` | Agent 会话文件扫描、元数据提取、全文搜索 | core + storage |
| `agent-config` | tokenless/rtk sidecar 管理、Hook 安装、环境检测 | core + storage + tokenless |
| `apps/desktop` | Tauri 2 后端 + IPC Commands + 托盘 + 通知 | 以上全部 + agent-proxy-rust Admin API |

**agent-proxy-rust workspace crates (外部依赖):**

| Crate | 职责 |
|-------|------|
| `agent-proxy-rust-core` | Proxy 引擎、ProxyMiddleware trait、认证层、Axum server builder |
| `agent-proxy-rust-model-router` | 渠道选择中间件 (FlatFee→Metered) |
| `agent-proxy-rust-bridge` | 协议转换 (Anthropic ↔ OpenAI) |
| `agent-proxy-rust-compress` | Token 压缩 |
| `agent-proxy-rust-cost` | 请求级成本记录 |
| `agent-proxy-rust-storage-sqlite` | Proxy 侧 SQLite (channels/cost_records/switch_logs) |

### 构建顺序

```
1. core             ← 零依赖
2. keychain         ← core
3. storage-sqlite   ← core + keychain
4. agent-proxy-rust ← 外部 workspace (独立构建，提供 Admin API)
5. session-scanner  ← core + storage
6. agent-config     ← core + storage + tokenless
7. apps/desktop     ← 全部 + React 前端 + agent-proxy-rust Admin API
```

## 4. SQLite 数据模型

### ER 图

```
┌──────────┐  1:N  ┌──────────┐  1:N  ┌───────────┐
│providers │───────│  models  │───────│ channels  │
│ id,name  │       │client_name│       │api_key_ref│
└──────────┘       └──────────┘       └─────┬─────┘
                                            │
          ┌─────────────────┬───────────────┤
          │                 │               │
    ┌─────┴──────┐  ┌───────┴──────┐  ┌─────┴──────┐  1:N ┌──────────┐
    │cost_records│  │ switch_logs  │  │agent_configs│───────│sessions  │
    │ token,cost │  │from→to,reason│  │type,mapping │       │title,path│
    └────────────┘  └──────────────┘  └─────────────┘       └──────────┘
```

### 7 张核心表

| 表 | 关键字段 | 说明 |
|---|---|---|
| `providers` | id, name, created_at | 厂商标签，用于 UI 筛选模型 |
| `models` | id, provider_id(FK), client_name, price_input, price_output | 客户端统一模型名 + 参考定价 |
| `channels` | id, model_id(FK), upstream_name, api_key_ref, base_url, protocol, billing_type, priority, enabled, health_status, cooldown_until, consecutive_failures, monthly_quota, quota_policy | 渠道 = 模型 + 连接信息 + 计费 + 健康状态 |
| `cost_records` | id, channel_id(FK), project, user_id, agent_type, input_tokens, output_tokens, cost, schema_saved_tokens, response_saved_tokens, rtk_saved_tokens, timestamp | 多维成本记录（三类压缩节省独立字段） |
| `switch_logs` | id, from_channel_id(FK), to_channel_id(FK), reason, cost_record_id(FK), created_at | 故障转移追踪 |
| `agent_configs` | id, agent_type, project_path, hooks_installed, model_mapping(JSON) | Agent Hook 状态 + 模型映射 |
| `sessions` | id, agent_type, external_id, title, project_path, file_path, last_active_at | 本地会话文件索引 |

### 关键索引

1. `channels(model_id, priority)` — 渠道链按模型 + 优先级排序
2. `channels(enabled, health_status)` — 快速定位可用渠道
3. `cost_records(project, timestamp)` — 项目维度报表
4. `cost_records(channel_id, timestamp)` — 渠道成本时序
5. `sessions(agent_type, last_active_at)` — 会话列表排序

### SQLite 并发安全

```sql
PRAGMA journal_mode = WAL;         -- 写不阻塞读，agent-proxy-rust 写 + cost-analyzer 读可并发
PRAGMA busy_timeout = 5000;        -- 写锁等待 5s
PRAGMA foreign_keys = ON;
```

写入侧 `database is locked` 时指数退避重试 3 次(100ms/200ms/400ms)。

### 迁移策略

- `PRAGMA user_version` 记录 schema 版本
- 迁移脚本按编号：`001_init.sql`, `002_xxx.sql`
- 启动时按序执行未应用迁移，包裹在事务中
- 不自动降级

## 5. Sidecar 生命周期

### agent-proxy-rust（常驻 sidecar）

```
启动: Tauri 检测首次 API 请求 → 拉起 sidecar → 传入 SQLite 路径
      sidecar 监听 127.0.0.1:随机端口 → stdout 输出端口号
运行: 每 5s 轮询 GET /health
      GUI 配置变更 → POST /config/reload 热加载
崩溃: 检测进程退出 → 自动重启最多 3 次 → 超过则弹通知
密钥: 由 Tauri Core 按请求注入内存，请求结束 zeroize，不落盘
```

### tokenless（一次性 sidecar）

```
仅 Hook 安装时调用: tauri::process::Command 执行 → 完成即退出
不常驻，不监听端口
```

## 6. IPC 通信设计

```
React (invoke) ──→ Rust Commands (薄层) ──→ Services (业务逻辑)
                                                │
                    ┌───────────────────────────┤
                    ▼                           ▼
              SQLite (r/w)              HTTP localhost (agent-proxy-rust)
                                                 │
                                         SSE 流式响应透传
```

- **前端 ↔ Rust**: Tauri `invoke()` 类型安全函数签名
- **Rust ↔ agent-proxy-rust**: HTTP `POST /v1/messages`，SSE 流式透传
- **Rust → tokenless**: `tauri::process::Command` 一次性调用
- **配置同步**: 渠道变更 → SQLite 写入 → HTTP `/config/reload` 通知 sidecar

## 7. 安全架构

### 信任边界

```
┌────────────── 桌面 GUI Webview ──────────────┐
│ React UI ←→ Tauri IPC                        │
│ 权限: 仅 UI 渲染，无密钥/文件系统访问           │
└──────────────────┬───────────────────────────┘
┌────────────────── Tauri Core (Rust) ─────────┐
│ • SQLite (唯一写入口)                          │
│ • 密钥管理 → Keychain/DPAPI (不落 SQLite)      │
│ • 会话文件扫描 (只读, canonicalize 校验)       │
│ • Deep Link 解析 (scheme 白名单, 弹窗确认)      │
└───┬──────────────────────────────────────────┘
    │ stdin/stdout 密钥注入
┌── agent-proxy-rust sidecar ──────────────────┐
│ • 仅监听 127.0.0.1                            │
│ • 密钥按请求注入内存，不持久化                   │
│ • 网络出口 → HTTPS only                        │
└──────────────────────────────────────────────┘
```

### TOP 5 风险与缓解

| # | 风险 | 缓解 |
|---|------|------|
| 1 | Deep Link 注入，导入伪造渠道 | scheme 注册校验来源；弹窗二次确认；禁止改已有密钥 |
| 2 | 会话文件路径穿越 | canonicalize() 校验；白名单限制 Agent 目录 |
| 3 | Sidecar 进程内存窃取 | 密钥按请求注入不缓存；macOS Hardened Runtime |
| 4 | SQLite 配置文件泄露 | 仅存非敏感配置；API Key 永不落 SQLite；文件权限 0600 |
| 5 | Webview XSS 调用后端 | Tauri 自定义协议隔离；关键命令后端二次鉴权 |

### 密钥管理

- **存储**: `security-framework`(macOS) / `dpapi` crate(Windows)，不落 SQLite
- **注入**: 每次代理请求从密钥链读取 → stdin JSON-RPC 注入 sidecar → 请求结束 zeroize
- **轮换**: 密钥链覆盖写入，sidecar 不缓存

## 8. 关键设计决策

| # | 决策 | 理由 |
|---|------|------|
| 1 | agent-proxy-rust 作为独立 sidecar 进程 | 崩溃不拖累 GUI；可独立升级；与 tokenless 一致 |
| 2 | SQLite 单一真相源 + GUI 唯一写入 | 消除配置漂移；事务性更新；审计追踪 |
| 3 | commands 薄层 + services 厚层 | 业务逻辑与 Tauri 解耦；未来可复用给移动端/CLI |
| 4 | 前端与后端接口契约先行 | 并行开发；Tauri Command 签名即契约 |

## 9. 前端组件树

```
App (TauriWindow)
├─ Sidebar (导航: 仪表盘/渠道/成本/Agent/会话)
├─ Header (全局健康指示器)
├─ Pages
│  ├─ Dashboard
│  │   ├─ HealthPanel (渠道状态面板)
│  │   ├─ RealTimeCost (实时消费流)
│  │   ├─ SwitchLogTimeline (切换事件时间线)
│  │   └─ SavingsCard (压缩节省概览)
│  ├─ ChannelPage
│  │   ├─ ProviderList + ProviderForm
│  │   ├─ ModelList + MappingEditor
│  │   └─ ChannelList (拖拽排序) + ChannelForm + ConnectTest
│  ├─ CostPage
│  │   ├─ ProjectReport (趋势图 + 模型分布)
│  │   ├─ SavingsChart (压缩节省)
│  │   └─ TimeRangeFilter
│  ├─ AgentConfigPage
│  │   ├─ AgentSelector (12+ Agent 类型)
│  │   ├─ HookInstaller (一键安装 + 进度)
│  │   ├─ ModelMappingEditor (模型-渠道映射)
│  │   └─ EnvCheckResult (环境就绪检测结果)
│  └─ SessionPage
│      ├─ SessionList (搜索 + Agent 过滤)
│      ├─ SessionPreview (虚拟滚动消息列表)
│      └─ ActionBar (恢复/删除)
└─ SystemTray (Tauri 原生: 健康图标 + 右键菜单)
```
