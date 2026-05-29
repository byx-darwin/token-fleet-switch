# 0009 - Session Storage Design

## 1. 定位

> AI 编码时代的统一会话档案 —— 跨工具搜索、回溯、审计每一次 AI 协作。

TokenFleet Switch 不是另一个 AI 会话管理工具。它是串联 12 种 AI 编码代理的历史记录、提供统一搜索和恢复入口的基础设施层。一句话：**把所有 AI 对话变成可搜索、可回溯、可继续的项目资产**。

## 2. 路线图

```
V1 (已完成)            V2 (已完成)              V3 (计划中)              V4 (远期)
─────────────────    ─────────────────    ─────────────────    ─────────────────
 sessions 表          ✅ FTS5 全文搜索       AI 摘要生成            自建 HNSW 语义搜索
 5 Agent 扫描         ✅ 恢复命令复制         自动标签               双路混合检索
 Agent 筛选 Tab       ✅ 删除会话+源文件      压缩归档               自然语言查询
 时间线分组           ✅ 会话预览面板         JSONL → gzip           向量索引持久化
 项目筛选             ✅ Agent 统计卡片       500-token 摘要          FAQ / RAG 问答
 自动扫描             ✅ 项目筛选下拉         
                      ✅ 自动扫描(页面加载)    
```

| Phase | 核心能力 | 用户价值 |
|-------|---------|---------|
| **V1** | 统一浏览：一张表看 5 种 Agent 的所有历史 | "我知道昨天改过那个 bug 但忘了在哪" |
| **V2** | 快速定位 + 操作：全文搜索 + 恢复 + 删除 | "找到这段对话，复制命令继续工作" |
| **V3** | AI 理解：自动摘要 + 标签 + 归档压缩 | "不用打开对话就知道做了什么" |
| **V4** | 语义搜索：自然语言查找历史对话 | "帮我找到哪个 session 修改了 JWT 中间件" |

## 3. Storage Decision

**SQLite is the right choice for AI session storage.**

Three independent reviews (DBA, AI Architect, Pragmatic Engineer) reached consensus:
SQLite handles millions of rows, FTS5 full-text search operates at <100ms for
millions of documents, and the `Storage` trait abstraction already provides a
clean migration path to PostgreSQL if ever needed.

| Concern | Verdict |
|---------|---------|
| Data volume (3K+ sessions/year) | SQLite single-db limit is 281 TB -- well within comfort zone |
| Full-text search latency | FTS5 < 100ms for million-row datasets |
| Semantic search | V4: self-built HNSW with ONNX MiniLM embeddings (no external dependency) |
| Multi-Agent format compatibility | Unified `agent_type` column + file-system original files |

**Why not AgentDB for embeddings?**

AgentDB (ruflo) provides HNSW but: (a) requires external service dependency, (b) no offline mode,
(c) coupling to a specific framework. A self-contained solution (ONNX + HNSW in-process) is simpler
to deploy, zero-cost, and works fully offline. See Section 8 for details.

## 4. Schema

### V5: Session metadata table (current)

```sql
CREATE TABLE IF NOT EXISTS sessions (
    id              TEXT PRIMARY KEY,
    agent_type      TEXT NOT NULL,           -- ClaudeCode | Cursor | Copilot | ...
    external_id     TEXT NOT NULL,           -- Agent-native session ID
    title           TEXT NOT NULL DEFAULT '',-- First user message, truncated 80 chars
    summary         TEXT NOT NULL DEFAULT '',-- AI-generated 40-60 char summary (V3)
    project_path    TEXT NOT NULL DEFAULT '',
    file_path       TEXT NOT NULL DEFAULT '',-- Original .jsonl file path
    message_count   INTEGER NOT NULL DEFAULT 0,
    total_tokens    INTEGER NOT NULL DEFAULT 0,
    tags            TEXT NOT NULL DEFAULT '[]', -- JSON array: user-defined + AI auto-tagged
    last_active_at  TEXT NOT NULL,
    created_at      TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_sessions_agent
    ON sessions(agent_type, last_active_at);
CREATE INDEX IF NOT EXISTS idx_sessions_project
    ON sessions(project_path);

-- FTS5 full-text index on title + summary
CREATE VIRTUAL TABLE IF NOT EXISTS sessions_fts
    USING fts5(title, summary, content='sessions', content_rowid='rowid');
```

### V6: Add embedding column (V4 phase)

