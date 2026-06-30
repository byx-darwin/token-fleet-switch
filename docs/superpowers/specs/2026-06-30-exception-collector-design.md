# Exception Collector Design

> 日期: 2026-06-30 | 状态: 设计完成，待实现

## 概述

全项目组异常收集系统。所有 TokenFleet-AI 下的 Rust 组件统一接入，自动捕获 panic、error 日志和 Result::Err，根据用户是否参与「共建计划」走两条上报路径：

- **共建用户**（已安装 `gh` CLI）：LLM 语义去重 → 自动创建 GitHub Issue
- **普通用户**（无 `gh`）：本地签名去重 → 批量上传自研收集平台（接口占位）

## 架构

### 新增 Crate: `crates/exception-collector/`

```
crates/exception-collector/
├── Cargo.toml
├── repo-map.toml              # 组件 → GitHub 仓库映射
├── src/
│   ├── lib.rs                 # 入口：install() 注册 hook + layer
│   ├── collector.rs           # 收集器：三入口（panic / tracing / Result::Err）
│   ├── buffer.rs              # 持久化缓冲：内存 DashMap + SQLite
│   ├── dedup.rs               # 去重引擎：本地签名归一化 + LLM 语义匹配
│   ├── pipeline.rs            # 上报流水线：定时/阈值触发 → 分发 → 标记
│   ├── reporter.rs            # Reporter trait + GitHubReporter + CustomPlatformReporter
│   ├── llm.rs                 # LLM 调用（复用现有 Channel 体系）
│   ├── config.rs              # 配置：阈值、周期、repo-map 加载
│   ├── signature.rs           # 异常签名计算
│   ├── normalize.rs           # 错误消息脱敏归一化
│   └── retry.rs               # 指数退避重试策略
```

### 依赖关系（单向，不引入循环）

```
exception-collector
  ├── token-fleet-switch-core  (Error types, AgentType 等基础类型)
  ├── rusqlite（自带 bundled，自行管理 SQLite 连接）
  └── 各组件通过 install() 集成
```

### 集成方式

每个组件在启动入口调一行：

```rust
use exception_collector::{install, CollectorConfig};

let config = CollectorConfig::from_file("repo-map.toml")?;
exception_collector::install(config, "component-name".into());
```

`install()` 内部：
1. 注册 `std::panic::set_hook`
2. 注册 `tracing::Layer`（拦截 `error!` 和 `warn!`）
3. 启动后台上报流水线任务

### 上报流程

```
异常发生 → 签名计算 → 缓冲区（内存 + SQLite）
                        ↓
                  触发条件满足？
                  （每天 UTC 02:00 OR 不同签名数 ≥ threshold）
                        ↓
            ┌───── 有 gh CLI? ─────┐
            ↓ (共建用户)            ↓ (普通用户)
       LLM 去重 + 生成         本地签名去重
       gh issue create          POST 自研平台
       或 comment                  (原始数据)
```

## 数据模型

