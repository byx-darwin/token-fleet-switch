---
sidebar_position: 1
---

# Agent Configuration Guide

This guide covers how to configure various AI agents to work with TokenFleet Switch.

## Supported Agents

TokenFleet Switch supports the following AI agents:

| Agent | Status | Configuration Method |
|-------|--------|---------------------|
| Claude Code | ✅ Supported | Hook-based |
| Cursor | ✅ Supported | Hook-based |
| Windsurf | ✅ Supported | Hook-based |
| Cline | ✅ Supported | Hook-based |
| Kilo Code | ✅ Supported | Hook-based |
| Antigravity | ✅ Supported | Hook-based |
| Augment | ✅ Supported | Hook-based |
| Gemini CLI | ✅ Supported | Hook-based |
| GitHub Copilot | ✅ Supported | Hook-based |
| OpenCode | ✅ Supported | Hook-based |
| Hermes | ✅ Supported | Hook-based |
| Pi | ✅ Supported | Hook-based |

## Configuration Methods

### Method 1: One-click Setup (Recommended)

For most agents, TokenFleet Switch provides one-click configuration:

1. Open TokenFleet Switch
2. Navigate to **Agent Config**
3. Find your agent in the list
4. Click **Configure**

TokenFleet Switch will automatically:
- Install necessary hooks
- Configure environment variables
- Run environment checks
- Verify the setup

### Method 2: Manual Configuration

If you prefer manual configuration or need to troubleshoot:

#### Step 1: Set Environment Variables

```bash
export HTTP_PROXY=http://localhost:8080
export HTTPS_PROXY=http://localhost:8080
export NO_PROXY=localhost,127.0.0.1
```

#### Step 2: Configure Agent-Specific Settings

Each agent has specific configuration requirements. See the agent-specific sections below.

## Agent-Specific Guides

### Claude Code

Claude Code uses hooks for integration:

```bash
# Install Claude Code hooks
tokenfleet agent configure claude-code

# Verify configuration
tokenfleet agent check claude-code
```

**Environment Variables**:
```bash
export ANTHROPIC_BASE_URL=http://localhost:8080
```

### Cursor

Cursor requires proxy configuration:

```bash
# Configure Cursor proxy
tokenfleet agent configure cursor

# Set proxy in Cursor settings
# Settings > Network > Proxy > Manual > http://localhost:8080
```

### Windsurf

Windsurf uses environment variables:

```bash
export WINDSURF_PROXY=http://localhost:8080
export WINDSURF_PROXY_AUTH=true
```

### GitHub Copilot

GitHub Copilot requires VS Code configuration:

```bash
# In VS Code settings.json:
{
  "http.proxy": "http://localhost:8080",
  "github.copilot.advanced": {
    "proxy": "http://localhost:8080"
  }
}
```

## Troubleshooting

### Agent Not Connecting

1. **Check proxy is running**: `tokenfleet status`
2. **Verify port**: Default is 8080, check for conflicts
3. **Check firewall**: Ensure localhost connections are allowed

### Authentication Errors

1. **Verify API keys**: Check channel configuration
2. **Check key permissions**: Ensure keys have necessary scopes
3. **Test direct connection**: Try using the API key directly

### High Latency

1. **Check network**: Ensure stable internet connection
2. **Monitor proxy logs**: `tokenfleet logs --follow`
3. **Check upstream status**: Verify provider status pages

## Advanced Configuration

### Custom Proxy Port

Change the proxy port:

```bash
tokenfleet config set proxy.port 9090
```

### Multiple API Keys

Configure multiple keys for the same provider:

```bash
tokenfleet channel add anthropic --key sk-ant-xxx
tokenfleet channel add anthropic --key sk-ant-yyy
```

TokenFleet Switch will automatically rotate keys for load balancing.

### Cost Alerts

Set up cost alerts:

```bash
tokenfleet config set alerts.daily_limit 50.00
tokenfleet config set alerts.monthly_limit 1000.00
```

## Next Steps

- [Cost Analysis](../../cost-analysis) - Understand your spending patterns
- [Session Manager](../../sessions) - Review past conversations
- [Channel Configuration](../../channels) - Manage API providers
