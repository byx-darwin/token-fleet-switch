<!-- Issue: #1 -->

# Exception Collector 实现计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 实现全项目组异常收集系统，自动捕获 panic/error 日志/Result::Err，共建用户通过 LLM 语义去重后自动创建 GitHub Issue，普通用户批量上传自研平台。

**Architecture:** 新增 `crates/exception-collector/` 独立 crate，包含 12 个模块（signature → normalize → config → buffer → dedup → retry → reporter → llm → pipeline → collector），通过 `install()` 一行接入。LLM 调用复用现有 Channel 体系。桌面端在 Settings 页新增「共建计划」区块。跨项目（agent-proxy-rust、tokenless、rtk、llm-bridge-rust）各自集成。

**Tech Stack:** Rust 2024, Tokio, DashMap, rusqlite（自行管理 SQLite，不复用 storage-sqlite），tracing, serde, sha2, thiserror, typed-builder, which

## Global Constraints

- 必须 TDD：先写测试 → RED → 实现 → GREEN → clippy
- 禁止 `unwrap()`/`expect()`/`todo!()`/`unimplemented!()`
- 所有 public 类型必须 `#[derive(Debug)]` + 文档注释
- `cargo clippy --all-targets --all-features -- -D warnings -W clippy::pedantic` 必须通过
- 不提交、push、merge 或 release 除非获得明确许可
- Commit message 引用 `#N`
- 不直接编辑 Cargo.lock

## Issue 规划

**Issue 标题:** feat: exception-collector — 全项目组异常收集与自动 Issue 创建

**Issue 标签:** enhancement,exception-collector,priority:high

**Issue 描述:**
实现全项目组异常收集系统。统一捕获 TokenFleet-AI 下所有 Rust 组件的 panic、error 日志和 Result::Err。共建用户（已安装 gh CLI）通过 LLM 语义去重后自动创建 GitHub Issue；普通用户批量上传自研平台。包含桌面端「共建计划」设置页。

**验收标准:**
- [ ] `crates/exception-collector/` 编译通过，单元测试和集成测试全部 GREEN
- [ ] `signature` → `normalize` → `config` → `buffer` → `dedup` → `retry` → `reporter` → `llm` → `pipeline` 所有模块通过 clippy pedantic
- [ ] 桌面端「共建计划」区块可展示 gh 状态和异常收集统计
- [ ] token-fleet-switch (desktop + server) 集成 `install()` 并通过集成测试
- [ ] 跨项目集成测试文件生成（agent-proxy-rust, tokenless, rtk, llm-bridge-rust）

**关联:**
- 计划文件: `docs/superpowers/plans/2026-06-30-exception-collector.md`
- 设计文件: `docs/superpowers/specs/2026-06-30-exception-collector-design.md`
- 里程碑: 无
- 依赖: 无

## File Structure

```
新增文件:
crates/exception-collector/
├── Cargo.toml
├── repo-map.toml
├── src/
│   ├── lib.rs
│   ├── collector.rs
│   ├── buffer.rs
│   ├── dedup.rs
│   ├── pipeline.rs
│   ├── reporter.rs
│   ├── llm.rs
│   ├── config.rs
│   ├── signature.rs
│   ├── normalize.rs
│   └── retry.rs

修改文件:
Cargo.toml                              # workspace 已用 crates/* 通配，无需额外注册
（本仓库无 storage-sqlite crate；exception-collector 自行管理 rusqlite） |
apps/desktop/src-tauri/Cargo.toml       # 添加 exception-collector 依赖
apps/desktop/src-tauri/src/lib.rs       # 新增 Tauri commands (check_gh_installed 等)
apps/desktop/src/pages/SettingsPage.tsx  # 新增「共建计划」区块
apps/desktop/src/invoke.ts              # 新增前端 invoke 函数
apps/desktop/src/i18n/zh.ts             # 中文字符串
apps/desktop/src/i18n/en.ts             # 英文字符串

跨项目（后续 Task）:
agent-proxy-rust/Cargo.toml             # 添加依赖
agent-proxy-rust/tests/exception_integration_test.rs
tokenless/Cargo.toml
tokenless/tests/exception_integration_test.rs
rtk/Cargo.toml
rtk/tests/exception_integration_test.rs
llm-bridge-rust/Cargo.toml
llm-bridge-rust/tests/exception_integration_test.rs
```