```sql
ALTER TABLE sessions ADD COLUMN embedding BLOB;
-- 384-dim f32 vector = 384 * 4 = 1536 bytes per session
-- 10K sessions = ~15MB total storage
```

### Design Principles

| Principle | Implementation |
|-----------|---------------|
| Index only, don't duplicate content | Original `.jsonl` files stay on disk; SQLite stores metadata |
| One table for 12 agents | `agent_type` column distinguishes; shared schema, shared search |
| FTS5 first, HNSW later | V2 uses keyword search; V4 adds self-built HNSW semantic layer |
| AI summary is cached | Generated once, stored in `summary`, reused indefinitely |
| Embedding is local | 1536 bytes BLOB, recomputed on summary update only |

## 5. Agent Data Sources

All 12 agent types store sessions as `.jsonl` files. Only the root directory differs.

| Agent | Session Root | Format |
|-------|-------------|--------|
| Claude Code | `~/.claude/projects/*/` | `.jsonl` |
| Cursor | `~/.cursor/workspace/*/` | `.jsonl` |
| Windsurf | `~/.codeium/windsurf/*/` | `.jsonl` |
| Cline | `~/.cline/history/*/` | `.jsonl` |
| Gemini CLI | `~/.gemini/history/*/` | `.jsonl` |
| Copilot | `~/.github-copilot/sessions/*/` | `.jsonl` |
| KiloCode | `~/.kilo-code/sessions/*/` | `.jsonl` |
| Antigravity | `~/.antigravity/sessions/*/` | `.jsonl` |
| Augment | `~/.augment/sessions/*/` | `.jsonl` |
| OpenCode | `~/.opencode/sessions/*/` | `.jsonl` |
| Hermes | `~/.hermes/sessions/*/` | `.jsonl` |
| Pi | `~/.pi/sessions/*/` | `.jsonl` |

The `SessionScanner` already supports all 12 types through `AgentType` and `AgentRoot`.

## 6. V2 功能详情

### 6.1 恢复会话（已实现）

**设计决策：** 不自动打开终端（用户终端已经很多），改为**复制恢复命令到剪贴板**。

```
用户点 ▶️ →
  后端查询 session → 构建命令: cd /path && claude --resume {id}
  → pbcopy 写入剪贴板 → 前端显示 "Copied!" (2秒后恢复图标)
  → 用户自行 paste 到终端
```

**当前支持:** Claude Code（唯一支持 CLI `--resume` 的 Agent）。

### 6.2 删除会话（已实现）

**设计：** 先删 JSONL 源文件，再删 DB 记录，防止下次扫描重新导入。

```
用户点 🗑️ → 显示 "Delete? Yes No" (自定义确认，替换浏览器 confirm)
  → Yes → 后端: remove_file(JSONL) + DELETE FROM sessions
  → 列表即时刷新
```

### 6.3 Agent 统计卡片（已实现）

页面顶部显示各 Agent 的会话数和消息数：

```
Claude   Codex   OpenCode   Openclaw   Hermes
 1200     300      250         150        119
 50K msgs                                           
```

### 6.4 项目筛选（已实现）

下拉菜单按项目（最后一级目录名）过滤会话，与 Agent 标签联动：

```
[All Projects v]  ← 下拉选择项目
token-fleet-switch (890)
agent-proxy-rust (450)
...
```

### 6.5 自动扫描（已实现）

进入会话页面时自动触发后台扫描（不显示 loading），新会话静默入库。

### 恢复能力矩阵

```
┌──────────────────┬───────────────────────────────────────────────────────────────┐
│ 恢复方式          │  Agent                                                        │
├──────────────────┼───────────────────────────────────────────────────────────────┤
│                   │                                                               │
│ CLI 直接恢复      │  Claude Code    claude --resume {session_id}                  │
│ (终端执行)        │  Gemini CLI     gemini --resume {session_id}                  │
│                   │                                                               │
├──────────────────┼───────────────────────────────────────────────────────────────┤
│                   │                                                               │
│ 项目级恢复        │  Cursor         cursor --reuse-window --folder {project_path} │
│ (重开项目)        │  Windsurf       windsurf --reuse-window --folder {project_path│
│                   │                                                               │
├──────────────────┼───────────────────────────────────────────────────────────────┤
│                   │                                                               │
│ 命令复制到剪贴板  │  Copilot        (GitHub Copilot Chat 无恢复 API)              │
│ + Toast 提示      │  Cline          同上                                          │
│                   │  KiloCode       同上                                          │
│                   │  Antigravity    同上                                          │
│                   │  Augment        同上                                          │
│                   │  OpenCode       同上                                          │
│                   │  Hermes         同上                                          │
│                   │  Pi             同上                                          │
│                   │                                                               │
└──────────────────┴───────────────────────────────────────────────────────────────┘
```

