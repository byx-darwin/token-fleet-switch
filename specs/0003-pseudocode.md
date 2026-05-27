# 0003 - Pseudocode（接口与算法设计）

## 1. Core Domain 实体

### 关键 Enum

```rust
enum BillingType { FlatFee, Metered }
// UI 映射: Healthy=绿, Degraded=黄, Cooldown=黄, Unavailable=红
enum HealthStatus { Healthy, Degraded, Cooldown, Unavailable }
enum QuotaPolicy { FallbackToMetered, Block }
enum Protocol { AnthropicMessages, OpenAIChat, OpenAIResponses }
enum AgentType {
    ClaudeCode, Cursor, Windsurf, Cline, KiloCode,
    Antigravity, Augment, GeminiCLI, Copilot, OpenCode,
    Hermes, Pi
}
```

### 7 个核心 Struct

```rust
struct Provider    { id: Uuid, name: String }
struct Model       { id: Uuid, provider_id: Uuid, client_name: String,
                     upstream_mappings: HashMap<String, String>, // 标签→上游名称
                     price_input: Decimal, price_output: Decimal }
struct Channel     { id: Uuid, model_id: Uuid, upstream_name: String,
                     api_key_ref: String,       // 密钥链句柄, 非明文
                     base_url: String, protocol: Protocol,
                     billing_type: BillingType, priority: u32,
                     enabled: bool, health_status: HealthStatus,
                     cooldown_until: Option<DateTime>,
                     consecutive_failures: u32, // 3次→隔离
                     monthly_quota: Option<u64>, quota_policy: QuotaPolicy }
struct CostRecord  { id: Uuid, channel_id: Uuid,
                     project: String, user_id: String, agent_type: AgentType,
                     input_tokens: u64, output_tokens: u64, cost: Decimal,
                     schema_saved_tokens: u64,    // schema 压缩节省
                     response_saved_tokens: u64,  // response 压缩节省
                     rtk_saved_tokens: u64,       // rtk 命令重写节省
                     timestamp: DateTime }
struct SwitchLog   { id: Uuid, from_channel_id: Uuid, to_channel_id: Uuid,
                     reason: String, cost_record_id: Option<Uuid>,
                     created_at: DateTime }
struct AgentConfig { id: Uuid, agent_type: AgentType, project_path: String,
                     hooks_installed: bool,
                     model_mapping: Vec<ChannelMapping> } // 结构化，非 JSON
struct ChannelMapping { client_model: String, upstream_name: String, channel_id: Uuid }
struct SessionMeta { id: Uuid, agent_type: AgentType, external_id: String,
                     title: String, project_path: String, file_path: String,
                     last_active_at: DateTime }
```

### 基础 Trait

```rust
/// 通用 CRUD: 所有 Repository 继承此 trait
trait Crud<T> {
    fn create(&self, entity: T) -> Result<T>;
    fn find_by_id(&self, id: Uuid) -> Result<Option<T>>;
    fn update(&self, entity: T) -> Result<T>;
    fn delete(&self, id: Uuid) -> Result<()>;
    fn list_all(&self) -> Result<Vec<T>>;
}

/// 密钥链抽象: 平台自适应 (macOS Keychain / Windows DPAPI)
trait KeychainRepo {
    fn store(&self, key_ref: &str, secret: SecretString) -> Result<()>;
    fn resolve(&self, key_ref: &str) -> Result<SecretString>;
    fn delete(&self, key_ref: &str) -> Result<()>;
}
```

### 聚合类型

```rust
enum CostDimension { Project, User, Agent, Channel }
struct CostSummary { dimension_value: String, total_cost: Decimal, total_tokens: u64, count: u64 }
```

### Repository Trait（核心查询方法）

```rust
trait ProviderRepo: Crud<Provider> {
    fn find_by_name(&self, name: &str) -> Vec<Provider>;
}
trait ModelRepo: Crud<Model> {
    fn list_by_provider(&self, provider_id: Uuid) -> Vec<Model>;
    fn find_by_client_name(&self, name: &str) -> Option<Model>;
}
struct HealthUpdate { channel_id: Uuid, status: HealthStatus, consecutive_failures: u32, cooldown_until: Option<DateTime> }

trait ChannelRepo: Crud<Channel> {
    fn list_chain(&self, model_id: Uuid) -> Vec<Channel>;  // 按优先级排序
    fn batch_update_health(&self, updates: &[HealthUpdate]);
}
trait CostRecordRepo: Crud<CostRecord> {
    fn aggregate(&self, group_by: CostDimension, range: TimeRange) -> Vec<CostSummary>;
    fn compression_savings(&self, project: &str, range: TimeRange) -> CompressionSavings;
}
trait SwitchLogRepo: Crud<SwitchLog> {
    fn list_recent(&self, limit: u32) -> Vec<SwitchLog>;
}
trait AgentConfigRepo: Crud<AgentConfig> {
    fn find_by_type_path(&self, agent: AgentType, path: &str) -> Option<AgentConfig>;
}
trait SessionMetaRepo: Crud<SessionMeta> {
    fn search(&self, query: &str) -> Vec<SessionMeta>;         // FTS5 全文搜索
    fn list_by_agent(&self, agent: AgentType, limit: u32, offset: u32) -> Vec<SessionMeta>;
    fn cleanup_orphans(&self, existing_paths: &[PathBuf]);     // 清理孤立记录
}
```