## Tasks

### Task 1: 创建 Issue

**Description:** 从 "Issue 规划" 部分提取信息，创建 GitHub Issue 并保存编号到 `.claude/gh-issue/current-issue.txt`。

- [ ] **Step 1: 运行 scripts/create-issue.sh**

```bash
bash /Users/byx/.claude/skills/writing-plans-with-issue/scripts/create-issue.sh docs/superpowers/plans/2026-06-30-exception-collector.md
```

- [ ] **Step 2: 验证 Issue 已创建**

```bash
cat .claude/gh-issue/current-issue.txt
gh issue view "$(cat .claude/gh-issue/current-issue.txt)"
```

### Task 2: 同步 Issue 状态为 in-progress

**Description:** 将 Issue 状态更新为 `status: in-progress`，表示开发已开始。

- [ ] **Step 1: 运行 scripts/sync-status.sh**

```bash
bash /Users/byx/.claude/skills/writing-plans-with-issue/scripts/sync-status.sh in-progress
```

- [ ] **Step 2: 确认**

```bash
echo "✅ Issue #$(cat .claude/gh-issue/current-issue.txt) 已标记为 in-progress"
```

### Task 3: Crate 骨架 + 数据模型

**Description:** 创建 `exception-collector` crate 骨架，定义所有数据模型类型。建立 workspace 集成。

**Dependencies:** 无（可与其他 Task 3 并行的任务都需要先完成任务 3）

- [ ] **Step 1: 创建 crate 目录结构和 Cargo.toml**

在 `Cargo.toml` 中声明依赖：`tokio`, `dashmap`, `serde`, `serde_json`, `sha2`, `thiserror`, `tracing`, `chrono`, `uuid`, `async-trait`, `which`, `rusqlite`（自带 bundled feature）。workspace 依赖 `token-fleet-switch-core`（path）。

- [ ] **Step 2: 定义 ExceptionRecord、ExceptionKind、AggregatedException**

文件：`crates/exception-collector/src/lib.rs`（最初放在 lib.rs，后续重构到各模块）

- [ ] **Step 3: 定义 ExceptionBatch、ReportTarget、BatchStatus**

- [ ] **Step 4: 定义 CollectorConfig（含 repo_map 字段和 from_file 构造器）**

- [ ] **Step 5: 定义 ExceptionReporter trait 和 ReportResult**

- [ ] **Step 6: 在 workspace 根 Cargo.toml 中注册 `exception-collector`**

- [ ] **Step 7: `cargo check -p exception-collector` 通过**

### Task 4: Signature 签名计算

**Description:** 实现 `dedup_signature` 计算逻辑。纯函数，无外部依赖。

**Dependencies:** Task 3（数据模型）

- [ ] **Step 1: TDD — 写测试**

```rust
// crates/exception-collector/src/signature.rs
#[cfg(test)]
mod tests {
    // test_should_produce_same_signature_for_same_exception()
    // test_should_produce_different_signature_for_different_exceptions()
    // test_should_use_top_3_stack_frames_only()
    // test_should_include_component_in_signature()
    // test_should_include_exception_kind_in_signature()
}
```

- [ ] **Step 2: 实现 `compute_signature(record: &ExceptionRecord) -> String`**

SHA256 of `component + kind + message_normalized + stacktrace_top_3`。其中 `message_normalized` 调用 `normalize.rs` 的公共函数（先写占位，Task 5 中实现）。

- [ ] **Step 3: `cargo test -p exception-collector -- signature` → GREEN**

- [ ] **Step 4: `cargo clippy -p exception-collector -- -D warnings` → PASS**

### Task 5: Normalize 消息脱敏

**Description:** 实现错误消息归一化，将数值、路径、IP、UUID 等替换为占位符。

**Dependencies:** Task 3（数据模型），与 Task 4 可并行

- [ ] **Step 1: TDD — 写测试**

```rust
// test_should_replace_numbers_with_wildcard()
// test_should_replace_file_paths_with_wildcard()
// test_should_replace_ip_addresses()
// test_should_replace_uuids()
// test_should_preserve_error_structure()
// test_should_handle_empty_message()
```

- [ ] **Step 2: 实现 `normalize_message(msg: &str) -> String`**

