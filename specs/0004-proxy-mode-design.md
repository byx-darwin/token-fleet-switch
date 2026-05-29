# 0004 - Proxy Mode Design

## 1. Two Modes

TokenFleet Switch supports two configuration modes for AI coding agents:

| Mode | Data Path | Use Case |
|------|-----------|----------|
| **Proxy** | Agent → agent-proxy-rust sidecar → upstream API | Multi-channel failover, compression, cost tracking |
| **Direct** | Agent → upstream API directly | Single channel, bypass proxy for debugging |

Mode switching is done by writing environment variables to the agent's config file
(e.g. `~/.claude/settings.json` for Claude Code). The agent CLI reads these env vars
on startup and routes API calls accordingly.

## 2. Proxy Mode Architecture

```text
┌─────────────────────────────────────────────────────────────┐
│ AI Coding Agent (Claude Code / Cursor / ...)                 │
│   Reads ~/.claude/settings.json → ANTHROPIC_BASE_URL        │
│   → ANTHROPIC_AUTH_TOKEN → ANTHROPIC_MODEL                  │
└──────────────────────────┬──────────────────────────────────┘
                           │ HTTP (127.0.0.1:PORT)
                           ▼
┌─────────────────────────────────────────────────────────────┐
│ agent-proxy-rust Sidecar                                     │
│                                                             │
│  Auth Layer  →  model-router  →  bridge  →  compress        │
│                  │                    │          │           │
│                  ▼                    ▼          ▼           │
│            Channel Chain        Protocol      Token          │
│            (FlatFee→Metered)    Translation   Compression    │
│                  │                                         │
│                  ▼                                         │
│            cost middleware → SQLite                         │
└──────────────────────────┬──────────────────────────────────┘
                           │ HTTPS
                           ▼
┌─────────────────────────────────────────────────────────────┐
│ Upstream APIs (Anthropic / OpenAI / DeepSeek / DashScope...) │
└─────────────────────────────────────────────────────────────┘
```

## 3. Settings File Management

### 3.1 Proxy Mode Config

```json
{
  "env": {
    "ANTHROPIC_BASE_URL": "http://127.0.0.1:11837",
    "ANTHROPIC_AUTH_TOKEN": "<64-char-hex-token>",
    "ANTHROPIC_MODEL": "claude-sonnet",
    "ANTHROPIC_DEFAULT_HAIKU_MODEL": "claude-haiku-4-5",
    "ANTHROPIC_DEFAULT_SONNET_MODEL": "claude-sonnet-4-6",
    "ANTHROPIC_DEFAULT_OPUS_MODEL": "claude-opus-4-7"
  }
}
```

### 3.2 Direct Mode Config

```json
{
  "env": {
    "ANTHROPIC_BASE_URL": "https://api.deepseek.com/anthropic",
    "ANTHROPIC_AUTH_TOKEN": "sk-xxx",
    "ANTHROPIC_MODEL": "deepseek-v4-pro"
  }
}
```

### 3.3 Atomic Write Strategy

Uses temp file + rename to prevent file corruption on crash or interruption:

```rust
fn write_claude_settings(mode: &ClaudeConfigMode) -> Result<()> {
    // 1. Read existing settings (preserve non-env fields like allowedTools)
    // 2. Build env JSON from mode
    // 3. Merge: insert "env" key, keep all other keys
    // 4. Write to temp file (tempfile::NamedTempFile)
    // 5. fsync + rename (atomic on same filesystem)
    // 6. Set file permissions to 0600
    Ok(())
}
```

**Design decisions:**

| Decision | Rationale |
|----------|-----------|
| Preserve non-env fields | User's `allowedTools`, `permissions` must survive config writes |
| temp file + rename | POSIX atomic rename; crash-safe |
| Permissions 0600 | Prevent other users from reading API keys |
| Auth token redacted in IPC | `ClaudeConfigResponse` must never leak full token to frontend |

### 3.4 Mode Detection

Detection is based on `ANTHROPIC_BASE_URL` prefix:

```rust
fn detect_mode(base_url: &str) -> Mode {
    if base_url.starts_with("http://127.0.0.1:") ||
       base_url.starts_with("http://localhost:") {
        Mode::Proxy { port: extract_port(base_url) }
    } else if !base_url.is_empty() {
        Mode::Direct
    } else {
        Mode::Unset
    }
}
```