---

## 2. Channel Engine（故障转移状态机）

### 状态转换图

```
                    ┌─────────┐
        ┌──────────►│ Healthy │◄──────────┐
        │ 成功响应   └────┬─────┘           │
        │                │失败              │
        │           ┌────▼─────┐   冷却到期  │
        │           │ Degraded │   自动恢复  │
        │           │(1-2次失败)│           │
        │           └────┬─────┘           │
        │                │                 │
        │           ┌────▼─────┐   ────────┘
        │ 3次连续失败 │ Unhealthy │
        └─────────── │(冷却 60s) │
         success清零  └──────────┘
                       ▲
                       │ 5xx 立即进入
```

### select_channel 伪代码

```rust
fn select_channel(model_name, channels, health_map) -> Result<SelectedChannel> {
    candidates = channels.filter(|ch| ch.enabled && ch.upstream_name_matches(model_name));
    (flatfee, metered) = candidates.partition(|ch| ch.billing_type == FlatFee);

    // Step 1: FlatFee 优先, 按优先级+健康排序
    for ch in flatfee.sort_by(|a,b| a.priority.cmp(&b.priority)) {
        if health_map.is_cooling(ch.id) { continue; }
        // 检查月度配额
        if let Some(quota) = ch.monthly_quota {
            if quota_tracker.usage_exceeds(ch.id, quota) {
                match ch.quota_policy {
                    Block => return Err(NoChannelAvailable),
                    FallbackToMetered => continue,
                }
            }
        }
        return Ok(SelectedChannel { channel: ch });
    }

    // Step 2: Metered 兜底
    for ch in metered.sort_by(|a,b| a.priority.cmp(&b.priority)) {
        if health_map.is_cooling(ch.id) { continue; }
        return Ok(SelectedChannel { channel: ch });
    }

    // Step 3: 全部不可用
    Err(NoChannelAvailable)
}
```

### record_failure 伪代码

```rust
fn record_failure(channel_id, status_code) {
    state = health_map.entry(channel_id).or_default();
    match status_code {
        500..=599 => {                          // 5xx: 立即隔离
            state.health = Unhealthy;
            state.consecutive_failures = 3;
            state.failed_at = Instant::now();
        }
        429 => {                                // 429: 累计计数
            state.consecutive_failures += 1;
            if state.consecutive_failures >= 3 {
                state.health = Unhealthy;
                state.failed_at = Instant::now();
            } else {
                state.health = Degraded;
            }
        }
        _ => { /* 4xx 非429, 不计入失败 */ }
    }
}

fn record_success(channel_id) {
    state = health_map.get_mut(channel_id);
    state.health = Healthy;
    state.consecutive_failures = 0;
    state.failed_at = None;
}
```

---

## 3. Cost Analyzer（成本分析）

### CostAnalyzer trait

```rust
trait CostAnalyzer {
    async fn get_realtime_cost(&self, project: &str) -> RealtimeCost;
    async fn get_project_report(&self, project: &str, range: TimeRange) -> ProjectReport;
    async fn get_compression_savings(&self, project: &str, range: TimeRange) -> CompressionSavings;
    async fn list_projects(&self) -> Vec<String>;
}
```

### 输出结构

```rust
struct RealtimeCost {
    session_cost: f64,  // 当前会话
    today_cost: f64,    // 今日 SUM
    month_cost: f64,    // 本月 SUM
}
struct ProjectReport {
    total_cost: f64,
    by_model: Vec<{model: String, cost: f64, input_tokens: u64, output_tokens: u64}>,
    channel_ratio: {subscription: f64, metered: f64, subscription_pct: f64},
    trend: Vec<{ts: DateTime, cost: f64, tokens: u64}>,
}
struct CompressionSavings {
    schema_saved_tokens: u64,      // 来自 CostRecord.schema_saved_tokens 聚合
    response_saved_tokens: u64,    // 来自 CostRecord.response_saved_tokens 聚合
    rtk_saved_tokens: u64,         // 来自 CostRecord.rtk_saved_tokens 聚合
    total_saved_tokens: u64,       // 三项之和
    total_saved_cost: f64,         // 按均价折算
}
```

