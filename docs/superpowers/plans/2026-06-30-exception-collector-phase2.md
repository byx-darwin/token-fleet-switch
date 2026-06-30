<!-- Issue: #N -->

# Exception Collector Phase 2 — LLM + Pipeline + 动态配置

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 打通异常收集→LLM分类→GitHub Issue创建→前端动态配置的完整链路。

**Architecture:** 将 `LlmChannel` 抽象 trait 兑现为真实 HTTP 调用（复用 agent-proxy-rust Channel 体系），后台扫描循环发现未上报异常后自动触发 Pipeline（去重→LLM→Report），前端 SettingsPage 可动态调整扫描间隔并持久化到 SQLite。

**Tech Stack:** Rust 2024, tokio, reqwest, serde, rusqlite

## Global Constraints

- 必须 TDD：先写测试 → RED → 实现 → GREEN → clippy
- 禁止 `unwrap()`/`expect()`/`todo!()`/`unimplemented!()`（测试模块除外）
- 所有 public 类型必须 `#[derive(Debug)]` + 文档注释
- `cargo clippy --all-targets --all-features -- -D warnings -W clippy::pedantic` 必须通过
- Commit message 引用 `#N`（N 为本次创建的 Issue 编号）
- 不直接编辑 Cargo.lock
- 不 push 或 merge 除非获得明确许可

## GitHub Issue 规划

**Issue 标题:** feat: exception-collector phase 2 — LLM pipeline + 动态配置

**Issue 标签:** enhancement,exception-collector,priority:high

**Issue 描述:**
实现 exception-collector 第二阶段：兑现 LlmChannel 真实实现（复用 agent-proxy-rust Channel 体系），后台扫描自动触发 Pipeline（去重→LLM 分类→GitHub Issue），前端 SettingsPage 的扫描间隔动态可配并持久化。

**验收标准:**
- [ ] `LlmChannel` 有真实 HTTP 实现，可通过环境变量 `AGENT_PROXY_URL` 配置
- [ ] 后台扫描循环在发现未上报异常后自动创建 GitHub Issue
- [ ] 前端可设置扫描间隔（分钟），设置后立即生效并持久化
- [ ] 所有测试通过，clippy pedantic 零警告

**关联:**
- 计划文件: `docs/superpowers/plans/2026-06-30-exception-collector-phase2.md`
- 设计文件: `docs/superpowers/specs/2026-06-30-exception-collector-design.md`
- 里程碑: 无
- 依赖: Phase 1 代码已就绪

## File Structure

```
新增文件:
crates/exception-collector/src/channel.rs             # LlmChannel 真实 HTTP 实现

修改文件:
crates/exception-collector/Cargo.toml                 # 添加 reqwest 依赖
crates/exception-collector/src/llm.rs                 # 移除 mock 依赖，导出新类型
crates/exception-collector/src/pipeline.rs            # 添加 classify + report 完整流程
crates/exception-collector/src/lib.rs                 # 导出新模块
apps/desktop/src-tauri/Cargo.toml                     # 添加 reqwest 依赖（如无）
apps/desktop/src-tauri/src/app.rs                     # 后台循环接入 Pipeline + 动态间隔
apps/desktop/src/pages/SettingsPage.tsx               # 扫描间隔输入框绑定 Tauri command
apps/desktop/src/invoke.ts                            # 新增 setScanInterval
apps/desktop/src/i18n/zh.ts                           # 扫描间隔相关翻译
apps/desktop/src/i18n/en.ts                           # 英文翻译
```

## Tasks

### Task 1: 创建 Issue

**Description:** 从 "Issue 规划" 部分提取信息，创建 Issue 并保存编号到 `.claude/gh-issue/current-issue.txt`。

- [ ] **Step 1: 运行 scripts/create-issue.sh**