### ExceptionRecord

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExceptionRecord {
    pub id: Uuid,
    pub component: String,           // "token-fleet-switch"
    pub kind: ExceptionKind,         // Panic / ErrorLog / ResultErr
    pub message: String,             // 截断至 500 字符
    pub stacktrace: String,
    pub span_chain: Vec<String>,     // tracing span 链
    pub module_path: Option<String>,
    pub location: Option<String>,    // file:line
    pub timestamp: DateTime<Utc>,
    pub dedup_signature: String,     // SHA256 归一化签名
    pub reported: bool,
    pub duplicate_of: Option<String>, // 关联 GitHub Issue URL
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ExceptionKind { Panic, ErrorLog, ResultErr }
```

### AggregatedException（缓冲区内）

```rust
struct AggregatedException {
    pub signature: String,
    pub first_seen: DateTime<Utc>,
    pub last_seen: DateTime<Utc>,
    pub count: u32,
    pub sample: ExceptionRecord,
}
```

### ExceptionBatch（上报批次）

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExceptionBatch {
    pub id: Uuid,
    pub component: String,
    pub records: Vec<ExceptionRecord>,
    pub target: ReportTarget,
    pub created_at: DateTime<Utc>,
    pub status: BatchStatus,
}

pub enum ReportTarget {
    GitHub { repo: String, issue_url: String },
    CustomPlatform { endpoint: String },
}

pub enum BatchStatus { Pending, Reported, Failed { reason: String, retry_at: DateTime<Utc> } }
```

### CollectorConfig

```rust
pub struct CollectorConfig {
    pub daily_trigger_hour: u8,            // 默认 2 (UTC 02:00)
    pub distinct_count_threshold: u32,      // 默认 20
    pub cooldown_duration: Duration,        // 上报成功冷却时间
    pub max_retries: u32,                   // 默认 3
    pub retry_base_delay: Duration,         // 默认 5min
    pub repo_map: HashMap<String, String>,  // 组件名 → "owner/repo"
}

impl CollectorConfig {
    /// 从 `repo-map.toml` 加载配置，未配置的字段使用默认值。
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self>;
}
```

## repo-map.toml

```toml
# TokenFleet-AI 组件 → GitHub 仓库映射
# 只列出 Rust 运行时项目。新增组件时追加。

[components]
"token-fleet-switch" = "TokenFleet-AI/token-fleet-switch"
"token-fleet-switch-server" = "TokenFleet-AI/token-fleet-switch"
"agent-proxy-rust" = "TokenFleet-AI/agent-proxy-rust"
"llm-bridge-rust" = "TokenFleet-AI/llm-bridge-rust"
"tokenless" = "TokenFleet-AI/tokenless"
"rtk" = "TokenFleet-AI/rtk"
```

## 去重机制

### 第一层：本地签名去重（全部用户）

```
dedup_signature = SHA256(
    component +
    exception_kind +
    message_normalized +          # 数值/URL/路径脱敏
    stacktrace_top_3_frames       # 前 3 帧，避免行号差异
)
```

脱敏规则（`normalize.rs`）：
- `"timeout after 30s"` → `"timeout after *s"`
- `"port 8080 already in use"` → `"port * already in use"`
- `"/Users/alice/project/src/main.rs:42"` → `"*/src/main.rs:*"`
- IP 地址、UUID、token 等替换为占位符

相同签名 → 只更新 `count` 和 `last_seen`，不新增记录。

### 第二层：LLM 语义去重（仅共建用户）

触发上报时执行：
1. `gh issue list --repo owner/repo --state open --limit 50 --json title,body,number` 拉取已有 issues
2. 本批次异常 + 已有 issues → 一次 LLM 请求成批判定
3. LLM 返回每条的判定结果

LLM 输入/输出格式：
```
系统提示：你是 TokenFleet Issue 分类助手...

输入：
  ## 已有 Issues (JSON)
  ## 新异常列表 (JSON)

输出（严格 JSON）：
  [{"signature": "xxx", "action": "duplicate|new_issue",
    "issue_number": 42,           // duplicate 时
    "title": "...", "body": "..."}] // new_issue 时
```

降级策略：
| 场景 | 处理 |
|------|------|
| LLM 超时（>30s） | 退化为本地签名去重，全部按 new_issue 处理 |
| LLM 返回非 JSON | 重试 1 次，再失败降级 |
| `duplicate` 但 `issue_number` 不存在 | 降级为 new_issue |
| Channel 全部不可用 | 纯本地处理，保留待下次上报 |

## 触发条件

两个条件满足其一即触发：
1. **定时**：每天 UTC `daily_trigger_hour` 时（默认 02:00）
2. **阈值**：缓冲区不同 dedup_signature 数量 ≥ `distinct_count_threshold`（默认 20）

触发后：
- 清空已上报成功的记录
- 失败的保留，下次重试
- 相同签名不重复上报（后续只更新 count）

## LLM 调用

- 复用现有 Channel 体系
- 固定 `agent_type = "exception-collector"`，用户可配置路由到便宜的模型
- **批次一次调用**（非逐条），减少 token 消耗
- 仅共建用户调用 LLM；普通用户不调用

## Issue 正文模板（LLM 生成）

```markdown
## 异常摘要
{message}

## 发生次数
{count} 次（首次: {first_seen}, 最近: {last_seen}）

## 堆栈（关键帧）
```
{stacktrace_top_frames}
```

## 影响范围
组件: {component}
模块: {module_path}
位置: {file}:{line}

---
> 由 TokenFleet Exception Collector 自动生成
```

## 共建计划 UI（桌面端）

在 `SettingsPage.tsx` 中新增「共建计划」区块。

### 状态一：gh 未安装

展示引导信息：安装 `gh` CLI、登录后可参与共建计划、异常自动分析并创建 GitHub Issue。

提供「重新检测」按钮，调用 `check_gh_installed()` Tauri command。

### 状态二：gh 已安装（已激活）

展示：
- GitHub 账号信息
- 异常收集统计（已收集 / 已上报 / 待上报）
- 上报配置摘要（触发条件、目标仓库）
- 「查看最近批次」按钮
- 「手动触发上报」按钮

### 新增 Tauri Commands

```
check_gh_installed() → bool
get_exception_stats() → ExceptionStats
get_exception_batch_status() → Vec<BatchInfo>
```

## 重试策略

```rust
struct RetryPolicy {
    max_retries: 3,
    base_delay: Duration::from_secs(300),  // 5 min
}
```

指数退避：5min → 25min → 125min。3 次后标记 `BatchStatus::Failed`，等待手动触发或下次自然触发。

## CLI 特殊处理

CLI 工具（tokenless、rtk）运行时间短，可能等不到触发。`install()` 返回的 guard 实现 `Drop`，在程序退出前将内存 buffer 持久化到 SQLite。下次任何 TokenFleet CLI 启动时检查并补报遗留数据。

## 测试策略

### exception-collector 单元测试

| 模块 | 测试点 | 方法 |
|------|--------|------|
| `signature.rs` | 相同异常产生相同签名、不同异常不同签名、堆栈截取前3帧 | 纯函数 |
| `normalize.rs` | message 数值/路径/IP 脱敏 | 纯函数 |
| `dedup.rs` | 同签名累加不新增、不同签名独立计数 | 内存 buffer |
| `buffer.rs` | SQLite 持久化/恢复、mark_reported 持久化 | 临时 SQLite |
| `config.rs` | repo-map.toml 解析、缺失文件报错、未知 component 返回 None | 临时 toml |
| `trigger.rs` | 时间到达触发、阈值触发、同周期不重复 | mock clock |
| `retry.rs` | 3次重试后标记 failed、指数退避间隔 | 模拟失败 |

### exception-collector 集成测试

| 测试 | 验证点 |
|------|--------|
| `test_pipeline_creates_issue_for_new_exception` | mock LLM 返回 new_issue → gh issue create 被正确调用 → buffer 标记 reported |
| `test_pipeline_comments_on_duplicate` | mock LLM 返回 duplicate → gh issue comment 被调用 → 不创建新 issue |
| `test_pipeline_fallback_on_llm_failure` | LLM 返回乱码/超时 → 降级为本地签名生成 title → gh issue create 仍成功 |
| `test_pipeline_marks_failed_after_exhaustion` | gh issue create 连续 3 次失败 → status = Failed → 记录保留可重试 |
| `test_pipeline_without_gh` | gh 不在 PATH → mock HTTP server 接收 POST → 请求体格式正确 |
| `test_cli_flush_on_drop` | Drop 时持久化 → 下次启动恢复 |

### 跨项目集成测试（各项目 tests/ 目录）

每个集成项目追加 `tests/exception_integration_test.rs`：
- `test_exception_collector_installed`：install() 不 panic，panic hook 捕获正常
- `test_exception_collector_batch_report`：mock gh → 上报到正确仓库（验证 repo-map 路由）

差异化关注点：
- `token-fleet-switch` (desktop)：Tauri command 边界 `Result::Err` 捕获 + ErrorBoundary
- `token-fleet-switch` (server)：HTTP 中间件 5xx 拦截 + 长期运行定时触发
- `agent-proxy-rust`：协议解析错误 + channel 路由失败 + 高并发 buffer 线程安全
- `tokenless` / `rtk`：CLI 短期运行 flush-on-drop
- `llm-bridge-rust`：Library 不自装，由宿主上报

### 测试工具

`exception-collector` 暴露 `testing` feature，导出 mock 工具：

```toml
[features]
testing = []  # 导出 mock_gh_cli(), mock_llm_response() 等
```

### TDD 实现顺序

```
signature → normalize → config → buffer → dedup → trigger → retry → 集成测试
```

## 自研平台接口（占位）

```rust
#[async_trait]
pub trait ExceptionReporter: Send + Sync {
    /// 上报异常批次。
    async fn report(&self, batch: &ExceptionBatch) -> Result<ReportResult>;
}

pub struct CustomPlatformReporter {
    endpoint: String,  // 占位：后续填充真实 API
}
```

`POST /api/exceptions` 请求体格式：
```json
{
  "component": "token-fleet-switch",
  "batch_id": "uuid",
  "records": [...]
}
```

## 范围外

- 自研收集平台的服务端实现（本次仅占位接口）
- 非 Rust 组件（tokenfleet-blog、tokenfleet-landing 等静态项目）
- Issue 创建后的自动关闭/生命周期管理
