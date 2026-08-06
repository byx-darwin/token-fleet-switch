---
sidebar_position: 3
---

# Lossy Downgrade

Per invariant **I2 (Explicit lossy downgrade)**: any field marked "unsupported" in this checklist **must be explicitly omitted and logged at `debug` level**. Silent drops are bugs.

The design contract promises **semantic fidelity** for the supported protocol subset — not byte-level lossless round trips. Features with no equivalent capability in the target protocol enter explicit lossy downgrade and are excluded from the round-trip guarantee.

## Anthropic → OpenAI Chat

| Source field | Action | Log message hint |
|---|---|---|
| `cache_control` | Omit | `dropping unsupported field: cache_control` |
| `thinking` (request-side) | Omit | `dropping unsupported field: thinking (not supported in OpenAI Chat)` |
| `document` | Omit | `dropping unsupported field: document` |
| `container` | Omit | `dropping unsupported field: container` |
| `metadata` | Omit | `dropping unsupported field: metadata` |

## OpenAI Chat → Anthropic Messages

| Source field | Action | Log message hint |
|---|---|---|
| `response_format` / structured outputs | Omit | `dropping unsupported field: response_format` |
| `logprobs` | Omit | `dropping unsupported field: logprobs` |
| `audio` | Omit | `dropping unsupported field: audio` |
| `prediction` | Omit | `dropping unsupported field: prediction` |
| `parallel_tool_calls` | Omit | `dropping unsupported field: parallel_tool_calls` |

Additional OpenAI parameters with no Anthropic equivalent are also downgraded:

| Source field | Action |
|---|---|
| `frequency_penalty` | Omit (Anthropic has no corresponding parameter) |
| `presence_penalty` | Omit (Anthropic has no corresponding parameter) |
| `seed` | Omit (Anthropic has no corresponding parameter) |

## Logging Discipline

- All downgrade logs use `tracing::debug!` level.
- Log messages **must not** contain request bodies, secrets, or image download data.
- Each downgrade should be logged **once per transform call**, not per-chunk.

## Streamed Thinking

The reverse direction is handled explicitly: OpenAI `reasoning_content` (and its streaming deltas) maps to Anthropic `thinking` / `thinking_delta` rather than being dropped.

## Design Invariants

| # | Invariant |
|---|---|
| I1 | **Supported-subset fidelity** — fields the design marks as supported convert with semantic equivalence |
| I2 | **Explicit lossy downgrade** — unsupported fields are explicitly omitted and logged at `debug`; silent drops are bugs |
| I3 | **Stable Anthropic stream shape** — all streaming Anthropic output follows `message_start -> content_block_* -> message_delta -> message_stop` |
| I4 | **Error is not stop reason** — abnormal termination uses `event: error`, never a normal `StopReason` |
| I5 | **Per-connection isolation** — each stream owns its `StreamState`; never reused across requests |
| I6 | **Boundary rejection** — SSRF, oversized JSON fragments, oversized buffers, and invalid input are rejected at the boundary |

## Next Steps

- [Protocol Matrix](../concepts/protocol-matrix.md) — the supported field maps
- [Usage Tokens](../reference/usage-tokens.md) — cache and reasoning token fields
