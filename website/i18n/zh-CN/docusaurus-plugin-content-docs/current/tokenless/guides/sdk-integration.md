---
sidebar_position: 3
---

# SDK 集成

Tokenless 提供三个独立的 Rust crates，用于将压缩能力嵌入第三方应用——无需 CLI 或 RTK，只需一个 Cargo 依赖。

## 概览

| Crate | 用途 | 依赖数 |
|-------|---------|:---:|
| `tokenless-schema` | schema 与响应压缩引擎 | 3（serde_json、regex、tracing） |
| `tokenless-stats` | 基于 SQLite 的压缩指标 | 7（rusqlite、serde 等） |
| `tokenless-semantic` | 上下文感知的字段过滤（可选 ONNX） | 3（启用 `onnx` feature 后为 6） |

所有 crates 都强制 `#![forbid(unsafe_code)]`，目标为 Rust 2024（MSRV 1.89.0）。

## 快速开始

### Cargo.toml

```toml
[dependencies]
tokenless-schema = "0.4.0"
tokenless-stats = "0.4.0"
tokenless-semantic = { version = "0.4.0", features = ["onnx"] }  # optional
```

### 最小示例

```rust
use tokenless_schema::ResponseCompressor;

fn main() {
    let json = r#"{"name":"Alice","debug":{"query_ms":42},"trace":"req-123"}"#;
    let value: serde_json::Value = serde_json::from_str(json).unwrap();

    let compressor = ResponseCompressor::new();
    let compressed = compressor.compress(&value);

    // debug and trace fields are dropped automatically
    println!("{}", serde_json::to_string(&compressed).unwrap());
}
```

## Crate 参考

### tokenless-schema

#### SchemaCompressor

压缩 OpenAI Function Calling tool 定义。

```rust
use tokenless_schema::SchemaCompressor;

let compressor = SchemaCompressor::new()
    .with_func_desc_max_len(256)      // function-level description cap
    .with_param_desc_max_len(160)     // parameter-level description cap
    .with_func_desc_max_tokens(40)    // token-aware limit (optional)
    .with_max_enum_items(20)          // enum truncation (optional)
    .with_drop_titles(true)
    .with_drop_examples(true);

let compressed = compressor.compress(&tool);
// Returns original if no savings (zero-cost fallback).
```

| Builder 方法 | 默认值 | 说明 |
|------|:---:|------|
| `with_func_desc_max_len(n)` | 256 | 函数级描述的最大字符数 |
| `with_param_desc_max_len(n)` | 160 | 参数级描述的最大字符数 |
| `with_func_desc_max_tokens(n)` | MAX | 令牌感知的软上限（支持 CJK 的估算器） |
| `with_param_desc_max_tokens(n)` | MAX | 参数的令牌感知软上限 |
| `with_max_enum_items(n)` | MAX | 截断枚举数组，并以 `x-tokenless-enum-truncated` 标记 |
| `with_drop_titles(b)` | true | 从所有 schema 层级移除 `title` |
| `with_drop_examples(b)` | true | 从所有 schema 层级移除 `examples` |
| `with_drop_markdown(b)` | true | 去除描述中的 markdown 格式 |

#### ResponseCompressor

压缩 JSON API 响应：丢弃 debug 字段，截断长字符串/数组，移除 null/空值。

```rust
use tokenless_schema::{ResponseCompressor, CompressionProfile};

// Standard profile: 512 chars, 16 items, 8 depth
let standard = ResponseCompressor::new();

// High-fidelity for shell command output: 4096 chars, 128 items
let hf = ResponseCompressor::new()
    .with_profile(CompressionProfile::HighFidelity);

// Fully custom
let custom = ResponseCompressor::new()
    .with_string_truncate(256)
    .with_array_truncate(8)
    .with_max_depth(6)
    .with_drop_nulls(true)
    .with_drop_empty_fields(false)
    .with_drop_field("internal_debug_key");
```