### 数据流

```
agent-proxy-rust sidecar → INSERT cost_records (写入)
cost-analyzer             → SELECT + GROUP BY (读取)
二者共享同一 SQLite 文件，写入侧独占、读取侧独占，无冲突
```

---

## 4. Agent Config（Agent 配置）

### install_hooks 伪代码

```rust
fn install_hooks(agent: AgentType, project_path: &Path, config: &InstallConfig)
    -> Result<InstallResult>
{
    ensure_dir(project_path)?;
    agent_arg = agent.to_tokenless_arg();     // "claude" | "cursor" | ...
    global_flag = if config.global { "--global" } else { "" };

    output = Command::new("tokenless")
        .args(["init", global_flag, "--agent", agent_arg])
        .current_dir(project_path)
        .output()?;

    hooks_path = parse_hooks_path(&output.stdout);
    Ok(InstallResult {
        agent, success: output.status.success(),
        hooks_path, rules_path: lookup_rules_path(agent, project_path),
    })
}
```

### check_environment 伪代码

```rust
fn check_environment(agent: AgentType) -> EnvCheckResult {
    // 第1层: 二进制并行检测
    binary = [check_dep("tokenless"), check_dep("rtk")];
    // 第2层: 配置文件存在性+JSON合法性
    config = agent.config_paths().iter().map(|p| { exists, valid_json }).collect();
    // 第3层: 权限检测
    permission = [check_perm(FileRead), check_perm(FileWrite), check_perm(ExecShell)];
    // 第4层: 网络连通性
    network = [check_net(HttpsOutbound)];

    EnvCheckResult { agent, status: aggregate(binary, config, permission, network),
                     binary, config, permission, network }
}

struct EnvCheckResult {
    agent: AgentType,
    status: CheckStatus,  // Ready | Partial | NotReady
    binary: Vec<{name: String, installed: bool, version: Option<String>}>,
    config: Vec<{path: String, exists: bool, valid_json: bool}>,
    permission: Vec<{name: String, granted: bool}>,
    network: Vec<{target: String, reachable: bool, latency_ms: u64}>,
}
```

### download_cli_deps 伪代码

```rust
fn download_cli_deps(cfg: &Config) -> Result<(), DepError> {
    if !binary_ok("tokenless") || version_lt("tokenless", MIN_TOKENLESS) {
        download_binary(TOKENLESS_RELEASE_URL, &cfg.bin_dir)?;
        chmod_755(&cfg.bin_dir.join("tokenless"))?;
    }
    if !binary_ok("rtk") || version_lt("rtk", MIN_RTK) {
        download_binary(RTK_RELEASE_URL, &cfg.bin_dir)?;
        chmod_755(&cfg.bin_dir.join("rtk"))?;
    }
    ensure_in_path(&cfg.bin_dir)?;
    Ok(())
}
```

---

## 5. Tauri Commands（前后端契约）

```typescript
// ── 仪表盘 ──
invoke<{channels: {name:string, health:Health, cooldown:number}[]}>("get_health_status")
invoke<{sessionCost:number, todayCost:number, monthCost:number}>("get_realtime_cost", {project})
invoke<{id,from,to,reason,timestamp}[]>("get_switch_logs", {limit?})

// ── 渠道管理 ──
invoke<Provider[]>("list_providers")
invoke<Provider>("create_provider", {name})
invoke<void>("delete_provider", {id})
invoke<Model[]>("list_models", {providerId})
invoke<Model>("create_model", {providerId, clientName, priceInput, priceOutput})
invoke<Channel[]>("list_channels", {modelId})
invoke<Channel>("create_channel", {modelId, upstreamName, apiKeyRef, baseUrl, protocol, billingType, priority, monthlyQuota?, quotaPolicy})
invoke<void>("update_channel", {id, ...Partial})
invoke<void>("delete_channel", {id})
invoke<void>("reorder_channels", {modelId, channelIds: string[]})
invoke<{success,latencyMs,error?}>("test_channel_connection", {id})

// ── 成本报表 ──
invoke<ProjectReport>("get_project_report", {project, start, end})
invoke<CompressionSavings>("get_compression_savings", {start, end})
invoke<{ts,cost,tokens}[]>("get_cost_trend", {start, end, granularity})

// ── Agent 配置 ──
invoke<AgentConfig[]>("list_agent_configs")
invoke<{success,hooks,errors}>("install_hooks", {agentType, projectPath})
invoke<EnvCheckResult>("check_environment")
invoke<{type,path,version,status}[]>("get_installed_agents")

// ── 会话管理 ──
invoke<SessionMeta[]>("scan_sessions", {agentType?})
invoke<SessionMeta[]>("search_sessions", {query})
invoke<Message[]>("get_session_messages", {id, offset, limit})
invoke<void>("delete_sessions", {ids: string[]})
invoke<{success,message?}>("resume_session", {id})

// ── 系统 ──
invoke<void>("start_proxy")
invoke<void>("stop_proxy")
invoke<{running,port?,pid?,uptime?}>("get_proxy_status")
invoke<{tokenless:DepStatus, rtk:DepStatus}>("get_cli_deps_status")
```