正则替换规则：`\d+s → *s`、`/\S+/src/\S+:\d+ → */src/*:*`、IP v4/v6 → `*`、UUID hex → `*`。

- [ ] **Step 3: `cargo test -p exception-collector -- normalize` → GREEN**

- [ ] **Step 4: `cargo clippy -p exception-collector -- -D warnings` → PASS**

### Task 6: Buffer 持久化缓冲

**Description:** 实现内存（DashMap）+ SQLite 双缓冲，支持重启后恢复。

**Dependencies:** Task 3（数据模型）、Task 4（signature，供聚合 key 使用），与 Task 5 可并行

- [ ] **Step 1: TDD — 写测试**

```rust
// test_should_upsert_same_signature()
// test_should_store_distinct_signatures()
// test_should_mark_as_reported()
// test_should_persist_to_sqlite_and_recover_after_restart()
// test_should_handle_concurrent_writes()
```

- [ ] **Step 2: 实现 `ExceptionBuffer` struct**

```rust
pub struct ExceptionBuffer {
    active: DashMap<String, AggregatedException>,
    db: SqliteExceptionRepo,  // 复用 storage-sqlite 连接
}
```

方法：`collect(record)` → 聚合写入，`flush()` → 强制同步到 SQLite，`load()` → 启动时从 SQLite 恢复，`mark_reported(signatures)` → 标记已上报。

- [ ] **Step 3: `cargo test -p exception-collector -- buffer` → GREEN**

- [ ] **Step 4: `cargo clippy -p exception-collector -- -D warnings` → PASS**

### Task 7: Config 配置加载

**Description:** 实现 `repo-map.toml` 解析 + `CollectorConfig::from_file()`。

**Dependencies:** Task 3（CollectorConfig 数据模型），可与 Task 4-6 并行。注意：sha2 和 which 在 exception-collector 的 Cargo.toml 中单独声明，不在 workspace 级别。

- [ ] **Step 1: 创建 `crates/exception-collector/repo-map.toml`**

按设计文档的映射内容。

- [ ] **Step 2: TDD — 写测试**

```rust
// test_should_parse_valid_repo_map()
// test_should_return_error_for_missing_file()
// test_should_return_none_for_unknown_component()
// test_should_use_default_values_when_not_in_config()
// test_should_handle_empty_config()
```

- [ ] **Step 3: 实现 `CollectorConfig::from_file(path) -> Result<Self>`**

解析 TOML → 填充 `repo_map: HashMap<String, String>`。未在 toml 中的字段使用 `Default` 值。

- [ ] **Step 4: `cargo test -p exception-collector -- config` → GREEN**

- [ ] **Step 5: `cargo clippy -p exception-collector -- -D warnings` → PASS**

### Task 8: Dedup 去重引擎

**Description:** 本地签名去重。LLM 语义去重延迟到 Task 11（llm 模块）。

**Dependencies:** Task 4（signature）、Task 5（normalize）、Task 6（buffer）

- [ ] **Step 1: TDD — 写测试**

```rust
// test_should_detect_duplicate_by_signature()
// test_should_count_distinct_signatures()
// test_should_not_duplicate_already_reported()
// test_should_return_correct_pending_batch()
```

- [ ] **Step 2: 实现 `DedupEngine` struct**

```rust
pub struct DedupEngine {
    buffer: Arc<ExceptionBuffer>,
}
```

方法：`is_duplicate(&self, signature: &str) -> bool`、`distinct_count(&self) -> usize`、`pending_batch(&self) -> Vec<ExceptionRecord>`。

- [ ] **Step 3: `cargo test -p exception-collector -- dedup` → GREEN**

- [ ] **Step 4: `cargo clippy -p exception-collector -- -D warnings` → PASS**

### Task 9: Retry 重试策略

**Description:** 指数退避重试，3 次后标记 Failed。

**Dependencies:** 无（纯逻辑，不依赖其他模块），可与 Task 4-8 并行

- [ ] **Step 1: TDD — 写测试**

```rust
// test_should_retry_up_to_max()
// test_should_exponential_backoff()
// test_should_mark_failed_after_exhaustion()
// test_should_reset_after_success()
```

- [ ] **Step 2: 实现 `RetryPolicy` struct 和 `with_retry` 函数**

