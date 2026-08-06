---
sidebar_position: 1
---

# 安装

`llm-bridge-core` 是一个发布在 crates.io 上的纯 Rust 库。除了标准的 Rust 工具链之外，它没有任何原生构建依赖。

## 要求

- **Rust 1.85+**（edition 2024）。该 crate 固定在 2024 edition，并要求至少 Rust 1.85。
- 不需要任何外部服务、二进制文件或 C 库。

## 添加依赖

将 `llm-bridge-core` 添加到您的项目：

```bash
cargo add llm-bridge-core
```

或者直接编辑 `Cargo.toml`：

```toml
[dependencies]
llm-bridge-core = "0.2"
```

## 验证安装

添加一个最小转换来确认 crate 能编译并链接：

```rust
use std::collections::HashMap;

use bytes::Bytes;
use llm_bridge_core::{model::TransformRequest, transform::anthropic_to_openai};
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let request = TransformRequest {
        headers: HashMap::from([
            ("x-api-key".to_string(), "test-key".to_string()),
            ("content-type".to_string(), "application/json".to_string()),
        ]),
        path: "/v1/messages".to_string(),
        body: Bytes::from(
            serde_json::to_vec(&json!({
                "model": "claude-sonnet-4-20250514",
                "max_tokens": 32,
                "messages": [{"role": "user", "content": "Hello"}]
            }))
            .unwrap(),
        ),
    };

    let transformed = anthropic_to_openai(&request)?;
    println!("path: {}", transformed.path); // /v1/chat/completions
    Ok(())
}
```

```bash
cargo run
```

## 模块布局

该 crate 公开了三个公共模块：

| 模块 | 内容 |
|---|---|
| `llm_bridge_core::model` | 领域类型：`TransformRequest`、`TransformResponse`、`TransformError`、`ApiFormat`、`ContentBlock`、`StreamState`、`Usage` 及相关枚举 |
| `llm_bridge_core::transform` | 非流式和流式转换函数（`anthropic_to_openai`、`openai_to_anthropic`、`transform_stream`、...） |
| `llm_bridge_core::stream` | 底层 SSE 分帧解析器、事件序列化，以及各方向的流式转换 |

## 构建与开发

该仓库（而非已发布的 crate）附带一个用于开发的 `Makefile`：

```bash
# 构建
make build

# 检查
make check

# 测试（cargo-nextest）
make test

# 格式化 + 静态检查
make lint

# CI 风格本地验证
make ci

# 生成文档
make doc

# 安全审计
cargo audit

# 依赖策略检查
cargo deny check
```

## 示例

仓库的 `crates/core/examples/` 目录包含可直接运行、自包含的示例：

```bash
cargo run --example basic_nonstream
cargo run --example all_transforms
cargo run --example streaming_text
cargo run --example streaming_tool_use
cargo run --example error_handling
cargo run --example chat-roundtrip
cargo run --example http-proxy
```

所有示例都不需要网络访问（`http-proxy` 除外，它需要上游 API 密钥）。

## 后续步骤

- [快速上手](./quick-start.md) —— 运行一次双向的 Anthropic ↔ OpenAI 转换
