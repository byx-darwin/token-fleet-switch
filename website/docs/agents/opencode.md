---
sidebar_position: 13
title: OpenCode
---

# OpenCode

## Agent Overview

OpenCode is an open-source AI coding agent CLI. TokenFleet Switch configures it via `~/.opencode/config.json`.

## Configure with TokenFleet Switch

In **Agent Config**, select **OpenCode**, choose **Proxy mode** or **Direct mode**, and click **Configure**. TokenFleet Switch runs the four-layer environment check, then writes `~/.opencode/config.json` atomically and reports the resulting mode and environment variables (auth token redacted).

### Proxy Mode

In Proxy mode, Switch writes `~/.opencode/config.json` to point the CLI at the local embedded proxy (`http://127.0.0.1:11837`) with an auto-generated auth token. Requests flow through the proxy, enabling multi-channel failover; the model name stays unchanged.

### Direct Mode

In Direct mode, Switch writes `~/.opencode/config.json` to point OpenCode straight at one upstream channel's API with the provider's real API key, bypassing the proxy — useful for debugging a single provider.

## Configure with Tokenless

Tokenless installs RTK command rewriting for OpenCode.

```bash
tokenless init --agent opencode --global
```

This uses settings + hook file integration with per-session and per-project stats. Global install is recommended.

## Verify

```bash
# 1. Config file is valid JSON and points at the proxy
jq . ~/.opencode/config.json

# 2. Proxy is listening
nc -z 127.0.0.1 11837 && echo "proxy listening"

# 3. Tokenless setup is healthy
tokenless doctor
tokenless stats summary
```

## Troubleshooting

### Agent not connecting

1. Confirm the proxy is listening: it runs on `127.0.0.1:11837` by default (override with `TOKENFLEET_PROXY_PORT`)
2. Re-run **Agent Config** — the environment check pinpoints the failing layer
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
