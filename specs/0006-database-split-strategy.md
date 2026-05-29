# 0006 - Database Split Strategy

## 1. Motivation

Two projects, each with their own SQLite schema, need to coexist in a unified
architecture without coupling. A three-way split aligns each database to its
ownership domain.

## 2. Three Databases

| Database | Owner | Scope |
|----------|-------|-------|
| `agent-proxy-rust.db` | agent-proxy-rust sidecar | Runtime: channels, model_mappings, cost_records, cost_daily, subscription_fees, switch_logs |
| `token-fleet-switch.db` | Tauri desktop | Configuration: providers, models, agent_configs, sessions |
| `.swarm/memory.db` | Ruflo / AgentDB | Agent memory, patterns, graph edges, vector indexes (unchanged) |

### Separation Principle

- **agent-proxy-rust.db**: Read/write on every proxy request. Owned by sidecar.
  No GUI code touches this database directly.
- **token-fleet-switch.db**: Configuration management. Tauri is the sole writer.
  Sidecar reads via Admin API push, never direct SQLite.
- **.swarm/memory.db**: Pure Ruflo domain. Neither Tauri nor sidecar touches this.

## 3. Schema Comparison

### agent-proxy-rust.db

| Table | Key Columns | Purpose |
|-------|------------|---------|
| `channels` | id, name, url, api_key, protocol, is_builtin, enabled, health_status, cooldown_until, consecutive_failures | Channel connection config + health state |
| `model_mappings` | id, channel_id(FK), client_name, upstream_name, billing, pricing_json | Denormalized name mapping + pricing |
| `cost_records` | id, timestamp, channel, project, model, input_tokens, output_tokens, actual_cost, schema_saved, response_saved, rtk_saved | Per-request cost log |
| `cost_records_daily` | date, channel, total_cost, total_tokens, request_count | Pre-aggregated daily rollup |
| `subscription_fees` | id, channel_name, month, monthly_price, currency | FlatFee tracking |
| `switch_logs` | id, from_channel, to_channel, reason, timestamp | Fault-transfer audit trail |

### token-fleet-switch.db

| Table | Key Columns | Purpose |
|-------|------------|---------|
| `providers` | id, name, created_at | Vendor labels for UI filtering |
| `models` | id, provider_id(FK), client_name, price_input, price_output | Model catalog with reference pricing |
| `agent_configs` | id, agent_type, project_path, hooks_installed, model_mapping(JSON) | Per-agent hook + model config |
| `sessions` | id, agent_type, external_id, title, file_path, last_active_at | Session file index + FTS5 |

### Key Differences

| Aspect | agent-proxy-rust | token-fleet-switch |
|--------|-----------------|-------------------|
| ID scheme | Human-readable strings ("anthropic-official") | UUIDs |
| Model organization | Flat: channel → model_mappings | Hierarchical: provider → model → channel |
| Health tracking | In table (health_status, cooldown_until) | In table + in-memory DashMap |
| Pricing storage | JSON blob (pricing_json) | Flat columns (price_input, price_output) |
| Cost fields | cache + thinking tokens | schema/response/rtk compression |
| Seed data | 14 channels, 64 model mappings | Basic preset models |

## 4. Final Table Assignment

```text
agent-proxy-rust.db          token-fleet-switch.db        .swarm/memory.db
─────────────────────        ─────────────────────        ────────────────
channels                     providers                    memory_entries
model_mappings               models                       patterns
cost_records                 agent_configs                graph_edges
cost_records_daily           sessions                     vector_indexes
subscription_fees            (sessions_fts)               trajectories
switch_logs                                               migration_state
auth_keys                                                 sessions (ruflo)
```

## 5. Enhancement: agent-proxy-rust.db

### 5.1 channels Table

