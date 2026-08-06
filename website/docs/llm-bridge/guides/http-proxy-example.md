---
sidebar_position: 4
---

# HTTP Proxy Example

The repository ships a runnable HTTP/SSE proxy (`crates/core/examples/http-proxy.rs`) that starts a real server, accepts Anthropic / OpenAI requests, and routes them to the opposite upstream protocol with **primary/backup failover**.

It differs from the in-memory `chat-roundtrip` example: this one exercises a **real network chain** — it starts an HTTP server, sends real requests to a real upstream provider, and relays real responses (including SSE streams) back to the client.

```bash
cargo run --example http-proxy
```

## Proxy Routes

| Client hits | Upstream target | Transform | Mode |
|---|---|---|---|
| `POST /v1/messages` (Anthropic) | OpenAI `/v1/chat/completions` | `anthropic_to_openai` | non-streaming + streaming |
| `POST /v1/chat/completions` (OpenAI) | Anthropic `/v1/messages` | `openai_to_anthropic` | non-streaming + streaming |

Same-protocol paths (`Anthropic → Anthropic`, `OpenAI → OpenAI`) are passed through **directly** — they never enter the `crates/core` transform layer.

## Environment Variables

The example reads upstream credentials from environment variables:

| Variable | Required | Purpose |
|---|---|---|
| `PRIMARY_API_KEY` | yes | API key for the primary upstream (`DashScope`) |
| `BACKUP_API_KEY` | yes | API key for the backup upstream (`TokenPlan`) |
| `PROXY_API_KEY` | no | Key clients must present at the proxy; if unset, auth is skipped |

```bash
PRIMARY_API_KEY=<dashscope-key> \
BACKUP_API_KEY=<tokenplan-key> \
PROXY_API_KEY=<proxy-key> \
cargo run --example http-proxy
```

The example hardcodes two upstream targets:

- **Primary**: DashScope — `coding.dashscope.aliyuncs.com` (OpenAI `/v1`, Anthropic `/apps/anthropic`)
- **Backup**: TokenPlan — `token-plan.cn-beijing.maas.aliyuncs.com` (OpenAI `/compatible-mode/v1`, Anthropic `/apps/anthropic`)

After startup, point an Anthropic-compatible client at `http://localhost:3000/v1/messages`, or an OpenAI-compatible client at `http://localhost:3000/v1/chat/completions`.

## Testing with curl

Send an Anthropic-format request and have the proxy forward it to the OpenAI upstream:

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

The proxy transforms the request with `anthropic_to_openai`, forwards it upstream, transforms the OpenAI response back to Anthropic format with `openai_response_to_anthropic_message`, and returns an Anthropic-format JSON body.

## Testing with the Anthropic SDK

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

## Streaming

For `stream: true` requests, the proxy performs bidirectional SSE forwarding:

1. Transform the request with `anthropic_to_openai`.
2. Send a streaming request upstream via `reqwest::bytes_stream()`.
3. Buffer incoming SSE until a complete frame boundary.
4. Convert each batch with `transform_stream(&frames, ApiFormat::OpenaiChat, &mut stream_state)`.
5. Relay Anthropic-format SSE (`event: message_start`, `event: content_block_start`, `event: message_stop`, ...) back to the client.

Same-protocol SSE streams are forwarded as-is without entering the transform layer.

## Failover Behavior

The `UpstreamRouter` tracks primary health with three mechanisms:

- **429 failover**: if the primary returns `429 Too Many Requests`, the proxy immediately fails over to the backup.
- **Connection-error threshold**: 3 consecutive connection errors (`CONNECTION_ERROR_THRESHOLD`) trigger failover without waiting for a health check.
- **Cooldown**: after failover, a 5-minute cooldown (`COOLDOWN_SECONDS = 300`) prevents the primary from being retried until it has been stable.

## Error Propagation

| Case | Handling |
|---|---|
| Upstream 4xx / 5xx | Transformed into the client's protocol error shape (e.g. Anthropic `error` envelope) and returned |
| Transform failure (`TransformError`) | Mapped to `400 Bad Request` |
| Network timeout | Mapped to `504 Gateway Timeout` |

HTTP status → Anthropic error-type mapping: `400 → invalid_request_error`, `401 → authentication_error`, `402 → billing_error`, `403 → permission_error`, `404 → not_found_error`, `413 → request_too_large`, `429 → rate_limit_error`, `504 → timeout_error`, `529 → overloaded_error`, other → `api_error`.

## Security & Limits

- API keys are never written to logs (redacted headers, truncated upstream error bodies).
- Request body limit: **16 MB** (`RequestBodyLimitLayer`).
- Upstream timeouts: 30 s request, 10 s connect.
- Pending SSE buffer: capped at **8 MB** (`MAX_SSE_PENDING_BYTES`).

## Architecture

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

Responsibility boundary:

- **Proxy layer**: routing, auth, same-protocol passthrough, upstream I/O, header copying, SSE transport forwarding.
- **Core transform layer**: cross-protocol request / response / SSE semantic conversion only.

## Next Steps

- [Streaming Translation](./streaming-translation.md) — the SSE event model behind the proxy
- [Rust API](./rust-api.md) — the functions the proxy calls
