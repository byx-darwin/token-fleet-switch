---
sidebar_position: 1
---

# llm-bridge 介绍

llm-bridge 是一个 **以 Rust 优先的 LLM API 协议翻译层（protocol translation layer）**，负责在 Anthropic 与 OpenAI 兼容接口之间转换请求载荷、响应载荷和流式 SSE 事件。它让您在边缘接受一种 LLM API 形态，而在内部与不同的上游提供商通信，同时保持协议语义的显式化。

当您需要协议互操作、但不想把认证、计费、路由、重试或令牌优化耦合进翻译核心时，请使用它。

## 工作原理

llm-bridge 位于您的转发器（forwarder，负责认证、限流和故障转移）与上游提供商之间。它是一个 **仅关注协议（protocol-only）** 的组件：

- 它负责 header / path / body 的映射、流式事件转换、错误语义归一化，以及对协议特有能力的显式降级。
- 它 **不** 负责令牌优化、路由、熔断、重试、计费、租户策略、上游选择或 HTTP 服务器监听。

```
Client Request (Anthropic / OpenAI)
  │
  ▼
Auth / RateLimit / Billing            ← external to the crate
  │
  ▼
Token Optimizer (optional)            ← external to the crate
  │
  ▼
┌──────────────────────────────────┐
│  crates/core (Rust)              │  ← single source of protocol semantics
│  Protocol Translation ·          │
│  Streaming State Machine         │
└──────────────────────────────────┘
  │
  ▼
Forwarder (CircuitBreaker + Failover) ← external to the crate
  │
  ▼
Upstream Provider (OpenAI / Anthropic)
```

`crates/core` 中的流式转换是纯协议层的 SSE → SSE 转换。它不会启动 HTTP 服务器——HTTP 监听、请求解析和响应写入由上层服务器或转发器负责。

## 为什么选择 llm-bridge

- **仅关注协议（protocol-only）的范围**：专注于语义翻译，而不是网关层面的关注点
- **流式感知（streaming-aware）**：以跨 chunk 的状态转换 SSE 事件流，而不只是一次性载荷
- **库优先（library-first）**：将 `crates/core` 嵌入任何 Rust 进程，或使用服务器应用作为 HTTP/SSE 边界
- **显式的降级行为**：不支持的字段在省略前以 `debug` 级别记录日志，而不是被静默丢弃

## 支持的转换方向

| 客户端协议 → 上游协议 | 频率 | 状态 |
|---|---|---|
| Anthropic → OpenAI Chat Completions | 最高 | 核心路径 |
| Anthropic → OpenAI Responses | 中 | 已实现 |
| Anthropic → Anthropic | 中 | 直通，不进行翻译 |
| OpenAI Chat Completions → OpenAI Chat Completions | 中 | 直通，不进行翻译 |
| OpenAI Responses → OpenAI Responses | 中 | 直通，不进行翻译 |
| OpenAI Chat Completions → Anthropic | 低 | 反向兼容 |
| OpenAI Responses → Anthropic | 低 | 已实现 |

同协议直通仍是调用方 / 代理的职责，而不是协议核心的职责。

## 关键设计决策

协议契约由一组显式决策定义（参见规范 99）：

- **语义保真，而非字节级无损往返** —— 对于受支持的协议子集，转换在语义上是等价的；对于没有对应能力的特性，crate 会以 `debug` 日志执行显式的 lossy downgrade。
- **Anthropic SSE 是规范化的流式契约** —— 所有流式输出都遵循 `message_start -> content_block_* -> message_delta -> message_stop`，这直接服务于最高频率的、Claude Code 兼容的调用路径。
- **错误不是停止原因** —— 异常终止以 `event: error` 表达；`message_stop` 是尽力而为的终结器。
- **图片 URL 不会被下载** —— `ImageSource::Url` 仅作为协议数据携带；转换层绝不会触发 DNS 解析、HTTP 请求或重定向。
- **v1 仅为 Rust 核心库** —— v1 不附带任何语言桥接（没有 cgo / FFI / 桥接服务器）。
- **v1 的范围是 Anthropic ↔ OpenAI** —— 其他提供商推迟到后续阶段。

## 何时使用 / 何时不使用

当您有以下需求时，**使用** llm-bridge：

- 需要让 Anthropic / OpenAI 兼容的客户端与不同的上游协议通信
- 希望在您自己的网关或服务中，把协议翻译做成一个聚焦的 Rust 组件
- 需要基于 fixture 的非流式和流式转换，用于互操作性测试

在以下情况，**不要使用** llm-bridge：

- 需要一个内置认证、计费、路由、故障转移或令牌优化的完整 API 网关
- 只需要不做翻译的同协议直通
- 希望在模型调用之上做业务逻辑编排

## Usage Tokens

`Usage` 结构体包含缓存和推理令牌字段（`cache_read_input_tokens`、`cache_creation_input_tokens`、`cached_tokens`、`reasoning_tokens`），并对所有转换路径提供完整的 SSE 解析和输出映射。请参阅 [Usage Tokens](./reference/usage-tokens.md)。

## 快速示例

将 Anthropic 请求转换为 OpenAI Chat Completions：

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

let transformed = anthropic_to_openai(&request)?;
assert_eq!(transformed.path, "/v1/chat/completions");
```

## 技术栈

- **语言**：Rust 2024 Edition（`#![forbid(unsafe_code)]`），MSRV 1.85+
- **异步运行时**：Tokio
- **序列化**：serde + serde_json
- **错误处理**：thiserror（库）+ anyhow（应用）
- **测试**：rstest（参数化）+ insta（快照）+ proptest（基于属性）
- **日志**：tracing + tracing-subscriber
- **分发**：`llm-bridge-core` 发布在 crates.io

## 许可证

llm-bridge 采用 **Apache 2.0** 许可证。

## 链接

- [GitHub 仓库](https://github.com/byx-darwin/llm-bridge-rust)
- [crates.io](https://crates.io/crates/llm-bridge-core)
- [docs.rs](https://docs.rs/llm-bridge-core)

## 后续步骤

- [安装](./getting-started/install.md) —— 将 `llm-bridge-core` 添加到您的项目
- [快速上手](./getting-started/quick-start.md) —— 您的第一个双向转换
- [协议矩阵](./concepts/protocol-matrix.md) —— 逐字段的映射表
- [Rust API](./guides/rust-api.md) —— 完整的 `crates/core` API
- [Lossy Downgrade](./guides/lossy-downgrade.md) —— 不支持的字段如何处理
