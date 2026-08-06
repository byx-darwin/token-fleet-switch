---
sidebar_position: 1
---

# Channel Failover

TokenFleet Switch keeps your AI agents working through upstream API hiccups by routing each request across a **channel chain** and failing over automatically when a channel misbehaves — without changing the model name your agent sees.

This guide explains the proxy-mode architecture, the failover triggers, how the channel chain is ordered, and what happens when a FlatFee channel's quota runs out.

## Proxy-Mode Architecture

In **Proxy mode**, requests flow through the local embedded proxy instead of going straight to a provider:

```text
AI coding agent (Claude Code / Cursor / ...)
        │  HTTP to local proxy
        ▼
Local proxy (127.0.0.1:11837)
        │  auth → model router → protocol bridge → compression
        ▼
Channel chain (FlatFee first, then Metered)
        │
        ▼
Upstream API (Anthropic / OpenAI / DeepSeek / DashScope / ...)
```

The proxy listens on `127.0.0.1:11837` by default (configurable with `TOKENFLEET_PROXY_PORT`). It authenticates requests with a locally generated token, routes across your channels, and writes cost records to the local database as it goes. It runs as a persistent local process managed by the app — you do not start or stop it yourself.

### Direct Mode

In **Direct mode**, the agent connects straight to one upstream channel, bypassing the proxy entirely. This is useful for debugging a single provider and has no failover. See the [Agent Configuration Guide](/switch/guides/agent-setup.md) for how the two modes are configured per agent.

## Model Mapping

A channel binds a client-facing model name to an upstream name for a specific provider. Because the mapping is per channel, the model name your agent sees never changes during a switch:

| Client name | Upstream name | Channel | Billing |
|-------------|---------------|---------|---------|
| `claude-sonnet` | `claude-sonnet-4-7` | Anthropic official | Metered |
| `claude-sonnet` | `anthropic.claude-sonnet-4-7` | DashScope coding plan | FlatFee |
| `deepseek-v4-flash` | `deepseek-v4-flash` | DeepSeek | Metered |

## Failover Triggers

Failover is triggered by upstream responses that indicate a channel cannot serve the request:

- **429 Too Many Requests** — rate limit reached
- **5xx Server Error** — provider-side failure

When a channel fails, the router advances to the next channel in the chain. Per the design spec, a channel is isolated after **3 consecutive failures** and enters a **60-second cooldown**; 5xx responses isolate a channel immediately, while 429 responses count toward the consecutive-failure threshold.

During the cooldown the channel is skipped; once it recovers it is tried again and the chain switches back automatically. Channel health is surfaced as **Healthy / Cooldown / Unavailable**, and the **Switch Log** records each switch with a timestamp, the reason, and the source → target channels.

## Channel Priority Chain

The failover order is the order of your channel chain. To change it:

1. Open **Channels**
2. Drag channels to reorder them — higher priority channels are tried first

Channel configuration changes are applied via a hot reload, so reordering or editing channels takes effect without restarting the proxy. In-flight requests already being processed continue with the configuration they started with.

The default strategy is **FlatFee-first**: FlatFee (subscription / coding plan) channels are placed ahead of Metered (pay-per-use) channels so subscription usage is consumed before metered spend.

## FlatFee Quota Exhaustion

A FlatFee channel can have a **monthly quota** cap. When the quota is exhausted, the channel's configured policy decides what happens:

- **Fallback to metered** — the router skips the exhausted FlatFee channel and uses a Metered channel for the same model
- **Block** — no further requests are routed through this channel for the model; requests stop

Quota policy is set per channel, alongside its monthly quota. Combined with the priority chain, this gives you control over both *which* channels are used and *what happens when budget runs out*.

## See Also

- [Introduction to TokenFleet Switch](/switch/intro.md) — product overview
- [Agent Configuration Guide](/switch/guides/agent-setup.md) — Proxy vs Direct mode setup
- [Quick Start](/switch/getting-started/quick-start.md) — adding your first channels
- [Cost Optimization](./cost-optimization.md) — billing models and quota tracking
