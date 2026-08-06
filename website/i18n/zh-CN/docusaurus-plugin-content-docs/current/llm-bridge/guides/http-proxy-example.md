---
sidebar_position: 4
---

# HTTP 代理示例

该仓库附带一个可运行的 HTTP/SSE 代理（`crates/core/examples/http-proxy.rs`），它会启动一个真实服务器，接受 Anthropic / OpenAI 请求，并以 **主备故障转移（primary/backup failover）** 的方式将请求路由到相反协议的上游。

它与内存中的 `chat-roundtrip` 示例不同：本示例演练的是 **真实的网络链路** —— 它启动一个 HTTP 服务器，向真实的上游提供商发送真实请求，并将真实响应（包括 SSE 流）转发回客户端。

```bash
cargo run --example http-proxy
```

## 代理路由

| 客户端请求 | 上游目标 | 转换 | 模式 |
|---|---|---|---|
| `POST /v1/messages`（Anthropic） | OpenAI `/v1/chat/completions` | `anthropic_to_openai` | 非流式 + 流式 |
| `POST /v1/chat/completions`（OpenAI） | Anthropic `/v1/messages` | `openai_to_anthropic` | 非流式 + 流式 |

同协议路径（`Anthropic → Anthropic`、`OpenAI → OpenAI`）会 **直接** 透传——它们绝不进入 `crates/core` 转换层。

## 环境变量

该示例从环境变量读取上游凭据：

| 变量 | 必需 | 用途 |
|---|---|---|
| `PRIMARY_API_KEY` | 是 | 主上游（`DashScope`）的 API 密钥 |
| `BACKUP_API_KEY` | 是 | 备上游（`TokenPlan`）的 API 密钥 |
| `PROXY_API_KEY` | 否 | 客户端在代理处必须提供的密钥；如果未设置，则跳过认证 |

```bash
PRIMARY_API_KEY=<dashscope-key> \
BACKUP_API_KEY=<tokenplan-key> \
PROXY_API_KEY=<proxy-key> \
cargo run --example http-proxy
```

该示例硬编码了两个上游目标：

- **主上游**：DashScope —— `coding.dashscope.aliyuncs.com`（OpenAI `/v1`，Anthropic `/apps/anthropic`）
- **备上游**：TokenPlan —— `token-plan.cn-beijing.maas.aliyuncs.com`（OpenAI `/compatible-mode/v1`，Anthropic `/apps/anthropic`）

启动后，将 Anthropic 兼容的客户端指向 `http://localhost:3000/v1/messages`，或将 OpenAI 兼容的客户端指向 `http://localhost:3000/v1/chat/completions`。

## 使用 curl 测试

发送一个 Anthropic 格式的请求，让代理将其转发到 OpenAI 上游：

```bash
curl http://localhost:3000/v1/messages \
  -H "x-api-key: sk-proxy-key" \
  -H "content-type: application/json" \
  -d '{
    "model": "claude-sonnet-4-20250514",
    "max_tokens": 256,
    "messages": [{"role": "user", "content": "Say hello"}]
  }'
```

代理使用 `anthropic_to_openai` 转换请求、向上游转发，再用 `openai_response_to_anthropic_message` 将 OpenAI 响应转换回 Anthropic 格式，并返回 Anthropic 格式的 JSON body。

## 使用 Anthropic SDK 测试

```python
import anthropic

client = anthropic.Anthropic(
    base_url="http://localhost:3000",
    api_key="sk-proxy-key",
)
response = client.messages.create(
    model="claude-sonnet-4-20250514",
    max_tokens=256,
    messages=[{"role": "user", "content": "Say hello"}],
)
print(response.content[0].text)
```

## 流式转发

对于 `stream: true` 请求，代理执行双向的 SSE 转发：

1. 用 `anthropic_to_openai` 转换请求。
2. 通过 `reqwest::bytes_stream()` 向上游发送流式请求。
3. 缓冲传入的 SSE，直到一个完整的帧边界。
4. 用 `transform_stream(&frames, ApiFormat::OpenaiChat, &mut stream_state)` 转换每一批。
5. 将 Anthropic 格式的 SSE（`event: message_start`、`event: content_block_start`、`event: message_stop`、...）转发回客户端。

同协议的 SSE 流会原样转发，不会进入转换层。

## 故障转移行为

`UpstreamRouter` 通过三种机制跟踪主上游的健康状态：

- **429 故障转移**：如果主上游返回 `429 Too Many Requests`，代理立即故障转移到备用上游。
- **连接错误阈值**：连续 3 次连接错误（`CONNECTION_ERROR_THRESHOLD`）无需等待健康检查即可触发故障转移。
- **冷却期**：故障转移后，5 分钟冷却期（`COOLDOWN_SECONDS = 300`）可防止在备用上游稳定之前重试主上游。

## 错误传播

| 情况 | 处理方式 |
|---|---|
| 上游 4xx / 5xx | 转换为客户端协议的错误形态（例如 Anthropic 的 `error` 封装）并返回 |
| 转换失败（`TransformError`） | 映射为 `400 Bad Request` |
| 网络超时 | 映射为 `504 Gateway Timeout` |

HTTP 状态 → Anthropic 错误类型映射：`400 → invalid_request_error`、`401 → authentication_error`、`402 → billing_error`、`403 → permission_error`、`404 → not_found_error`、`413 → request_too_large`、`429 → rate_limit_error`、`504 → timeout_error`、`529 → overloaded_error`、其他 → `api_error`。

## 安全与限制

- API 密钥绝不会写入日志（header 会被脱敏，上游错误 body 会被截断）。
- 请求 body 限制：**16 MB**（`RequestBodyLimitLayer`）。
- 上游超时：请求 30 秒，连接 10 秒。
- 挂起的 SSE 缓冲区：上限 **8 MB**（`MAX_SSE_PENDING_BYTES`）。

## 架构

```
main()
├── read_env() -> ProxyConfig
├── create_router(config) -> Router
│   ├── POST /v1/messages           -> handle_anthropic_request()
│   ├── POST /v1/chat/completions   -> handle_openai_request()
│   ├── POST /v1/responses          -> handle_openai_responses_request()
│   └── GET  /health                -> handle_health()
└── axum::serve(listener, router).await
```

职责边界：

- **代理层**：路由、认证、同协议透传、上游 I/O、header 复制、SSE 传输转发。
- **核心转换层**：仅负责跨协议的 request / response / SSE 语义转换。

## 后续步骤

- [流式翻译](./streaming-translation.md) —— 代理背后的 SSE 事件模型
- [Rust API](./rust-api.md) —— 代理调用的那些函数
