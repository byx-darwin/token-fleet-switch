---
sidebar_position: 1
---

# TransformRequest Reference

This page is the field-by-field reference for the non-streaming request and response types used across all transform functions.

## `TransformRequest`

A non-streaming protocol transform request carrying the full HTTP request context — headers, path, and body.

```rust
pub struct TransformRequest {
    pub headers: HashMap<String, String>,
    pub path: String,
    pub body: Bytes,
}
```

| Field | Type | Meaning |
|---|---|---|
| `headers` | `HashMap<String, String>` | HTTP headers from the original request (e.g. `x-api-key`, `content-type`, `authorization`) |
| `path` | `String` | The request path, e.g. `/v1/messages` or `/v1/chat/completions` |
| `body` | `Bytes` | The raw request body bytes |

Construction (struct literal):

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

A non-streaming protocol transform response carrying the transformed HTTP response context.

```rust
pub struct TransformResponse {
    pub headers: HashMap<String, String>,
    pub path: String,
    pub body: Bytes,
}
```

| Field | Type | Meaning |
|---|---|---|
| `headers` | `HashMap<String, String>` | Transformed headers for the target provider |
| `path` | `String` | The transformed path, e.g. `/v1/chat/completions` |
| `body` | `Bytes` | The transformed body bytes |

## Transform Functions

All non-streaming transforms share the signature `fn(&TransformRequest) -> Result<TransformResponse, TransformError>`:

| Function | Direction |
|---|---|
| `anthropic_to_openai` | Anthropic Messages → OpenAI Chat Completions |
| `anthropic_to_openai_responses` | Anthropic Messages → OpenAI Responses |
| `openai_to_anthropic` | OpenAI Chat Completions → Anthropic Messages |
| `responses_to_anthropic` | OpenAI Responses → Anthropic Messages |
| `anthropic_response_to_openai_response` | Anthropic response body → OpenAI Chat response body |
| `anthropic_response_to_responses_response` | Anthropic response body → OpenAI Responses response body |
| `openai_response_to_anthropic_message` | OpenAI response body → Anthropic message response body |

The request and response transform surfaces are separated — one `body: Bytes` is never used to carry both "full JSON conversion" and "incremental streaming conversion" at the same time. Streaming uses the `transform_stream` family instead.

## Header / Path Semantics

The transform layer owns header / path mapping:

| Source | Target | Header mapping | Path mapping |
|---|---|---|---|
| Anthropic | OpenAI Chat | `x-api-key` → `Authorization: Bearer <token>` | `/v1/messages` → `/v1/chat/completions` |
| OpenAI Chat | Anthropic | `Authorization: Bearer <token>` → `x-api-key` | `/v1/chat/completions` → `/v1/messages` |

`max_tokens` is mapped to the target output-token field via route / provider configuration rather than by the transform layer alone.

## `TransformError`

The error type returned by every transform:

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

| Variant | Meaning |
|---|---|
| `InvalidFormat` | Input could not be parsed as the expected protocol format |
| `MissingRequiredField` | A required field was missing from the input |
| `BufferLimitExceeded` | A buffer limit was exceeded (stream total, tool-call params, etc.) |
| `StreamInterrupted` | The stream was interrupted before normal termination |
| `UpstreamError` | An error from the upstream provider |
| `LossyDowngrade` | A feature was explicitly unsupported, triggering lossy downgrade |

Helpers:

- `sanitized_message()` — client-safe message with internal serde details redacted.
- `with_source(source)` — wraps the error with an underlying source for richer chains.

## `ApiFormat`

```rust
pub enum ApiFormat {
    AnthropicMessages,  // /v1/messages
    OpenaiChat,         // /v1/chat/completions
    OpenaiResponses,    // /v1/responses
}
```

Used as the `source` argument to the streaming functions.

## Internal Canonical Types

The transform layer normalizes both protocols into these internal types (all in `llm_bridge_core::model`):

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

The transform layer treats `ImageSource::Url` as protocol data only — it never downloads, DNS-resolves, redirect-follows, or MIME-probes the URL.

### `StreamEvent` and `StreamDelta`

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

`StopReason` only represents normal termination. Errors are never encoded as a stop reason.

## Resource Limits

| Constant | Value | Purpose |
|---|---|---|
| `MAX_JSON_DEPTH` | `64` | Maximum JSON nesting depth (prevents stack overflow) |
| `MAX_MESSAGES_COUNT` | `10_000` | Maximum messages-array length in a request body |
| `MAX_SSE_STREAM_BYTES` | `1024 * 1024` (1 MB) | Maximum accumulated SSE stream data |

`validate_json_depth(value)` rejects payloads that exceed `MAX_JSON_DEPTH` with `TransformError::InvalidFormat`.

## Next Steps

- [Rust API](../guides/rust-api.md) — the full `crates/core` API guide
- [Usage Tokens](./usage-tokens.md) — the `Usage` struct fields
- [Protocol Matrix](../concepts/protocol-matrix.md) — the field-by-field mapping tables