| Builder 方法 | 默认值 | 说明 |
|------|:---:|------|
| `with_string_truncate(n)` | 512 | 最大字符串长度（在 UTF-8 边界处按字符安全截断） |
| `with_array_truncate(n)` | 16 | 最大数组元素数 |
| `with_max_depth(n)` | 8 | 最大嵌套深度 |
| `with_drop_nulls(b)` | true | 移除 `null` 值 |
| `with_drop_empty_fields(b)` | true | 移除 `""`、`[]`、`{}` |
| `with_drop_field(name)` | — | 向丢弃列表添加自定义字段名 |
| `with_profile(profile)` | Standard | 应用预设：`Standard` 或 `HighFidelity` |

#### 格式路由器

根据 JSON 结构智能选择最优编码策略：

```rust
use tokenless_schema::{compress_auto, strategy_name, Strategy};

let (strategy, result) = compress_auto(&value, &original_json);
// Strategy: ToonHrv | EnhancedToon | CjsonCompact | CompressorOnly
```

#### 策略选择

面向自定义路由逻辑的更低层导出：

```rust
use tokenless_schema::{select_strategy, JsonShape, TopType, analyze};

// Inspect JSON structure before deciding on a strategy
let shape: JsonShape = analyze(&value);
// shape.top_type: TopType::Object | Array | Primitive
// shape.field_count, shape.max_depth, shape.total_string_chars

// Select optimal strategy manually
let strategy = select_strategy(&shape);
```

| 导出 | 用途 |
|--------|---------|
| `select_strategy(shape)` | 从 `JsonShape` 选择最佳压缩策略 |
| `JsonShape` | 结构摘要：`top_type`、`field_count`、`max_depth`、`total_string_chars` |
| `TopType` | 枚举：`Object`、`Array`、`Primitive` |
| `analyze(value)` | 从任意 `&serde_json::Value` 计算 `JsonShape` |

### tokenless-stats

基于 SQLite 的压缩操作指标记录。

#### 记录

```rust
use tokenless_stats::{StatsRecorder, StatsRecord, OperationType};

let recorder = StatsRecorder::new("/path/to/stats.db")?;

let record = StatsRecord::new(
    OperationType::CompressResponse,
    "my-agent".into(),         // agent_id
    before_chars,              // byte length before
    before_tokens,             // estimated tokens before
    after_chars,               // byte length after
    after_tokens,              // estimated tokens after
)
.with_session_id("session-abc")
.with_tool_use_id("call_xyz")
.with_project("my-project")
.with_namespace("default")
.with_experimental_mode(false)
.with_source_pid(12345);

recorder.record(&record)?;
```

#### 操作类型

```rust
pub enum OperationType {
    CompressSchema,      // Schema compression
    CompressResponse,    // Response compression
    CompressToon,        // TOON encoding
    RewriteCommand,      // RTK command rewriting
}
```

#### 查询

```rust
// Summary with breakdown by operation type
let records = recorder.all_records(Some(100))?;
println!("{}", format_summary(&records, Some("Daily Report")));

// Single record by ID
let record = recorder.record_by_id(42)?.unwrap();

// Time range query
let records = recorder.records_since(Some("2026-05-01"), Some("2026-06-01"))?;

// Project-level queries
let projects = recorder.all_projects()?;
let summaries = recorder.projects_summary()?;
let trends = recorder.project_daily_trends("my-project", 30)?; // last N days
```

#### 令牌估算

```rust
// Standard: ~4 chars per token for ASCII
let tokens = estimate_tokens_from_bytes(json_string.len());

// CJK-aware: 1 char = 1 token for Chinese/Japanese/Korean
let tokens = estimate_tokens_cjk_aware(text);

// Byte-count mode
let tokens = estimate_tokens_from_bytes(text.len());
```

#### 配置

```rust
use tokenless_stats::TokenlessConfig;

let mut config = TokenlessConfig::load();
config.stats_enabled = true;
config.experimental_mode = true;
config.save()?;
```

### tokenless-semantic

上下文感知的字段过滤。第 1 级（关键词规则）无需任何额外依赖；第 2 级加入 ONNX 嵌入模型支持。

#### 第 1 级：基于规则（默认）

```rust
use tokenless_semantic::SemanticCompressor;

let compressor = SemanticCompressor::new();

// Compress based on user context
let result = compressor.compress(&json_value, "今天天气怎么样");
// weather rules: keep temp*, wind*; drop station_id, sensor_*

// Detect context category
let category = compressor.detect_category("kubectl get pods");
// → "devops"

// Check if a single field should be kept
let kept = compressor.is_field_kept("temperature", "天气怎么样");
// → true
```