### 恢复流程

```
User clicks "Continue Session"
         │
         ├── Agent 支持 CLI 恢复?
         │       └── Yes → 打开终端，自动执行恢复命令
         │              例: claude --resume abc123
         │
         ├── Agent 支持项目级恢复?
         │       └── Yes → 打开终端，自动执行项目打开命令
         │              例: cursor --reuse-window --folder /path/to/project
         │
         └── 不支持恢复?
                 └── 复制会话 ID + 项目路径到剪贴板
                     Toast: "会话信息已复制到剪贴板，请在 {Agent} 中手动查找"
```

### 恢复 UI

```
┌───────────────────────────────────────────────┐
│  修复 token 脱敏逻辑逻辑                          │
│  ──────────────────────────────────────────   │
│  Project:  token-fleet-switch                  │
│  Agent:    Claude Code                         │
│  Messages: 142                                 │
│  Tokens:   45,000                              │
│                                                │
│  ┌────────────────────────────────────────┐    │
│  │  ▶ 继续对话 (claude --resume)          │    │  ← 主按钮
│  └────────────────────────────────────────┘    │
│  ┌────────────────────────────────────────┐    │
│  │  📋 复制会话 ID                        │    │  ← 次按钮
│  └────────────────────────────────────────┘    │
│  ┌────────────────────────────────────────┐    │
│  │  🗑 删除会话                           │    │  ← 危险按钮
│  └────────────────────────────────────────┘    │
└───────────────────────────────────────────────┘
```

### 6.6 V3: AI 摘要生成（方案）

**数据流：**

```
scan_sessions 发现新会话 (summary 为空)
       │
       ▼
  读 JSONL → 取前 3 条 user + 后 3 条 assistant
       │
       ▼
  拼 prompt:
  "Summarize this coding session in one sentence (60 chars max, Chinese): ..."
       │
       ▼
  reqwest::post(API_URL) → Haiku/DeepSeek → 返回摘要
       │
       ▼
  存 sessions.summary (永久缓存，不再调 API)
```

**统一 AI 配置 (AiClient)：**

项目内所有 AI 调用（摘要、标签、未来语义搜索）共用同一个 `AiClient`。

```
Phase 1 (当前):  直连上游（sidecar 未就绪）
  Tauri → reqwest.post("https://api.deepseek.com/anthropic/v1/messages")
        └── 读 ANTHROPIC_BASE_URL / ANTHROPIC_AUTH_TOKEN

Phase 3 (sidecar 稳定后):  删除直连，只走代理
  Tauri → reqwest.post("http://127.0.0.1:11837/v1/messages")
        └── agent-proxy-rust → model-router → 最便宜渠道 → 上游
```

| 设计决策 | 理由 |
|---------|------|
| Phase 1 直连 | sidecar 还没跑起来，先调上游 API 把功能做出来 |
| Phase 3 切代理 | sidecar 已有渠道选择、故障转移、成本记录，不再重复造轮子 |
| 一个实例复用 | AppState 初始化一次，所有 AI 任务共用 |
| 两阶段仅改 URL | 代码逻辑一致，一行 diff 完成切换 |

> **注意：** AiClient 仅适用于项目内部 AI 调用（摘要等），与 Agent 配置页的 Proxy/Direct 切换无关。Agent 配置页保持不变。

**触发时机：** 扫描时后台静默，不阻塞页面。

**成本：**

| 项目 | 值 |
|------|-----|
| 每条输入 | ~2000 tokens |
| 每条输出 | ~60 tokens |
| 单条费用 | ~$0.001 |
| 2000 条存量 | ~$2 |
| 月增 100 条 | ~$0.10 |

**摘要格式：**

```
sessions.summary = "修复了 ANTHROPIC_AUTH_TOKEN 明文展示的安全漏洞，涉及 claude_config.rs 和 AgentConfigPage.tsx"
```

