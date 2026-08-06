---
sidebar_position: 2
---

# Cost Optimization

TokenFleet Switch helps you understand and control what your AI coding agents cost. Because every request flows through the local proxy in Proxy mode, cost is tracked automatically and can be analyzed across several dimensions — project, agent, and team.

This guide covers the two billing models, quota limits and alerts, and the cost tracking dimensions.

## FlatFee vs Metered Billing

Every channel is assigned one billing type:

| Type | Meaning | Cost behavior |
|------|---------|---------------|
| **FlatFee** | A subscription or coding plan (for example a provider's monthly plan) | Consumption is measured against the plan's quota rather than priced per token |
| **Metered** | Pay-per-use | Cost is tracked by actual token usage at the channel's rates |

The billing type participates in routing: the default channel strategy is **FlatFee-first**, placing subscription channels ahead of metered ones so you use paid-for capacity before incurring per-token spend. See [Channel Failover](./channel-failover.md) for how the channel chain works.

## Quota Limits and Alerts

FlatFee channels can set a **monthly quota** cap. When a channel's quota is exhausted, its configured policy decides what happens:

- **Fallback to metered** — the exhausted FlatFee channel is skipped and a Metered channel serves the same model
- **Block** — no further requests are routed through the channel for that model

You can watch quota usage in the cost dashboard, and the app can surface quota warnings through desktop notifications so you know when a plan is close to running out.

## Cost Tracking Dimensions

### Real-Time Consumption

The cost view shows a live spend stream for the current session and current project, including this-session, today, and this-month totals.

### By Project

Project-level reporting shows total cost, a spending trend over time, and the model distribution for a project. A time range filter (day / week / month / custom) narrows the analysis window.

### By Agent

Per-agent analysis groups spend by agent type (Claude Code, Cursor, Gemini CLI, and so on), showing request counts, token consumption, and cost for each.

### By Team Member

Per-developer analysis attributes spend to individual team members, showing total cost, model preferences, and active periods. This view is designed for team usage where several people share the same proxy.

## Compression Savings

Beyond raw spend, TokenFleet Switch quantifies what token optimization saves you before requests ever reach the upstream API:

- **Schema compression** — reduced request schemas (Tokenless)
- **Response compression** — reduced response payloads (Tokenless)
- **Command rewriting** — RTK rewriting of agent commands

The dashboard reports the total tokens and amount saved, and the savings ratio. See [Compression Strategies](/tokenless/concepts/compression-strategies.md) for how these pipelines work.

## See Also

- [Channel Failover](./channel-failover.md) — billing models, quotas, and the channel chain
- [Agent Configuration Guide](/switch/guides/agent-setup.md) — setting channels and billing types
- [Compression Strategies](/tokenless/concepts/compression-strategies.md) — how Tokenless compression saves tokens
