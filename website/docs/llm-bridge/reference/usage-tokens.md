---
sidebar_position: 2
---

# Usage Tokens

The `Usage` struct carries cache and reasoning token fields alongside the base input/output token counts. These fields are parsed from upstream SSE streams and response bodies and mapped into the output for every transform path — giving downstream clients accurate billing and metering data.

## The `Usage` Struct

```rust
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    // Cache and reasoning:
    pub cache_read_input_tokens: u64,       // Anthropic cache hit
    pub cache_creation_input_tokens: u64,   // Anthropic cache write
    pub cached_tokens: u64,                 // OpenAI cache hit
    pub reasoning_tokens: u64,              // OpenAI/Anthropic reasoning cost
}
```

All new fields default to `0` via `#[serde(default)]`, preserving backward compatibility with responses that omit them.

| Field | Source protocol | Meaning |
|---|---|---|
| `input_tokens` | both | Number of input tokens consumed |
| `output_tokens` | both | Number of output tokens produced |
| `cache_read_input_tokens` | Anthropic | Cache-hit input tokens |
| `cache_creation_input_tokens` | Anthropic | Cache-write (creation) input tokens |
| `cached_tokens` | OpenAI | `prompt_tokens_details.cached_tokens` |
| `reasoning_tokens` | OpenAI / Anthropic | Reasoning cost tokens |

## Upstream Fields

Before this extension, the crate ignored these fields (they were not extracted from upstream bodies or SSE) or hardcoded them to `0` in output. They are now parsed and mapped:

**Anthropic usage fields:**

| Field | Status |
|---|---|
| `cache_read_input_tokens` | Parsed and output |
| `cache_creation_input_tokens` | Parsed and output |

**OpenAI usage fields:**

| Field | Status |
|---|---|
| `prompt_tokens_details.cached_tokens` | Parsed and output (no longer hardcoded to `0`) |
| `completion_tokens_details.reasoning_tokens` | Parsed and output (no longer hardcoded to `0`) |

Anthropic SSE parsing extracts the cache fields from `message_start` and `message_delta` usage objects. OpenAI SSE parsing extracts the details fields from the final usage object. OpenAI non-streaming response parsing reads `prompt_tokens_details` and `completion_tokens_details` directly.

## Field Mapping Table

| Anthropic → OpenAI | OpenAI → Anthropic |
|---|---|
| `cache_read_input_tokens` → `prompt_tokens_details.cached_tokens` | `prompt_tokens_details.cached_tokens` → `cache_read_input_tokens` |
| `cache_creation_input_tokens` → (no OpenAI equivalent, omitted) | `completion_tokens_details.reasoning_tokens` → preserved |

Streaming output reads values from `state.last_usage` instead of hardcoding `0`. Non-streaming output adds the `prompt_tokens_details` / `completion_tokens_details` objects (Anthropic → OpenAI) and the cache fields (OpenAI → Anthropic) to the `usage` object.

## Backward Compatibility

- Responses without cache / reasoning fields still work — all new fields default to `0`.
- The change is pure field extraction and mapping; no tokenizer dependency, no protocol-logic change, no local token computation.

## Scope Boundaries

- **IN scope**: pure JSON field extraction and mapping across request / response / SSE paths.
- **OUT of scope**: token-counting logic, tokenizer library integration, and local token computation.

## Next Steps

- [TransformRequest Reference](./transform-request.md) — the request / response types
- [Protocol Matrix](../concepts/protocol-matrix.md) — how `Usage` fields map across protocols
