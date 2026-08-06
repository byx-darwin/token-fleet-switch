---
sidebar_position: 1
---

# TransformRequest 参考

本页是跨所有转换函数使用的非流式请求和响应类型的逐字段参考。

## `TransformRequest`

一个携带完整 HTTP 请求上下文——headers、path 和 body——的非流式协议转换请求。

```rust
pub struct TransformRequest {
    pub headers: HashMap<String, String>,
    pub path: String,
    pub body: Bytes,
}
```

| 字段 | 类型 | 含义 |
|---|---|---|
| `headers` | `HashMap<String, String>` | 来自原始请求的 HTTP headers（例如 `x-api-key`、`content-type`、`authorization`） |
| `path` | `String` | 请求路径，例如 `/v1/messages` 或 `/v1/chat/completions` |
| `body` | `Bytes` | 原始请求 body bytes |

构造（结构体字面量）：

```rust
use std::collections::HashMap;

use bytes::Bytes;
use llm_bridge_core::model::TransformRequest;

let request = TransformRequest {
    headers: HashMap::from([
        ("x-api-key".to_string(), "your-anthropic-api-key".to_string()),
        ("content-type".to_string(), "application/json".to_string()),
    ]),
    path: "/v1/messages".to_string(),
    body: Bytes::from(r#"{"model":"claude-sonnet-4-20250514"}"#),
};
```

## `TransformResponse`

一个携带转换后 HTTP 响应上下文的非流式协议转换响应。

```rust
pub struct TransformResponse {
    pub headers: HashMap<String, String>,
    pub path: String,
    pub body: Bytes,
}
```

| 字段 | 类型 | 含义 |
|---|---|---|
| `headers` | `HashMap<String, String>` | 面向目标提供商的转换后 headers |
| `path` | `String` | 转换后的路径，例如 `/v1/chat/completions` |
| `body` | `Bytes` | 转换后的 body bytes |

## 转换函数

所有非流式转换都共享签名 `fn(&TransformRequest) -> Result<TransformResponse, TransformError>`：

| 函数 | 方向 |
|---|---|
| `anthropic_to_openai` | Anthropic Messages → OpenAI Chat Completions |
| `anthropic_to_openai_responses` | Anthropic Messages → OpenAI Responses |
| `openai_to_anthropic` | OpenAI Chat Completions → Anthropic Messages |
| `responses_to_anthropic` | OpenAI Responses → Anthropic Messages |
| `anthropic_response_to_openai_response` | Anthropic 响应 body → OpenAI Chat 响应 body |
| `anthropic_response_to_responses_response` | Anthropic 响应 body → OpenAI Responses 响应 body |
| `openai_response_to_anthropic_message` | OpenAI 响应 body → Anthropic 消息响应 body |

请求和响应转换面是分离的——同一个 `body: Bytes` 绝不会同时用于承载 "完整 JSON 转换" 和 "增量流式转换"。流式使用 `transform_stream` 函数族。

## Header / Path 语义

转换层负责 header / path 映射：

| 来源 | 目标 | Header 映射 | Path 映射 |
|---|---|---|---|
| Anthropic | OpenAI Chat | `x-api-key` → `Authorization: Bearer <token>` | `/v1/messages` → `/v1/chat/completions` |
| OpenAI Chat | Anthropic | `Authorization: Bearer <token>` → `x-api-key` | `/v1/chat/completions` → `/v1/messages` |

`max_tokens` 通过路由 / 提供商配置映射到目标输出令牌字段，而不是仅由转换层决定。

## `TransformError`

每次转换返回的错误类型：

```rust
pub enum TransformError {
    InvalidFormat(String),
    MissingRequiredField(String),
    BufferLimitExceeded(String),
    StreamInterrupted(String),
    UpstreamError(String),
    LossyDowngrade(String),
}
```

| 变体 | 含义 |
|---|---|
| `InvalidFormat` | 输入无法解析为预期的协议格式 |
| `MissingRequiredField` | 输入缺少必填字段 |
| `BufferLimitExceeded` | 超出缓冲区限制（流总量、工具调用参数等） |
| `StreamInterrupted` | 流在正常终止之前被中断 |
| `UpstreamError` | 来自上游提供商的错误 |
| `LossyDowngrade` | 某特性被显式地不支持，触发 lossy downgrade |

辅助方法：

- `sanitized_message()` —— 客户端安全的消息，内部的 serde 细节会被脱敏。
- `with_source(source)` —— 用底层 source 包装错误，形成更丰富的错误链。

## `ApiFormat`

```rust
pub enum ApiFormat {
    AnthropicMessages,  // /v1/messages
    OpenaiChat,         // /v1/chat/completions
    OpenaiResponses,    // /v1/responses
}
```

用作流式函数的 `source` 参数。

## 内部规范化类型

转换层将两种协议归一化为这些内部类型（全部位于 `llm_bridge_core::model`）：

### `ContentBlock`

```rust
pub enum ContentBlock {
    Text { text: String },
    Image { source: ImageSource },
    ToolUse { id: String, name: String, input: serde_json::Value },
    ToolResult { tool_use_id: String, content: Vec<ContentBlock> },
    Thinking { text: String, usage: Option<u64> },
}
```

### `ImageSource`

```rust
pub enum ImageSource {
    Inline { media_type: String, data: Bytes },
    Url { url: String },
}
```

转换层将 `ImageSource::Url` 仅视为协议数据——它绝不会下载、DNS 解析、跟随重定向或探测该 URL 的 MIME 类型。

### `StreamEvent` 和 `StreamDelta`

```rust
pub enum StreamDelta {
    Text { text: String },
    Thinking { thinking: String },
    Signature { signature: String },
    InputJson { partial_json: String },
}

pub enum StreamEvent {
    MessageStart { role: String, message_id: String, model: String, usage: Usage },
    ContentBlockStart { index: usize, content_block: ContentBlock },
    ContentBlockDelta { index: usize, delta: StreamDelta },
    ContentBlockStop { index: usize },
    MessageDelta { stop_reason: Option<StopReason>, stop_sequence: Option<String>, usage: Usage },
    MessageStop,
    Error { error_type: String, message: String },
}
```

### `StopReason`

```rust
pub enum StopReason {
    EndTurn,
    MaxTokens,
    ToolUse,
    StopSequence,
    ContentFilter,
}
```

`StopReason` 仅表示正常终止。错误绝不会被编码为停止原因。

## 资源限制

| 常量 | 值 | 用途 |
|---|---|---|
| `MAX_JSON_DEPTH` | `64` | 最大 JSON 嵌套深度（防止栈溢出） |
| `MAX_MESSAGES_COUNT` | `10_000` | 请求 body 中 messages 数组的最大长度 |
| `MAX_SSE_STREAM_BYTES` | `1024 * 1024`（1 MB） | 最大累积 SSE 流数据 |

`validate_json_depth(value)` 会以 `TransformError::InvalidFormat` 拒绝超过 `MAX_JSON_DEPTH` 的载荷。

## 后续步骤

- [Rust API](../guides/rust-api.md) —— 完整的 `crates/core` API 指南
- [Usage Tokens](./usage-tokens.md) —— `Usage` 结构体字段
- [协议矩阵](../concepts/protocol-matrix.md) —— 逐字段的映射表
