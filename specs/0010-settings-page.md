# 0010 - Settings Page Design

## 1. 定位

全局设置页面，统一管理项目内所有可配置项。独立于 Agent 配置页，放在导航最底部。

## 2. 导航

```
Dashboard
Channels
Cost
Agents
Sessions
──────────
Settings    ← 新增，分隔线区分
```

## 3. 页面布局

```
┌─────────────────────────────────────────────────────────────┐
│  Settings                                                    │
│                                                             │
│  ┌─ AI Configuration ─────────────────────────────────────┐ │
│  │                                                        │ │
│  │  Base URL                    [https://api.deepseek...]  │ │
│  │  API Key                     [••••••••]                │ │
│  │  Summary Model               [deepseek-chat v]         │ │
│  │  Max Tokens                  [100]                     │ │
│  │                                                        │ │
│  │  Status: ✅ Connected    [Test Connection]              │ │
│  │  [Save]                                                │ │
│  └────────────────────────────────────────────────────────┘ │
│                                                             │
│  ┌─ Session Scanning ────────────────────────────────────┐ │
│  │                                                        │ │
│  │  Auto-scan on page load     [✓]                        │ │
│  │  Min message filter         [1] (skip empty sessions)  │ │
│  │  Enabled Agents             [✓ Claude] [✓ Codex] ...   │ │
│  │                                                        │ │
│  │  [Save]                                                │ │
│  └────────────────────────────────────────────────────────┘ │
│                                                             │
│  ┌─ Display ─────────────────────────────────────────────┐ │
│  │                                                        │ │
│  │  Language                   [English v] [中文]          │ │
│  └────────────────────────────────────────────────────────┘ │
└─────────────────────────────────────────────────────────────┘
```

## 4. 配置项详细设计

### 4.1 AI Configuration

| 字段 | 类型 | 默认值 | 说明 |
|------|------|--------|------|
| `ai.base_url` | string | `https://api.deepseek.com/anthropic` | 从 `ANTHROPIC_BASE_URL` 初始化 |
| `ai.api_key` | string (masked) | 从 `ANTHROPIC_AUTH_TOKEN` 初始化 | 显示为 `••••••••` |
| `ai.default_model` | select | `deepseek-chat` | 默认模型（摘要/标签等 AI 功能共用） |
| `ai.max_tokens` | number | 100 | 摘要输出上限 |
| `ai.timeout_secs` | number | 30 | API 调用超时 |
| `ai.auto_summary` | boolean | false | 扫描/点开时自动生成摘要 |
| `ai.summary_lang` | enum | zh | 摘要语言: zh / en |

**Test Connection 按钮：** 用当前配置发一个最小请求，验证 Base URL + API Key 是否有效。

**Phase 1：** base_url 和 api_key 从 Agent 配置页的 settings.json 自动填充。手动修改会覆盖。

**Phase 3（sidecar 稳定后）：** base_url 锁定为 `http://127.0.0.1:11837`，不可编辑。

### 4.2 Session Scanning

| 字段 | 类型 | 默认值 | 说明 |
|------|------|--------|------|
| `scan.auto` | boolean | true | 进入会话页是否自动扫描 |
| `scan.min_messages` | number | 1 | 跳过少于 N 条消息的空会话 |
| `scan.agents` | AgentType[] | ACTIVE_AGENTS | 启用的扫描 Agent 列表 |

### 4.3 Display

| 字段 | 类型 | 默认值 | 说明 |
|------|------|--------|------|
| `display.language` | enum | 系统语言 | en / zh |

## 5. 数据存储

```
token-fleet-switch.db
  └── settings 表
      key         TEXT PRIMARY KEY
      value       TEXT NOT NULL      -- JSON 或简单字符串
      updated_at  TEXT NOT NULL
```

**示例数据：**

| key | value |
|-----|-------|
| `ai.base_url` | `"https://api.deepseek.com/anthropic"` |
| `ai.summary_model` | `"deepseek-chat"` |
| `ai.max_tokens` | `100` |
| `scan.auto` | `true` |
| `scan.min_messages` | `1` |
| `display.language` | `"en"` |

## 6. 后期可扩展配置

| 分类 | 配置项 | 优先级 |
|------|--------|--------|
| **代理** | 端口、sidecar 路径、健康检查间隔 | Phase 3 |
| **存储** | 数据目录、会话保留天数、JSONL 压缩策略 | V3 |
| **通知** | 渠道异常通知、配额预警 | Phase 4 |
| **语义搜索** | ONNX 模型路径、HNSW 参数 | V4 |

## 7. 实现阶段

| Phase | 内容 |
|-------|------|
| **Phase 1** | Settings 页面框架 + AI Configuration（Base URL / API Key / Model）|
| **Phase 2** | Session Scanning 配置（Auto-scan / Min messages / Enabled Agents）|
| **Phase 3** | 代理配置（sidecar 端口、路径）— sidecar 稳定后 |
| **V4+** | Display 配置、通知配置、存储配置 |

## 8. AiClient 设计

```rust
// crates/core/src/ai.rs
pub struct AiConfig {
    pub base_url: String,
    pub api_key: String,
    pub summary_model: String,
    pub max_tokens: u32,
    pub timeout_secs: u32,
}
```

**配置来源优先级：**

```
1. settings 表 (用户手动配置)
2. settings.json 的 ANTHROPIC_* env vars (Agent 配置页)
3. 默认值 (Phase 1 直连 DeepSeek)
```

**Phase 1 (直连)：**

```
AiClient.base_url = settings.json → ANTHROPIC_BASE_URL
                  或 settings 表 → ai.base_url
                  或 默认 https://api.deepseek.com/anthropic
```

**Phase 3 (代理)：**

```
AiClient.base_url = http://127.0.0.1:11837   ← 不可编辑
                   sidecar → model-router → 上游
```
