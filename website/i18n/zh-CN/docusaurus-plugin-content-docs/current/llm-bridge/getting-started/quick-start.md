---
sidebar_position: 2
---

# 快速上手

本指南演示一次完整的 **Anthropic Messages ↔ OpenAI Chat Completions** 往返。它对应仓库中的 `chat-roundtrip` 示例——一个端到端、可运行的演示，覆盖两个方向以及完整的 request → response 流程。

```bash
cargo add llm-bridge-core
cargo run --example chat-roundtrip
```

## 最小的 Anthropic → OpenAI

将单个 Anthropic 请求转换为 OpenAI Chat Completions 请求：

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

let output = anthropic_to_openai(&request)?;

// Verify the key conversions
assert_eq!(output.path, "/v1/chat/completions");
assert!(output.headers["authorization"].starts_with("Bearer "));
assert_eq!(output.body["messages"][0]["role"], "system");
```

上面可见的关键转换：

| Anthropic | OpenAI |
|---|---|
| `x-api-key` header | `Authorization: Bearer <token>` |
| path `/v1/messages` | path `/v1/chat/completions` |
| 顶层 `system` | `messages[0].role = "system"` |
| `content[]` text 块 | `content` text 字符串 |

## 场景 1：简单文本对话

- **输入**：Anthropic 用户消息 `"Say hello"`
- **转换**：Anthropic → OpenAI
- **断言**：转换后的 path 是 `/v1/chat/completions`，`messages[0].role` 是 `"user"`

## 场景 2：系统提示词

- **输入**：带 `system: "You are a concise assistant."` 的 Anthropic 请求
- **转换**：Anthropic → OpenAI
- **断言**：`system` 变成 OpenAI 的 `messages[0].role = "system"`

## 场景 3：工具调用往返

本场景在一次运行中同时演练两个方向：

1. Anthropic `tool_use`（助手）+ `tool_result`（用户）→ OpenAI `tool_calls` + `role=tool`
2. 得到的 OpenAI 消息 → 再转回 Anthropic
3. **断言**：工具调用 ID 正确往返——`call_abc` → `toolu_call_abc` → 再回到 `call_abc`

## 场景 4：多轮对话

- **输入**：三轮 Anthropic 对话（user → assistant → user）
- **转换**：Anthropic → OpenAI
- **断言**：消息数量和角色交替被保留

## 反向方向：OpenAI → Anthropic

```rust
use llm_bridge_core::transform::openai_to_anthropic;

let openai_request = TransformRequest {
    headers: HashMap::from([
        ("authorization".to_string(), "Bearer OPENAI_KEY".to_string()),
        ("content-type".to_string(), "application/json".to_string()),
    ]),
    path: "/v1/chat/completions".to_string(),
    body: Bytes::from(
        serde_json::to_vec(&json!({
            "model": "gpt-4o",
            "max_tokens": 256,
            "messages": [
                { "role": "system", "content": "You are a helpful assistant." },
                { "role": "user", "content": "What is Rust?" }
            ]
        }))
        .unwrap(),
    ),
};

let anthropic_request = openai_to_anthropic(&openai_request)?;
assert_eq!(anthropic_request.path, "/v1/messages");
```

## 流式转换

对于 SSE 流，请使用 `transform_stream` 函数族：

```rust
use llm_bridge_core::{model::{ApiFormat, StreamState}, transform::transform_stream};

let raw_sse = br#"data: {"choices":[{"delta":{"content":"Hel"}}]}

data: {"choices":[{"delta":{"content":"lo"}}]}

data: {"choices":[{"delta":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":12,"completion_tokens":2}}

data: [DONE]
"#;

let mut state = StreamState::default();
let anthropic_sse = transform_stream(raw_sse, ApiFormat::OpenaiChat, &mut state)?;
```

完整的事件序列请参阅 [流式翻译](../guides/streaming-translation.md)。

## 后续步骤

- [协议矩阵](../concepts/protocol-matrix.md) —— 逐字段的映射表
- [Rust API](../guides/rust-api.md) —— 完整的 `crates/core` API 参考
- [HTTP 代理示例](../guides/http-proxy-example.md) —— 一次真实的网络往返
