---
sidebar_position: 1
---

# Introduction to TokenFleet Switch

TokenFleet Switch is an **AI Coding Agent Operations Console** — a cross-platform desktop application (macOS / Windows) that gives developers control over their AI coding agents. It sits between your AI tools and upstream LLM APIs, providing channel failover, cost governance, and agent configuration in one place.

## What It Does

TokenFleet Switch runs a local proxy server inside the desktop app. Your AI agents (Claude Code, Cursor, Codex, Gemini CLI, and more) connect through this proxy, which routes requests across your configured API channels with automatic failover — all while keeping the model name your agent sees unchanged.

## Core Features

### Seamless Channel Failover

- Auto-switch between API providers when you hit 429 rate limits or 5xx errors, **without changing your model**
- Strategy chain: **FlatFee** (subscription / coding plan) first, then **Metered** (pay-per-use) as fallback
- 3 consecutive failures automatically isolate a channel with a 60-second cooldown
- Quota-exhausted channels fall back to metered or block, per your policy
- Channels recover and switch back automatically

### Multi-dimensional Cost Tracking

- Per-project, per-agent, per-team-member cost analysis
- Subscription vs. metered breakdown
- **Compression savings quantification** — shows exactly what schema / response / RTK compression saves

### One-click Agent Setup

- Install tokenless hooks, rtk rewrite rules, and model configuration for **14 AI agents**:
  Claude Code, Cursor, Windsurf, Cline, Kilo Code, Antigravity, Augment, Gemini CLI, GitHub Copilot, OpenCode, Hermes, Pi, Codex, OpenClaw
- Four-layer environment check: **binary → config → permission → network**
- Two modes per agent: **Proxy mode** (through the embedded proxy for multi-channel failover) and **Direct mode** (connect straight to one upstream channel, for debugging)

### Session Manager

- Browse, search, and resume past conversations across all your AI tools
- Full-text search (FTS5) with agent type and project filtering
- Resume sessions with a single click, or delete sessions with their source files

### System Tray & Switch Log

- Native tray with health indicator (green / yellow / red)
- Quick channel status view and desktop notifications for channel anomalies
- Real-time switch event timeline: timestamps, reasons, source → target channels

## Architecture

```
┌─────────────────────────────────────────┐
│         React Frontend (TypeScript)      │
│   Dashboard / Channels / Cost / Agents   │
└──────────────────┬──────────────────────┘
                   │ Tauri IPC
┌──────────────────▼──────────────────────┐
│          Tauri Desktop App (Rust)        │
│  Commands / Tray / State / Settings     │
│  ┌─────────────────────────────────┐    │
│  │  Embedded Proxy Server (Axum)   │    │
│  │  Core / Router / Bridge /       │    │
│  │  Compress / Cost / Resilience   │    │
│  └─────────────────────────────────┘    │
└──────┬───────────────────────┬──────────┘
       │ HTTPS                 │ file system
┌──────▼───────────────────────▼──────────┐
│   Upstream APIs & Session Files         │
└─────────────────────────────────────────┘
```

The embedded Axum proxy server runs inside the Tauri application on `127.0.0.1:11837` by default (configurable via the `TOKENFLEET_PROXY_PORT` environment variable). No separate sidecar process to manage.

## Technology Stack

- **Desktop**: Tauri 2, React 18, TypeScript
- **Backend**: Rust 2024, Tokio, Axum, SQLite (rusqlite + r2d2)
- **Proxy**: Axum + Tower (embedded)
- **Testing**: 553+ tests across 12 crates

## Prerequisites

- Rust 1.96+
- Node.js 22+
- bun

## Next Steps

- [Installation](./getting-started/install.md) — build and run TokenFleet Switch
- [Quick Start](./getting-started/quick-start.md) — your first 5 minutes
- [Agent Setup](./guides/agent-setup.md) — configure your AI agents