```rust
pub async fn with_retry<F, T, E>(policy: &RetryPolicy, f: F) -> Result<T, E>
where F: Fn() -> Future<Output = Result<T, E>> { ... }
```

- [ ] **Step 3: `cargo test -p exception-collector -- retry` → GREEN**

- [ ] **Step 4: `cargo clippy -p exception-collector -- -D warnings` → PASS**

### Task 10: Reporter trait + 两个实现

**Description:** `ExceptionReporter` trait + `GitHubReporter`（gh CLI 调用）+ `CustomPlatformReporter`（HTTP POST 占位）。

**Dependencies:** Task 3（ExceptionBatch / ReportTarget 类型），可与 Task 9 并行

- [ ] **Step 1: TDD — 写测试**

```rust
// test_github_reporter_creates_issue()
// test_github_reporter_comments_on_duplicate()
// test_github_reporter_handles_gh_not_installed()
// test_custom_platform_reporter_posts_json()
// test_custom_platform_reporter_handles_http_error()
```

- [ ] **Step 2: 实现 `ExceptionReporter` trait**

```rust
#[async_trait]
pub trait ExceptionReporter: Send + Sync {
    async fn report(&self, batch: &ExceptionBatch) -> Result<ReportResult>;
    async fn check_available(&self) -> bool;
}

pub struct ReportResult {
    pub created_issues: Vec<String>,   // Issue URLs
    pub commented_issues: Vec<String>, // Duplicate issue URLs
    pub errors: Vec<String>,           // Failed records
}
```

- [ ] **Step 3: 实现 `GitHubReporter`**

- `check_available()`: `which::which("gh").is_ok()`
- `report()`: 对每条 new_issue → `gh issue create --repo X --title "..." --body "..."`，对每条 duplicate → `gh issue comment N --body "..."` 收集每条命令的 stdout/stderr。

- [ ] **Step 4: 实现 `CustomPlatformReporter`**（占位）

- `check_available()`: 检查 `endpoint` 配置非空
- `report()`: `POST {endpoint}/api/exceptions`，JSON body 包含 batch

- [ ] **Step 5: `cargo test -p exception-collector -- reporter` → GREEN**

- [ ] **Step 6: `cargo clippy -p exception-collector -- -D warnings` → PASS**

### Task 11: LLM 模块

**Description:** LLM 调用封装：拉取已有 issues → LLM 判定去重 + 生成 Issue 内容。降级策略完整实现。

**Dependencies:** Task 3（数据模型）、Task 10（Reporter trait），需要 Channel 选择器接口

- [ ] **Step 1: TDD — 写测试（mock LLM Channel）**

```rust
// test_should_detect_duplicate_via_llm()
// test_should_generate_issue_title_and_body_for_new_exception()
// test_should_fallback_on_llm_timeout()
// test_should_fallback_on_non_json_response()
// test_should_fallback_when_no_channel_available()
```

- [ ] **Step 2: 实现 `LlmClassifier` struct**

```rust
pub struct LlmClassifier {
    channel: Arc<dyn ChannelSelector>,  // 复用现有 Channel 体系
}

pub struct ClassificationResult {
    pub signature: String,
    pub action: ClassificationAction,
}

pub enum ClassificationAction {
    Duplicate { issue_number: u32 },
    NewIssue { title: String, body: String },
}
```

`classify_batch()`: 构建 prompt → 调用 Channel → 解析 JSON 响应 → 降级处理。

- [ ] **Step 3: `cargo test -p exception-collector -- llm` → GREEN**

- [ ] **Step 4: `cargo clippy -p exception-collector -- -D warnings` → PASS**

### Task 12: Pipeline 上报流水线

**Description:** 触发循环 + 完整流水线编排：检查触发条件 → gh 检测 → LLM 分类 → Reporter 上报 → 标记完成。

**Dependencies:** Task 6（Buffer）、Task 8（Dedup）、Task 9（Retry）、Task 10（Reporter）、Task 11（LLM）

- [ ] **Step 1: 集成测试（mock gh + mock LLM + mock HTTP）**

```rust
// test_pipeline_creates_issue_for_new_exception()
// test_pipeline_comments_on_duplicate()
// test_pipeline_fallback_on_llm_failure()
// test_pipeline_marks_failed_after_exhaustion()
// test_pipeline_without_gh()
// test_cli_flush_on_drop()
```