**关键点：**
- 只调一次 — 生成后缓存，永久复用
- 不依赖特定 Agent — 摘要只关心对话内容
- 后台静默 — 不阻塞 UI
- 两种触发方式：扫描新会话时自动生成 + 点开会话时懒生成
- 通过 `ai.auto_summary` 开关控制
- 摘要语言可配置（`ai.summary_lang`: zh/en）
- 列表显示：有摘要显示摘要，无摘要显示原标题

**懒摘要流程：**
```
用户点开会话 → get_session_messages
  → 检查 summary 为空 + auto_summary = true
  → tokio::spawn 后台调 AiClient.chat()
  → 成功 → UPDATE sessions SET summary = ...
  → 下次打开页面直接显示
```

## 7. 压缩策略

会话文件从磁盘上的原始 JSONL 到内存中的向量索引，经过三条压缩管线。

```
原始 JSONL                      gzip 归档                       AI 摘要                      ONNX 向量
~200KB/session    ──5:1──►     ~40KB/session    ──20:1──►     ~2KB/session    ──1.3:1──►     ~1.5KB/session
                                                                                            (384-dim f32)

压缩比 5:1                      压缩比 100:1                    压缩比 133:1
(累积 5:1)                      (累积 100:1)                   (累积 133:1)
```

| 层级 | 格式 | 大小 | 压缩比 | 用途 | 恢复能力 |
|------|------|------|--------|------|---------|
| L0 原始 | JSONL 文件 | ~200KB/session | 1:1 | 完整记录、恢复对话 | 100% 完整恢复 |
| L1 归档 | gzip | ~40KB/session | 5:1 | 磁盘长期存储 | 解压后完整恢复 |
| L2 摘要 | 文本 (500 tokens) | ~2KB/session | 100:1 | 快速浏览、FTS5 搜索 | 不可恢复对话 |
| L3 向量 | f32[384] | ~1.5KB/session | 133:1 | 语义搜索、相似度 | 不可恢复对话 |

### 压缩触发策略

```
每次扫描完成
      │
      ├── 新会话 → L0 (JSONL 已存在)
      │          → L3 (ONNX embedding, 实时生成)
      │
      └── 批量任务 (后台, 每 6 小时)
           ├── L1 (gzip 归档 >30 天的会话文件)
           └── L2 (AI 摘要生成, 新会话 + 摘要为空)
```

### 存储估算

| 会话数量 | L0 原始 | L1 归档 | L2 摘要 | L3 向量 | 总计 |
|---------|--------|--------|--------|--------|------|
| 500     | 100MB  | 20MB   | 1MB    | 0.75MB | ~122MB |
| 2,000   | 400MB  | 80MB   | 4MB    | 3MB    | ~487MB |
| 10,000  | 2GB    | 400MB  | 20MB   | 15MB   | ~2.4GB |

> 注: L0 可以定期清理（删除 >90 天 JSONL），保留 L1 归档即可。

## 8. 嵌入方案（自建，不依赖 AgentDB）

V4 语义搜索采用完全自建的方案，不依赖任何外部服务或框架。

### 架构概览

```
┌─────────────────────────────────────────────────────┐
│                   TokenFleet Switch                  │
│  ┌───────────────────────────────────────────────┐  │
│  │              EmbeddingService                  │  │
│  │  ┌──────────────┐  ┌──────────────────────┐   │  │
│  │  │ ONNX Runtime  │  │  HNSW Index (内存)   │   │  │
│  │  │ (all-MiniLM)  │  │  < 3MB for 2000 vec  │   │  │
│  │  └──────┬───────┘  └──────────┬───────────┘   │  │
│  │         │                     │                │  │
│  │    Text → f32[384]       Query → topK IDs     │  │
│  └─────────┼─────────────────────┼────────────────┘  │
│            │                     │                    │
│  ┌─────────▼─────────────────────▼────────────────┐  │
│  │              SQLite sessions                   │  │
│  │         embedding BLOB (1.5KB/row)             │  │
│  └────────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────┘
```

### 模型选型

| 参数 | 值 |
|------|-----|
| 模型 | Xenova/all-MiniLM-L6-v2 (ONNX) |
| 维度 | 384 |
| 量化 | INT8 (标准 ONNX 量化) |
| 磁盘占用 | ~80MB (模型文件) |
| 内存占用 | ~100MB (模型加载) + ~3MB (2000 条向量 HNSW 索引) |
| 推理速度 | < 10ms/sentence (CPU only, M1/M2) |
| API 费用 | $0 (完全本地) |

