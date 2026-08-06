---
slug: llm-bridge-protocol-translation
title: "llm-bridge：在 API 边界同时说两种协议"
authors:
  - name: byx-darwin
    url: https://github.com/byx-darwin
tags: [llm-bridge, api, protocol, rust]
date: 2026-08-06
---

Anthropic 与 OpenAI 暴露的 API 形态不同。字段、请求头、流式事件和错误语义都存在差异，手工在两者之间转换既繁琐又容易出错。llm-bridge 是一个**以 Rust 优先的 LLM API 协议转换层**，在 Anthropic 与 OpenAI 兼容接口之间转换请求负载、响应负载以及流式 SSE 事件。在边界接受一种协议，在上游对接另一种提供商——而无需把鉴权、计费、路由或重试耦合进转换核心。

<!-- truncate -->

## 只做协议转换的设计

llm-bridge 只负责转换问题：请求头、路径与请求体的映射；流式事件转换；错误语义归一化；以及对协议专属能力的显式降级。它刻意**不**负责 token 优化、路由、熔断、重试、计费或 HTTP 服务监听——这些都属于它外围的转发层或网关。这样的拆分让 `crates/core` 保持为专注、可嵌入的库。

## 双向转换

核心路径是 **Anthropic → OpenAI Chat Completions**，这是 Claude Code 兼容客户端最高频的路线。反向路径——OpenAI Chat Completions → Anthropic 以及 OpenAI Responses → Anthropic——也已实现以保持兼容。同协议直通（Anthropic → Anthropic、OpenAI → OpenAI）则无需任何转换。

一次函数调用即可完成请求转换：

```rust
let transformed = anthropic_to_openai(&request)?;
assert_eq!(transformed.path, "/v1/chat/completions");
```

## 显式的有损降级

设计契约是**对受支持子集的语义保真**——而不是字节级无损往返。当一个字段在目标协议中没有对应物时，llm-bridge 会执行**显式的有损降级**：该字段被丢弃，并在 `debug` 级别记录日志。静默丢弃被视为缺陷。例如，Anthropic 的 `cache_control`、`thinking` 与 `document` 在 OpenAI Chat 方向会被丢弃；OpenAI 的 `response_format`、`logprobs` 与 `seed` 在 Anthropic 方向会被丢弃。每次降级在每次转换调用中只记录一次，而不是每个分块一次，且日志绝不会包含请求体或密钥。

## 把流式当作状态机

流式输出被归一化为**以 Anthropic SSE 事件模型作为规范契约**——`message_start → content_block_* → message_delta → message_stop`。上游 SSE 分两层解析（通用帧解析器，然后是提供商专属的负载解析器），再重新发射为规范的 Anthropic 事件。

跨分块状态被小心处理。OpenAI 流式的 `tool_calls` 以按 index 键控的增量 delta 到达：第一个分块携带 `id` 与函数名，后续分块只追加 `arguments`，参数片段会累积直到块关闭，形成完整的 Anthropic `tool_use` 块。每个连接都拥有自己的 `StreamState`——绝不在请求之间共享——并且 1 MB 的缓冲上限为每条流设限。

错误绝不会被编码为 `StopReason`。异常终止通过 `event: error` 表达，随后是最佳努力式的 `message_stop`。

## 以 Rust 优先、以库为形态

llm-bridge 使用 Rust 2024，`#![forbid(unsafe_code)]`，基于 Tokio、serde 与 thiserror，并用 rstest + insta + proptest 覆盖流式与非流式转换。它以 `llm-bridge-core` 发布在 crates.io 上，可以嵌入任何 Rust 进程，也可以作为 HTTP/SSE 边界放在服务应用之后。

如果你的网关需要接受一种协议、服务另一种协议，llm-bridge 正好做这一件事——不多不少。查看[llm-bridge 文档](/docs/llm-bridge/intro)了解协议矩阵与流式转换指南。
