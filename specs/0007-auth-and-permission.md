# 0007 - Auth & Permission Management

## 1. Authentication Tiers

agent-proxy-rust provides three authentication tiers. The configuration is
set at proxy startup via a Tauri-sidecar shared secret.

| Tier | Mechanism | Use Case |
|------|-----------|----------|
| **None** | No auth required | Local dev, single-user machine |
| **Simple key** | Single `ANTHROPIC_AUTH_TOKEN` in settings.json | Single agent per machine |
| **Role mapping** | Multiple tokens, each mapped a role | Multi-agent on same proxy, per-agent cost/routing |

## 2. Agent Auth: Token → Role Mapping

```text
┌──────────────────────────────────────────────────────────────┐
│ Tauri Desktop                                                 │
│                                                              │
│  1. generate_auth_token() → 64-char hex                       │
│  2. register with proxy:                                      │
│     POST /admin/auth/register                                 │
│     {"key_hash": SHA256(token), "role": "coder",              │
│      "agent_type": "ClaudeCode"}                              │
│                                                              │
│  3. Write to agent config:                                    │
│     ~/.claude/settings.json                                   │
│     env.ANTHROPIC_AUTH_TOKEN = <token>                        │
│                                                              │
│  4. Agent starts: reads token → sends as x-api-key header     │
└──────────────────────────────────────────────────────────────┘
                           │
                           ▼
┌──────────────────────────────────────────────────────────────┐
│ agent-proxy-rust Auth Middleware                              │
│                                                              │
│  extract_api_key(req.headers)                                 │
│    ├─ Check x-api-key header                                  │
│    └─ Fallback: Authorization: Bearer <key>                   │
│                                                              │
│  proxy_auth_keys.get(provided_key)                            │
│    ├─ Found → req.extensions.insert(AgentRole(role))          │
│    └─ Not found → 401 Unauthorized                            │
│                                                              │
│  Downstream middleware reads AgentRole:                       │
│    - model-router: per-role channel strategy                  │
│    - cost: tag records with agent_role                        │
└──────────────────────────────────────────────────────────────┘
```

## 3. Two-Layer Separation

| Layer | Endpoints | Auth Header | Key Storage |
|-------|-----------|-------------|-------------|
| **Admin API** | `/admin/*` | `x-admin-key` | macOS Keychain (generated once, never in settings.json) |
| **Proxy API** | `/v1/*` | `x-api-key` or `Authorization: Bearer` | SHA256 hash in proxy DB, raw token in agent settings.json |

```text
┌──────────────────────────────────────────────────────────┐
│                    agent-proxy-rust                        │
│                                                          │
│  /admin/*  ──► admin_auth_middleware                      │
│                checks x-admin-key against ProxyConfig     │
│                (loaded from keychain at startup)          │
│                                                          │
│  /v1/*     ──► auth_middleware                            │
│                checks x-api-key against auth_keys table   │
│                injects AgentRole extension                │
└──────────────────────────────────────────────────────────┘
```

## 4. Key Lifecycle

```text
GENERATE ──► Tauri generates 32-byte random token (generate_auth_token)
   │
REGISTER ──► POST /admin/auth/register
   │         (DB stores SHA256(token), never raw token)
   │
USE     ──► Agent sends x-api-key: <token> on every request
   │         Middleware hashes + lookup + injects role
   │
ROTATE  ──► User clicks "Regenerate" in UI
   │         1. Generate new token
   │         2. PUT /admin/auth/rotate {old_hash, new_hash, role}
   │         3. Overwrite settings.json with new token
   │         4. Old token immediately invalid
   │
REVOKE  ──► User switches to Direct mode
            DELETE /admin/auth/{key_hash}
            Clear settings.json env.ANTHROPIC_AUTH_TOKEN
```

## 5. auth_keys Table Design

```sql
CREATE TABLE IF NOT EXISTS auth_keys (
    key_hash     TEXT PRIMARY KEY,       -- SHA256(raw_token)
    role         TEXT NOT NULL,          -- "coder" | "reviewer" | "architect"
    agent_type   TEXT NOT NULL,          -- "ClaudeCode" | "Cursor" | ...
    created_at   INTEGER NOT NULL,
    last_used_at INTEGER,
    revoked      INTEGER DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_auth_keys_role ON auth_keys(role);
```

**Design principles:**

| Principle | Implementation |
|-----------|---------------|
| DB never stores raw token | Only SHA256 hash. DB leak = no token leak |
| Admin vs Proxy separation | Two independent auth middlewares with different keys |
| Token is revocable | DELETE from auth_keys = immediate invalidation (no TTL needed) |
| Role is injectable | `AgentRole` in request extensions, read by downstream middleware |

## 6. Middleware Chain with Roles

```text
Request Pipeline:                   Role Available:
─────────────────                   ──────────────
                                    (none)
auth_middleware ──────────────────► AgentRole injected
model_router    ──────────────────► Per-role channel strategy
compress        ──────────────────► (role-agnostic)
bridge          ──────────────────► (role-agnostic)
cost            ──────────────────► Records tagged with agent_role
                                    │
                                    ▼
                              cost_records.agent_role = "coder"
```

## 7. Admin API Endpoints

| Method | Endpoint | Description |
|--------|----------|-------------|
| `GET` | `/admin/auth/keys` | List all registered keys (roles shown, hashes redacted prefix only) |
| `POST` | `/admin/auth/register` | Register new key_hash → role mapping |
| `PUT` | `/admin/auth/rotate` | Replace old key_hash with new one |
| `DELETE` | `/admin/auth/{key_hash}` | Revoke key |

**Admin auth:** All `/admin/*` endpoints protected by `x-admin-key` header.
The admin key is generated once at first Tauri startup, stored in macOS Keychain,
and never written to disk as plaintext.

## 8. Security Principles

| Principle | How |
|-----------|-----|
| DB stores hashes, not secrets | SHA256(token) — same as `/etc/shadow` |
| Admin key never in settings.json | Separate channel: keychain → env var → proxy startup arg |
| Token rotation is atomic | `write_claude_settings` uses temp file + rename |
| Frontend never sees full token | `ClaudeConfigResponse` redacts beyond first 8 chars |
| File permissions 0600 | `settings.json` is user-read-only |
