---
sidebar_position: 1
---

# Introduction to TokenFleet Switch

TokenFleet Switch is an **AI Coding Agent Operations Console** that sits between your AI coding tools and upstream LLM APIs, providing unified management and operational control.

## What is TokenFleet Switch?

TokenFleet Switch is a cross-platform desktop application (macOS/Windows) built with Tauri 2, React, and Rust. It provides a centralized interface for managing your AI coding agents, with features for reliability, cost tracking, and configuration management.

## Core Features

### Seamless Channel Failover

Automatically switch between API providers when encountering 429 rate limits or 5xx errors, **without changing the model name** your agent sees.

- **Strategy chain**: Use subscription plans first, then fall back to metered pay-per-use
- **Auto-recovery**: 3 consecutive failures trigger automatic isolation with 60s cooldown
- **Zero configuration**: Works out of the box with intelligent defaults

### Multi-dimensional Cost Tracking

Track costs at every level of your organization:

- **Per-project**: See which projects consume the most resources
- **Per-agent**: Identify which AI agents are most expensive
- **Per-team-member**: Understand individual usage patterns
- **Subscription vs. metered**: Clear breakdown of cost sources

### One-click Agent Configuration

Support for **12+ AI agents** with one-click setup:

- Claude Code
- Cursor
- Windsurf
- Cline
- Kilo Code
- Antigravity
- Augment
- Gemini CLI
- GitHub Copilot
- OpenCode
- Hermes
- Pi

Each agent gets automatic hook installation, environment checks, and configuration management.

### Session Manager

Browse, search, and resume past AI conversations:

- **Full-text search**: Find any conversation instantly
- **Agent filtering**: Filter by agent type and project
- **One-click resume**: Continue conversations in the correct terminal and directory

### System Tray Integration

Native system tray with health indicators:

- **Green**: All channels healthy
- **Yellow**: Warnings detected
- **Red**: Channel failures
- **Quick status view**: See channel health at a glance

## Architecture

```
React Frontend (TypeScript)
    ↓ Tauri IPC
Tauri Desktop App (Rust)
    ↓
Embedded Proxy Server (Axum)
    ↓ HTTPS
Upstream LLM APIs
```

TokenFleet Switch uses an embedded Axum proxy server that runs inside the Tauri application. This means no separate sidecar process to manage - everything runs in one application.

## Technology Stack

- **Desktop**: Tauri 2, React 18, TypeScript, TailwindCSS
- **Backend**: Rust 2024, Tokio, Axum, SQLite
- **Testing**: 553+ tests across 12 crates
- **License**: MIT

## Next Steps

- [Installation](./getting-started/install.md) - Get TokenFleet Switch installed
- [Quick Start](./getting-started/quick-start.md) - Your first 5 minutes
- [Agent Setup](./guides/agent-setup.md) - Configure your AI agents