### 启动与索引策略

```
应用启动
    │
    ├── 1. 加载 ONNX 模型 (< 200ms)
    │
    ├── 2. 从 SQLite 读取所有 embedding BLOB
    │       SELECT id, embedding FROM sessions WHERE embedding IS NOT NULL
    │
    ├── 3. 构建内存 HNSW 索引
    │       2000 条 → ~50ms, 3MB 内存
    │       10000 条 → ~200ms, 15MB 内存
    │
    └── 4. 注册钩子: 新会话摘要生成后自动更新向量
            摘要变化 → 重新生成 embedding → 更新 BLOB → 更新 HNSW 索引
```

### 持久化策略

| 数据规模 | 策略 |
|---------|------|
| < 10,000 条 | 纯内存 HNSW。启动时从 SQLite BLOB 重建索引。O(n) 重建，无额外磁盘 I/O。 |
| > 10,000 条 | HNSW 索引持久化到磁盘（mmap 文件）。增量更新，避免全量重建。 |
| > 100,000 条 | 考虑 IVF + PQ 混合索引，评估是否引入外部向量数据库。 |

### 搜索流程

```
User query: "改 JWT 中间件的 session"
        │
        ├── 1. FTS5 关键词搜索 (title + summary)
        │       SQL: SELECT * FROM sessions_fts WHERE sessions_fts MATCH 'JWT 中间件'
        │       返回: [sess_102, sess_455]  精确关键词匹配
        │
        ├── 2. HNSW 语义搜索 (embedding cosine)
        │       vec = embed("改 JWT 中间件的 session")  // f32[384], < 10ms
        │       topK = hnsw.search(vec, k=20)            // < 5ms
        │       返回: [sess_102, sess_89, sess_455]  语义相似
        │
        └── 3. 双路合并
                ┌─────────────────────────────┐
                │  FTS5 结果 (精确匹配)         │  ← 权重 0.6
                │  HNSW 结果 (语义相似)         │  ← 权重 0.4
                │                              │
                │  合并去重 → 按加权分数排序     │
                │  标注匹配来源 (keyword/semantic/both) │
                └─────────────────────────────┘
```

### 为什么不用 AgentDB?

| 对比维度 | AgentDB (ruflo) | 自建 (ONNX + HNSW) |
|---------|----------------|-------------------|
| 部署方式 | 外部服务，需 ruflo CLI | 内嵌进程，零外部依赖 |
| 离线可用 | 否 (需要 ruflo daemon) | 是 (纯本地) |
| API 费用 | $0 (本地推理) | $0 (本地推理) |
| 框架耦合 | 绑定 ruflo 生态 | 独立，可迁移 |
| 磁盘占用 | 共享 ruflo 数据目录 | 仅 ONNX 模型 80MB + BLOB |
| 适用场景 | ruflo 多项目集群 | 单项目桌面应用 |

## 9. UI Design

```
┌─────────────────────────────────────────────────────────────┐
│  Sessions                                                   │
│  ┌─────────────────────────────────────────────────────┐    │
│  │  ⌘K 搜索会话...                                      │    │
│  └─────────────────────────────────────────────────────┘    │
│  ┌──────────┬──────────────────────────────────────────┐    │
│  │ Agent    │ [All:1523] [Claude:890] [Cursor:234] ... │    │
│  │ Filter   │                                          │    │
│  │ Tabs     │                                          │    │
│  ├──────────┼──────────────────────────────────────────┤    │
│  │          │  ┌──────────────────────────────────┐    │    │
│  │ Session  │  │ 🟢 Claude . 修复 token 脱敏      │    │    │
│  │ List     │  │   142 msgs . 45K tokens . 今天    │    │    │
│  │          │  └──────────────────────────────────┘    │    │
│  │ ──────── │  ┌──────────────────────────────────┐    │    │
│  │ Today    │  │ 🟣 Cursor . 重构 ChannelPage      │    │    │
│  │  ● sess1 │  │   89 msgs . 23K tokens . 昨天     │    │    │
│  │  ○ sess2 │  └──────────────────────────────────┘    │    │
│  │  ○ sess3 │  ┌──────────────────────────────────┐    │    │
│  │ ──────── │  │ 🟡 Copilot . API doc update      │    │    │
│  │ Yesterday│  │   56 msgs . 12K tokens . 前天     │    │    │
│  │  ○ sess4 │  └──────────────────────────────────┘    │    │
│  │  ○ sess5 │                                          │    │
│  │ ──────── │  单击任意会话 → 右侧展开预览面板           │    │
│  │ This Wk  │                                          │    │
│  │  ○ ...   │                                          │    │
│  └──────────┴──────────────────────────────────────────┘    │
└─────────────────────────────────────────────────────────────┘
```