## 4. Sidecar Lifecycle

### 4.1 Always-On (Persistent) Design

**Decision: Sidecar runs as a persistent daemon process, not on-demand.**

| Factor | Persistent | On-Demand |
|--------|-----------|-----------|
| Cold start latency | 0ms | 500ms-2s |
| Agent config | Static (fixed port in settings.json) | Must rewrite on each start |
| Resource usage | ~5-15MB idle | 0MB idle, but startup cost |
| Crash recovery | Auto-restart | Request fails, then restart |
| Config hot-reload | POST /config/reload | N/A (re-read on start) |

The agent's config file points to a fixed port (`127.0.0.1:11837`). If the proxy is
not running, the agent's HTTP request fails immediately with a connection refused error.
There is no "wake-on-request" mechanism — a pre-proxy would add complexity without
meaningful benefit given the sidecar's minimal idle footprint.

### 4.2 Lifecycle States

```text
Tauri App Start
  │
  ├─ 1. Open SQLite pool
  ├─ 2. Spawn sidecar process (tauri::process::Command::new_sidecar)
  │     --db-path <path>
  │     --port <port>
  │     --admin-key <key>
  │
  ├─ 3. Wait for ready signal (stdout JSON: {"status":"ready","port":11837})
  ├─ 4. Write agent config (settings.json → proxy mode)
  │
  ├─ 5. Start health loop (every 5s: GET /admin/health)
  │     ├─ OK → reset failures counter
  │     └─ Err → failures++
  │           └─ failures >= 3 → restart sidecar
  │
Tauri App Exit
  │
  ├─ POST /admin/shutdown (graceful)
  └─ kill sidecar process (force after 5s timeout)
```

### 4.3 Health Polling

```rust
async fn health_loop(port: u16, child: &mut CommandChild) {
    let mut failures = 0u32;
    loop {
        sleep(Duration::from_secs(5)).await;
        match reqwest::get(format!("http://127.0.0.1:{port}/admin/health")).await {
            Ok(_) => failures = 0,
            Err(_) => {
                failures += 1;
                if failures >= 3 {
                    child = restart_sidecar(port).await;
                    failures = 0;
                }
            }
        }
    }
}
```

## 5. Port Management

Default port: **11837** (configurable).

Port allocation flow:
1. Attempt to bind default port 11837
2. If occupied, find a random free port
3. If random port used, update `settings.json` with new port
4. Sidecar stdout reports actual port: `{"port":11837}`

## 6. Model Mapping

The proxy-sidecar uses `model_mappings` to translate client-facing model names
to upstream names:

| client_name | upstream_name | channel | billing |
|-------------|--------------|---------|---------|
| claude-sonnet | claude-sonnet-4-7 | anthropic-official | metered |
| claude-sonnet | anthropic.claude-sonnet-4-7 | dashscope-coding-anthropic | flatfee |
| deepseek-v4-flash | deepseek-v4-flash | deepseek-openai | metered |

Channel selection (FlatFee-first with Metered fallback) is handled by the
model-router middleware — see agent-proxy-rust specs 0003-channel-model.md.

## 7. Config Hot Reload

When the user changes channel configuration through the Tauri UI:

1. Tauri POSTs updated config to `POST /admin/config/reload`
2. Sidecar reloads `model_mappings` and `channels` from payload
3. No process restart required
4. Existing in-flight requests complete with old config

## 8. Design Decisions

| # | Decision | Rationale |
|---|----------|-----------|
| 1 | Sidecar is always-on | Fixed agent config requires persistent port; restart cost > idle cost |
| 2 | Temp file + rename for settings | Crash-safe atomic write |
| 3 | Config via env vars | All AI agents support env-based API config |
| 4 | Non-env fields preserved on write | Prevents data loss of user settings |
| 5 | Auth token redacted in IPC response | Prevent secret leakage to frontend/memory |
| 6 | Health polling via Admin API | Same endpoint used by Tauri UI, no separate mechanism |
| 7 | Auto-restart on crash | Maximum 3 retries, then desktop notification |