- [ ] **Step 2: 实现 `PipelineRunner` struct**

```rust
pub struct PipelineRunner {
    config: CollectorConfig,
    buffer: Arc<ExceptionBuffer>,
    dedup: DedupEngine,
    reporter: Box<dyn ExceptionReporter>,
    classifier: Option<LlmClassifier>,  // None when gh not available
    retry: RetryPolicy,
}
```

方法：`start_loop()` → 后台 tokio task，`trigger_now()` → 手动触发（供 Tauri command 和测试使用）。

- [ ] **Step 3: 实现触发条件检查**

- 定时：`tokio::time::interval` + UTC 时间比对
- 阈值：每次 `buffer.collect()` 后检查 `distinct_count`

- [ ] **Step 4: 实现流水线编排**

```
trigger → buffer.drain_pending()
       → check gh available?
         → YES: llm_classifier.classify_batch()
                → classify each: duplicate → reporter.report_comment()
                                new_issue → reporter.report_issue()
         → NO:  reporter = CustomPlatformReporter
                → reporter.report_batch()
       → buffer.mark_reported(succeeded)
       → retry failed ones
```

- [ ] **Step 5: `cargo test -p exception-collector -- integration` → GREEN**

- [ ] **Step 6: `cargo clippy -p exception-collector --all-targets -- -D warnings` → PASS**

### Task 13: Collector 入口 + install()

**Description:** 实现三个收集入口（panic hook、tracing layer、Result::Err），`install()` 函数整合所有组件，Drop guard 实现 CLI flush。

**Dependencies:** Task 12（Pipeline）

- [ ] **Step 1: 实现 `collect_panic(info: &PanicHookInfo)`**

注册 `std::panic::set_hook`。提取 message + backtrace → 构建 `ExceptionRecord` → `buffer.collect()`。

- [ ] **Step 2: 实现 tracing `ExceptionLayer`**

```rust
impl<S: Subscriber> Layer<S> for ExceptionLayer {
    fn on_event(&self, event: &Event<'_>, ctx: Context<'_, S>) {
        if *event.metadata().level() <= Level::ERROR { ... }
    }
}
```

- [ ] **Step 3: 实现 `collect_result_err()` 公共函数**

供 Tauri command handler 等手动调用。

- [ ] **Step 4: 实现 `install()` 和 `ExceptionCollectorGuard`**

```rust
pub fn install(config: CollectorConfig, component: &str) -> ExceptionCollectorGuard {
    // 1. 注册 panic hook
    // 2. 注册 tracing layer
    // 3. 从 SQLite 恢复遗留数据
    // 4. 启动 PipelineRunner 后台任务
    // 5. 返回 guard
}

pub struct ExceptionCollectorGuard { ... }
impl Drop for ExceptionCollectorGuard {
    fn drop(&mut self) { /* 持久化 buffer 到 SQLite */ }
}
```

- [ ] **Step 5: `cargo test -p exception-collector` → 全部 GREEN**

- [ ] **Step 6: `cargo clippy -p exception-collector --all-targets --all-features -- -D warnings -W clippy::pedantic` → PASS**

### Task 14: Tauri Commands + 共建计划 UI

**Description:** 在桌面端新增 3 个 Tauri commands 和 SettingsPage 中的「共建计划」区块。

**Dependencies:** Task 13（install 入口）

- [ ] **Step 1: 实现 Tauri commands**

```rust
// apps/desktop/src-tauri/src/commands.rs (或 exception_commands.rs)
#[tauri::command]
fn check_gh_installed() -> bool { ... }

#[tauri::command]
fn get_exception_stats() -> Result<ExceptionStats, String> { ... }

#[tauri::command]
fn get_exception_batch_status() -> Result<Vec<BatchInfo>, String> { ... }

#[tauri::command]
fn trigger_exception_report() -> Result<String, String> { ... }
```

- [ ] **Step 2: 注册 commands 到 Tauri builder**

在 `apps/desktop/src-tauri/src/lib.rs` 中注册。

- [ ] **Step 3: 新增前端 invoke 函数和数据接口**

`apps/desktop/src/invoke.ts` 添加 `checkGhInstalled()`、`getExceptionStats()`、`getExceptionBatchStatus()`、`triggerExceptionReport()`。

