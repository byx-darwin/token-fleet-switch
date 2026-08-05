---
sidebar_position: 1
---

# Introduction to llm-bridge

llm-bridge is a **LLM API Protocol Translation Layer** that converts LLM API payloads between Anthropic Messages and OpenAI formats.

:::note
This is a placeholder page. Complete documentation for llm-bridge will be available soon.
:::

## Overview

llm-bridge provides bidirectional protocol conversion with these features:

- **Bidirectional conversion**: Anthropic Messages ↔ OpenAI Chat Completions/Responses
- **SSE streaming translation**: Real-time stream conversion with state machines
- **Explicit lossy downgrade**: Unsupported fields are logged before being dropped
- **Usage token support**: Cache tokens and reasoning tokens included

## Quick Example

```rust
use llm_bridge_core::{TransformRequest, transform};

let request = TransformRequest {
    source_format: "anthropic".into(),
    target_format: "openai".into(),
    payload: json_payload,
};

let transformed = transform(request)?;
```

## Architecture

llm-bridge is a library-first crate published on crates.io, with an optional HTTP server application.

```
Client Request
  → Protocol Translation (llm-bridge)
  → Forwarder (external)
  → Upstream Provider
```

## License

llm-bridge is licensed under MIT.

## Links

- [GitHub Repository](https://github.com/TokenFleet-AI/llm-bridge-rust)
- [crates.io](https://crates.io/crates/llm-bridge-core)