```sql
-- Add health tracking columns (if not present)
ALTER TABLE channels ADD COLUMN health_status TEXT NOT NULL DEFAULT 'Healthy';
ALTER TABLE channels ADD COLUMN cooldown_until TEXT;
ALTER TABLE channels ADD COLUMN consecutive_failures INTEGER NOT NULL DEFAULT 0;
ALTER TABLE channels ADD COLUMN billing_type TEXT NOT NULL DEFAULT 'metered';
ALTER TABLE channels ADD COLUMN monthly_quota INTEGER;
ALTER TABLE channels ADD COLUMN quota_policy TEXT NOT NULL DEFAULT 'fallback';
```

### 5.2 cost_records Table

```sql
-- Add compression savings fields
ALTER TABLE cost_records ADD COLUMN schema_saved_tokens INTEGER NOT NULL DEFAULT 0;
ALTER TABLE cost_records ADD COLUMN response_saved_tokens INTEGER NOT NULL DEFAULT 0;
ALTER TABLE cost_records ADD COLUMN rtk_saved_tokens INTEGER NOT NULL DEFAULT 0;
```

### 5.3 switch_logs Table (New)

```sql
CREATE TABLE IF NOT EXISTS switch_logs (
    id TEXT PRIMARY KEY,
    from_channel_id TEXT NOT NULL,
    to_channel_id TEXT NOT NULL,
    reason TEXT NOT NULL,
    cost_record_id INTEGER,
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_switch_logs_time ON switch_logs(created_at);
```

### 5.4 auth_keys Table (New)

```sql
CREATE TABLE IF NOT EXISTS auth_keys (
    key_hash TEXT PRIMARY KEY,        -- SHA256(token)
    role TEXT NOT NULL,               -- "coder" | "reviewer" | ...
    agent_type TEXT NOT NULL,         -- "ClaudeCode" | "Cursor" | ...
    created_at INTEGER NOT NULL,
    last_used_at INTEGER
);
```

## 6. Access Method: Tauri → Admin API

### Before (Direct SQLite)

```text
Tauri → SqliteChannelRepo → token-fleet-switch.db (channels table)
Tauri → SqliteCostRecordRepo → token-fleet-switch.db (cost_records table)
```

### After (HTTP Admin API)

```text
Tauri → reqwest → GET http://127.0.0.1:{port}/admin/channels
Tauri → reqwest → GET http://127.0.0.1:{port}/admin/cost-records?project=X
```

### Endpoint Mapping

| Operation | Admin API Endpoint |
|-----------|-------------------|
| List channels | `GET /admin/channels?model_id=X` |
| Get channel health | `GET /admin/channels/{id}` |
| Update channel | `PUT /admin/channels/{id}` |
| Mark healthy | `POST /admin/channels/{id}/healthy` |
| Record failure | `POST /admin/channels/{id}/failure` |
| List cost records | `GET /admin/cost-records?project=X&from=&to=` |
| Get compression savings | `GET /admin/cost-records/savings?from=&to=` |
| List switch logs | `GET /admin/switch-logs?limit=` |
| Config reload | `POST /admin/config/reload` |
| Get proxy health | `GET /admin/health` |

## 7. Configuration Push Flow

When user edits channels in the Tauri UI:

```text
1. Tauri validates input
2. Tauri writes to token-fleet-switch.db (providers/models tables)
3. Tauri POSTs config payload to agent-proxy-rust Admin API
4. agent-proxy-rust updates its model_mappings and channels tables
5. agent-proxy-rust reloads in-memory routing state
6. No process restart needed
```

## 8. Migration Strategy

| Database | Version | Changes |
|----------|---------|---------|
| agent-proxy-rust.db | v1→v2 | Add health fields to channels |
| agent-proxy-rust.db | v2→v3 | Add compression fields to cost_records |
| agent-proxy-rust.db | v3→v4 | Create switch_logs + auth_keys tables |
| token-fleet-switch.db | v1 | Existing schema (unchanged) |

All migrations use `PRAGMA user_version` tracking, run inside transactions,
and use `IF NOT EXISTS` / `ALTER TABLE ADD COLUMN` to avoid data loss.
