---
sidebar_position: 2
---

# Quick Start

This guide walks through a complete **Anthropic Messages ↔ OpenAI Chat Completions** round trip. It mirrors the `chat-roundtrip` example in the repository — an end-to-end, runnable demonstration that covers both directions and the full request → response loop.

```bash
cargo add llm-bridge-core
cargo run --example chat-roundtrip
```

## Minimal Anthropic → OpenAI

Convert a single Anthropic request into an OpenAI Chat Completions request:

```rust
use std::collections::HashMap;

use bytes::Bytes;
use llm_bridge_core::{model::TransformRequest, transform::anthropic_to_openai};
use serde_json::json;

let request = TransformRequest {
    headers: HashMap::from([
        ("x-api-key".to_string(), "your-anthropic-api-key".to_string()),
        ("content-type".to_string(), "application/json".to_string()),
    ]),
    path: "/v1/messages".to_string(),
    body: Bytes::from(
        serde_json::to_vec(&json!({
            "model": "claude-sonnet-4-20250514",
            "max_tokens": 256,
            "system": "You are a helpful assistant.",
            "messages": [
                {
                    "role": "user",
                    "content": [{"type": "text", "text": "Say hello in one sentence."}]
                }
            ]
        }))
        .unwrap(),
    ),
};

let output = anthropic_to_openai(&request)?;

// Verify the key conversions
assert_eq!(output.path, "/v1/chat/completions");
assert!(output.headers["authorization"].starts_with("Bearer "));
assert_eq!(output.body["messages"][0]["role"], "system");
```

Key conversions visible above:

| Anthropic | OpenAI |
|---|---|
| `x-api-key` header | `Authorization: Bearer <token>` |
| path `/v1/messages` | path `/v1/chat/completions` |
| top-level `system` | `messages[0].role = "system"` |
| `content[]` text blocks | `content` text string |

## Scenario 1: Simple Text Conversation

- **Input**: Anthropic user message `"Say hello"`
- **Transform**: Anthropic → OpenAI
- **Assert**: transformed path is `/v1/chat/completions`, `messages[0].role` is `"user"`

## Scenario 2: System Prompt

- **Input**: Anthropic request with `system: "You are a concise assistant."`
- **Transform**: Anthropic → OpenAI
- **Assert**: `system` becomes OpenAI `messages[0].role = "system"`

## Scenario 3: Tool Use Round Trip

This scenario exercises both directions in one run:

1. Anthropic `tool_use` (assistant) + `tool_result` (user) → OpenAI `tool_calls` + `role=tool`
2. The resulting OpenAI message → back to Anthropic
3. **Assert**: the tool-call ID round-trips correctly — `call_abc` → `toolu_call_abc` → back to `call_abc`

## Scenario 4: Multi-Turn Conversation

- **Input**: three rounds of Anthropic dialogue (user → assistant → user)
- **Transform**: Anthropic → OpenAI
- **Assert**: message count and role alternation are preserved

## Reverse Direction: OpenAI → Anthropic

```rust
use llm_bridge_core::transform::openai_to_anthropic;

let openai_request = TransformRequest {
    headers: HashMap::from([
        ("authorization".to_string(), "Bearer OPENAI_KEY".to_string()),
        ("content-type".to_string(), "application/json".to_string()),
    ]),
    path: "/v1/chat/completions".to_string(),
    body: Bytes::from(
        serde_json::to_vec(&json!({
            "model": "gpt-4o",
            "max_tokens": 256,
            "messages": [
                { "role": "system", "content": "You are a helpful assistant." },
                { "role": "user", "content": "What is Rust?" }
            ]
        }))
        .unwrap(),
    ),
};

let anthropic_request = openai_to_anthropic(&openai_request)?;
assert_eq!(anthropic_request.path, "/v1/messages");
```

## Streaming

For SSE streams, use the `transform_stream` family of functions:

```rust
use llm_bridge_core::{model::{ApiFormat, StreamState}, transform::transform_stream};

let raw_sse = br#"data: {"choices":[{"delta":{"content":"Hel"}}]}

data: {"choices":[{"delta":{"content":"lo"}}]}

data: {"choices":[{"delta":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":12,"completion_tokens":2}}

data: [DONE]
"#;

let mut state = StreamState::default();
let anthropic_sse = transform_stream(raw_sse, ApiFormat::OpenaiChat, &mut state)?;
```

See [Streaming Translation](../guides/streaming-translation.md) for the full event sequence.

## Next Steps

- [Protocol Matrix](../concepts/protocol-matrix.md) — the field-by-field mapping tables
- [Rust API](../guides/rust-api.md) — the complete `crates/core` API reference
- [HTTP Proxy Example](../guides/http-proxy-example.md) — a real network round trip
