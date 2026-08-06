---
sidebar_position: 2
---

# Rust API

`llm-bridge-core` exposes three public modules: `model`, `transform`, and `stream`. This guide documents the complete public API surface. For full rustdoc output, see [docs.rs/llm-bridge-core](https://docs.rs/llm-bridge-core).

## Request / Response Types

### `TransformRequest`

A non-streaming protocol transform request. Carries the full HTTP request context:

```rust
pub struct TransformRequest {
    pub headers: HashMap<String, String>,
    pub path: String,
    pub body: Bytes,
}
```

Construct it directly with a struct literal:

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

A non-streaming protocol transform response:

```rust
pub struct TransformResponse {
    pub headers: HashMap<String, String>,
    pub path: String,
    pub body: Bytes,
}
```

## Transform Functions

All non-streaming transforms take `&TransformRequest` and return `Result<TransformResponse, TransformError>`:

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

Response-body transforms (for converting an upstream response back to the client's protocol):

```rust
use llm_bridge_core::transform::{
    anthropic_response_to_openai_response,
    anthropic_response_to_responses_response,
    openai_response_to_anthropic_message,
};
```

## Streaming Functions

```rust
use llm_bridge_core::{
    model::{ApiFormat, StreamState},
    transform::{
        transform_stream, transform_stream_to_openai, transform_stream_to_openai_responses,
    },
};

let mut state = StreamState::default();

// Upstream OpenAI SSE → Anthropic SSE bytes
let anthropic_sse = transform_stream(raw_openai_sse, ApiFormat::OpenaiChat, &mut state)?;

// Upstream Anthropic SSE → OpenAI Chat SSE bytes
let openai_sse = transform_stream_to_openai(raw_anthropic_sse, ApiFormat::AnthropicMessages, &mut state)?;

// Upstream Anthropic SSE → OpenAI Responses SSE bytes
let responses_sse = transform_stream_to_openai_responses(raw_anthropic_sse, ApiFormat::AnthropicMessages, &mut state)?;
```

Lower-level helpers in `llm_bridge_core::stream`:

```rust
use llm_bridge_core::{
    model::{ApiFormat, StreamState},
    stream::{events_to_sse, parse_sse_frames, transform_stream_events},
};

// Raw SSE → canonical StreamEvent sequence
let events = transform_stream_events(raw_sse, ApiFormat::OpenaiChat, &mut state)?;

// StreamEvent sequence → SSE bytes
let sse_bytes = events_to_sse(&events);

// Frame-level access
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

Per-connection streaming state. Each connection owns its own `StreamState` and must not share it across requests:

```rust
let mut state = StreamState::default();
```

It tracks content-block indices, tool-call accumulation, `tool_call_id → tool_use_id` correlation maps, and the overall message lifecycle. Start with `StreamState::default()`; the crate updates it in place across chunk boundaries.

## Error Handling

`TransformError` is a `thiserror` enum:

| Variant | Meaning |
|---|---|
| `InvalidFormat(String)` | Input could not be parsed as the expected protocol format |
| `MissingRequiredField(String)` | A required field was missing from the input |
| `BufferLimitExceeded(String)` | A buffer limit was exceeded (stream total, tool-call params, etc.) |
| `StreamInterrupted(String)` | The stream ended before normal termination |
| `UpstreamError(String)` | An error from the upstream provider |
| `LossyDowngrade(String)` | A feature was explicitly unsupported, triggering lossy downgrade |

```rust
let transformed = match anthropic_to_openai(&request) {
    Ok(response) => response,
    Err(err) => {
        eprintln!("transform failed: {err}");
        return Err(err.into());
    }
};
```

Two helpers are available:

- `TransformError::sanitized_message()` — returns a client-safe message with internal serde details redacted.
- `TransformError::with_source(source)` — wraps the error with an underlying source for richer error chains.

## Resource Limits

| Constant | Value | Purpose |
|---|---|---|
| `MAX_JSON_DEPTH` | `64` | Maximum JSON nesting depth (prevents stack overflow) |
| `MAX_MESSAGES_COUNT` | `10_000` | Maximum messages-array length in a request body |
| `MAX_SSE_STREAM_BYTES` | `1024 * 1024` (1 MB) | Maximum accumulated SSE stream data |

`validate_json_depth(value)` returns `Err(TransformError::InvalidFormat)` when a payload exceeds `MAX_JSON_DEPTH`.

## Public Type Checklist

| Type | Location |
|---|---|
| `TransformRequest`, `TransformResponse` | `model` |
| `TransformError` | `model` |
| `ApiFormat` | `model` |
| `ContentBlock`, `ImageSource` | `model` |
| `StreamEvent`, `StreamDelta` | `model` |
| `StopReason` | `model` |
| `StreamState`, `ResponsesStreamState` | `model` |
| `Usage` | `model` |
| `MessageId`, `ModelName` | `model` |
| `SseFrame`, `parse_sse_frames` | `stream` |
| `events_to_sse` | `stream` |
| `transform_stream_events` | `stream` |

## Next Steps

- [TransformRequest Reference](../reference/transform-request.md) — field-by-field reference for the request / response types
- [Usage Tokens](../reference/usage-tokens.md) — cache and reasoning token fields
- [HTTP Proxy Example](./http-proxy-example.md) — the API wired into a real server
