---
sidebar_position: 3
---

# Lossy Downgrade

根据不变式 **I2（显式 lossy downgrade）**：本检查清单中标记为 "unsupported" 的任何字段 **都必须被显式省略，并以 `debug` 级别记录日志**。静默丢弃是 bug。

设计契约承诺对受支持的协议子集提供 **语义保真**——而不是字节级的无损往返。目标协议中没有对应能力的特性会进入显式 lossy downgrade，并被排除在往返保证之外。

## Anthropic → OpenAI Chat

| 源字段 | 动作 | 日志消息提示 |
|---|---|---|
| `cache_control` | 省略 | `dropping unsupported field: cache_control` |
| `thinking`（请求侧） | 省略 | `dropping unsupported field: thinking (not supported in OpenAI Chat)` |
| `document` | 省略 | `dropping unsupported field: document` |
| `container` | 省略 | `dropping unsupported field: container` |
| `metadata` | 省略 | `dropping unsupported field: metadata` |

## OpenAI Chat → Anthropic Messages

| 源字段 | 动作 | 日志消息提示 |
|---|---|---|
| `response_format` / 结构化输出 | 省略 | `dropping unsupported field: response_format` |
| `logprobs` | 省略 | `dropping unsupported field: logprobs` |
| `audio` | 省略 | `dropping unsupported field: audio` |
| `prediction` | 省略 | `dropping unsupported field: prediction` |
| `parallel_tool_calls` | 省略 | `dropping unsupported field: parallel_tool_calls` |

没有 Anthropic 对应参数的其他 OpenAI 参数也会被降级：

| 源字段 | 动作 |
|---|---|
| `frequency_penalty` | 省略（Anthropic 没有对应参数） |
| `presence_penalty` | 省略（Anthropic 没有对应参数） |
| `seed` | 省略（Anthropic 没有对应参数） |

## 日志纪律

- 所有降级日志使用 `tracing::debug!` 级别。
- 日志消息 **不得** 包含请求 body、密钥或图片下载数据。
- 每次降级应该 **每次转换调用记录一次**，而不是按 chunk 记录。

## 流式 Thinking

反向方向被显式处理：OpenAI 的 `reasoning_content`（及其流式增量）映射为 Anthropic 的 `thinking` / `thinking_delta`，而不是被丢弃。

## 设计不变式

| # | 不变式 |
|---|---|
| I1 | **受支持子集的保真** —— 设计标记为 supported 的字段以语义等价方式转换 |
| I2 | **显式 lossy downgrade** —— 不支持的字段被显式省略并以 `debug` 记录日志；静默丢弃是 bug |
| I3 | **稳定的 Anthropic 流形态** —— 所有流式 Anthropic 输出遵循 `message_start -> content_block_* -> message_delta -> message_stop` |
| I4 | **错误不是停止原因** —— 异常终止使用 `event: error`，绝不使用正常的 `StopReason` |
| I5 | **每连接隔离** —— 每个流拥有自己的 `StreamState`；绝不在请求之间复用 |
| I6 | **边界拒绝** —— SSRF、超大 JSON 片段、超大缓冲区和无效输入都会在边界被拒绝 |

## 后续步骤

- [协议矩阵](../concepts/protocol-matrix.md) —— 受支持的字段映射
- [Usage Tokens](../reference/usage-tokens.md) —— 缓存与推理令牌字段