### Preview Panel (right side, shown on click)

```
┌──────────────────────────────────────────┐
│  修复 token 脱敏逻辑逻辑                     │
│  ─────────────────────────────────────   │
│  Project:  token-fleet-switch             │
│  Agent:    Claude Code                    │
│  Messages: 142                            │
│  Tokens:   45,000                         │
│  Tags:     [bug-fix] [security] [frontend]│
│                                           │
│  Summary:                                 │
│  修复了 AgentConfigPage 中 ANTHROPIC_     │
│  AUTH_TOKEN 明文展示的安全漏洞...           │
│                                           │
│  ┌─────────────────────────────────┐      │
│  │  ▶ 继续对话 (claude --resume)   │      │  ← 3 种恢复方式
│  └─────────────────────────────────┘      │
│  ┌─────────────────────────────────┐      │
│  │  📋 复制会话信息                 │      │
│  └─────────────────────────────────┘      │
│  ┌─────────────────────────────────┐      │
│  │  🗑 删除会话                    │      │
│  └─────────────────────────────────┘      │
└──────────────────────────────────────────┘
```

### Key Interactions

| Interaction | Description |
|-------------|-------------|
| ⌘K global search | Spotlight-style, filters list instantly as you type |
| Agent filter tabs | Click to show only sessions from a specific agent |
| Timeline grouping | Today / Yesterday / This Week / Older -- auto-collapsed |
| Preview panel | Click a session -> right panel shows metadata (no page navigation) |
| Quick preview | Reads first 5 and last 5 messages from the JSONL file |
| Continue Session | Context-aware: CLI resume / project reopen / clipboard copy + Toast |
| Tags | Auto-tagged by AI (bug-fix / feature / refactor / discussion) + manual tags |

## 10. Search Strategy

```
User types "改 JWT 中间件"
       │
       ├──→ [V2] FTS5 关键词搜索 (title + summary)
       │       └── Exact match: "JWT" hits "JWT 中间件重构"
       │       └── Latency: < 10ms (millions of rows)
       │
       └──→ [V4] 自建 HNSW 语义搜索 (embedding cosine)
               └── Semantic match: "改 JWT 中间件" ~= "重构认证层"
               └── Latency: embed < 10ms + search < 5ms
                       │
                       └──→ 双路合并
                             ├── FTS5 matches (weight: 0.6) ← 精确优先
                             ├── HNSW matches (weight: 0.4) ← 语义补充
                             ├── Dedup by session ID
                             ├── Sort by weighted score DESC
                             └── Annotate match source (keyword / semantic / both)

搜索结果 UI:

┌──────────────────────────────────────────────┐
│  ⌘K  "改 JWT 中间件"                          │
│  ─────────────────────────────────────────── │
│  ★ sess_102  JWT 中间件重构          [both]   │  ← 双路命中, 最高权重
│  ● sess_455  认证层性能优化           [semantic]│  ← 语义匹配
│  ● sess_89   token 过期处理           [keyword] │  ← 关键词匹配
│  ● sess_201  API 安全加固             [semantic]│
│  ...                                         │
└──────────────────────────────────────────────┘
```

### 实现规划

| Phase | Search Type | Implementation | Trigger |
|-------|------------|---------------|---------|
| V2 (now) | FTS5 keyword | SQLite FTS5 on title+summary | This milestone |
| V4 | + Self-built HNSW semantic | ONNX MiniLM + in-memory HNSW | V3 完成后 |
| V4.1 | + Hybrid ranking | Weighted merge (FTS5*0.6 + HNSW*0.4) | Semantic search stable |
| V5 | + FAQ/RAG | Semantic search + LLM answer generation | >10K sessions |

## 11. Summary Generation (V3)

For semantic search and quick browsing, each session needs a 40-60 character summary.
This is generated once and cached in the `summary` column.

