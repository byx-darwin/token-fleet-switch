---
sidebar_position: 1
---

# Introduction to llm-bridge

llm-bridge is a **Rust-first LLM API protocol translation layer** that converts request payloads, response payloads, and streaming SSE events between Anthropic and OpenAI-compatible interfaces. It lets you accept one LLM API shape at the edge and talk to a different upstream provider internally, while keeping protocol semantics explicit.

Use it when you want protocol interoperability without coupling auth, billing, routing, retries, or token optimization into the translation core.

## How It Works

llm-bridge sits between your forwarder (which handles auth, rate limiting, and failover) and the upstream provider. It is a **protocol-only** component:

- It owns header / path / body mapping, streaming event conversion, error-semantics normalization, and explicit downgrade of protocol-specific capabilities.
- It does **not** own token optimization, routing, circuit breaking, retry, billing, tenant policy, upstream selection, or HTTP server listening.

```
Client Request (Anthropic / OpenAI)
  │
  ▼
Auth / RateLimit / Billing            ← external to the crate
  │
  ▼
Token Optimizer (optional)            ← external to the crate
  │
  ▼
┌──────────────────────────────────┐
│  crates/core (Rust)              │  ← single source of protocol semantics
│  Protocol Translation ·          │
│  Streaming State Machine         │
└──────────────────────────────────┘
  │
  ▼
Forwarder (CircuitBreaker + Failover) ← external to the crate
  │
  ▼
Upstream Provider (OpenAI / Anthropic)
```

The streaming transform in `crates/core` is a pure protocol-layer SSE → SSE conversion. It does not start an HTTP server — HTTP listening, request parsing, and response writing are handled by the upper-level server or forwarder.

## Why llm-bridge

- **Protocol-only scope**: focus on semantic translation instead of gateway concerns
- **Streaming-aware**: convert SSE event streams with cross-chunk state, not just one-shot payloads
- **Library-first**: embed `crates/core` into any Rust process, or use the server application as the HTTP/SSE boundary
- **Explicit downgrade behavior**: unsupported fields are logged at `debug` level before omission rather than silently dropped

## Supported Directions

| Client Protocol → Upstream Protocol | Frequency | Status |
|---|---|---|
| Anthropic → OpenAI Chat Completions | Highest | Core path |
| Anthropic → OpenAI Responses | Medium | Implemented |
| Anthropic → Anthropic | Medium | Passthrough, no translation |
| OpenAI Chat Completions → OpenAI Chat Completions | Medium | Passthrough, no translation |
| OpenAI Responses → OpenAI Responses | Medium | Passthrough, no translation |
| OpenAI Chat Completions → Anthropic | Low | Reverse compatibility |
| OpenAI Responses → Anthropic | Low | Implemented |

Same-protocol passthrough remains a caller / proxy concern rather than a protocol-core responsibility.

## Key Design Decisions

The protocol contract is defined by a set of explicit decisions (see spec 99):

- **Semantic fidelity, not byte-lossless round trips** — for the supported protocol subset, conversion is semantically equivalent; for features with no equivalent capability, the crate performs an explicit lossy downgrade with a `debug` log.
- **Anthropic SSE is the canonical stream contract** — all streaming output follows `message_start -> content_block_* -> message_delta -> message_stop`, which directly serves the highest-frequency Claude Code-compatible calling path.
- **Errors are not stop reasons** — abnormal termination is expressed with an `event: error`; `message_stop` is a best-effort finalizer.
- **Image URLs are not downloaded** — `ImageSource::Url` is carried as protocol data only; the transform layer never triggers DNS resolution, HTTP requests, or redirects.
- **v1 is a Rust core library only** — no language bridge (no cgo / FFI / bridge server) ships in v1.
- **v1 scope is Anthropic ↔ OpenAI** — additional providers are deferred to later phases.

## When to Use / When Not to Use

**Use** llm-bridge when you:

- need Anthropic / OpenAI-compatible clients to talk to a different upstream protocol
- want protocol translation as a focused Rust component inside your own gateway or service
- need fixture-backed non-streaming and streaming conversions for interoperability testing

**Don't use** llm-bridge if you:

- need a full API gateway with auth, billing, routing, failover, or token optimization built in
- only need same-protocol passthrough with no translation
- expect business-logic orchestration on top of model calls

## Usage Tokens

The `Usage` struct includes cache and reasoning token fields (`cache_read_input_tokens`, `cache_creation_input_tokens`, `cached_tokens`, `reasoning_tokens`) with full SSE parsing and output mapping for all transform paths. See [Usage Tokens](./reference/usage-tokens.md).

## Quick Example

Convert an Anthropic request to OpenAI Chat Completions:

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

let transformed = anthropic_to_openai(&request)?;
assert_eq!(transformed.path, "/v1/chat/completions");
```

## Technology

- **Language**: Rust 2024 Edition (`#![forbid(unsafe_code)]`), MSRV 1.85+
- **Async runtime**: Tokio
- **Serialization**: serde + serde_json
- **Error handling**: thiserror (library) + anyhow (application)
- **Testing**: rstest (parameterized) + insta (snapshot) + proptest (property-based)
- **Logging**: tracing + tracing-subscriber
- **Distribution**: `llm-bridge-core` published on crates.io

## License

llm-bridge is licensed under **Apache 2.0**.

## Links

- [GitHub Repository](https://github.com/byx-darwin/llm-bridge-rust)
- [crates.io](https://crates.io/crates/llm-bridge-core)
- [docs.rs](https://docs.rs/llm-bridge-core)

## Next Steps

- [Installation](./getting-started/install.md) — add `llm-bridge-core` to your project
- [Quick Start](./getting-started/quick-start.md) — your first bidirectional transform
- [Protocol Matrix](./concepts/protocol-matrix.md) — field-by-field mapping tables
- [Rust API](./guides/rust-api.md) — the complete `crates/core` API
- [Lossy Downgrade](./guides/lossy-downgrade.md) — how unsupported fields are handled
