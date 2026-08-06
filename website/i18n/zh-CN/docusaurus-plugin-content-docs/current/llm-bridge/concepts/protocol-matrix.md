---
sidebar_position: 1
---

# 协议矩阵

llm-bridge 实现了 Anthropic Messages 与 OpenAI 之间的 **语义保真字段映射（semantic-fidelity field map）**。标记为 "supported" 的字段以语义等价的方式转换；没有对应能力的字段会被显式降级（请参阅 [Lossy Downgrade](../guides/lossy-downgrade.md)）。

## 支持的转换方向

| 来源 | 目标 | 覆盖面 | 模式 |
|---|---|---|---|
| Anthropic Messages | OpenAI Chat Completions | request + response | 高频 |
| Anthropic Messages | Anthropic Messages | 直通（不进行翻译） | — |
| OpenAI Chat Completions | OpenAI Chat Completions | 直通（不进行翻译） | — |
| OpenAI Chat Completions | Anthropic Messages | request + response | 低频 |

## Header 与 Path 映射

| 来源 | 目标 | Header 映射 | Path 映射 |
|---|---|---|---|
| Anthropic | OpenAI Chat | `x-api-key` → `Authorization: Bearer <token>` | `/v1/messages` → `/v1/chat/completions` |
| OpenAI Chat | Anthropic | `Authorization: Bearer <token>` → `x-api-key` | `/v1/chat/completions` → `/v1/messages` |

## Anthropic → OpenAI Chat

| Anthropic 字段 | OpenAI 字段 |
|---|---|
| 顶层 `system` | `messages[0].role = "system"` |
| `content[]` `text` / `image` 块 | `content` 字符串（OpenAI 消息内容） |
| `tool_use` content 块 | 助手消息 `tool_calls[]`（绝不在 `content[]` 中） |
| `tool_result` content 块 | `role = "tool"` 消息，保留 `tool_call_id` 关联 |
| 顶层 `tools` | OpenAI 顶层工具定义 |
| `tool_choice`（`any` / `auto` / `tool`） | `tool_choice` |
| `stop_sequences` | `stop` |
| `max_tokens` | 目标输出令牌字段（通过路由 / 提供商配置映射） |

## OpenAI Chat → Anthropic Messages

| OpenAI 字段 | Anthropic 字段 |
|---|---|
| `messages[].content`（text / image） | `content[]` 块 |
| 助手 `tool_calls` | `tool_use` content 块 |
| `role = "tool"` | `tool_result` content 块，通过 `tool_call_id → tool_use_id` 索引关联 |
| 顶层 `tools[].function` | Anthropic 工具定义 |
| `tool_choice` | Anthropic tool choice |
| `reasoning_content`（以及流式增量） | `thinking` / `thinking_delta` |
| `usage.prompt_tokens` / `usage.completion_tokens` | `input_tokens` / `output_tokens` |
| `finish_reason` `stop` / `length` / `tool_calls` | `end_turn` / `max_tokens` / `tool_use` |

## Usage Token 映射

`Usage` 结构体跨边界携带缓存与推理字段（请参阅 [Usage Tokens](../reference/usage-tokens.md)）：

| Anthropic → OpenAI | OpenAI → Anthropic |
|---|---|
| `cache_read_input_tokens` → `prompt_tokens_details.cached_tokens` | `prompt_tokens_details.cached_tokens` → `cache_read_input_tokens` |
| `cache_creation_input_tokens` →（无 OpenAI 对应字段，省略） | `completion_tokens_details.reasoning_tokens` → 保留 |

## 规范化内部模型

转换层将两种协议都转换为一个内部规范化模型，该模型能够表达协议差异而不产生非法状态：

- `ApiFormat`：`AnthropicMessages` | `OpenaiChat` | `OpenaiResponses`
- `ContentBlock`：`Text` | `Image` | `ToolUse` | `ToolResult` | `Thinking`
- `ImageSource`：
  - `Inline { media_type, data }`
  - `Url { url }`
- `StreamEvent`：`MessageStart` | `ContentBlockStart` | `ContentBlockDelta` | `ContentBlockStop` | `MessageDelta` | `MessageStop` | `Error`
- `StopReason`：仅正常停止原因（`EndTurn` | `MaxTokens` | `ToolUse` | `StopSequence` | `ContentFilter`）
- `TransformError`：一个 `thiserror` 枚举，包含 `InvalidFormat`、`MissingRequiredField`、`BufferLimitExceeded`、`StreamInterrupted`、`UpstreamError` 和 `LossyDowngrade` 变体

## 显式的 Lossy Downgrade

目标协议中没有对应能力的字段会被显式省略，并以 `debug` 级别记录日志——绝不会被静默丢弃：

- Anthropic `cache_control`、请求侧 `thinking`、`document` / `container`、`metadata`
- OpenAI `response_format` / 结构化输出、`logprobs`、`audio`、`prediction`、`parallel_tool_calls`、`frequency_penalty`、`presence_penalty`、`seed`

完整的检查清单和日志消息约定，请参阅 [Lossy Downgrade](../guides/lossy-downgrade.md)。

## 往返保证

往返保证仅适用于受支持 **且** 未被显式降级的字段。这里不存在字节级的可逆性承诺——只对受支持的子集保证语义保真。
