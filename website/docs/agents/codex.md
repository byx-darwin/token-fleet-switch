---
sidebar_position: 6
title: Codex
---

# Codex

## Agent Overview

Codex is OpenAI's AI coding agent CLI. TokenFleet Switch locates its config file at setup time (config detected at setup) rather than using a fixed path.

## Configure with TokenFleet Switch

In **Agent Config**, select **Codex**, choose **Proxy mode** or **Direct mode**, and click **Configure**. TokenFleet Switch runs the four-layer environment check, then detects the Codex config file at setup and writes it atomically, reporting the resulting mode and environment variables (auth token redacted).

### Proxy Mode

In Proxy mode, Switch sets the agent's API base URL to the local embedded proxy (`http://127.0.0.1:11837`) with an auto-generated auth token in the detected config file. Requests flow through the proxy, enabling multi-channel failover; the model name stays unchanged.

### Direct Mode

In Direct mode, Switch points Codex straight at one upstream channel's API with the provider's real API key in the detected config file, bypassing the proxy — useful for debugging a single provider.

## Configure with Tokenless

Tokenless installs RTK command rewriting for Codex.

```bash
tokenless init --agent codex --global
```

Codex has no hook protocol, so Tokenless embeds RTK usage instructions in rules files (`AGENTS.md` + `RTK.md`). Global install only.

## Verify

```bash
# 1. Re-run Agent Config — Switch detects the config file at setup
# 2. Proxy is listening
nc -z 127.0.0.1 11837 && echo "proxy listening"

# 3. Tokenless setup is healthy
tokenless doctor
```

## Troubleshooting

### Agent not connecting

1. Confirm the proxy is listening: it runs on `127.0.0.1:11837` by default (override with `TOKENFLEET_PROXY_PORT`)
2. Re-run **Agent Config** — the environment check pinpoints the failing layer and detects the config file
3. Verify the channel's API key and Base URL

### Authentication errors

1. Check the channel API key in the system keychain
2. In **Direct mode**, verify the upstream URL and key are correct
3. Test the connection with the channel connectivity check in **Channels**

### Channel health

- 429 / 5xx errors trigger failover; 3 consecutive failures isolate with a 60-second cooldown
- Watch the **Switch Log** for the switch event timeline (reason, source → target channel)

## Related

- [Agent Setup Overview](./overview.md)
- [Agent Configuration Guide](/switch/guides/agent-setup.md)
