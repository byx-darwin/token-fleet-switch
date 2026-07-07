# 供应商/渠道/模型管理全栈实现 Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 新增供应商和模型管理完整 CRUD，全量迁移前端到 shadcn/ui + TanStack Query。

**Architecture:** 后端补全 Tauri 命令 + Admin API 路由，使用本地 SQLite repos（非 agent-proxy Storage）。前端引入 shadcn/ui 组件库和 TanStack Query 数据层，按复杂度从低到高迁移 6 个页面，最后在 ChannelPage 中加入供应商/模型 CRUD UI。

**Tech Stack:** Rust 2024, Tauri 2, Axum 0.8, SQLite/rusqlite, React 19, TypeScript, Tailwind CSS v4, shadcn/ui (Radix UI), TanStack Query v5, react-router-dom v7, i18next

## Global Constraints

- Rust 2024 edition, pinned toolchain in `rust-toolchain.toml`
- `#![forbid(unsafe_code)]` at crate roots
- `cargo clippy --all-targets --all-features -- -D warnings -W clippy::pedantic` must pass
- All public items require documentation
- No `unwrap()`/`expect()` in production code
- `thiserror` for domain errors, `anyhow` for application context
- shadcn/ui components in `apps/desktop/src/components/ui/`
- TanStack Query hooks in `apps/desktop/src/hooks/`
- i18n keys in `apps/desktop/src/i18n/en.json` and `zh.json`

---

## File Structure

### Backend (Rust)

```
crates/core/src/lib.rs                    — Add ModelUpdate type
crates/storage/src/model_repo.rs          — Fix update SQL (add currency)
crates/storage/src/provider_repo.rs       — No changes needed (Crud<Provider>::update exists)
apps/desktop/src-tauri/src/commands/channel.rs — Add update_provider, update_model commands
apps/desktop/src-tauri/src/admin.rs       — Add POST/PUT/DELETE routes for providers/models
apps/desktop/src-tauri/src/state.rs       — No changes needed
```

### Frontend (TypeScript/React)

```
apps/desktop/
├── package.json                          — Add shadcn/ui + TanStack Query deps
├── components.json                       — shadcn/ui config (NEW)
├── src/
│   ├── lib/utils.ts                      — cn() utility (NEW)
│   ├── components/ui/                    — shadcn components (NEW, via npx shadcn add)
│   ├── components/
│   │   ├── EmptyState.tsx                — Shared empty state (NEW)
│   │   ├── Spinner.tsx                   — Loading spinner (NEW)
│   │   ├── ConfirmDeleteDialog.tsx       — Delete confirmation (NEW)
│   ├── hooks/
│   │   ├── queryKeys.ts                  — Query key factory (NEW)
│   │   ├── useProviders.ts              — Provider hooks (NEW)
│   │   ├── useModels.ts                 — Model hooks (NEW)
│   │   ├── useChannels.ts              — Channel hooks (NEW)
│   ├── pages/
│   │   ├── SettingsPage.tsx             — Migrate to shadcn + TanStack Query
│   │   ├── AgentConfigPage.tsx          — Migrate
│   │   ├── SessionPage.tsx             — Migrate
│   │   ├── CostPage.tsx                — Migrate
│   │   ├── Dashboard.tsx               — Migrate
│   │   ├── ChannelPage.tsx             — Migrate + add Provider/Model CRUD
│   ├── invoke.ts                        — Add updateProvider, updateModel typed wrappers
│   ├── App.tsx                          — Add QueryClientProvider
│   ├── i18n/en.json                     — Add provider/model/channel keys
│   ├── i18n/zh.json                     — Add provider/model/channel keys
```

---

## Task 1: Backend — Fix Model Update SQL + Add ModelUpdate Type

**Files:**
- Modify: `crates/core/src/lib.rs` (add `ModelUpdate` struct)
- Modify: `crates/storage/src/model_repo.rs` (fix `update` to include `currency`)
- Test: `crates/storage/src/model_repo.rs` (add test)

**Interfaces:**
- Consumes: existing `Model`, `Crud<Model>` trait
- Produces: `ModelUpdate` struct (exported from `token_fleet_switch_core`)

- [ ] **Step 1: Write the failing test for model update with currency**

Add to `crates/storage/src/model_repo.rs` in the `mod tests` block:

```rust
#[tokio::test]
async fn test_should_update_model_currency() {
    let (pool, _d, pid) = setup();
    let repo = SqliteModelRepo::new(pool);
    let m = Model::new("test-model", pid).unwrap();
    let c = repo.create(m).await.unwrap();
    assert_eq!(c.currency, "USD");

    // Update currency to CNY
    let mut updated = c.clone();
    updated.currency = "CNY".into();
    updated.price_input = rust_decimal::Decimal::new(10, 0);
    let result = repo.update(updated).await.unwrap();
    assert_eq!(result.currency, "CNY");

    // Verify from DB
    let fetched = repo.find_by_id(c.id).await.unwrap().unwrap();
    assert_eq!(fetched.currency, "CNY");
    assert_eq!(fetched.price_input, rust_decimal::Decimal::new(10, 0));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p token-fleet-switch-storage test_should_update_model_currency -- --nocapture`
Expected: FAIL — `currency` remains "USD" because the update SQL doesn't set it.

- [ ] **Step 3: Fix the model update SQL**

In `crates/storage/src/model_repo.rs`, modify the `update` method in the `Crud<Model>` impl to include `currency`:

