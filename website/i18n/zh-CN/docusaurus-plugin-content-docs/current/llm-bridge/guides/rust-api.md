---
sidebar_position: 2
---

# Rust API

`llm-bridge-core` 公开了三个公共模块：`model`、`transform` 和 `stream`。本指南记录完整的公共 API 面。完整的 rustdoc 输出请参阅 [docs.rs/llm-bridge-core](https://docs.rs/llm-bridge-core)。

## 请求 / 响应类型

### `TransformRequest`

一个非流式的协议转换请求。它携带完整的 HTTP 请求上下文：

```rust
pub struct TransformRequest {
    pub headers: HashMap<String, String>,
    pub path: String,
    pub body: Bytes,
}
```

直接用结构体字面量构造：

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

### `TransformResponse`

一个非流式的协议转换响应：

```rust
pub struct TransformResponse {
    pub headers: HashMap<String, String>,
    pub path: String,
    pub body: Bytes,
}
```

## 转换函数

所有非流式转换都接收 `&TransformRequest` 并返回 `Result<TransformResponse, TransformError>`：

```rust
use llm_bridge_core::transform::{
    anthropic_to_openai, anthropic_to_openai_responses,
    openai_to_anthropic, responses_to_anthropic,
};

let openai = anthropic_to_openai(&anthropic_req)?;        // Anthropic → OpenAI Chat
let openai_resp = anthropic_to_openai_responses(&req)?;   // Anthropic → OpenAI Responses
let anthropic = openai_to_anthropic(&openai_req)?;        // OpenAI Chat → Anthropic
let anthropic = responses_to_anthropic(&responses_req)?;  // OpenAI Responses → Anthropic
```

响应 body 转换（用于将上游响应转换回客户端的协议）：

```rust
use llm_bridge_core::transform::{
    anthropic_response_to_openai_response,
    anthropic_response_to_responses_response,
    openai_response_to_anthropic_message,
};
```

## 流式函数

```rust
use llm_bridge_core::{
    model::{ApiFormat, StreamState},
    transform::{
        transform_stream, transform_stream_to_openai, transform_stream_to_openai_responses,
    },
};

let mut state = StreamState::default();

// 上游 OpenAI SSE → Anthropic SSE bytes
let anthropic_sse = transform_stream(raw_openai_sse, ApiFormat::OpenaiChat, &mut state)?;

// 上游 Anthropic SSE → OpenAI Chat SSE bytes
let openai_sse = transform_stream_to_openai(raw_anthropic_sse, ApiFormat::AnthropicMessages, &mut state)?;

// 上游 Anthropic SSE → OpenAI Responses SSE bytes
let responses_sse = transform_stream_to_openai_responses(raw_anthropic_sse, ApiFormat::AnthropicMessages, &mut state)?;
```

`llm_bridge_core::stream` 中更低层的辅助函数：

```rust
use llm_bridge_core::{
    model::{ApiFormat, StreamState},
    stream::{events_to_sse, parse_sse_frames, transform_stream_events},
};

// 原始 SSE → 规范化的 StreamEvent 序列
let events = transform_stream_events(raw_sse, ApiFormat::OpenaiChat, &mut state)?;

// StreamEvent 序列 → SSE bytes
let sse_bytes = events_to_sse(&events);

// 帧级访问
let frames = parse_sse_frames(raw_sse);
```

## `ApiFormat`

```rust
pub enum ApiFormat {
    AnthropicMessages,  // /v1/messages
    OpenaiChat,         // /v1/chat/completions
    OpenaiResponses,    // /v1/responses
}
```

## `StreamState`

每连接的流式状态。每个连接拥有自己的 `StreamState`，并且绝不能在请求之间共享：

```rust
let mut state = StreamState::default();
```

它跟踪 content-block 索引、工具调用累积、`tool_call_id → tool_use_id` 关联映射，以及完整的消息生命周期。从 `StreamState::default()` 开始；crate 会在 chunk 边界上原地更新它。

## 错误处理

`TransformError` 是一个 `thiserror` 枚举：

| 变体 | 含义 |
|---|---|
| `InvalidFormat(String)` | 输入无法解析为预期的协议格式 |
| `MissingRequiredField(String)` | 输入缺少必填字段 |
| `BufferLimitExceeded(String)` | 超出缓冲区限制（流总量、工具调用参数等） |
| `StreamInterrupted(String)` | 流在正常终止之前结束 |
| `UpstreamError(String)` | 来自上游提供商的错误 |
| `LossyDowngrade(String)` | 某特性被显式地不支持，触发 lossy downgrade |

```rust
let transformed = match anthropic_to_openai(&request) {
    Ok(response) => response,
    Err(err) => {
        eprintln!("transform failed: {err}");
        return Err(err.into());
    }
};
```

提供了两个辅助方法：

- `TransformError::sanitized_message()` —— 返回客户端安全的消息，内部的 serde 细节会被脱敏。
- `TransformError::with_source(source)` —— 用底层 source 包装错误，形成更丰富的错误链。

## 资源限制

| 常量 | 值 | 用途 |
|---|---|---|
| `MAX_JSON_DEPTH` | `64` | 最大 JSON 嵌套深度（防止栈溢出） |
| `MAX_MESSAGES_COUNT` | `10_000` | 请求 body 中 messages 数组的最大长度 |
| `MAX_SSE_STREAM_BYTES` | `1024 * 1024`（1 MB） | 最大累积 SSE 流数据 |

当载荷超过 `MAX_JSON_DEPTH` 时，`validate_json_depth(value)` 返回 `Err(TransformError::InvalidFormat)`。

## 公共类型清单

| 类型 | 位置 |
|---|---|
| `TransformRequest`、`TransformResponse` | `model` |
| `TransformError` | `model` |
| `ApiFormat` | `model` |
| `ContentBlock`、`ImageSource` | `model` |
| `StreamEvent`、`StreamDelta` | `model` |
| `StopReason` | `model` |
| `StreamState`、`ResponsesStreamState` | `model` |
| `Usage` | `model` |
| `MessageId`、`ModelName` | `model` |
| `SseFrame`、`parse_sse_frames` | `stream` |
| `events_to_sse` | `stream` |
| `transform_stream_events` | `stream` |

## 后续步骤

- [TransformRequest 参考](../reference/transform-request.md) —— 请求 / 响应类型的逐字段参考
- [Usage Tokens](../reference/usage-tokens.md) —— 缓存与推理令牌字段
- [HTTP 代理示例](./http-proxy-example.md) —— 接入真实服务器的 API