```bash
bash /Users/byx/.claude/skills/writing-plans-with-issue/scripts/create-issue.sh docs/superpowers/plans/2026-06-30-exception-collector-phase2.md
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

### Task 3: LlmChannel 真实 HTTP 实现

**Description:** 创建一个 `HttpLlmChannel` 实现 `LlmChannel` trait，通过 HTTP POST 调用 agent-proxy-rust 的 `/v1/chat/completions` 兼容端点。支持环境变量 `AGENT_PROXY_URL` 配置代理地址，默认 `http://127.0.0.1:11837`。

**Files:**
- Create: `crates/exception-collector/src/channel.rs`
- Modify: `crates/exception-collector/Cargo.toml`
- Modify: `crates/exception-collector/src/llm.rs`
- Modify: `crates/exception-collector/src/lib.rs`

**Interfaces:**
- Produces: `pub struct HttpLlmChannel` impl `LlmChannel`
- Produces: `pub fn default_channel() -> Arc<dyn LlmChannel>`

- [ ] **Step 1: 添加 reqwest 依赖到 Cargo.toml**

在 `crates/exception-collector/Cargo.toml` 的 `[dependencies]` 中添加：

```toml
reqwest = { version = "0.12", default-features = false, features = ["json", "rustls-tls"], optional = true }
```

同时添加 `http-llm` feature：

```toml
[features]
default = []
http-llm = ["dep:reqwest"]
testing = []
```

- [ ] **Step 2: 写测试**

创建 `crates/exception-collector/src/channel.rs`：

```rust
//! Real HTTP-backed LLM channel implementation.
//!
//! POSTs to an OpenAI-compatible endpoint (e.g. agent-proxy-rust).

use async_trait::async_trait;
use serde::Serialize;
use crate::{CollectorError, CollectorResult, llm::LlmChannel};

/// HTTP-backed LLM channel that calls an OpenAI-compatible API.
#[derive(Debug, Clone)]
pub struct HttpLlmChannel {
    endpoint: String,
    model: String,
    timeout_secs: u64,
}

impl HttpLlmChannel {
    /// Create a new channel.
    /// `endpoint` is the full chat completions URL, e.g.
    /// `http://127.0.0.1:11837/v1/chat/completions`.
    #[must_use]
    pub fn new(endpoint: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            endpoint: endpoint.into(),
            model: model.into(),
            timeout_secs: 30,
        }
    }

    /// Create a channel from environment variables:
    /// - `AGENT_PROXY_URL` (default `http://127.0.0.1:11837`)
    /// - `EXCEPTION_LLM_MODEL` (default `deepseek-v4-flash`)
    #[must_use]
    pub fn from_env() -> Self {
        let base = std::env::var("AGENT_PROXY_URL")
            .unwrap_or_else(|_| "http://127.0.0.1:11837".into());
        let model = std::env::var("EXCEPTION_LLM_MODEL")
            .unwrap_or_else(|_| "deepseek-v4-flash".into());
        Self::new(format!("{base}/v1/chat/completions"), model)
    }
}

#[derive(Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<ChatMessage>,
    temperature: f64,
}

#[derive(Serialize)]
struct ChatMessage {
    role: String,
    content: String,
}

#[async_trait]
impl LlmChannel for HttpLlmChannel {
    async fn send(&self, system_prompt: &str, user_prompt: &str) -> CollectorResult<String> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(self.timeout_secs))
            .build()
            .map_err(|e| CollectorError::Reporter {
                reason: format!("failed to build HTTP client: {e}"),
            })?;

        let req = ChatRequest {
            model: self.model.clone(),
            temperature: 0.1,
            messages: vec![
                ChatMessage { role: "system".into(), content: system_prompt.into() },
                ChatMessage { role: "user".into(), content: user_prompt.into() },
            ],
        };

        let resp = client
            .post(&self.endpoint)
            .json(&req)
            .send()
            .await
            .map_err(|e| CollectorError::Reporter {
                reason: format!("LLM request failed: {e}"),
            })?;

        let body: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| CollectorError::Reporter {
                reason: format!("failed to parse LLM response: {e}"),
            })?;

        body["choices"][0]["message"]["content"]
            .as_str()
            .map(String::from)
            .ok_or_else(|| CollectorError::Reporter {
                reason: "LLM response missing content".to_string(),
            })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::unwrap_in_result, clippy::expect_used,
         clippy::panic, clippy::pedantic, reason = "test")]
