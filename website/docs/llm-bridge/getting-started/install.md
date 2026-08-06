---
sidebar_position: 1
---

# Installation

`llm-bridge-core` is a pure Rust library published on crates.io. It has no native build dependencies beyond a standard Rust toolchain.

## Requirements

- **Rust 1.85+** (edition 2024). The crate pins the 2024 edition and requires at least Rust 1.85.
- No external services, binaries, or C libraries are required.

## Add the Dependency

Add `llm-bridge-core` to your project:

```bash
cargo add llm-bridge-core
```

Or edit `Cargo.toml` directly:

```toml
[dependencies]
llm-bridge-core = "0.2"
```

## Verify the Installation

Add a minimal transform to confirm the crate compiles and links:

```rust
use std::collections::HashMap;

use bytes::Bytes;
use llm_bridge_core::{model::TransformRequest, transform::anthropic_to_openai};
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let request = TransformRequest {
        headers: HashMap::from([
            ("x-api-key".to_string(), "test-key".to_string()),
            ("content-type".to_string(), "application/json".to_string()),
        ]),
        path: "/v1/messages".to_string(),
        body: Bytes::from(
            serde_json::to_vec(&json!({
                "model": "claude-sonnet-4-20250514",
                "max_tokens": 32,
                "messages": [{"role": "user", "content": "Hello"}]
            }))
            .unwrap(),
        ),
    };

    let transformed = anthropic_to_openai(&request)?;
    println!("path: {}", transformed.path); // /v1/chat/completions
    Ok(())
}
```

```bash
cargo run
```

## Module Layout

The crate exposes three public modules:

| Module | Contents |
|---|---|
| `llm_bridge_core::model` | Domain types: `TransformRequest`, `TransformResponse`, `TransformError`, `ApiFormat`, `ContentBlock`, `StreamState`, `Usage`, and related enums |
| `llm_bridge_core::transform` | Non-streaming and streaming transform functions (`anthropic_to_openai`, `openai_to_anthropic`, `transform_stream`, ...) |
| `llm_bridge_core::stream` | Low-level SSE framing parser, event serialization, and per-direction stream transforms |

## Build & Development

The repository (not the published crate) ships a `Makefile` for development:

```bash
# Build
make build

# Check
make check

# Test (cargo-nextest)
make test

# Format + lint
make lint

# CI-style local verification
make ci

# Generate docs
make doc

# Security audit
cargo audit

# Dependency policy check
cargo deny check
```

## Examples

The repository's `crates/core/examples/` directory contains runnable, self-contained examples:

```bash
cargo run --example basic_nonstream
cargo run --example all_transforms
cargo run --example streaming_text
cargo run --example streaming_tool_use
cargo run --example error_handling
cargo run --example chat-roundtrip
cargo run --example http-proxy
```

All examples require no network access (except `http-proxy`, which needs upstream API keys).

## Next Steps

- [Quick Start](./quick-start.md) — run a bidirectional Anthropic ↔ OpenAI conversion