```rust
async fn update(&self, e: Model) -> Result<Model> {
    conn(&self.pool)?
        .execute(
            "UPDATE models SET \
             provider_id=?1,client_name=?2,price_input=?3,price_output=?4,\
             currency=?5,context_window=?6 \
             WHERE id=?7",
            rusqlite::params![
                e.provider_id.to_string(),
                e.client_name,
                e.price_input.to_f64().unwrap_or(0.0),
                e.price_output.to_f64().unwrap_or(0.0),
                e.currency,
                e.context_window as i64,
                e.id.to_string(),
            ],
        )
        .map_err(|e| CoreError::Storage(e.to_string()))?;
    Ok(e)
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test -p token-fleet-switch-storage test_should_update_model_currency -- --nocapture`
Expected: PASS

- [ ] **Step 5: Add `ModelUpdate` struct to `crates/core/src/lib.rs`**

Add after the `Model` struct definition (around line 249):

```rust
/// Partial update fields for a [`Model`].
///
/// Only non-`None` fields are applied in the UPDATE statement.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelUpdate {
    /// Updated client name.
    pub client_name: Option<String>,
    /// Updated input price per 1M tokens.
    pub price_input: Option<Decimal>,
    /// Updated output price per 1M tokens.
    pub price_output: Option<Decimal>,
    /// Updated currency code ("USD" or "CNY").
    pub currency: Option<String>,
    /// Updated context window size.
    pub context_window: Option<u64>,
}
```

- [ ] **Step 6: Commit**

```bash
git add crates/core/src/lib.rs crates/storage/src/model_repo.rs
git commit -m "fix(storage): include currency in model update SQL; add ModelUpdate type"
```

---

## Task 2: Backend — Add Provider/Model Update Tauri Commands

**Files:**
- Modify: `apps/desktop/src-tauri/src/commands/channel.rs`
- Modify: `apps/desktop/src-tauri/src/commands/mod.rs` (if needed)

**Interfaces:**
- Consumes: `AppState`, Admin API (via HTTP)
- Produces: `update_provider`, `update_model` Tauri commands

- [ ] **Step 1: Add `update_provider` command**

Add to `apps/desktop/src-tauri/src/commands/channel.rs`:

```rust
/// Updates a provider's name via Admin API.
///
/// # Errors
///
/// Returns an error string if the Admin API operation fails.
#[tauri::command]
pub async fn update_provider(
    id: String,
    name: String,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/providers/{id}", state.admin_base_url);
    let resp = state
        .http
        .put(&url)
        .header("x-admin-key", &state.active_admin_key())
        .json(&serde_json::json!({"name": name}))
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    state.data_cache.invalidate_providers_cache();
    resp.json().await.map_err(|e| format!("JSON: {e}"))
}
```

- [ ] **Step 2: Add `update_model` command**

Add to `apps/desktop/src-tauri/src/commands/channel.rs`:

```rust
/// Updates a model's fields via Admin API.
///
/// # Errors
///
/// Returns an error string if the Admin API operation fails.
#[tauri::command(rename_all = "camelCase")]
pub async fn update_model(
    id: String,
    client_name: Option<String>,
    price_input: Option<f64>,
    price_output: Option<f64>,
    currency: Option<String>,
    context_window: Option<u64>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/models/{id}", state.admin_base_url);
    let resp = state
        .http
        .put(&url)
        .header("x-admin-key", &state.active_admin_key())
        .json(&serde_json::json!({
            "clientName": client_name,
            "priceInput": price_input,
            "priceOutput": price_output,
            "currency": currency,
            "contextWindow": context_window,
        }))
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    resp.json().await.map_err(|e| format!("JSON: {e}"))
}
```

- [ ] **Step 3: Register new commands in `app.rs`**

In `apps/desktop/src-tauri/src/app.rs`, find the `invoke_handler` registration and add `commands::channel::update_provider` and `commands::channel::update_model` to the list.

- [ ] **Step 4: Build to verify compilation**

Run: `cargo build -p token-fleet-switch-desktop`
Expected: Compiles without errors.

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src-tauri/src/commands/channel.rs apps/desktop/src-tauri/src/app.rs
git commit -m "feat(tauri): add update_provider and update_model commands"
```

---

## Task 3: Backend — Add Admin API Routes for Provider/Model CRUD

**Files:**
- Modify: `apps/desktop/src-tauri/src/admin.rs`
- Modify: `apps/desktop/src-tauri/src/embedded_server.rs` (pass local pool to admin routes)
- Modify: `apps/desktop/src-tauri/src/state.rs` (if needed)

**Interfaces:**
- Consumes: `token_fleet_switch_storage::SqliteProviderRepo`, `SqliteModelRepo`
- Produces: `POST /admin/providers`, `PUT /admin/providers/{id}`, `DELETE /admin/providers/{id}`, `POST /admin/models`, `PUT /admin/models/{id}`, `DELETE /admin/models/{id}`

**Key architecture decision:** The agent-proxy `Storage` trait does not support provider/model create/update/delete. The Admin API routes for these operations use the local `token-fleet-switch.db` repos (`SqliteProviderRepo`, `SqliteModelRepo`) directly, not the agent-proxy Storage.

- [ ] **Step 1: Extend `AdminState` to include local DB pool**

In `admin.rs`, add a field to `AdminState`:

```rust
/// Local DB pool for provider/model CRUD (agent-proxy Storage doesn't support these).
pub local_pool: Arc<r2d2::Pool<r2d2_sqlite::SqliteConnectionManager>>,
```

Update `admin_routes()` signature to accept the local pool.

- [ ] **Step 2: Update `embedded_server.rs` to pass local pool**

In `start_embedded_server()`, accept the local pool parameter and pass it to `admin_routes()`.

- [ ] **Step 3: Update `app.rs` to pass local pool to embedded server**

In the `setup` closure, pass `Arc::new(pool.clone())` to `start_embedded_server()`.

- [ ] **Step 4: Add provider CRUD handlers in `admin.rs`**

Add handler functions:

```rust
async fn create_provider(
    State(state): State<AdminState>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let name = body["name"].as_str().unwrap_or_default();
    if name.trim().is_empty() {
        return (StatusCode::BAD_REQUEST, Json(serde_json::json!({"error": "name is required"}))).into_response();
    }
    let repo = token_fleet_switch_storage::SqliteProviderRepo::new(state.local_pool.clone());
    match token_fleet_switch_core::Crud::create(&repo, token_fleet_switch_core::Provider::new(name).unwrap()).await {
        Ok(p) => (StatusCode::CREATED, Json(serde_json::to_value(&p).unwrap())).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": e.to_string()}))).into_response(),
    }
}