**设计要点:**
- Commands 是薄层，仅参数反序列化，委托给 services
- `apiKeyRef` 是密钥链句柄，非实际密钥，不经过 IPC
- `reorder_channels` 用全量 ID 列表原子更新优先级
- `resume_session` 由后端做 canonicalize + 白名单安全校验
- tokenless 通过 `tauri::process::Command` 一次性调用，不常驻

**补充命令:**
```typescript
// 预设导入
invoke<{imported:number}>("import_presets", {presetType: "providers"|"models"})
// 运维操作
invoke<{used:u64,limit:u64,pct:number}>("get_quota_status", {channelId})
invoke<HealthStatus>("trigger_health_check", {channelId})
invoke<{lines:string[]}>("get_proxy_logs", {limit?, level?})
```

---

## 6. Session Scanner（会话扫描器算法）

```rust
struct SessionScanner {
    // 已知 Agent 类型的会话根目录 + 文件扩展名映射
    agent_roots: HashMap<AgentType, (PathBuf, Vec<String>)>,
}

impl SessionScanner {
    /// 扫描指定 Agent 类型的会话目录，返回新发现的 ScannedSession
    /// 不调用 Repository，纯文件系统操作
    fn scan(agent_types: &[AgentType]) -> Vec<ScannedSession> {
        sessions = vec![];
        for agent in agent_types {
            let (root, exts) = self.agent_roots.get(agent);
            // 递归遍历 root，找匹配 exts 的文件（跳过 subagent/agent- 前缀）
            for file in walkdir(root).filter(|f| exts.contains(f.extension)) {
                // 安全校验: canonicalize + 验证在 root 子树内
                if !is_safe_path(file, root) { continue; }
                // 读头尾提取元数据 (head 10行, tail 30行, 跳过>16kb文件全量读)
                let meta = extract_meta(file, head_n=10, tail_n=30);
                sessions.push(ScannedSession {
                    agent_type: agent, external_id: meta.session_id,
                    title: meta.title, project_path: meta.cwd,
                    file_path: file, message_count: meta.line_count,
                    last_active_at: meta.last_timestamp,
                });
            }
        }
        sessions
    }

    /// 构建/重建 FTS5 全文搜索索引
    fn build_index(sessions: &[ScannedSession]) { /* INSERT INTO sessions_fts */ }
}

struct ScannedSession {
    agent_type: AgentType, external_id: String,
    title: String, project_path: String, file_path: PathBuf,
    message_count: u64, last_active_at: DateTime,
}
```

---

## 7. Sidecar HTTP API 契约

agent-proxy-rust sidecar 暴露的 HTTP 端点：

```
GET  /health                    → { status: "ok"|"degraded", uptime_secs, channels: {id, health} }
POST /config/reload             → 热加载 SQLite 配置，无需重启
GET  /metrics                   → { requests_total, errors_by_channel, latency_p50, latency_p95 }
POST /v1/messages               → Anthropic Messages API 代理 (主要业务端点)
POST /v1/chat/completions       → OpenAI Chat API 代理
POST /v1/responses              → OpenAI Responses API 代理
```

Tauri Core 通过 HTTP localhost 调用这些端点。sidecar 启动时将监听端口通过 stdout JSON 输出: `{"port": 12345}`。

---

## 8. SQLite 并发安全配置

```sql
-- 初始化时执行 (storage-sqlite 启动)
PRAGMA journal_mode = WAL;         -- 写不阻塞读
PRAGMA busy_timeout = 5000;        -- 写锁等待 5s
PRAGMA foreign_keys = ON;
```

写入侧 (agent-proxy-rust) 在 `database is locked` 时指数退避重试 3 次 (100ms/200ms/400ms)。
