---
sidebar_position: 1
---

# 流式翻译

所有流式提供商都被归一化为 **Anthropic SSE 事件模型**，作为规范化契约。上游 SSE 分两层解析——先是通用的 SSE 帧解析器，然后是特定提供商的 `data:` 载荷解析器——并重新发射为规范化的 Anthropic 事件序列。

## 规范化事件模型

每个流式 Anthropic 输出都遵循不变式形态：

```
message_start
  → content_block_start
  → content_block_delta (one or more)
  → content_block_stop
  → ... (more content blocks)
  → message_delta
  → message_stop
```

| 事件 | 职责 |
|---|---|
| `message_start` | 开始一条助手消息（role、稳定的消息 id、model、初始 usage） |
| `content_block_start` / `delta` / `stop` | `text`、`tool_use` 或 `thinking` 块的增量输出 |
| `message_delta` | 携带 `usage`、`stop_reason`、`stop_sequence` |
| `message_stop` | 仅标记消息结束——不携带 `usage` 或 `stop_reason` |

错误绝不会被编码为 `StopReason`。异常终止以 `event: error` 事件表达。

## 源分帧

**OpenAI Chat** 使用标准 SSE，通常只有 `data:` 行，以 `data: [DONE]` 结束。该实现分两层解析 SSE：

1. **帧层**：将原始 SSE bytes 拆分为帧（通过 `parse_sse_frames`），处理 `event:` 和 `data:` 行。
2. **提供商层**：为每个提供商解释 `data:` 载荷。

## 工具调用累积

OpenAI 流式 `tool_calls` 以按键为 `index` 的增量到达：

- **第一个 chunk** 携带 `id` 和 `function.name`。
- **后续 chunk** 只追加 `function.arguments`。
- 参数 JSON 片段会被累积，直到该块关闭，从而生成一个完整的 Anthropic `tool_use` 块。

一个流式示例（`streaming_tool_use.rs`）展示了 OpenAI 的 `call_123` 跨两个 `arguments` chunk 变成 Anthropic 的 `toolu_call_123`：

```rust
use llm_bridge_core::{model::{ApiFormat, StreamState}, transform::transform_stream};

let raw_sse: &[u8] = b"\
data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_123\",\"function\":{\"name\":\"get_weather\",\"arguments\":\"\"}}]}}]}\n\
\n\
data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"{\\\"city\\\":\\\"Par\"}}]}}]}\n\
\n\
data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"is\\\"}\"}}]},\"finish_reason\":\"tool_calls\"}],\"usage\":{\"prompt_tokens\":20,\"completion_tokens\":6}}\n\
\n\
data: [DONE]\n\
";

let mut state = StreamState::default();
let anthropic_sse = transform_stream(raw_sse, ApiFormat::OpenaiChat, &mut state)?;
```

工具结果关联（`role=tool` → `tool_result`）依赖在同一请求内建立的 `tool_call_id → tool_use_id` 索引。

## 流式 API

| 函数 | 输出流 |
|---|---|
| `transform::transform_stream(...)` | Anthropic SSE bytes |
| `transform::transform_stream_to_openai(...)` | OpenAI Chat Completions SSE bytes |
| `transform::transform_stream_to_openai_responses(...)` | OpenAI Responses SSE bytes |
| `stream::transform_stream_events(...)` | 规范化的 `Vec<StreamEvent>`（在 SSE 序列化之前） |
| `stream::events_to_sse(&events)` | 将 `StreamEvent` 序列化为 SSE bytes |

所有流式入口都接收原始 SSE bytes（`&[u8]`）、一个源 `ApiFormat` 和一个每连接的 `&mut StreamState`，并返回 `Result<Vec<u8>, TransformError>`。当前 API 是同步的（`&[u8]` → `Vec<u8>`）；一个异步的 `Stream<Item = Bytes>` 包装器已计划用于第三方集成便利。

## 流式文本示例

`streaming_text.rs` 示例将 OpenAI SSE → Anthropic SSE 转换，并发出这个规范化序列：

```
✓ message_start
✓ content_block_start (index 0)
✓ content_block_delta "Hel"
✓ content_block_delta "lo"
✓ content_block_stop (index 0)
✓ message_delta (stop_reason=end_turn)
✓ message_stop
```

```rust
use llm_bridge_core::{model::{ApiFormat, StreamState}, transform::transform_stream};

let raw_sse_input = br#"
data: {"id":"chatcmpl-123","object":"chat.completion.chunk","choices":[{"index":0,"delta":{"content":"Hel"}}]}

data: {"id":"chatcmpl-123","object":"chat.completion.chunk","choices":[{"index":0,"delta":{"content":"lo"}}]}

data: {"id":"chatcmpl-123","object":"chat.completion.chunk","choices":[{"index":0,"delta":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":12,"completion_tokens":2}}

data: [DONE]
"#;

let mut state = StreamState::default();
let events = transform_stream(raw_sse_input, ApiFormat::OpenaiChat, &mut state)?;
```

## 错误终止

| 情况 | `message_start` 之前 | `message_start` 之后 |
|---|---|---|
| 上游结构化错误 | 返回错误并关闭连接 | 发送 `event: error`，然后尽力而为地发送 `message_stop` |
| 内部转换器错误 | 返回错误并关闭连接 | 发送 `event: error`，然后尽力而为地发送 `message_stop` |
| 传输错误 / 超时 / 客户端取消 | 关闭连接 | 如果仍可写，发送 `event: error` + 尽力而为的 `message_stop`；否则关闭 |

## 每连接隔离

每个流连接拥有自己的 `StreamState`。状态会跟踪 content-block 索引、工具调用累积、工具调用关联映射，以及完整的消息生命周期。**它绝不能在请求之间共享。**

## 缓冲区限制

- 流缓冲区总量：**1 MB**（`MAX_SSE_STREAM_BYTES`）—— 在处理任何 SSE 帧之前强制检查
- 超过限制会以 `TransformError::BufferLimitExceeded` 终止流

## 后续步骤

- [Rust API](./rust-api.md) —— 完整的 `crates/core` API
- [HTTP 代理示例](./http-proxy-example.md) —— 端到端的流式 SSE 转发
