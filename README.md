<p align="center">
  <h1 align="center">TokenFleet Switch</h1>
  <p align="center">
    AI Coding Agent Operations Console — channel failover, cost governance, agent configuration, all in one desktop app.
  </p>
</p>

---

## What is TokenFleet Switch?

A cross-platform desktop application (macOS / Windows) that gives developers control over their AI coding agents. It sits between your AI tools (Claude Code, Cursor, Codex, etc.) and upstream LLM APIs, providing:

- **Seamless Channel Failover** — auto-switch between API providers when you hit 429 rate limits, without changing your model.
- **Multi-dimensional Cost Tracking** — per-project, per-agent, per-team-member cost analysis with compression savings quantification.
- **One-click Agent Setup** — install tokenless hooks, rtk rewrite rules, and run environment checks for 12+ AI agents.
- **Session Manager** — browse, search, and resume past conversations across all your AI tools.

## Architecture

```
┌─────────────────────────────────────────┐
│         React Frontend (TypeScript)      │
│   Dashboard / Channels / Cost / Agents   │
└──────────────────┬──────────────────────┘
                   │ Tauri IPC
┌──────────────────▼──────────────────────┐
│          Tauri Backend (Rust)            │
│  Commands / Tray / State / Keychain     │
└──────┬───────────────────────┬──────────┘
       │                       │
┌──────▼────────┐    ┌─────────▼──────────┐
│ agent-proxy    │    │ tokenless + rtk    │
│ (sidecar)      │    │ (hook installer)   │
└──────┬────────┘    └────────────────────┘
       │ HTTPS
┌──────▼──────────────────────────────────┐
│   Upstream APIs (Anthropic, OpenAI, ..) │
└─────────────────────────────────────────┘
```

## Crates

| Crate | Description |
|-------|-------------|
| `core` | Domain entities, enums, Repository traits |
| `keychain` | Platform-adaptive API key storage (macOS Keychain / Windows DPAPI) |
| `storage-sqlite` | SQLite-backed repository implementations with WAL migrations |
| `channel-engine` | Health state machine + channel selection (FlatFee → Metered failover) |
| `cost-analyzer` | Multi-dimensional cost aggregation + compression savings |
| `session-scanner` | Local agent session file discovery + metadata extraction |
| `agent-config` | Tokenless hook installer + 4-layer environment checker |
| `desktop` | Tauri 2 desktop app (Rust backend + React frontend) |

## Quick Start

### Prerequisites

- Rust 1.89+
- Node.js 22+
- pnpm

### Development

```bash
# Run all tests
cargo test --workspace

# Start the desktop app (dev mode with hot-reload)
cd apps/desktop
pnpm install
pnpm tauri dev
```

### Build

```bash
cd apps/desktop
pnpm build
cargo build -p token-fleet-switch-desktop --release
```

## Features

### Dashboard
Real-time channel health overview, cost snapshot, and system status.

### Channels
Manage API providers, models, and channel chains. Drag-to-prioritize failover order.

### Cost Analysis
Project-level cost reports by model, subscription vs. metered breakdown, compression savings from schema/response/RTK.

### Agent Configuration
One-click hook installation for Claude Code, Cursor, Windsurf, Cline, Gemini CLI, Copilot, and more. Four-layer environment check (binary/config/permission/network).

### Sessions
Browse and search past AI agent conversations. Resume with a single click.

## Tech Stack

- **Desktop**: Tauri 2, React 18, TypeScript, TailwindCSS, Vite
- **Backend**: Rust 2024, Tokio, SQLite (rusqlite + r2d2), DashMap
- **i18n**: react-i18next (English / 中文)
- **Testing**: 222 tests across 8 crates

## License

MIT — see [LICENSE.md](LICENSE.md) for details.
