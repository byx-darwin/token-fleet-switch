---
sidebar_position: 2
---

# Quick Start

This guide gets you from a fresh clone to a running TokenFleet Switch with your first channel and agent configured.

## Step 1: Launch the App

From the repository root, start the desktop app in dev mode:

```bash
make dev
```

The app launches and the embedded proxy server starts automatically on `127.0.0.1:11837`. You'll see the **Dashboard** with a real-time channel health overview and cost snapshot.

## Step 2: Configure a Channel

A **channel** represents one API endpoint — a model plus API credentials plus billing type.

1. Open **Channels** in the left sidebar
2. Click **Add Channel**
3. Enter the channel details:
   - **Model**: the model name (e.g. `claude-sonnet-4-7`)
   - **Provider / Vendor**: e.g. Anthropic, OpenAI, Google
   - **API Key**: your provider API key (stored in the system keychain)
   - **Base URL**: the upstream endpoint
   - **Protocol type**: Anthropic Messages / OpenAI Chat / OpenAI Responses
   - **Billing type**: `FlatFee` (subscription / coding plan) or `Metered` (pay-per-use)
   - **Priority**: higher priority channels are tried first
4. Click **Save**

Add multiple channels (e.g. a FlatFee plan plus a Metered fallback) to enable failover.

## Step 3: Configure Your Agent

Let's configure Claude Code as an example:

1. Open **Agent Config** in the left sidebar
2. Find **Claude Code** in the list
3. Choose a configuration mode:
   - **Proxy mode**: routes through the embedded proxy, enabling multi-channel failover
   - **Direct mode**: connects straight to one upstream channel (useful for debugging)
4. Click **Configure**. TokenFleet Switch:
   - Runs a four-layer environment check: **binary** (tokenless / rtk on PATH) → **config** → **permission** → **network**
   - Writes `~/.claude/settings.json` with the appropriate environment variables

## Step 4: Start Coding

Open your terminal, go to your project, and run your agent (e.g. `claude`). Requests flow through the embedded proxy, which applies failover and tracks cost automatically.

## Step 5: Monitor

- **Dashboard**: real-time channel health and cost snapshot
- **Channels**: channel status, cooldown timers, and drag-to-prioritize failover order
- **Cost Analysis**: per-project / per-agent cost breakdowns and compression savings
- **Sessions**: browse, search, and resume past conversations
- **Switch Log**: real-time channel switch event timeline

## Common Issues

### Agent not connecting

1. Verify the proxy is running — the Dashboard should show the proxy listening on `127.0.0.1:11837`
2. Check the channel's API key and Base URL are correct
3. Run **Agent Config** again — the four-layer environment check reports exactly which layer failed (binary / config / permission / network)

### Channel marked unhealthy

- 3 consecutive failures isolate a channel with a 60-second cooldown
- Check the **Switch Log** for the failure reason (429 / 5xx / timeout)
- The channel recovers and switches back automatically

### High costs

- Check **Cost Analysis** to find expensive operations
- Use FlatFee (subscription) channels for heavy usage
- Enable tokenless compression to reduce token consumption