#### 第 2 级：ONNX 模型（可选启用）

```rust
let mut compressor = SemanticCompressor::new();
compressor.load_onnx()?;  // auto-download ~86MB model on first call

let result = compressor.compress(&json_value, "排查线上故障");
// Uses cosine similarity between field names and context embedding.
// Fields with similarity < 0.3 are dropped.
// Falls back to Level 1 automatically on model failure.
```

#### 内置规则域

| 域 | 触发词 | 保留 | 丢弃 |
|--------|----------|------|------|
| `weather` | weather、天气、temperature | temp*、wind*、humid* | station_id、sensor_* |
| `devops` | k8s、kubectl、deploy、pod | pod*、cpu*、status* | uid、self_link、owner_ref* |
| `database` | sql、query、查询 | query*、table*、result* | internal_* |
| `git` | git、commit、branch | branch*、status、diff* | author_*、committer_* |
| `default` | 其他任何内容 | — | debug、trace、logs、stack* |

可以通过 `~/.tokenless/context_rules.toml` 添加自定义规则。

## 集成模式

### 1. Agent 平台（Hook 协议）

```rust
// Called by the PostToolUse hook after each tool execution.
fn handle_post_tool_use(payload: &str) -> String {
    let val: serde_json::Value = serde_json::from_str(payload).unwrap();
    let tool_name = val["tool_name"].as_str().unwrap_or("");
    let output = val["output"].as_str().unwrap_or("");
    let command = val.pointer("/tool_input/command")
        .and_then(|v| v.as_str()).unwrap_or("");

    let mut output_val: serde_json::Value = serde_json::from_str(output).unwrap();

    // 1. Semantic filter: drop fields irrelevant to the user's command
    let semantic = SemanticCompressor::new();
    let _ = semantic.load_onnx(); // no-op if model unavailable
    output_val = semantic.compress(&output_val, command);

    // 2. Structural compression
    let compressor = ResponseCompressor::new();
    output_val = compressor.compress(&output_val);

    // 3. Record stats
    let recorder = StatsRecorder::new("stats.db").unwrap();
    let record = StatsRecord::new(
        OperationType::CompressResponse, "agent".into(),
        output.len(), estimate_tokens_from_bytes(output.len()),
        output_val.to_string().len(), estimate_tokens_from_bytes(output_val.to_string().len()),
    );
    recorder.record(&record).ok();

    serde_json::to_string(&output_val).unwrap()
}
```

### 2. API 网关 / 代理

```rust
// Intercept API responses between agent and LLM provider.
fn proxy_response(api_response: &str, user_query: &str) -> String {
    let value = serde_json::from_str(api_response).unwrap();

    let semantic = SemanticCompressor::new();
    let value = semantic.compress(&value, user_query);

    let compressor = ResponseCompressor::new();
    let compressed = compressor.compress(&value);

    serde_json::to_string(&compressed).unwrap()
}
```

### 3. MCP Server

```rust
// Register as an MCP tool.
fn tool_call(name: &str, args: serde_json::Value) -> String {
    match name {
        "compress_schema" => {
            let compressor = SchemaCompressor::new();
            let result = compressor.compress(&args);
            serde_json::to_string(&result).unwrap()
        }
        "compress_response" => {
            let compressor = ResponseCompressor::new();
            let result = compressor.compress(&args);
            serde_json::to_string(&result).unwrap()
        }
        _ => "{}".into(),
    }
}
```

## 安装

SDK crates 已发布在 [crates.io](https://crates.io)：

```bash
cargo add tokenless-schema tokenless-stats tokenless-semantic
```

如需 ONNX 第 2 级支持：

```bash
cargo add tokenless-semantic --features onnx
```

ONNX 模型文件会在首次使用时自动下载，也可以本地安装：

```bash
make models-install   # copies model files to ~/.tokenless/models/
```

## 许可证

Apache 2.0。

## 相关

- [压缩策略](../concepts/compression-strategies.md) —— 这些 crates 实现的策略
- [MCP Server](./mcp-server.md) —— 通过 MCP 协议提供相同的操作