async fn update_provider(
    State(state): State<AdminState>,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let name = body["name"].as_str().unwrap_or_default();
    let repo = token_fleet_switch_storage::SqliteProviderRepo::new(state.local_pool.clone());
    let uuid = uuid::Uuid::parse_str(&id).unwrap_or_default();
    match repo.find_by_id(uuid).await {
        Ok(Some(mut p)) => {
            p.name = name.to_string();
            match token_fleet_switch_core::Crud::update(&repo, p).await {
                Ok(updated) => (StatusCode::OK, Json(serde_json::to_value(&updated).unwrap())).into_response(),
                Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": e.to_string()}))).into_response(),
            }
        }
        Ok(None) => (StatusCode::NOT_FOUND, Json(serde_json::json!({"error": "not found"}))).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": e.to_string()}))).into_response(),
    }
}

async fn delete_provider(
    State(state): State<AdminState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let repo = token_fleet_switch_storage::SqliteProviderRepo::new(state.local_pool.clone());
    let uuid = uuid::Uuid::parse_str(&id).unwrap_or_default();
    match token_fleet_switch_core::Crud::delete(&repo, uuid).await {
        Ok(()) => (StatusCode::OK, Json(serde_json::json!({"ok": true}))).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": e.to_string()}))).into_response(),
    }
}
```

Note: Cascade delete is handled by SQLite `ON DELETE CASCADE` foreign keys (models → providers, channel_models → models).

- [ ] **Step 5: Add model CRUD handlers in `admin.rs`**

```rust
async fn create_model_handler(
    State(state): State<AdminState>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let client_name = body["clientName"].as_str().unwrap_or_default();
    let provider_id = body["providerId"].as_str().unwrap_or_default();
    if client_name.trim().is_empty() || provider_id.trim().is_empty() {
        return (StatusCode::BAD_REQUEST, Json(serde_json::json!({"error": "clientName and providerId are required"}))).into_response();
    }
    let repo = token_fleet_switch_storage::SqliteModelRepo::new(state.local_pool.clone());
    let pid = uuid::Uuid::parse_str(provider_id).unwrap_or_default();
    let mut m = match token_fleet_switch_core::Model::new(client_name, pid) {
        Ok(m) => m,
        Err(e) => return (StatusCode::BAD_REQUEST, Json(serde_json::json!({"error": e.to_string()}))).into_response(),
    };
    if let Some(v) = body["priceInput"].as_f64() { m.price_input = rust_decimal::Decimal::from_f64_retain(v).unwrap_or_default(); }
    if let Some(v) = body["priceOutput"].as_f64() { m.price_output = rust_decimal::Decimal::from_f64_retain(v).unwrap_or_default(); }
    if let Some(v) = body["currency"].as_str() { m.currency = v.to_string(); }
    if let Some(v) = body["contextWindow"].as_u64() { m.context_window = v; }
    match token_fleet_switch_core::Crud::create(&repo, m).await {
        Ok(created) => (StatusCode::CREATED, Json(serde_json::to_value(&created).unwrap())).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": e.to_string()}))).into_response(),
    }
}

async fn update_model_handler(
    State(state): State<AdminState>,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let repo = token_fleet_switch_storage::SqliteModelRepo::new(state.local_pool.clone());
    let uuid = uuid::Uuid::parse_str(&id).unwrap_or_default();
    let existing = match repo.find_by_id(uuid).await {
        Ok(Some(m)) => m,
        Ok(None) => return (StatusCode::NOT_FOUND, Json(serde_json::json!({"error": "not found"}))).into_response(),
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": e.to_string()}))).into_response(),
    };
    let mut updated = existing;
    if let Some(v) = body["clientName"].as_str() { updated.client_name = v.to_string(); }
    if let Some(v) = body["priceInput"].as_f64() { updated.price_input = rust_decimal::Decimal::from_f64_retain(v).unwrap_or_default(); }
    if let Some(v) = body["priceOutput"].as_f64() { updated.price_output = rust_decimal::Decimal::from_f64_retain(v).unwrap_or_default(); }
    if let Some(v) = body["currency"].as_str() { updated.currency = v.to_string(); }
    if let Some(v) = body["contextWindow"].as_u64() { updated.context_window = v; }
    match token_fleet_switch_core::Crud::update(&repo, updated).await {
        Ok(u) => (StatusCode::OK, Json(serde_json::to_value(&u).unwrap())).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": e.to_string()}))).into_response(),
    }
}