```
Scan finds new session ->
  Read first 3 user messages + last 3 assistant responses ->
  Send to small local model (Haiku-level) ->
  "Summarize this coding session in one sentence (60 chars max): ..." ->
  Store in sessions.summary ->
  (V4) Generate embedding (384-dim MiniLM) ->
  (V4) Store in sessions.embedding BLOB ->
  (V4) Update in-memory HNSW index

批量处理:
  - 每次扫描后检查无摘要的会话
  - 每批最多 10 条 (控制 API 调用频率)
  - 失败重试 3 次, 间隔 5 秒
  - 摘要为空时降级为 title (前 60 字符)
```

### 自动标签

标签由 AI 从摘要中推断，存储为 JSON 数组：

```json
["bug-fix", "security", "frontend"]
```

预定义标签集合（可扩展）：

| 类别 | 标签 |
|------|------|
| 任务类型 | `bug-fix`, `feature`, `refactor`, `docs`, `test`, `config` |
| 技术领域 | `frontend`, `backend`, `database`, `api`, `security`, `devops` |
| 影响范围 | `critical`, `major`, `minor`, `cosmetic` |

## 12. 成本估算

### 一次性成本

| 项目 | 方案 | 费用 |
|------|------|------|
| AI 摘要生成 | Haiku API, ~500 token/session, 500 sessions backlog | $2 - $4 |
| 嵌入模型 | ONNX all-MiniLM-L6-v2, 本地 | $0 |
| 存储 | SQLite BLOB + gzip 归档 | $0 |
| **总计** | | **$2 - $4** |

### 月度增量成本

| 项目 | 方案 | 费用 |
|------|------|------|
| AI 摘要生成 | ~20 new sessions/month, Haiku API | ~$0.10 / 月 |
| 嵌入推理 | 本地 ONNX, CPU only | $0 |
| 存储增量 | ~4MB JSONL + ~1MB metadata/month | $0 |
| **总计** | | **~$0.10 / 月** |

### 零成本路径

如果完全没有 API 预算：

| 功能 | 降级方案 |
|------|---------|
| AI 摘要 | 使用 title (前 60 字符) 替代 |
| 自动标签 | 跳过 AI 标签，仅保留手动标签 |
| 语义搜索 | 仅使用 FTS5 关键词搜索 |
| 嵌入生成 | 摘要为空时不生成 embedding |

> 结论：AI 摘要是锦上添花。核心功能（扫描、搜索、恢复）零 API 成本即可运行。

## 13. 功能矩阵

四象限分析，指导实现优先级。

```
                    低成本                              高成本
                    ┌─────────────────────────┬─────────────────────────┐
                    │                          │                          │
                    │  ★★★ 优先做              │  ★★ 规划好再做           │
                    │                          │                          │
   高价值           │  . FTS5 全文搜索          │  . AI 摘要生成            │
                    │  . Agent 筛选 Tab         │  . 自动标签               │
                    │  . 时间线分组             │  . 双路搜索合并           │
                    │  . JSONL 预览             │  . FAQ/RAG 问答          │
                    │  . 恢复 Claude Code       │  . 自动备份到云           │
                    │  . 删除会话               │                          │
                    │                          │                          │
                    ├─────────────────────────┼─────────────────────────┤
                    │                          │                          │
                    │  ★ 有空再做              │  ✗ 暂不考虑              │
                    │                          │                          │
   低价值           │  . 导出会话为 Markdown    │  . 实时协作共享            │
                    │  . 会话备注               │  . 跨设备同步             │
                    │  . 深色/浅色主题切换       │  . 企业 SSO 集成          │
                    │  . 快捷键自定义           │  . 审计日志合规           │
                    │                          │                          │
                    └─────────────────────────┴─────────────────────────┘
```

### 按阶段映射

```
V1 (已完成)          V2 (进行中)            V3 (计划中)
────────────────    ─────────────────    ─────────────────
 ★★★ sessions 表    ★★★ FTS5 搜索        ★★  AI 摘要
 ★★★ 12 Agent 扫描   ★★★ 搜索框           ★★  自动标签
 ★★★ Agent Tab       ★★★ 恢复对话         ★   归档 (gzip)
 ★★★ 时间线分组      ★★  预览面板          ★   会话备注
 ★★★ 基础列表 UI     ★★  删除会话
                     
                                             V4 (远期)
                                             ─────────────────
                                              ★★★ 自建 HNSW
                                              ★★  双路搜索
                                              ★   自然语言查询
                                              ★   向量索引持久化
```

## 14. Phased Implementation

### V1: 统一浏览 (Completed)