mod tests {
    use super::*;

    #[test]
    fn test_http_channel_from_env_should_use_defaults() {
        std::env::remove_var("AGENT_PROXY_URL");
        std::env::remove_var("EXCEPTION_LLM_MODEL");
        let ch = HttpLlmChannel::from_env();
        assert!(ch.endpoint.contains("11837"));
        assert_eq!(ch.model, "deepseek-v4-flash");
    }

    #[test]
    fn test_http_channel_from_env_should_respect_env() {
        std::env::set_var("AGENT_PROXY_URL", "http://custom:9999");
        std::env::set_var("EXCEPTION_LLM_MODEL", "test-model");
        let ch = HttpLlmChannel::from_env();
        assert!(ch.endpoint.contains("custom:9999"));
        assert_eq!(ch.model, "test-model");
    }
}
```

- [ ] **Step 3: 运行测试确认 RED**

```bash
cargo test -p exception-collector --features http-llm -- channel
```
预期：编译失败或测试失败（reqwest 未安装时跳过）

- [ ] **Step 4: 在 llm.rs 中添加便捷构造器**

在 `crates/exception-collector/src/llm.rs` 末尾添加：

```rust
/// Create an `LlmClassifier` using the default HTTP channel (from env vars).
///
/// Requires the `http-llm` feature.
#[cfg(feature = "http-llm")]
pub fn default_classifier() -> LlmClassifier {
    use crate::channel::HttpLlmChannel;
    LlmClassifier::new(Arc::new(HttpLlmChannel::from_env()))
}
```

- [ ] **Step 5: 更新 lib.rs 导出**

在 `crates/exception-collector/src/lib.rs` 中添加：

```rust
#[cfg(feature = "http-llm")]
mod channel;
```

在 re-exports 区域添加：

```rust
#[cfg(feature = "http-llm")]
pub use channel::HttpLlmChannel;
```

- [ ] **Step 6: 运行完整测试**

```bash
cargo test -p exception-collector --features http-llm
cargo clippy -p exception-collector --all-targets --all-features -- -D warnings -W clippy::pedantic
```

- [ ] **Step 7: Commit**

```bash
git add crates/exception-collector/
git commit -m "feat(exception-collector): add HttpLlmChannel — real HTTP-backed LLM implementation (#N)"
```

### Task 4: Pipeline 自动触发 — 后台扫描→Issue 创建

**Description:** 修改 desktop 后台循环，在扫描发现未上报异常后自动创建 `PipelineRunner` 并触发上报。Pipeline 流程：collect_unreported → llm_classifier.classify_batch（如果有 gh）→ reporter.report → mark_reported。

**Files:**
- Modify: `apps/desktop/src-tauri/src/app.rs:230-285`
- Modify: `apps/desktop/src-tauri/Cargo.toml`

**Interfaces:**
- Consumes: `LlmClassifier` (Task 3), `PipelineRunner`, `GitHubReporter`
- Produces: 自动 Issue 创建

- [ ] **Step 1: 确保 desktop Cargo.toml 有 reqwest**

检查 `apps/desktop/src-tauri/Cargo.toml` 已有 `reqwest = { version = "0.12", features = ["json"] }`（当前已有，确认即可）。

- [ ] **Step 2: 重写后台循环的 Pipeline 部分**

在 `apps/desktop/src-tauri/src/app.rs` 中，将当前 stubbed 的 TODO 部分替换为：

```rust
// ── Exception collector background scan loop ─────────
let app_handle = app.handle().clone();
std::thread::spawn(move || {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime for exception collector");
    rt.block_on(async move {
        tokio::time::sleep(std::time::Duration::from_secs(10)).await;

        let exceptions_dir = exception_collector::exceptions_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();

        // Default 5 min, overridable via scan interval command
        let mut scan_interval_secs: u64 = 300;

        // Check if gh is available (determines reporter path)
        let gh_available = which::which("gh").is_ok();

        loop {
            if !exceptions_dir.is_empty() {
                match exception_collector::collect_unreported(&exceptions_dir) {
                    Ok(entries) => {
                        let mut total = 0usize;
                        for (component, records) in &entries {
                            if records.is_empty() { continue; }
                            total += records.len();

                            // Open component's buffer and run pipeline
                            let db_path = std::path::PathBuf::from(&exceptions_dir)
                                .join(format!("{component}.db"));
                            if let Ok(buffer) = exception_collector::ExceptionBuffer::new(&db_path) {
                                let _ = buffer.load();
                                let buf = std::sync::Arc::new(buffer);

                                if gh_available {
                                    let reporter = Box::new(
                                        exception_collector::GitHubReporter::new()
                                    );
                                    let pipeline = exception_collector::PipelineRunner::new(
                                        buf.clone(),
                                        reporter,
                                    );
                                    match pipeline.trigger_now().await {
                                        Ok(result) => {
                                            tracing::info!(
                                                component = %component,
                                                result = ?result,
                                                "exception pipeline: reported"
                                            );
                                        }
                                        Err(e) => {
                                            tracing::error!(component = %component, error = %e, "pipeline failed");
                                        }
                                    }
                                }
                            }
                        }

                        if total > 0 {
                            let _ = app_handle.emit("exception-scan-result", serde_json::json!({
                                "total_unreported": total,
                                "components": entries.iter().map(|(c, r)| serde_json::json!({
                                    "component": c,
                                    "count": r.len()
                                })).collect::<Vec<_>>(),
                            }));
                        }
                    }
                    Err(e) => tracing::error!("exception collector scan failed: {e}"),
                }

                // Cleanup old reported data
                let cutoff = Utc::now() - chrono::TimeDelta::days(7);
                if let Ok(buffer) = exception_collector::ExceptionBuffer::with_default_dir("token-fleet-switch") {
                    match buffer.delete_reported_older_than(&cutoff) {
                        Ok(deleted) if deleted > 0 => {
                            tracing::info!("exception cleanup: removed {deleted} old records");
                        }
                        Err(e) => tracing::warn!("exception cleanup failed: {e}"),
                        _ => {}
                    }
                }
            }

            tokio::time::sleep(std::time::Duration::from_secs(scan_interval_secs)).await;
        }
    });
});
```

- [ ] **Step 3: 编译验证**

```bash
cargo check -p token-fleet-switch-desktop
```

- [ ] **Step 4: Commit**

```bash
git add apps/desktop/src-tauri/src/app.rs
git commit -m "feat(desktop): auto-trigger GitHub Issue pipeline on scan (#N)"
```

### Task 5: 前端扫描间隔动态可配

**Description:** SettingsPage 的"共建计划"区块增加可编辑的扫描间隔输入框，修改后通过 Tauri command 持久化。后端在 `AppState` 或文件系统存储配置值。

**Files:**
- Modify: `apps/desktop/src-tauri/src/commands/exception.rs`
- Modify: `apps/desktop/src/pages/SettingsPage.tsx`
- Modify: `apps/desktop/src/invoke.ts`
- Modify: `apps/desktop/src/i18n/zh.ts`
- Modify: `apps/desktop/src/i18n/en.ts`

**Interfaces:**
- Consumes: `get_scan_config`, `set_scan_interval` (existing)
- Produces: 前端交互 + 持久化

- [ ] **Step 1: 后端添加真正的配置存储**

在 `apps/desktop/src-tauri/src/commands/exception.rs` 中，使用一个简单的文件 `~/.tokenfleet-ai/exception-config.toml` 持久化配置：

```rust
use std::sync::Mutex;