- [ ] **Step 4: 在 SettingsPage.tsx 中新增「共建计划」区块**

- gh 未安装：展示安装引导 + 重新检测按钮
- gh 已安装：展示统计面板（已收集 / 已上报 / 待上报）+ 手动触发按钮

- [ ] **Step 5: i18n 中英文字符串**

`zh.ts` 和 `en.ts` 添加共建计划相关翻译。

- [ ] **Step 6: 前端测试**

`SettingsPage.test.tsx` 添加共建计划区块的渲染和交互测试。

- [ ] **Step 7: `cargo test -p token-fleet-switch-desktop` → GREEN**

### Task 15: token-fleet-switch 集成 + 跨项目集成测试模板

**Description:** 在 token-fleet-switch 的 desktop 和 server 入口中调用 `install()`。编写本项目的集成测试，建立跨项目测试模板。

**Dependencies:** Task 13（install）、Task 14（桌面端 UI）

- [ ] **Step 1: desktop 入口集成**

`apps/desktop/src-tauri/src/main.rs` 或 `lib.rs` 中添加：
```rust
let config = CollectorConfig::from_file(
    include_str!("../../../../crates/exception-collector/repo-map.toml").into()
)?;
exception_collector::install(config, "token-fleet-switch".into());
```

- [ ] **Step 2: server 入口集成**（如果有独立 server 入口）

- [ ] **Step 3: 编写 `apps/desktop/src-tauri/tests/exception_integration_test.rs`**

```rust
// test_exception_collector_installed()
// test_panic_hook_captures_panic()
// test_exception_collector_batch_report() — mock gh + verify repo route
```

- [ ] **Step 4: 导出 testing feature 的 mock 工具**

`crates/exception-collector/Cargo.toml` 添加 `testing` feature，`src/lib.rs` 中 `#[cfg(feature = "testing")]` 导出 `mock_gh_cli()`、`mock_llm_response()`。

- [ ] **Step 5: `cargo test --workspace` → 全部 GREEN**

### Task 16: 跨项目集成（其他仓库）

**Description:** 为 agent-proxy-rust、tokenless、rtk、llm-bridge-rust 生成集成代码和测试文件。这些仓库的变更以 patch/PR 形式提交。

**Dependencies:** Task 15（模板建立）

> **注意：** 此 Task 涉及其他仓库的代码变更。仅在本仓库中生成测试模板文件，实际在其他仓库的修改需要单独 PR。

- [ ] **Step 1: 为 agent-proxy-rust 生成集成测试模板**

在本仓库创建 `docs/superpowers/integration/agent-proxy-rust-integration.md`，包含：
- `Cargo.toml` 添加 `exception-collector` 依赖的方式
- 入口集成代码片段
- 集成测试 `tests/exception_integration_test.rs` 模板

- [ ] **Step 2: 为 tokenless 生成集成测试模板**

`docs/superpowers/integration/tokenless-integration.md`。重点关注 CLI flush-on-drop 场景。

- [ ] **Step 3: 为 rtk 生成集成测试模板**

`docs/superpowers/integration/rtk-integration.md`。同 CLI 场景。

- [ ] **Step 4: 为 llm-bridge-rust 生成集成测试模板**

`docs/superpowers/integration/llm-bridge-rust-integration.md`。Library 不自装，文档说明如何通过宿主上报。

- [ ] **Step 5: 验证所有模板中的代码片段可编译**

### Task 17: 收尾 — 本地合并后关闭 Issue

**Description:** 开发完成并本地合并到 base 分支后，push 并关闭 Issue。

> **注意：** 如果选择 PR 路径，则不需要此任务 — PR body 中包含 `Closes #N`，PR 合并时自动关闭 Issue。

- [ ] **Step 1: 确保已合并到 base 分支**

```bash
git branch --show-current
```

- [ ] **Step 2: 运行 scripts/finish-issue.sh**

```bash
bash /Users/byx/.claude/skills/writing-plans-with-issue/scripts/finish-issue.sh
```

- [ ] **Step 3: 确认 Issue 已关闭且验收 checkbox 已打钩**

```bash
gh issue view "$(cat .claude/gh-issue/current-issue.txt 2>/dev/null || echo 'already cleaned')"
```