async fn delete_model_handler(
    State(state): State<AdminState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let repo = token_fleet_switch_storage::SqliteModelRepo::new(state.local_pool.clone());
    let uuid = uuid::Uuid::parse_str(&id).unwrap_or_default();
    match token_fleet_switch_core::Crud::delete(&repo, uuid).await {
        Ok(()) => (StatusCode::OK, Json(serde_json::json!({"ok": true}))).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": e.to_string()}))).into_response(),
    }
}
```

- [ ] **Step 6: Register new routes**

In `admin_routes()`, add:

```rust
.route("/admin/providers", post(create_provider))
.route("/admin/providers/{id}", put(update_provider))
.route("/admin/providers/{id}", delete(delete_provider))
.route("/admin/models", post(create_model_handler))
.route("/admin/models/{id}", put(update_model_handler))
.route("/admin/models/{id}", delete(delete_model_handler))
```

- [ ] **Step 7: Build and run tests**

Run: `cargo build -p token-fleet-switch-desktop`
Run: `cargo test -p token-fleet-switch-storage`
Expected: All pass.

- [ ] **Step 8: Commit**

```bash
git add apps/desktop/src-tauri/src/admin.rs apps/desktop/src-tauri/src/embedded_server.rs apps/desktop/src-tauri/src/app.rs
git commit -m "feat(admin): add POST/PUT/DELETE routes for providers and models"
```

---

## Task 4: Backend — Cascade Delete Tests

**Files:**
- Test: `crates/storage/src/provider_repo.rs`
- Test: `crates/storage/src/model_repo.rs`

- [ ] **Step 1: Write cascade delete test for provider → models**

Add to `crates/storage/src/provider_repo.rs` tests:

```rust
#[tokio::test]
async fn test_should_cascade_delete_models_when_provider_deleted() {
    let (pool, _d) = setup();
    let repo = SqliteProviderRepo::new(pool.clone());
    let model_repo = crate::SqliteModelRepo::new(pool);
    let p = Provider::new("CascadeTest").unwrap();
    let created = repo.create(p).await.unwrap();
    model_repo
        .create(token_fleet_switch_core::Model::new("model-a", created.id).unwrap())
        .await
        .unwrap();
    model_repo
        .create(token_fleet_switch_core::Model::new("model-b", created.id).unwrap())
        .await
        .unwrap();
    assert_eq!(model_repo.list_by_provider(created.id).await.unwrap().len(), 2);

    repo.delete(created.id).await.unwrap();
    assert!(model_repo.list_by_provider(created.id).await.unwrap().is_empty());
}
```

- [ ] **Step 2: Write cascade delete test for model → channel_models**

Add to `crates/storage/src/model_repo.rs` tests (requires inserting a channel and channel_models row first):

```rust
#[tokio::test]
async fn test_should_cascade_delete_channel_models_when_model_deleted() {
    let (pool, _d, pid) = setup();
    let repo = SqliteModelRepo::new(pool.clone());
    let m = token_fleet_switch_core::Model::new("bindable-model", pid).unwrap();
    let created = repo.create(m).await.unwrap();

    // Insert a channel and a binding
    let c = conn(&pool).unwrap();
    let channel_id = uuid::Uuid::now_v7();
    c.execute(
        "INSERT INTO channels (id,name,base_url,protocol,billing_type,priority,created_at) \
         VALUES (?1,'test-ch','https://x.com','AnthropicMessages','Metered',1,?2)",
        rusqlite::params![channel_id.to_string(), chrono::Utc::now().to_rfc3339()],
    ).unwrap();
    c.execute(
        "INSERT INTO channel_models (channel_id,model_id,upstream_name) VALUES (?1,?2,'upstream')",
        rusqlite::params![channel_id.to_string(), created.id.to_string()],
    ).unwrap();

    // Delete model — channel_models should cascade
    repo.delete(created.id).await.unwrap();
    let count: i64 = c.query_row(
        "SELECT COUNT(*) FROM channel_models WHERE model_id=?1",
        rusqlite::params![created.id.to_string()],
        |r| r.get(0),
    ).unwrap();
    assert_eq!(count, 0);
}
```

- [ ] **Step 3: Run all storage tests**

Run: `cargo test -p token-fleet-switch-storage`
Expected: All tests pass (cascade is handled by SQLite `ON DELETE CASCADE`).

- [ ] **Step 4: Commit**

```bash
git add crates/storage/src/provider_repo.rs crates/storage/src/model_repo.rs
git commit -m "test(storage): add cascade delete tests for provider→models and model→bindings"
```

---

## Task 5: Backend — Quality Gate

- [ ] **Step 1: Run clippy**

Run: `cargo clippy --all-targets --all-features -- -D warnings -W clippy::pedantic`
Expected: No warnings.

- [ ] **Step 2: Run all tests**

Run: `cargo test --workspace`
Expected: All pass.

- [ ] **Step 3: Run cargo audit**

Run: `cargo audit`
Expected: No vulnerabilities.

- [ ] **Step 4: If issues found, fix and re-run**

- [ ] **Step 5: Commit any fixes**

```bash
git add -A
git commit -m "fix: resolve clippy pedantic warnings from backend changes"
```

---

## Task 6: Frontend — Install shadcn/ui + TanStack Query

**Files:**
- Modify: `apps/desktop/package.json`
- Create: `apps/desktop/components.json`
- Create: `apps/desktop/src/lib/utils.ts`
- Create: `apps/desktop/src/components/ui/*.tsx` (via `npx shadcn add`)

- [ ] **Step 1: Install dependencies**

```bash
cd apps/desktop
npm install @tanstack/react-query @radix-ui/react-dialog @radix-ui/react-dropdown-menu \
  @radix-ui/react-select @radix-ui/react-tabs @radix-ui/react-toast @radix-ui/react-tooltip \
  @radix-ui/react-slot @radix-ui/react-alert-dialog @radix-ui/react-label @radix-ui/react-switch \
  class-variance-authority clsx tailwind-merge
```

- [ ] **Step 2: Initialize shadcn/ui**

```bash
cd apps/desktop
npx shadcn@latest init
```

Accept defaults. This creates `components.json`.

- [ ] **Step 3: Create `src/lib/utils.ts`**

```ts
import { type ClassValue, clsx } from 'clsx'
import { twMerge } from 'tailwind-merge'

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs))
}
```

- [ ] **Step 4: Install shadcn components**

```bash
npx shadcn@latest add button input select dialog dropdown-menu tabs toast \
  tooltip card badge label table form textarea alert-dialog switch
```

- [ ] **Step 5: Verify build**

Run: `npm run build` (in `apps/desktop/`)
Expected: No errors.

- [ ] **Step 6: Commit**

```bash
git add apps/desktop/package.json apps/desktop/package-lock.json apps/desktop/components.json \
  apps/desktop/src/lib/utils.ts apps/desktop/src/components/ui/
git commit -m "feat(frontend): add shadcn/ui and TanStack Query dependencies"
```

---

## Task 7: Frontend — Configure TanStack Query + Create Query Hooks

**Files:**
- Modify: `apps/desktop/src/App.tsx` (add `QueryClientProvider`)
- Create: `apps/desktop/src/hooks/queryKeys.ts`
- Create: `apps/desktop/src/hooks/useProviders.ts`
- Create: `apps/desktop/src/hooks/useModels.ts`
- Create: `apps/desktop/src/hooks/useChannels.ts`
- Modify: `apps/desktop/src/invoke.ts` (add `updateProvider`, `updateModel` wrappers)

- [ ] **Step 1: Add `updateProvider` and `updateModel` to `invoke.ts`**

```ts
export function updateProvider(id: string, name: string): Promise<Provider> {
  return invoke('update_provider', { id, name })
}

export function updateModel(
  id: string,
  args: {
    clientName?: string
    priceInput?: number
    priceOutput?: number
    currency?: string
    contextWindow?: number
  }
): Promise<Model> {
  return invoke('update_model', { id, ...args })
}
```

- [ ] **Step 2: Create `queryKeys.ts`**

```ts
export const queryKeys = {
  providers: {
    all: ['providers'] as const,
    lists: () => [...queryKeys.providers.all, 'list'] as const,
  },
  models: {
    all: ['models'] as const,
    lists: () => [...queryKeys.models.all, 'list'] as const,
    byProvider: (providerId: string) =>
      [...queryKeys.models.all, 'byProvider', providerId] as const,
  },
  channels: {
    all: ['channels'] as const,
    lists: () => [...queryKeys.channels.all, 'list'] as const,
    detail: (id: string) => [...queryKeys.channels.all, 'detail', id] as const,
    bindings: (channelId: string) =>
      [...queryKeys.channels.all, 'bindings', channelId] as const,
  },
} as const
```

- [ ] **Step 3: Create provider hooks (`useProviders.ts`)**

```ts
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query'
import { listProviders, createProvider, updateProvider, deleteProvider } from '../invoke'
import { queryKeys } from './queryKeys'
import type { Provider } from '../invoke'

export function useProviders() {
  return useQuery<Provider[]>({
    queryKey: queryKeys.providers.lists(),
    queryFn: () => listProviders().then((v) => (Array.isArray(v) ? v : [])),
  })
}

export function useCreateProvider() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (name: string) => createProvider(name),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: queryKeys.providers.lists() })
    },
  })
}

export function useUpdateProvider() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: ({ id, name }: { id: string; name: string }) => updateProvider(id, name),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: queryKeys.providers.lists() })
    },
  })
}

export function useDeleteProvider() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (id: string) => deleteProvider(id),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: queryKeys.providers.lists() })
      qc.invalidateQueries({ queryKey: queryKeys.models.lists() })
    },
  })
}
```

- [ ] **Step 4: Create model hooks (`useModels.ts`)**

```ts
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query'
import { listModels, createModel, updateModel, deleteModel } from '../invoke'
import { queryKeys } from './queryKeys'
import type { Model } from '../invoke'

export function useModels(providerId?: string) {
  return useQuery<Model[]>({
    queryKey: providerId
      ? queryKeys.models.byProvider(providerId)
      : queryKeys.models.lists(),
    queryFn: () => listModels().then((v) => {
      const arr = Array.isArray(v) ? v : []
      return providerId ? arr.filter((m) => m.providerId === providerId) : arr
    }),
  })
}

export function useCreateModel() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (args: { clientName: string; providerId: string; priceInput?: number; priceOutput?: number; contextWindow?: number }) =>
      createModel(args),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: queryKeys.models.all })
    },
  })
}

export function useUpdateModel() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: ({ id, ...args }: { id: string; clientName?: string; priceInput?: number; priceOutput?: number; currency?: string; contextWindow?: number }) =>
      updateModel(id, args),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: queryKeys.models.all })
    },
  })
}

export function useDeleteModel() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (id: string) => deleteModel(id),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: queryKeys.models.all })
      qc.invalidateQueries({ queryKey: queryKeys.channels.all })
    },
  })
}
```

- [ ] **Step 5: Create channel hooks (`useChannels.ts`)**

```ts
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query'
import {
  listChannels, createChannel, updateChannel, deleteChannel,
  listChannelModels, createChannelModel, updateChannelModel, deleteChannelModel,
  testChannelConnection, reorderChannels,
} from '../invoke'
import { queryKeys } from './queryKeys'
import type { Channel, ChannelModelBinding, ConnectionTestResult } from '../invoke'

export function useChannels() {
  return useQuery<Channel[]>({
    queryKey: queryKeys.channels.lists(),
    queryFn: () => listChannels().then((v) => (Array.isArray(v) ? v : [])),
  })
}

export function useCreateChannel() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (args: Parameters<typeof createChannel>[0]) => createChannel(args),
    onSuccess: () => qc.invalidateQueries({ queryKey: queryKeys.channels.lists() }),
  })
}

export function useUpdateChannel() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: ({ id, ...args }: { id: string } & Parameters<typeof updateChannel>[1]) =>
      updateChannel(id, args),
    onSuccess: (_, { id }) => {
      qc.invalidateQueries({ queryKey: queryKeys.channels.lists() })
      qc.invalidateQueries({ queryKey: queryKeys.channels.detail(id) })
    },
  })
}

export function useDeleteChannel() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (id: string) => deleteChannel(id),
    onSuccess: () => qc.invalidateQueries({ queryKey: queryKeys.channels.lists() }),
  })
}

export function useChannelBindings(channelId: string) {
  return useQuery<ChannelModelBinding[]>({
    queryKey: queryKeys.channels.bindings(channelId),
    queryFn: () => listChannelModels(channelId).then((v) => (Array.isArray(v) ? v : [])),
    enabled: !!channelId,
  })
}

export function useCreateChannelBinding() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (args: { channelId: string } & Parameters<typeof createChannelModel>[1]) =>
      createChannelModel(args),
    onSuccess: (_, { channelId }) =>
      qc.invalidateQueries({ queryKey: queryKeys.channels.bindings(channelId) }),
  })
}

export function useUpdateChannelBinding() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (args: Parameters<typeof updateChannelModel>[0]) => updateChannelModel(args),
    onSuccess: (_, { channelId }) =>
      qc.invalidateQueries({ queryKey: queryKeys.channels.bindings(channelId) }),
  })
}

export function useDeleteChannelBinding() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (args: { channelId: string; modelId: string }) =>
      deleteChannelModel(args.channelId, args.modelId),
    onSuccess: (_, { channelId }) =>
      qc.invalidateQueries({ queryKey: queryKeys.channels.bindings(channelId) }),
  })
}

export function useTestChannelConnection() {
  return useMutation({
    mutationFn: (channelId: string) => testChannelConnection(channelId),
  })
}

export function useReorderChannels() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: (ids: string[]) => reorderChannels(ids),
    onSuccess: () => qc.invalidateQueries({ queryKey: queryKeys.channels.lists() }),
  })
}
```

- [ ] **Step 6: Add `QueryClientProvider` to `App.tsx`**

```tsx
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'

const queryClient = new QueryClient({
  defaultOptions: {
    queries: { staleTime: 30_000, retry: 1 },
  },
})

// Wrap <ToastProvider> with <QueryClientProvider client={queryClient}>
```

- [ ] **Step 7: Verify build**

Run: `npm run build`
Expected: No errors.

- [ ] **Step 8: Commit**

```bash
git add apps/desktop/src/App.tsx apps/desktop/src/invoke.ts apps/desktop/src/hooks/
git commit -m "feat(frontend): add TanStack Query hooks for providers, models, channels"
```

---

## Task 8: Frontend — Create Shared Components

**Files:**
- Create: `apps/desktop/src/components/EmptyState.tsx`
- Create: `apps/desktop/src/components/Spinner.tsx`
- Create: `apps/desktop/src/components/ConfirmDeleteDialog.tsx`

- [ ] **Step 1: Create `EmptyState.tsx`**

```tsx
import { type LucideIcon } from 'lucide-react'

interface EmptyStateProps {
  icon: LucideIcon
  title: string
  description?: string
  action?: React.ReactNode
}

export function EmptyState({ icon: Icon, title, description, action }: EmptyStateProps) {
  return (
    <div className="flex flex-col items-center justify-center py-12 text-center">
      <Icon className="mb-4 h-12 w-12 text-muted-foreground" />
      <h3 className="mb-2 text-lg font-semibold">{title}</h3>
      {description && <p className="mb-4 max-w-sm text-sm text-muted-foreground">{description}</p>}
      {action}
    </div>
  )
}
```

- [ ] **Step 2: Create `Spinner.tsx`**

```tsx
import { Loader2 } from 'lucide-react'

export function Spinner({ className }: { className?: string }) {
  return <Loader2 className={`h-6 w-6 animate-spin text-muted-foreground ${className ?? ''}`} />
}
```

- [ ] **Step 3: Create `ConfirmDeleteDialog.tsx`**

Built on shadcn `<AlertDialog>`. Props: `open`, `onOpenChange`, `title`, `description`, `onConfirm`, `isPending`.

- [ ] **Step 4: Verify build**

Run: `npm run build`
Expected: No errors.

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src/components/EmptyState.tsx apps/desktop/src/components/Spinner.tsx \
  apps/desktop/src/components/ConfirmDeleteDialog.tsx
git commit -m "feat(frontend): add shared EmptyState, Spinner, ConfirmDeleteDialog components"
```

---

## Task 9: Frontend — Migrate SettingsPage

**Files:**
- Modify: `apps/desktop/src/pages/SettingsPage.tsx`

**Migration pattern:**

1. Replace all `useEffect` + `useState` data fetching with corresponding TanStack Query hooks from `hooks/`
2. Replace `<button className="...">` with `<Button variant="..." size="...">`
3. Replace `<input className="...">` with `<Input />`
4. Replace `<select>` with `<Select>` / `<SelectContent>` / `<SelectItem>`
5. Remove `inputClass`, `selectClass` local constants
6. Replace hand-rolled toast with `useToast()`
7. Wrap loading states with `<Spinner />`

- [ ] **Step 1: Replace data fetching with TanStack Query hooks**

Replace all `useEffect` + `invoke` patterns with the appropriate hooks from `hooks/`. Use `useSetting` / `useSetSetting` patterns for settings.

- [ ] **Step 2: Replace UI components with shadcn**

Systematically replace each hand-rolled component.

- [ ] **Step 3: Verify functionality**

Run: `npm run build`
Manual test: navigate to Settings page, verify all controls work.

- [ ] **Step 4: Commit**

```bash
git add apps/desktop/src/pages/SettingsPage.tsx
git commit -m "refactor(frontend): migrate SettingsPage to shadcn/ui + TanStack Query"
```

---

## Task 10: Frontend — Migrate AgentConfigPage

**Files:**
- Modify: `apps/desktop/src/pages/AgentConfigPage.tsx`

**Migration steps:**

1. Replace `useEffect` + `invoke('list_agent_configs')` with `useQuery` hook
2. Replace `useEffect` + `invoke('check_environment')` / `invoke('check_agent_binaries')` with `useQuery` hooks
3. Replace all `<button>` with `<Button>` from shadcn
4. Replace all `<input>` / `<select>` with `<Input>` / `<Select>` from shadcn
5. Replace environment check status cards with `<Card>` + `<Badge>` from shadcn
6. Remove local `inputClass` / `selectClass` / `StatusBadge` definitions (use shared components)
7. Replace hand-rolled toast with `useToast()`

- [ ] **Step 1: Replace data fetching with hooks**
- [ ] **Step 2: Replace UI components with shadcn**
- [ ] **Step 3: Verify build + manual test**
- [ ] **Step 4: Commit**

```bash
git add apps/desktop/src/pages/AgentConfigPage.tsx
git commit -m "refactor(frontend): migrate AgentConfigPage to shadcn/ui + TanStack Query"
```

---

## Task 11: Frontend — Migrate SessionPage

**Files:**
- Modify: `apps/desktop/src/pages/SessionPage.tsx`

**Migration steps:**

1. Replace `useEffect` + `invoke('scan_sessions')` with `useQuery` hook
2. Replace search `useEffect` with `useQuery` using `enabled` flag tied to search input
3. Replace all `<button>` with `<Button>`, `<input>` with `<Input>`
4. Replace session list cards with `<Card>` from shadcn
5. Extract search input as `<SearchInput>` shared component
6. Replace hand-rolled empty state with `<EmptyState>`
7. Remove local style constants

- [ ] **Step 1: Replace data fetching with hooks**
- [ ] **Step 2: Replace UI components with shadcn**
- [ ] **Step 3: Verify build + manual test**
- [ ] **Step 4: Commit**

```bash
git add apps/desktop/src/pages/SessionPage.tsx
git commit -m "refactor(frontend): migrate SessionPage to shadcn/ui + TanStack Query"
```

---

## Task 12: Frontend — Migrate CostPage

**Files:**
- Modify: `apps/desktop/src/pages/CostPage.tsx`

**Migration steps:**

1. Replace all `useEffect` + `invoke` cost queries with `useQuery` hooks
2. Replace all `<button>` with `<Button>`, `<select>` with `<Select>`
3. Replace filter controls with shadcn form components
4. **Keep recharts components unchanged** — only surrounding UI migrates
5. Replace hand-rolled tables with shadcn `<Table>` if applicable
6. Remove local style constants

- [ ] **Step 1: Replace data fetching with hooks**
- [ ] **Step 2: Replace UI components with shadcn**
- [ ] **Step 3: Verify build + manual test (charts still render correctly)**
- [ ] **Step 4: Commit**

```bash
git add apps/desktop/src/pages/CostPage.tsx
git commit -m "refactor(frontend): migrate CostPage to shadcn/ui + TanStack Query"
```

---

## Task 13: Frontend — Migrate Dashboard

**Files:**
- Modify: `apps/desktop/src/pages/Dashboard.tsx`

**Migration steps:**

1. Replace `setInterval` polling for proxy status / cost with TanStack Query `refetchInterval`:
   ```ts
   useQuery({
     queryKey: ['proxyStatus'],
     queryFn: () => invoke('get_proxy_status'),
     refetchInterval: 10_000, // 10s
   })
   ```
2. Replace cost trend polling with `refetchInterval: 30_000`
3. Replace all `<button>` with `<Button>`, other hand-rolled UI with shadcn
4. **Keep `components/topology/` unchanged** — only surrounding UI migrates
5. **Keep recharts components unchanged**
6. Remove local style constants

- [ ] **Step 1: Replace polling with refetchInterval**
- [ ] **Step 2: Replace UI components with shadcn**
- [ ] **Step 3: Verify build + manual test (realtime updates still work)**
- [ ] **Step 4: Commit**

```bash
git add apps/desktop/src/pages/Dashboard.tsx
git commit -m "refactor(frontend): migrate Dashboard to shadcn/ui + TanStack Query"
```

---

## Task 14: Frontend — Migrate ChannelPage + Add Provider/Model CRUD

**Files:**
- Modify: `apps/desktop/src/pages/ChannelPage.tsx` (major refactor)

This is the largest task. The current 1703-line file is refactored to use shadcn + TanStack Query, and new CRUD UI is added for providers and models.

- [ ] **Step 1: Replace data fetching**

Remove module-level `window.tf_*` cache. Replace all `useEffect` + `invoke` with hooks:

```tsx
const { data: providers = [] } = useProviders()
const { data: models = [] } = useModels(selectedProviderId)
const { data: channels = [] } = useChannels()
const { data: bindings = [] } = useChannelBindings(selectedChannelId)
```

- [ ] **Step 2: Replace UI components**

- All `<button>` → `<Button>`
- All `<input>` → `<Input>`
- All `<select>` → `<Select>`
- Delete confirmation → `<ConfirmDeleteDialog>`
- Health badges → `<Badge variant="...">`
- Connection test results → `<Card>`
- Toast → `useToast()`

- [ ] **Step 3: Add Provider CRUD UI**

In the "模型" Tab, left sidebar:

- Add "新建供应商" button → opens `<Dialog>` with name input
- Each provider item: hover shows edit (pencil) and delete (trash) buttons
- Edit → opens `<Dialog>` with name input (pre-filled)
- Delete → opens `<ConfirmDeleteDialog>` with cascade warning text

```tsx
const createProvider = useCreateProvider()
const updateProvider = useUpdateProvider()
const deleteProvider = useDeleteProvider()
```

- [ ] **Step 4: Add Model CRUD UI**

In the "模型" Tab, right side:

- Add "新建模型" button → opens `<Dialog>` with fields: provider (select), clientName, priceInput, priceOutput, currency, contextWindow
- Click model item → right panel shows detail (view mode)
- Detail panel has "编辑" button → switches to edit mode (inline form)
- Detail panel has "删除" button → opens `<ConfirmDeleteDialog>`

```tsx
const createModel = useCreateModel()
const updateModel = useUpdateModel()
const deleteModel = useDeleteModel()
```

- [ ] **Step 5: Verify functionality**

Run: `npm run build`
Manual test:
- Navigate to Channels page → "模型" Tab
- Create a provider → appears in sidebar
- Edit provider name → updates
- Create a model → appears in list
- Edit model price → updates
- Delete model → confirmed, removed
- Delete provider → confirmed, models cascade deleted
- Switch to "渠道" Tab → verify all existing functionality still works

- [ ] **Step 6: Commit**

```bash
git add apps/desktop/src/pages/ChannelPage.tsx
git commit -m "feat(frontend): migrate ChannelPage + add provider/model CRUD UI"
```

---

## Task 15: Frontend — i18n

**Files:**
- Modify: `apps/desktop/src/i18n/en.json`
- Modify: `apps/desktop/src/i18n/zh.json`

- [ ] **Step 1: Add provider keys**

```json
{
  "provider": {
    "create": "New Provider",
    "edit": "Edit Provider",
    "delete": "Delete Provider",
    "name": "Provider Name",
    "namePlaceholder": "Enter provider name",
    "deleteConfirm": "This will also delete all models under this provider. This action cannot be undone.",
    "nameExists": "Provider name already exists"
  }
}
```

- [ ] **Step 2: Add model keys**

```json
{
  "model": {
    "create": "New Model",
    "edit": "Edit Model",
    "delete": "Delete Model",
    "clientName": "Client Name",
    "clientNamePlaceholder": "e.g. claude-sonnet-4-20250514",
    "priceInput": "Input Price",
    "priceOutput": "Output Price",
    "currency": "Currency",
    "contextWindow": "Context Window",
    "provider": "Provider",
    "deleteConfirm": "This will also remove all channel bindings for this model."
  }
}
```

- [ ] **Step 3: Add channel keys**

```json
{
  "channel": {
    "create": "New Channel",
    "edit": "Edit Channel",
    "delete": "Delete Channel",
    "name": "Channel Name",
    "apiKeyRef": "API Key Ref",
    "baseUrl": "Base URL",
    "protocol": "Protocol",
    "billingType": "Billing Type",
    "priority": "Priority",
    "monthlyQuota": "Monthly Quota",
    "quotaPolicy": "Quota Policy",
    "enabled": "Enabled",
    "testConnection": "Test Connection",
    "testSuccess": "Connected, latency {latency}ms",
    "testFailed": "Connection failed: {reason}",
    "deleteConfirm": "Are you sure you want to delete this channel? This cannot be undone.",
    "health": {
      "healthy": "Healthy",
      "degraded": "Degraded",
      "cooldown": "Cooldown",
      "unavailable": "Unavailable"
    },
    "binding": {
      "create": "Bind Model",
      "edit": "Edit Binding",
      "delete": "Unbind",
      "clientModel": "Client Model",
      "upstreamName": "Upstream Name",
      "deleteConfirm": "Unbind this model from the channel?"
    }
  }
}
```

- [ ] **Step 4: Add English translations in `en.json`** (same keys, English values)

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src/i18n/en.json apps/desktop/src/i18n/zh.json
git commit -m "feat(i18n): add provider, model, channel translation keys"
```

---

## Task 16: Quality Gate + PR

- [ ] **Step 1: Run gitflow-quality**

```
使用 gitflow-quality 技能，对当前分支运行 6 项质量检查。
```

Checks:
- Build (Rust + Frontend)
- Test (cargo test)
- Coverage
- Format (rustfmt + prettier)
- Static (clippy)
- Pre-commit

- [ ] **Step 2: Fix any failures**

- [ ] **Step 3: Commit final fixes**

```bash
git add -A
git commit -m "chore: final quality gate fixes"
```

- [ ] **Step 4: Push branch**

```bash
git push origin HEAD
```

- [ ] **Step 5: Create PR**

```bash
gitflow-cli pr create --title "feat: 供应商/渠道/模型管理全栈实现" \
  --body "Closes #6" --base main
```

- [ ] **Step 6: Update Issue #6**

```bash
gitflow-cli issue comment 6 --body "PR created: <PR URL>"
```
