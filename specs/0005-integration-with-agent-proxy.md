# 0005 - Integration with agent-proxy-rust

## 1. Overview

`agent-proxy-rust` is a composable HTTP proxy for AI agent APIs. It sits between
AI coding agents and upstream API providers, providing channel routing, protocol
translation, compression, and cost tracking.

This spec defines how `token-fleet-switch` (the Tauri desktop management console)
integrates with `agent-proxy-rust` (the proxy runtime) as a workspace dependency.

## 2. agent-proxy-rust Architecture

```text
agent-proxy-rust/
├── crates/
│   ├── core/            Proxy engine, ProxyMiddleware trait, auth, server builder
│   ├── model-router/    Channel selection middleware (FlatFee→Metered)
│   ├── bridge/          Protocol translation (Anthropic ↔ OpenAI)
│   ├── compress/        Token compression
│   ├── cost/            Per-request cost recording
│   ├── storage/         Storage trait (async, abstract)
│   └── storage-sqlite/  SQLite backend with migrations
├── apps/
│   ├── server/          Axum HTTP server (proxy + admin API)
│   └── cli/             CLI management tool
└── specs/               14 spec documents
```

## 3. Capability Comparison

| Capability | agent-proxy-rust | token-fleet-switch | Winner |
|------------|-----------------|-------------------|--------|
| Middleware Architecture | `ProxyMiddleware` trait, composable chain | None (free functions) | agent-proxy-rust |
| Channel Selection | model-router (FlatFee→Metered) | channel-engine (same logic) | Equal (code dup!) |
| Health State Machine | Binary (Healthy/Unhealthy) | 4-tier (Healthy→Degraded→Cooldown→Unavailable) | token-fleet-switch |
| HTTP Server | Axum (`apps/server`) | Stub (`AtomicBool`) | agent-proxy-rust |
| Admin API | REST (`/admin/*`) | Tauri IPC (direct SQLite) | agent-proxy-rust |
| Auth Layer | 3-tier (simple/token/role-map) | None (proxy-level) | agent-proxy-rust |
| Keychain | API key in SQLite | macOS Keychain + `SecretString` | token-fleet-switch |
| Agent Config | None | 12 agent types, hooks, env checks | token-fleet-switch |
| Session Scanner | None | FTS5 + file scanning | token-fleet-switch |
| Desktop GUI | None | Tauri 2 + React + shadcn/ui | token-fleet-switch |

## 4. Duplicate Code Identification

| token-fleet-switch crate | agent-proxy-rust equivalent | Overlap | Action |
|---|---|---|---|
| `channel-engine` | `model-router` | **100%** | **Delete** from token-fleet-switch |
| `cost-analyzer` | `cost` | ~60% | Keep in B but query via Admin API |
| `storage-sqlite` | `storage-sqlite` | ~50% | Keep both (different trait sigs) |
| `core` (domain types) | `storage` (types) | ~40% | Keep B's for UI, A's for runtime |

## 5. Integration Architecture

```text
┌──────────────────────────────────────────────────────────────┐
│ token-fleet-switch (Tauri Desktop)                            │
│                                                              │
│  React UI → Tauri IPC Commands                               │
│              │                                               │
│    ┌─────────┼─────────┬──────────────┐                      │
│    ▼         ▼         ▼              ▼                      │
│  agent    channel   cost         session                     │
│  config   (HTTP)    (HTTP)       scanner                     │
│    │         │         │              │                      │
│    ▼         └────┬────┘              ▼                      │
│  SQLite           │              SQLite                      │
│  (providers,      │              (sessions)                  │
│   models,         │                                          │
│   agent_configs)  │ HTTP Admin API                           │
└───────────────────┼──────────────────────────────────────────┘
                    │
                    ▼
┌──────────────────────────────────────────────────────────────┐
│ agent-proxy-rust (Sidecar Process)                            │
│                                                              │
│  Auth → Route → Bridge → Compress → Cost → Upstream          │
│                    │                          │              │
│                    ▼                          ▼              │
│              SQLite                      Upstream APIs       │
│              (channels,                                        │
│               cost_records,                                    │
│               switch_logs)                                     │
└──────────────────────────────────────────────────────────────┘
```

## 6. Implementation Plan (7 Steps)

### Step 1: Workspace Dependency

**What:** Add agent-proxy-rust storage crate as a path dependency.

```toml
# token-fleet-switch/Cargo.toml
[workspace.dependencies]
agent-proxy-rust-storage = { path = "../agent-proxy-rust/crates/storage" }
```

**Files:** `Cargo.toml` (root)
**Dependencies:** None

### Step 2: agent-proxy-rust Schema Upgrade

**What:** Extend agent-proxy-rust's SQLite schema with B's richer health tracking
and compression savings fields.

