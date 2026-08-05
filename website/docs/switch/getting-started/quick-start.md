---
sidebar_position: 2
---

# Quick Start

This guide will get you up and running with TokenFleet Switch in 5 minutes.

## Step 1: Launch TokenFleet Switch

Open TokenFleet Switch from your applications menu or use the command line:

```bash
tokenfleet switch start
```

The application will launch and you'll see the main dashboard.

## Step 2: Configure Your First Channel

A "channel" represents an API provider (e.g., Anthropic, OpenAI, etc.).

1. Click on **Channels** in the left sidebar
2. Click **Add Channel**
3. Enter your API credentials:
   - **Name**: "My Anthropic Account"
   - **Provider**: Anthropic
   - **API Key**: Your Anthropic API key
   - **Model**: claude-3-5-sonnet-20241022
4. Click **Save**

Repeat for additional providers if you have them.

## Step 3: Configure Your AI Agent

Let's set up Claude Code as an example:

1. Click on **Agent Config** in the left sidebar
2. Find **Claude Code** in the list
3. Click **Configure**
4. TokenFleet Switch will:
   - Install the necessary hooks
   - Configure environment variables
   - Run environment checks
   - Verify the setup

## Step 4: Start Coding

Now you're ready to use your AI agent with TokenFleet Switch:

1. Open your terminal
2. Navigate to your project
3. Run your AI agent (e.g., `claude`)
4. TokenFleet Switch will automatically:
   - Route requests through the proxy
   - Apply failover if needed
   - Track costs in real-time

## Step 5: Monitor and Analyze

Check the dashboard to see:

- **Dashboard**: Real-time channel health and cost overview
- **Cost Analysis**: Detailed cost breakdown by project and agent
- **Sessions**: Browse and search past conversations

## What's Next?

- [Agent Setup Guide](../guides/agent-setup.md) - Detailed guide for configuring specific agents
- Explore the [Cost Analysis](../../cost-analysis) page to understand your spending
- Check out [Session Manager](../../sessions) to review past conversations

## Common Issues

### "Channel not responding"

This usually means the API key is invalid or the provider is down. Check:
- API key is correct
- Account has sufficient credits
- Provider status page shows no outages

### "Agent not configured"

Make sure you've run the agent configuration step. Run `tokenfleet doctor` to check.

### High costs

Check the Cost Analysis page to identify expensive operations. Consider:
- Using subscription plans for heavy usage
- Enabling Tokenless compression to reduce token usage
- Setting up cost alerts
