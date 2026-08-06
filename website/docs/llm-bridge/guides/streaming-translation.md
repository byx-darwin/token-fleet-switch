---
sidebar_position: 1
---

# Streaming Translation

All streaming providers are normalized to the **Anthropic SSE event model** as the canonical contract. Upstream SSE is parsed in two layers — a generic SSE frame parser, then a provider-specific `data:` payload parser — and re-emitted as a canonical Anthropic event sequence.

## Canonical Event Model

Every streaming Anthropic output follows the invariant shape:

```
message_start
  → content_block_start
  → content_block_delta (one or more)
  → content_block_stop
  → ... (more content blocks)
  → message_delta
  → message_stop
```

| Event | Responsibility |
|---|---|
| `message_start` | Begins an assistant message (role, stable message id, model, initial usage) |
| `content_block_start` / `delta` / `stop` | Incremental output of a `text`, `tool_use`, or `thinking` block |
| `message_delta` | Carries `usage`, `stop_reason`, `stop_sequence` |
| `message_stop` | Marks the end of the message only — carries no `usage` or `stop_reason` |

Errors are never encoded as a `StopReason`. Abnormal termination is expressed with an `event: error` event.

## Source Framing

**OpenAI Chat** uses standard SSE, typically `data:` lines only, terminated by `data: [DONE]`. The implementation parses SSE in two layers:

1. **Frame layer**: splits raw SSE bytes into frames (via `parse_sse_frames`), handling `event:` and `data:` lines.
2. **Provider layer**: interprets the `data:` payload for each provider.

## Tool Call Accumulation

OpenAI streaming `tool_calls` arrive as incremental deltas keyed by `index`:

- The **first chunk** carries `id` and `function.name`.
- **Subsequent chunks** only append `function.arguments`.
- Argument JSON fragments are accumulated until the block closes, producing a complete Anthropic `tool_use` block.

A streaming example (`streaming_tool_use.rs`) shows an OpenAI `call_123` becoming Anthropic `toolu_call_123` across two `arguments` chunks:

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

Tool-result correlation (`role=tool` → `tool_result`) relies on a `tool_call_id → tool_use_id` index established within the same request.

## Streaming API

| Function | Output stream |
|---|---|
| `transform::transform_stream(...)` | Anthropic SSE bytes |
| `transform::transform_stream_to_openai(...)` | OpenAI Chat Completions SSE bytes |
| `transform::transform_stream_to_openai_responses(...)` | OpenAI Responses SSE bytes |
| `stream::transform_stream_events(...)` | Canonical `Vec<StreamEvent>` (before SSE serialization) |
| `stream::events_to_sse(&events)` | Serialize `StreamEvent`s into SSE bytes |

All streaming entry points take raw SSE bytes (`&[u8]`), a source `ApiFormat`, and a per-connection `&mut StreamState`, and return `Result<Vec<u8>, TransformError>`. The current API is synchronous (`&[u8]` → `Vec<u8>`); an async `Stream<Item = Bytes>` wrapper is planned for third-party integration convenience.

## Streaming Text Example

The `streaming_text.rs` example converts OpenAI SSE → Anthropic SSE and emits this canonical sequence:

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

## Error Termination

| Case | Before `message_start` | After `message_start` |
|---|---|---|
| Upstream structured error | Return the error and close the connection | Send `event: error`, then best-effort `message_stop` |
| Internal transformer error | Return the error and close the connection | Send `event: error`, then best-effort `message_stop` |
| Transport error / timeout / client cancel | Close the connection | If still writable, `event: error` + best-effort `message_stop`; otherwise close |

## Per-Connection Isolation

Each stream connection owns its own `StreamState`. State tracks content-block indices, tool-call accumulation, tool-call correlation maps, and the overall message lifecycle. **It must never be shared across requests.**

## Buffer Limits

- Total stream buffer: **1 MB** (`MAX_SSE_STREAM_BYTES`) — enforced before processing any SSE frame
- Exceeding a limit terminates the stream with a `TransformError::BufferLimitExceeded`

## Next Steps

- [Rust API](./rust-api.md) — the complete `crates/core` API
- [HTTP Proxy Example](./http-proxy-example.md) — streaming SSE forwarding end to end