**Add to channels table:**
- `health_status TEXT DEFAULT 'Healthy'`
- `cooldown_until TEXT`
- `consecutive_failures INTEGER DEFAULT 0`

**Add to cost_records:**
- `schema_saved_tokens INTEGER DEFAULT 0`
- `response_saved_tokens INTEGER DEFAULT 0`
- `rtk_saved_tokens INTEGER DEFAULT 0`

**Add switch_logs table** (migrated from B).

**Add cost_daily table** (pre-aggregated rollup).

**Files:** `agent-proxy-rust/crates/storage-sqlite/migrations/`
**Dependencies:** Step 1

### Step 3: Tauri Command HTTP Refactor

**What:** Modify ~26 Tauri commands to call agent-proxy-rust's Admin API
instead of direct SQLite access.

| Tauri Command | Current | New |
|---------------|---------|-----|
| `list_channels` | `SqliteChannelRepo::list_all()` | `GET /admin/channels` |
| `get_health_status` | `HealthStateMachine::get_health()` | `GET /admin/health` |
| `get_realtime_cost` | `CostRecordRepo::list_all()` | `GET /admin/cost-records` |
| `get_switch_logs` | `SwitchLogRepo::list_recent()` | `GET /admin/switch-logs` |
| `list_providers` | `ProviderRepo::list_all()` | **Unchanged** (B's DB) |
| `list_models` | `ModelRepo::list_by_provider()` | **Unchanged** (B's DB) |
| `install_hooks` | `AgentManager::install_hooks()` | **Unchanged** |

> **Note on Channel creation/deletion:** `create_channel` and `delete_channel` remain
> available at the Rust backend level (via Admin API `POST/DELETE /admin/channels`)
> but are **not exposed in ChannelPage UI**. Channel creation happens through the
> provider/model configuration workflow (ChannelPage is read + update only).
> This is by design — not a gap.

**New AppState field:** `reqwest::Client` pointing to `http://127.0.0.1:{port}`

**Files:** `apps/desktop/src-tauri/src/lib.rs`
**Dependencies:** Step 1, Step 2

### Step 4: Sidecar Lifecycle Management

**What:** Replace `start_proxy` AtomicBool with real process management.

```rust
fn start_proxy(app: &AppHandle, db_path: &Path) -> Result<u16> {
    let port = find_free_port();
    let (mut rx, child) = app.shell()
        .sidecar("agent-proxy-rust-server")
        .args(["--db-path", ..., "--port", ..., "--admin-key", ...])
        .spawn()?;
    wait_for_ready(&mut rx, Duration::from_secs(5))?;
    Ok(port)
}
```

**Also:** Add `--port` and `--admin-key` CLI args to agent-proxy-rust's `main.rs`.

**Files:** `apps/desktop/src-tauri/src/lib.rs`, `agent-proxy-rust/apps/server/src/main.rs`
**Dependencies:** Step 3

### Step 5: Provider/Model Ownership

**Decision:** Providers and models remain in token-fleet-switch's SQLite (Option A).

Rationale: The proxy only needs `model_mappings` (client_name → upstream_name).
The provider/model hierarchy is UI metadata for display and filtering.

**Files:** None (no change needed)
**Dependencies:** None

### Step 6: Remove Duplicate Crates

**What:** Delete `channel-engine` from token-fleet-switch workspace.

```diff
# Cargo.toml
- token-fleet-switch-channel-engine = { path = "crates/channel-engine" }
- "crates/channel-engine",
```

**Files:** `Cargo.toml` (root), `apps/desktop/src-tauri/Cargo.toml`
**Dependencies:** Step 3 (all Tauri commands migrated)

### Step 7: HSM Migration

**What:** Migrate token-fleet-switch's 4-tier HealthStateMachine logic into
agent-proxy-rust's model-router.

- Source: `token-fleet-switch/crates/channel-engine/src/lib.rs`
- Target: `agent-proxy-rust/crates/model-router/src/lib.rs`

Key improvements: 429/5xx differentiation, persisted health to DB, cooldown auto-recovery.

**Files:** `agent-proxy-rust/crates/model-router/src/lib.rs`
**Dependencies:** Step 2

## 7. Risk Assessment

| Risk | Mitigation |
|------|------------|
| Admin API not yet complete | Add endpoints iteratively; start with GET-only commands |
| Dependency version mismatch | Both projects use identical crate versions (anyhow 1.0.102, tokio 1.52, etc.) |
| Sidecar process crash | Health loop auto-restart, max 3 retries, then system notification |
| Breaking change during migration | Feature flag: `#[cfg(feature = "use-admin-api")]` for gradual rollout |
| Cross-filesystem portability | agent-proxy-rust's server uses axum/tokio (cross-platform) |
