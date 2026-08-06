---
sidebar_position: 2
---

# Usage Tokens

`Usage` 结构体在基础输入/输出令牌计数之外，还携带缓存和推理令牌字段。这些字段从上游 SSE 流和响应 body 中解析，并映射到每条转换路径的输出中——为下游客户端提供准确的计费与计量数据。

## `Usage` 结构体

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

所有新字段都通过 `#[serde(default)]` 默认值为 `0`，保持与省略这些字段的响应的向后兼容。

| 字段 | 源协议 | 含义 |
|---|---|---|
| `input_tokens` | 两者 | 消耗的输入令牌数 |
| `output_tokens` | 两者 | 产生的输出令牌数 |
| `cache_read_input_tokens` | Anthropic | 缓存命中的输入令牌 |
| `cache_creation_input_tokens` | Anthropic | 缓存写入（创建）的输入令牌 |
| `cached_tokens` | OpenAI | `prompt_tokens_details.cached_tokens` |
| `reasoning_tokens` | OpenAI / Anthropic | 推理成本令牌 |

## 上游字段

在此扩展之前，crate 会忽略这些字段（不从上游 body 或 SSE 中提取），或在输出中将其硬编码为 `0`。现在它们会被解析和映射：

**Anthropic usage 字段：**

| 字段 | 状态 |
|---|---|
| `cache_read_input_tokens` | 已解析并输出 |
| `cache_creation_input_tokens` | 已解析并输出 |

**OpenAI usage 字段：**

| 字段 | 状态 |
|---|---|
| `prompt_tokens_details.cached_tokens` | 已解析并输出（不再硬编码为 `0`） |
| `completion_tokens_details.reasoning_tokens` | 已解析并输出（不再硬编码为 `0`） |

Anthropic SSE 解析会从 `message_start` 和 `message_delta` 的 usage 对象中提取缓存字段。OpenAI SSE 解析会从最终的 usage 对象中提取 details 字段。OpenAI 非流式响应解析会直接读取 `prompt_tokens_details` 和 `completion_tokens_details`。

## 字段映射表

| Anthropic → OpenAI | OpenAI → Anthropic |
|---|---|
| `cache_read_input_tokens` → `prompt_tokens_details.cached_tokens` | `prompt_tokens_details.cached_tokens` → `cache_read_input_tokens` |
| `cache_creation_input_tokens` →（无 OpenAI 对应字段，省略） | `completion_tokens_details.reasoning_tokens` → 保留 |

流式输出从 `state.last_usage` 读取值，而不是硬编码 `0`。非流式输出会向 `usage` 对象添加 `prompt_tokens_details` / `completion_tokens_details` 对象（Anthropic → OpenAI）以及缓存字段（OpenAI → Anthropic）。

## 向后兼容

- 没有缓存 / 推理字段的响应仍然可用——所有新字段默认值为 `0`。
- 该改动纯粹是字段提取和映射；没有 tokenizer 依赖、没有协议逻辑改动、没有本地令牌计算。

## 范围边界

- **范围内（IN scope）**：跨 request / response / SSE 路径的纯 JSON 字段提取与映射。
- **范围外（OUT of scope）**：令牌计数逻辑、tokenizer 库集成，以及本地令牌计算。

## 后续步骤

- [TransformRequest 参考](./transform-request.md) —— 请求 / 响应类型
- [协议矩阵](../concepts/protocol-matrix.md) —— `Usage` 字段如何跨协议映射