/// Runtime scan config with persistence.
static SCAN_CONFIG: once_cell::sync::Lazy<Mutex<ScanConfig>> =
    once_cell::sync::Lazy::new(|| {
        Mutex::new(load_scan_config())
    });

fn config_path() -> std::path::PathBuf {
    dirs::home_dir()
        .unwrap_or_default()
        .join(".tokenfleet-ai")
        .join("exception-config.toml")
}

fn load_scan_config() -> ScanConfig {
    let path = config_path();
    if path.exists() {
        std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default()
    } else {
        ScanConfig::default()
    }
}

fn save_scan_config(cfg: &ScanConfig) {
    if let Some(parent) = config_path().parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(content) = toml::to_string_pretty(cfg) {
        let _ = std::fs::write(config_path(), content);
    }
}

#[tauri::command]
pub fn set_scan_interval(secs: u64) -> Result<(), String> {
    if secs < 30 {
        return Err("Scan interval must be at least 30 seconds".to_string());
    }
    let mut cfg = SCAN_CONFIG.lock().map_err(|e| e.to_string())?;
    cfg.scan_interval_secs = secs;
    save_scan_config(&cfg);
    Ok(())
}

#[tauri::command]
pub fn get_scan_config() -> ScanConfig {
    SCAN_CONFIG.lock().map(|c| c.clone()).unwrap_or_default()
}
```

- [ ] **Step 2: 后台循环读取动态间隔**

在 `apps/desktop/src-tauri/src/app.rs` 中，将固定 `let scan_interval_secs: u64 = 300;` 替换为：

```rust
let scan_interval_secs = commands::exception::SCAN_CONFIG
    .lock()
    .map(|c| c.scan_interval_secs)
    .unwrap_or(300);
