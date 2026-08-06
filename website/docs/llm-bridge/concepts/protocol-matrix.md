---
sidebar_position: 1
---

# Protocol Matrix

llm-bridge implements a **semantic-fidelity field map** between Anthropic Messages and OpenAI. Fields marked as "supported" are converted with semantic equivalence; fields with no equivalent capability are explicitly downgraded (see [Lossy Downgrade](../guides/lossy-downgrade.md)).

## Supported Directions

| Source | Target | Surface | Mode |
|---|---|---|---|
| Anthropic Messages | OpenAI Chat Completions | request + response | high-frequency |
| Anthropic Messages | Anthropic Messages | passthrough (no translation) | — |
| OpenAI Chat Completions | OpenAI Chat Completions | passthrough (no translation) | — |
| OpenAI Chat Completions | Anthropic Messages | request + response | low-frequency |

## Header and Path Mapping

| Source | Target | Header mapping | Path mapping |
|---|---|---|---|
| Anthropic | OpenAI Chat | `x-api-key` → `Authorization: Bearer <token>` | `/v1/messages` → `/v1/chat/completions` |
| OpenAI Chat | Anthropic | `Authorization: Bearer <token>` → `x-api-key` | `/v1/chat/completions` → `/v1/messages` |

## Anthropic → OpenAI Chat

| Anthropic field | OpenAI field |
|---|---|
| top-level `system` | `messages[0].role = "system"` |
| `content[]` `text` / `image` blocks | `content` string (OpenAI message content) |
| `tool_use` content block | assistant message `tool_calls[]` (never in `content[]`) |
| `tool_result` content block | `role = "tool"` message, preserving `tool_call_id` correlation |
| top-level `tools` | OpenAI top-level tool definitions |
| `tool_choice` (`any` / `auto` / `tool`) | `tool_choice` |
| `stop_sequences` | `stop` |
| `max_tokens` | target output-token field (mapped via route / provider configuration) |

## OpenAI Chat → Anthropic Messages

| OpenAI field | Anthropic field |
|---|---|
| `messages[].content` (text / image) | `content[]` blocks |
| assistant `tool_calls` | `tool_use` content block |
| `role = "tool"` | `tool_result` content block, correlated via `tool_call_id → tool_use_id` index |
| top-level `tools[].function` | Anthropic tool definitions |
| `tool_choice` | Anthropic tool choice |
| `reasoning_content` (and streaming deltas) | `thinking` / `thinking_delta` |
| `usage.prompt_tokens` / `usage.completion_tokens` | `input_tokens` / `output_tokens` |
| `finish_reason` `stop` / `length` / `tool_calls` | `end_turn` / `max_tokens` / `tool_use` |

## Usage Token Mapping

The `Usage` struct carries cache and reasoning fields across the boundary (see [Usage Tokens](../reference/usage-tokens.md)):

| Anthropic → OpenAI | OpenAI → Anthropic |
|---|---|
| `cache_read_input_tokens` → `prompt_tokens_details.cached_tokens` | `prompt_tokens_details.cached_tokens` → `cache_read_input_tokens` |
| `cache_creation_input_tokens` → (no OpenAI equivalent, omitted) | `completion_tokens_details.reasoning_tokens` → preserved |

## Canonical Internal Model

The transform layer converts both protocols into an internal canonical model that can express protocol differences without producing illegal states:

- `ApiFormat`: `AnthropicMessages` | `OpenaiChat` | `OpenaiResponses`
- `ContentBlock`: `Text` | `Image` | `ToolUse` | `ToolResult` | `Thinking`
- `ImageSource`:
  - `Inline { media_type, data }`
  - `Url { url }`
- `StreamEvent`: `MessageStart` | `ContentBlockStart` | `ContentBlockDelta` | `ContentBlockStop` | `MessageDelta` | `MessageStop` | `Error`
- `StopReason`: normal stop reasons only (`EndTurn` | `MaxTokens` | `ToolUse` | `StopSequence` | `ContentFilter`)
- `TransformError`: a `thiserror` enum with `InvalidFormat`, `MissingRequiredField`, `BufferLimitExceeded`, `StreamInterrupted`, `UpstreamError`, and `LossyDowngrade` variants

## Explicit Lossy Downgrade

Fields with no equivalent capability in the target protocol are explicitly omitted and logged at `debug` level — never silently dropped:

- Anthropic `cache_control`, request-side `thinking`, `document` / `container`, `metadata`
- OpenAI `response_format` / structured outputs, `logprobs`, `audio`, `prediction`, `parallel_tool_calls`, `frequency_penalty`, `presence_penalty`, `seed`

See [Lossy Downgrade](../guides/lossy-downgrade.md) for the full checklist and log-message conventions.

## Round-Trip Guarantee

The round-trip guarantee applies to fields that are supported **and** not explicitly downgraded. There is no byte-level reversibility promise — only semantic fidelity for the supported subset.
