# Codex 配置支持

## 概述

为 TokenFleet Switch 添加 OpenAI Codex CLI 的代理模式和直连模式配置支持，
参照 [cc-switch](https://github.com/farion1231/cc-switch) 的实现模式。

## 核心差异: Codex vs ClaudeCode

| | ClaudeCode | Codex |
|---|---|---|
| 配置文件 | `~/.claude/settings.json` (JSON) | `~/.codex/auth.json` + `config.toml` (TOML) |
| 协议 | `anthropic_messages` | `openai_responses` (`wire_api = "responses"`) |
| API Key 字段 | `ANTHROPIC_AUTH_TOKEN` | `OPENAI_API_KEY` in auth.json |
| Base URL | 顶层 `ANTHROPIC_BASE_URL` | `[model_providers.custom].base_url` |
| 模型选择 | 4 槽位 (Haiku/Sonnet/Opus/主) | 单默认模型 + 模型目录 |
| 配置读写 | 读 settings.json + DB | **只写不读**,纯 DB 恢复 |
| 模型目录 | 不需要 | `token-fleet-switch-model-catalog.json` |

## 文件结构

```
~/.codex/
├── auth.json                                  # { OPENAI_API_KEY: "..." }
├── config.toml                                # model_provider + base_url + wire_api
└── token-fleet-switch-model-catalog.json      # 用户自选模型列表
```

## UI 布局

```
┌─ Codex Tab ────────────────────────────────────┐
│                                                 │
│  [代理] ═══════════════════ [直连]              │
│                                                 │
│  ┌─ 模式配置 (代理/直连 二选一显示) ──────┐     │
│  │ 代理: 端口 + Token + [应用配置]         │     │
│  │ 直连: 渠道下拉 + URL + wire_api +[应用] │     │
│  └─────────────────────────────────────────┘     │
│                                                 │
│  ┌─ 模型目录 ─────────────────────────────┐     │
│  │ 默认模型: [▼ 下拉选择]                   │     │
│  │ ┌─ model ─── displayName ── ctxWin ─┐  │     │
│  │ │ gpt-5.5   GPT-5.5         272K   ×│  │     │
│  │ │ glm-5     GLM-5           128K   ×│  │     │
│  │ └───────────────────────────────────┘  │     │
│  │ [+ 添加模型]                             │     │
│  └─────────────────────────────────────────┘     │
│                                                 │
│  ┌─ 配置预览 ─────────────────────────────┐     │
│  │ ── auth.json ──                        │     │
│  │ { "OPENAI_API_KEY": "..." }            │     │
│  │ ── config.toml ──                      │     │
│  │ model_provider = "custom"              │     │
│  │ model = "gpt-5.5"                      │     │
│  │ [model_providers.custom]               │     │
│  │ base_url = "http://127.0.0.1:11837/v1" │     │
│  │ wire_api = "responses"                 │     │
│  │ model_catalog_json = "..."             │     │
│  └─────────────────────────────────────────┘     │
└─────────────────────────────────────────────────┘
```

## 数据流

### 加载 (打开页面 / 切换 Agent tab)

```
loadAgentConfig(agentType) → DB
  → 上次模式 (proxy/direct)
  → 上次渠道 ID
  → 上次默认模型
  → 上次 model catalog 列表
  → 不读 ~/.codex/* (Codex 配置文件只写不读)
```

### 应用 (点击按钮)

```
applyCodexConfig(model, channelId?, mode, catalogModels)
  1. persist_agent_config(...) → 写 DB
  2. 写 ~/.codex/auth.json
  3. 写 ~/.codex/config.toml
  4. 写 ~/.codex/token-fleet-switch-model-catalog.json
```

### 代理模式数据流

```
Codex CLI
  → POST http://127.0.0.1:11837/v1/responses
  → body: { "model": "{catalog中的model}" }
  → proxy 检测 UA 含 "codex"
  → 按 openai_responses 协议路由
  → 查 model-mappings 匹配 upstreamName
  → bridge: responses ↔ anthropic_messages 转换
  → 上游渠道
```

### 直连模式数据流

```
Codex CLI
  → POST {channel_base_url}/v1/responses
  → body: { "model": "{catalog中的model}" }
  → Authorization: Bearer {OPENAI_API_KEY}
  → 渠道 openai_responses 协议
  → 直接上游
```

## 模型目录规则

| | 代理模式 | 直连模式 |
|---|---|---|
| 可选模型池 | 所有 `openai_responses` 渠道的全部 binding | 选中渠道的 binding |
| 切换渠道 | 不影响已有 catalog | 清空 catalog,重新选 |
| catalog 约束 | `slug` = model-mapping 的 `upstreamName` | 同 |

## DB 存储字段

```
agent.Codex.{mode}.channel_id       # 渠道 ID (直连模式)
agent.Codex.{mode}.model            # 默认模型名
agent.Codex.{mode}.catalog_models   # JSON 数组: ["gpt-5.5","glm-5",...]
agent.Codex.{mode}.wire_api         # "responses" | "chat"
agent.Codex.last_mode               # "proxy" | "direct"
```

## 实施 Phase

### Phase 1: Tauri 后端 — Codex 配置读写 ✅

**新建 `crates/agent-config/src/codex_config.rs`** ✅

- `CodexMode` enum (Proxy / Direct) ✅
- `write_codex_proxy(codex_dir, port, auth_token, model, catalog_models)` ✅
- `write_codex_direct(codex_dir, base_url, api_key, model, catalog_models)` ✅
- `generate_model_catalog(models, template)` → catalog JSON ✅
- 静态模板: `crates/agent-config/src/resources/gpt5_5_template.json` ✅
- 11 个单元测试全部通过 ✅

### Phase 2: Tauri 命令 ✅

**新增 `apply_codex_config` 命令** ✅

位置: `apps/desktop/src-tauri/src/lib.rs:2597-2700`

参数:
- `mode: String` - "proxy" 或 "direct"
- `model: String` - 默认模型名
- `catalog_models: Vec<CodexCatalogModelInput>` - 模型目录
- `channel_id: Option<String>` - 渠道 ID (直连模式必需)
- `base_url: Option<String>` - 渠道 base URL (直连模式必需)
- `api_key: Option<String>` - 渠道 API key (直连模式必需)

功能:
- 代理模式: 生成随机 token,写 proxy 配置到 DB + 文件 ✅
- 直连模式: 用渠道 API key,写直连配置到 DB + 文件 ✅
- 生成 model catalog JSON ✅
- 已在 `invoke_handler` 中注册 ✅

### Phase 3: 前端 AgentConfigPage 通用化 ✅

**新增 Codex invoke 函数** ✅

位置: `apps/desktop/src/invoke.ts:691-713`

- `CodexCatalogModel` 接口 ✅
- `applyCodexConfig()` 函数 ✅

**AgentConfigPage 新增 Codex 支持** ✅

位置: `apps/desktop/src/pages/AgentConfigPage.tsx`

- 添加 "Codex" 到 ALL_AGENTS ✅
- Codex 状态变量 (mode, defaultModel, catalogModels) ✅
- Codex 配置 UI ✅
  - 模式切换 (代理/直连) ✅
  - 渠道选择 (直连模式) ✅
  - 模型目录管理 (添加/删除) ✅
  - 默认模型选择 ✅
  - 配置预览 (auth.json + config.toml) ✅
  - 应用按钮 ✅

**编译验证** ✅

- TypeScript: 无错误 ✅
- Vite build: 成功 ✅
- AgentConfigPage chunk: 25.63 kB ✅

### Phase 4: 渠道 ✅ (运行时配置)

**TokenFleet AI 等渠道添加 `openai_responses` 协议** ✅

需要在运行时通过 Admin UI 或 API 为支持 OpenAI Responses API 的渠道添加协议声明。

配置方式:
```bash
# 通过 Admin API 更新渠道协议
curl -X PATCH http://127.0.0.1:11837/admin/channels/{channelId} \
  -H "x-admin-key: {key}" \
  -H "Content-Type: application/json" \
  -d '{
    "protocols": "[\"anthropic_messages\", \"openai_responses\"]"
  }'
```

**支持的渠道:**
- TokenFleet AI (已支持 openai_responses)
- DeepSeek Official (已支持)
- 其他支持 OpenAI Responses API 的渠道

## 总结

✅ **Phase 1**: Tauri 后端 Codex 配置读写模块
- `codex_config.rs` 实现 ✅
- 11 个单元测试全部通过 ✅

✅ **Phase 2**: Tauri 命令
- `apply_codex_config` 命令实现 ✅
- 支持 proxy/direct 模式 ✅
- 生成 model catalog ✅

✅ **Phase 3**: 前端 AgentConfigPage
- Codex invoke 函数 ✅
- Codex 配置 UI ✅
- 模型目录管理 ✅
- TypeScript 编译通过 ✅
- Vite build 成功 ✅

✅ **Phase 4**: 渠道协议 (运行时配置)
- 文档说明 ✅
- 需要运行时配置 ✅

## 使用方法

1. 启动 Tauri 开发服务器: `make dev`
2. 打开 Agent 配置页面
3. 选择 "Codex" tab
4. 配置模式 (代理/直连)
5. 添加模型到目录
6. 选择默认模型
7. 点击 "应用配置"
8. 启动 Codex CLI,使用配置的模型

## 文件清单

### 新增文件
- `crates/agent-config/src/codex_config.rs` - Codex 配置模块
- `crates/agent-config/src/resources/gpt5_5_template.json` - gpt-5.5 模型模板
- `docs/codex-config.md` - 实施文档

### 修改文件
- `crates/agent-config/Cargo.toml` - 添加 toml 依赖
- `crates/agent-config/src/lib.rs` - 导出 codex_config 模块
- `apps/desktop/src-tauri/src/lib.rs` - 添加 apply_codex_config 命令
- `apps/desktop/src/invoke.ts` - 添加 Codex invoke 函数
- `apps/desktop/src/pages/AgentConfigPage.tsx` - 添加 Codex UI

## TDD 策略

每个 Phase 先写测试 → RED → 实现 → GREEN:

1. `codex_config.rs`: 单元测试 (write/read round-trip, catalog generation)
2. Tauri 命令: 集成测试
3. 前端 chartUtils 模式: 已有 vitest 框架,为新组件加测试
4. 渠道: API 层面验证