| 交付物 | 描述 | 耗时 |
|--------|------|------|
| `sessions` 表 (migration V5) | 元数据存储 | 0.5 day |
| `SessionScanner` 12 agents | 多源扫描 + 去重 + 增量更新 | 1 day |
| Agent filter tabs | 按 Agent 类型筛选 | 0.5 day |
| Timeline grouping | Today / Yesterday / This Week / Older | 0.5 day |
| Basic list UI | 会话列表 + 基础信息展示 | 0.5 day |
| **合计** | | **2-3 days** |

### V2: 搜索与恢复 (In Progress)

| 交付物 | 描述 | 耗时 |
|--------|------|------|
| FTS5 full-text index | 基于 title + summary 的全文索引 | 0.5 day |
| ⌘K search box | Spotlight 风格全局搜索 | 0.5 day |
| Preview panel | 右侧面板: 元数据 + 前 5/后 5 消息预览 | 0.5 day |
| Claude Code 恢复 | `claude --resume {session_id}` 终端执行 | 0.5 day |
| Cursor/Windsurf 恢复 | `{binary} --reuse-window --folder {path}` | 0.5 day |
| 其他 Agent 恢复 | 剪贴板 + Toast 降级方案 | 0.5 day |
| Delete session | 软删除 (标记 deleted_at) + 后续清理 | 0.5 day |
| **合计** | | **3-4 days** |

### V3: AI 摘要与归档 (Planned)

| 交付物 | 描述 | 耗时 |
|--------|------|------|
| AI summary generation | Haiku API, 批量处理, 失败重试 | 1 day |
| Auto-tagging | 从摘要推断标签, 预定义标签集 | 0.5 day |
| Tags filter UI | 标签筛选器, 多选 | 0.5 day |
| gzip archive | >30 天会话自动压缩, L0→L1 | 0.5 day |
| Cleanup policy | 可配置的保留策略 (30/60/90 天) | 0.5 day |
| **合计** | | **3 days** |

### V4: 语义搜索 (Future)

| 交付物 | 描述 | 耗时 |
|--------|------|------|
| ONNX model integration | 加载 all-MiniLM-L6-v2, 文本 → f32[384] | 1 day |
| `sessions.embedding` (V6) | BLOB 列 + 迁移脚本 | 0.5 day |
| In-memory HNSW index | 启动时构建, 实时更新 | 1 day |
| Dual-path search merge | FTS5 + HNSW 加权合并 | 1 day |
| Search result annotation | 标注匹配来源 (keyword/semantic/both) | 0.5 day |
| Persistent index (>10K) | HNSW mmap 持久化 | 1 day |
| **合计** | | **5 days** |

### V5: 智能问答 (Vision)

| 交付物 | 描述 |
|--------|------|
| Natural language Q&A | "上周谁改了认证模块?" → 搜索 → LLM 生成答案 |
| Session context RAG | 选中的 session 作为上下文, 继续提问 |
| Usage analytics | 统计 Agent 使用频率、Token 消耗趋势 |

## 15. Developer Workflow

### 启动开发环境

```bash
# 推荐：使用 npm run start（自动清理旧构建）
npm run start

# 或手动：
npm run clean  # rm -rf dist node_modules/.vite
npx tauri dev
```

### 常见问题

| 问题 | 原因 | 解决 |
|------|------|------|
| 源码改了但页面不更新 | `dist/` 旧构建被 Tauri 使用 | `npm run clean && npm run start` |
| 端口 5173 占用 | 上次 Vite 进程残留 | `lsof -ti:5173 \| xargs kill -9` |
| 按钮点击无反应 | Tauri webview 用了旧 dist | 确认 Vite dev server 正在运行（非 dist fallback） |

### 5 Agent 配置

当前活跃 Agent 列表在 `invoke.ts` 中统一管理：

```ts
export const ACTIVE_AGENTS: AgentType[] = [
  "ClaudeCode", "Codex", "OpenCode", "Openclaw", "Hermes",
];
```

SessionPage 和 AgentConfigPage 都引用此常量，修改一处即可同步所有页面。

### 统计数据

```bash
# 查看当前会话统计
sqlite3 ~/Library/Application\ Support/com.tokenfleet.switch/token-fleet-switch.db \
  "SELECT COUNT(*) AS sessions, SUM(message_count) AS messages FROM sessions WHERE message_count > 0;"
```
| Export reports | 周报/月报自动生成 |
