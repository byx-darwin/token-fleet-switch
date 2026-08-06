---
slug: llm-bridge-protocol-translation
title: "llm-bridge: Speaking Both Protocols at the API Boundary"
authors:
  - name: byx-darwin
    url: https://github.com/byx-darwin
tags: [llm-bridge, api, protocol, rust]
date: 2026-08-06
---

Anthropic and OpenAI expose different API shapes. Fields, headers, streaming events, and error semantics all diverge, and translating between them by hand is error-prone. llm-bridge is a **Rust-first LLM API protocol translation layer** that converts request payloads, response payloads, and streaming SSE events between Anthropic and OpenAI-compatible interfaces. Accept one protocol at the edge, talk to a different provider upstream — without coupling auth, billing, routing, or retries into the translation core.

<!-- truncate -->

## Protocol-only by design

llm-bridge owns exactly the translation problem: header, path, and body mapping; streaming event conversion; error-semantics normalization; and explicit downgrade of protocol-specific capabilities. It deliberately does **not** own token optimization, routing, circuit breaking, retry, billing, or HTTP server listening — those live in the forwarder or gateway around it. That separation keeps `crates/core` a focused, embeddable library.

## Two-way conversion

The core path is **Anthropic → OpenAI Chat Completions**, the highest-frequency route for Claude Code-compatible clients. Reverse directions — OpenAI Chat Completions → Anthropic and OpenAI Responses → Anthropic — are implemented for compatibility. Same-protocol passthrough (Anthropic → Anthropic, OpenAI → OpenAI) needs no translation.

A single function call converts a request:

```rust
let transformed = anthropic_to_openai(&request)?;
assert_eq!(transformed.path, "/v1/chat/completions");
```

## Lossy downgrade, made explicit

The design contract is **semantic fidelity for the supported subset** — not byte-lossless round trips. When a field has no equivalent in the target protocol, llm-bridge performs an **explicit lossy downgrade**: the field is omitted and logged at `debug` level. Silent drops are treated as bugs. For example, Anthropic `cache_control`, `thinking`, and `document` are omitted in the OpenAI Chat direction; OpenAI `response_format`, `logprobs`, and `seed` are omitted in the Anthropic direction. Each downgrade is logged once per transform call, never per chunk, and logs never contain request bodies or secrets.

## Streaming as a state machine

Streaming output is normalized to the **Anthropic SSE event model** as the canonical contract — `message_start → content_block_* → message_delta → message_stop`. Upstream SSE is parsed in two layers (a generic frame parser, then a provider-specific payload parser) and re-emitted as canonical Anthropic events.

Cross-chunk state is handled with care. OpenAI streaming `tool_calls` arrive as incremental deltas keyed by index: the first chunk carries `id` and function name, subsequent chunks append `arguments`, and fragments accumulate until the block closes into a complete Anthropic `tool_use` block. Each connection owns its own `StreamState` — never shared across requests — and a 1 MB buffer limit bounds every stream.

Errors are never encoded as a `StopReason`. Abnormal termination is expressed with `event: error`, followed by a best-effort `message_stop`.

## Rust-first, library-shaped

llm-bridge is Rust 2024, `#![forbid(unsafe_code)]`, built on Tokio, serde, and thiserror, with rstest + insta + proptest covering non-streaming and streaming conversions. It ships as `llm-bridge-core` on crates.io, embeddable in any Rust process or used behind the server application as an HTTP/SSE boundary.

If your gateway needs to accept one protocol and serve another, llm-bridge does exactly that — and nothing more. See the [llm-bridge docs](/docs/llm-bridge/intro) for the protocol matrix and streaming guides.