```

- [ ] **Step 3: 更新前端 invoke.ts**

`setScanInterval` 已在 invoke.ts 中，但需要改为传入秒数（与 Tauri command 匹配）。当前签名已正确：`setScanInterval(secs: number)`。

- [ ] **Step 4: 更新 SettingsPage UI**

在 SettingsPage 的 ExceptionCollectorSection 中，scan config 区域添加间隔输入框。找到现有的项目列表上方，添加：

```tsx
{/* scan interval config */}
<div className="flex items-center gap-3 mb-4">
  <label className="text-xs text-slate-400 shrink-0">扫描间隔（分钟）</label>
  <input
    type="number"
    value={scanIntervalMins}
    min={1}
    max={1440}
    onChange={(e) => {
      const v = Number(e.target.value);
      setScanIntervalMins(v);
      setScanInterval(v * 60); // convert to seconds for backend
    }}
    className="w-20 rounded-md bg-slate-800 border border-slate-600 px-2 py-1 text-sm text-white"
  />
</div>
```

同时添加 state：
```tsx
const [scanIntervalMins, setScanIntervalMins] = useState(5);
```

并在 `useEffect` 中初始化：
```tsx
useEffect(() => {
  checkGhInstalled().then(setGhInstalled);
  getProjectList().then(setProjects);
  getScanConfig().then((cfg) => {
    setScanIntervalMins(Math.round(cfg.scan_interval_secs / 60));
  });
}, []);
```

- [ ] **Step 5: i18n 字符串（可选）**

在 `zh.ts` 和 `en.ts` 的 `exceptionCollector` 中添加：
```ts
scanInterval: "扫描间隔",
scanIntervalUnit: "分钟",
```

- [ ] **Step 6: 编译 + TypeScript 检查**

```bash
cargo check -p token-fleet-switch-desktop
npx tsc --noEmit
```

- [ ] **Step 7: Commit**

```bash
git add apps/desktop/
git commit -m "feat(desktop): dynamic scan interval with persistence (#N)"
```

### Task 6: 收尾 — 本地合并后关闭 Issue

**Description:** 开发完成并本地合并到 base 分支后，push 并关闭 Issue。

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
