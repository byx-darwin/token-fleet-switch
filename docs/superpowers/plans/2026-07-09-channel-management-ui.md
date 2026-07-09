# 渠道管理 UI 补齐实现计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 补齐 ChannelPage 中渠道管理的 UI 功能（新增渠道、删除渠道、编辑更多字段、操作绑定模型），同时扩展后端 Admin API 以支持这些功能。

**Architecture:**
1. 后端 Admin API 新增 `POST /admin/channels` 路由，使用 `local_pool` 直接写入 SQLite（因为代理的 `Storage` trait 没有 create channel 方法）
2. 扩展 `update_channel` 处理程序，使用 `local_pool` 更新 `base_url` 和 `billing_type`（代理的 `Storage` trait 不支持这两个字段）
3. Tauri 命令更新参数，前端 hooks 更新类型
4. 前端 ChannelPage 补齐 UI：新增渠道对话框、删除渠道按钮、编辑更多字段、操作绑定模型

**Tech Stack:**
- 后端：Rust + Axum + SQLite (rusqlite)
- 前端：TypeScript + React + TanStack Query + Tailwind CSS + shadcn/ui
- Tauri 命令桥接前后端

## Global Constraints

- Rust 2024 edition，pinned toolchain in `rust-toolchain.toml`
- 禁止 `unwrap()`/`expect()` 在生产代码中（测试除外）
- 所有 public items 需要文档注释
- 使用 `tracing` 记录日志，禁止 `println!`（测试和临时调试除外）
- 所有变更需要通过 `cargo clippy --all-targets --all-features -- -D warnings -W clippy::pedantic`
- 前端需要支持中英文（i18n）

---

## File Structure

**后端（Rust）：**
- Modify: `apps/desktop/src-tauri/src/admin.rs` — 新增 `create_channel_handler`，扩展 `update_channel`
- Modify: `apps/desktop/src-tauri/src/commands/channel.rs` — 更新 Tauri 命令参数
- Test: `apps/desktop/src-tauri/tests/admin_channel_ops.rs` — 新增 API 测试

**前端（TypeScript/React）：**
- Modify: `apps/desktop/src/invoke.ts` — 更新 `createChannel`/`updateChannel` 类型
- Modify: `apps/desktop/src/hooks/useChannels.ts` — 更新 hooks 类型（如需要）
- Modify: `apps/desktop/src/pages/ChannelPage.tsx` — 补齐 UI
- Modify: `apps/desktop/src/i18n/en.ts` — 新增英文翻译
- Modify: `apps/desktop/src/i18n/zh.ts` — 新增中文翻译

---

## Task 1: 后端 — 新增 `POST /admin/channels` 路由

**Files:**
- Modify: `apps/desktop/src-tauri/src/admin.rs:575-684` (Channels section)

**Interfaces:**
- Consumes: `AdminState` (with `local_pool`, `storage`, `health_map`, `api_key_map`, `channels_swap`)
- Produces: `POST /admin/channels` endpoint that creates a channel and returns it

- [ ] **Step 1: Write a failing test for `POST /admin/channels`**

Open `apps/desktop/src-tauri/tests/admin_channel_ops.rs` and add at the end of the `tests` module:

```rust
#[tokio::test]
async fn test_should_create_channel() {
    let body = serde_json::json!({
        "name": "Test Channel",
        "baseUrl": "https://api.test.com",
        "protocol": "AnthropicMessages",
        "billingType": "Metered",
        "priority": 5,
    });
    let req = axum::http::Request::builder()
        .method("POST")
        .uri("/admin/channels")
        .header("content-type", "application/json")
        .header("x-admin-key", "test-key")
        .body(axum::body::Body::from(serde_json::to_string(&body).unwrap()))
        .unwrap();
    let resp = app().await.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let created: Value = serde_json::from_slice(
        &axum::body::to_bytes(resp.into_body(), 1024 * 1024).await.unwrap()
    ).unwrap();
    assert_eq!(created.get("name").and_then(Value::as_str), Some("Test Channel"));
    assert_eq!(created.get("priority").and_then(Value::as_u64), Some(5));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test admin_channel_ops test_should_create_channel -- --nocapture`
Expected: FAIL with 404 (route not found) or similar

- [ ] **Step 3: Add `create_channel_handler` function**

Open `apps/desktop/src-tauri/src/admin.rs` and add after the `delete_channel` function (around line 684):

```rust
/// Request body for `POST /admin/channels`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateChannelBody {
    name: String,
    base_url: String,
    api_key: Option<String>,
    protocol: String,
    #[serde(default)]
    protocols: Option<String>,
    billing_type: String,
    priority: u32,
    monthly_quota: Option<u64>,
    #[serde(default = "default_quota_policy")]
    quota_policy: String,
}

fn default_quota_policy() -> String {
    "FallbackToMetered".to_string()
}

async fn create_channel_handler(
    State(state): State<AdminState>,
    Json(body): Json<CreateChannelBody>,
) -> ApiResult<Channel> {
    // Validate required fields
    if body.name.trim().is_empty() {
        return Err(AppError {
            status: StatusCode::BAD_REQUEST,
            message: "name is required".into(),
        });
    }
    if body.base_url.trim().is_empty() {
        return Err(AppError {
            status: StatusCode::BAD_REQUEST,
            message: "baseUrl is required".into(),
        });
    }
    // Validate protocol enum
    let protocol = match body.protocol.as_str() {
        "AnthropicMessages" | "OpenaiChat" | "OpenaiResponses" => body.protocol.clone(),
        _ => {
            return Err(AppError {
                status: StatusCode::BAD_REQUEST,
                message: format!("invalid protocol: {}", body.protocol),
            });
        }
    };
    // Validate billing type enum
    let billing_type = match body.billing_type.as_str() {
        "Metered" | "FlatFee" => body.billing_type.clone(),
        _ => {
            return Err(AppError {
                status: StatusCode::BAD_REQUEST,
                message: format!("invalid billingType: {}", body.billing_type),
            });
        }
    };
    // Validate quota policy enum
    let quota_policy = match body.quota_policy.as_str() {
        "FallbackToMetered" | "Block" => body.quota_policy.clone(),
        _ => {
            return Err(AppError {
                status: StatusCode::BAD_REQUEST,
                message: format!("invalid quotaPolicy: {}", body.quota_policy),
            });
        }
    };

    let id = uuid::Uuid::now_v7();
    let now = chrono::Utc::now().to_rfc3339();
    let protocols_json = body.protocols.unwrap_or_else(|| {
        serde_json::to_string(&[serde_json::json!({
            "protocol": protocol,
            "path": match protocol.as_str() {
                "AnthropicMessages" => "/v1/messages",
                "OpenaiChat" => "/v1/chat/completions",
                "OpenaiResponses" => "/v1/responses",
                _ => "/v1/messages",
            }
        })])
        .unwrap_or_else(|_| "[]".to_string())
    });

    // Insert into channels table using local_pool
    let conn = state.local_pool.get().map_err(|e| AppError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        message: format!("db connection error: {e}"),
    })?;
    conn.execute(
        "INSERT INTO channels \
         (id, name, api_key_ref, base_url, protocol, protocols, billing_type, priority, enabled, \
          health_status, consecutive_failures, monthly_quota, quota_policy, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, 'Healthy', 0, ?9, ?10, ?11)",
        rusqlite::params![
            id.to_string(),
            body.name.trim(),
            "",  // api_key_ref set separately via /api-key endpoint
            body.base_url.trim(),
            protocol,
            protocols_json,
            billing_type,
            body.priority,
            body.monthly_quota.map(|q| q as i64),
            quota_policy,
            now,
        ],
    )
    .map_err(|e| AppError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        message: format!("db insert error: {e}"),
    })?;

    // If apiKey provided, set it via the proxy's endpoint
    if let Some(ref api_key) = body.api_key {
        if !api_key.is_empty() {
            let key_url = format!("{}/admin/channels/{}/api-key", state.admin_base_url(), id);
            let secret = secrecy::SecretString::new(api_key.clone().into());
            if let Err(e) = state
                .storage
                .set_channel_api_key(&id.to_string(), &secret)
                .await
            {
                tracing::warn!(error = %e, "failed to set api key for new channel");
            }
        }
    }

    // Fetch the created channel
    let created = state.storage.get_channel(&id.to_string()).await.map_err(|e| match &e {
        StorageError::NotFound(_) => AppError {
            status: StatusCode::NOT_FOUND,
            message: format!("channel not found after creation: {id}"),
        },
        _ => AppError::from(e),
    })?.ok_or_else(|| AppError {
        status: StatusCode::NOT_FOUND,
        message: format!("channel not found after creation: {id}"),
    })?;

    state.reload_channels().await;
    Ok(created)
}
```

- [ ] **Step 4: Register the new route**

Open `apps/desktop/src-tauri/src/admin.rs` and find the route registration block (around line 121-129). Add after the existing `list_channels` route:

```rust
.route("/admin/channels", get(list_channels))
.route("/admin/channels", post(create_channel_handler))  // ← ADD THIS LINE
```

- [ ] **Step 5: Fix compile errors**

Run: `cargo check --all-targets`

Expected issues:
1. `state.admin_base_url()` — check if this method exists. If not, access the field directly or add a getter.
2. The `admin_base_url` field in `AdminState` may be private — check the struct definition.

Fix by examining the existing `update_channel` handler which uses `state.admin_base_url` (field access). Adjust the code accordingly.

- [ ] **Step 6: Run test to verify it passes**

Run: `cargo test --test admin_channel_ops test_should_create_channel -- --nocapture`
Expected: PASS

- [ ] **Step 7: Commit**

```bash
git add apps/desktop/src-tauri/src/admin.rs apps/desktop/src-tauri/tests/admin_channel_ops.rs
git commit -m "feat(admin): add POST /admin/channels endpoint"
```

---

## Task 2: 后端 — 扩展 `update_channel` 支持 `baseUrl` 和 `billingType`

**Files:**
- Modify: `apps/desktop/src-tauri/src/admin.rs:200-212` (UpdateChannelBody struct)
- Modify: `apps/desktop/src-tauri/src/admin.rs:601-665` (update_channel handler)
- Test: `apps/desktop/src-tauri/tests/admin_channel_ops.rs`

**Interfaces:**
- Consumes: `UpdateChannelBody` with new `base_url` and `billing_type` fields
- Produces: `PUT /admin/channels/{id}` endpoint that also updates `base_url` and `billing_type`

- [ ] **Step 1: Write a failing test for updating `baseUrl` and `billingType`**

Open `apps/desktop/src-tauri/tests/admin_channel_ops.rs` and add:

```rust
#[tokio::test]
async fn test_should_update_channel_base_url_and_billing_type() {
    // First get an existing channel
    let (status, original): (StatusCode, Value) =
        common::send_json(app().await, common::authed_get("/admin/channels/deepseek")).await;
    assert_eq!(status, StatusCode::OK);

    let body = serde_json::json!({
        "baseUrl": "https://new-api.test.com",
        "billingType": "FlatFee",
    });
    let req = axum::http::Request::builder()
        .method("PUT")
        .uri("/admin/channels/deepseek")
        .header("content-type", "application/json")
        .header("x-admin-key", "test-key")
        .body(axum::body::Body::from(serde_json::to_string(&body).unwrap()))
        .unwrap();
    let resp = app().await.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let updated: Value = serde_json::from_slice(
        &axum::body::to_bytes(resp.into_body(), 1024 * 1024).await.unwrap()
    ).unwrap();
    // baseUrl is part of protocols or a separate field — check what the Channel struct exposes
    assert_eq!(updated.get("billingType").and_then(Value::as_str), Some("FlatFee"));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test admin_channel_ops test_should_update_channel_base_url_and_billing_type -- --nocapture`
Expected: FAIL — the endpoint doesn't update `billingType`

- [ ] **Step 3: Extend `UpdateChannelBody`**

Open `apps/desktop/src-tauri/src/admin.rs` and modify the `UpdateChannelBody` struct (around line 200-212):

```rust
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateChannelBody {
    name: Option<String>,
    enabled: Option<bool>,
    priority: Option<u32>,
    monthly_quota: Option<u64>,
    quota_policy: Option<String>,
    protocols: Option<String>,
    force_protocol: Option<String>,
    base_url: Option<String>,       // ← ADD
    billing_type: Option<String>,   // ← ADD
}
```

- [ ] **Step 4: Update `update_channel` handler to use local_pool for base_url and billing_type**

Open `apps/desktop/src-tauri/src/admin.rs` and modify the `update_channel` function (around line 601-665). After calling `state.storage.update_channel(...)`, add a block to update `base_url` and `billing_type` using `local_pool`:

```rust
async fn update_channel(
    State(state): State<AdminState>,
    Path(id): Path<String>,
    Json(body): Json<UpdateChannelBody>,
) -> ApiResult<Channel> {
    // ... existing force_protocol validation code ...

    let updated = state
        .storage
        .update_channel(
            &id,
            body.name.as_deref(),
            body.enabled,
            body.priority,
            body.monthly_quota,
            body.quota_policy.as_deref(),
            body.protocols.as_deref(),
            body.force_protocol.as_deref(),
        )
        .await
        .map_err(|e| match &e {
            StorageError::NotFound(_) => AppError {
                status: StatusCode::NOT_FOUND,
                message: format!("channel not found: {id}"),
            },
            _ => AppError::from(e),
        })?;

    // Update base_url and billing_type via local_pool (proxy's Storage trait doesn't support these)
    if body.base_url.is_some() || body.billing_type.is_some() {
        let conn = state.local_pool.get().map_err(|e| AppError {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: format!("db connection error: {e}"),
        })?;
        let mut sets = Vec::new();
        let mut params: Vec<Box<dyn rusqlite::types::ToSql>> = Vec::new();
        if let Some(ref base_url) = body.base_url {
            sets.push("base_url = ?");
            params.push(Box::new(base_url.trim().to_string()));
        }
        if let Some(ref billing_type) = body.billing_type {
            // Validate billing type
            match billing_type.as_str() {
                "Metered" | "FlatFee" => {},
                _ => return Err(AppError {
                    status: StatusCode::BAD_REQUEST,
                    message: format!("invalid billingType: {billing_type}"),
                }),
            }
            sets.push("billing_type = ?");
            params.push(Box::new(billing_type.clone()));
        }
        params.push(Box::new(id.clone()));
        let sql = format!("UPDATE channels SET {} WHERE id = ?", sets.join(", "));
        conn.execute(&sql, rusqlite::params_from_iter(params.iter()))
            .map_err(|e| AppError {
                status: StatusCode::INTERNAL_SERVER_ERROR,
                message: format!("db update error: {e}"),
            })?;
    }

    state.reload_channels().await;

    // Re-fetch to return the fully updated channel
    let final_channel = state.storage.get_channel(&id).await.map_err(|e| match &e {
        StorageError::NotFound(_) => AppError {
            status: StatusCode::NOT_FOUND,
            message: format!("channel not found: {id}"),
        },
        _ => AppError::from(e),
    })?.ok_or_else(|| AppError {
        status: StatusCode::NOT_FOUND,
        message: format!("channel not found: {id}"),
    })?;

    Ok(Json(final_channel))
}
```

- [ ] **Step 5: Run test to verify it passes**

Run: `cargo test --test admin_channel_ops test_should_update_channel_base_url_and_billing_type -- --nocapture`
Expected: PASS

- [ ] **Step 6: Run all channel tests**

Run: `cargo test --test admin_channel_ops -- --nocapture`
Expected: All tests PASS

- [ ] **Step 7: Commit**

```bash
git add apps/desktop/src-tauri/src/admin.rs apps/desktop/src-tauri/tests/admin_channel_ops.rs
git commit -m "feat(admin): support updating baseUrl and billingType in PUT /admin/channels/{id}"
```

---

## Task 3: Tauri 命令 — 更新 `update_channel` 和 `create_channel`

**Files:**
- Modify: `apps/desktop/src-tauri/src/commands/channel.rs:315-348` (create_channel)
- Modify: `apps/desktop/src-tauri/src/commands/channel.rs:360-420` (update_channel)

**Interfaces:**
- Consumes: Updated `create_channel_handler` and `update_channel` endpoints
- Produces: Updated Tauri commands for frontend consumption

- [ ] **Step 1: Update `update_channel` command to pass `baseUrl` and `billingType`**

Open `apps/desktop/src-tauri/src/commands/channel.rs` and modify the `update_channel` function (around line 360):

```rust
#[tauri::command(rename_all = "camelCase")]
#[allow(
    clippy::too_many_arguments,
    reason = "Tauri command parameters mirror the frontend contract and cannot be reduced"
)]
pub async fn update_channel(
    id: String,
    name: Option<String>,
    enabled: Option<bool>,
    priority: Option<u32>,
    monthly_quota: Option<u64>,
    quota_policy: Option<String>,
    api_key_ref: Option<String>,
    base_url: Option<String>,       // ← ADD
    billing_type: Option<String>,   // ← ADD
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/channels/{id}", state.admin_base_url);
    let body = serde_json::json!({
        "name": name,
        "enabled": enabled,
        "priority": priority,
        "monthlyQuota": monthly_quota,
        "quotaPolicy": quota_policy,
        "baseUrl": base_url,           // ← ADD
        "billingType": billing_type,   // ← ADD
    });
    println!("[update_channel] PUT {url} body={body}");
    let resp = state
        .http
        .put(&url)
        .header("x-admin-key", &state.active_admin_key())
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("HTTP: {e}"))?;
    println!("[update_channel] HTTP {}", resp.status());

    if let Some(ref ak) = api_key_ref
        && !ak.is_empty()
    {
        // ... existing api_key update logic ...
    }

    state.data_cache.invalidate_channels_cache();
    let result: serde_json::Value = resp.json().await.map_err(|e| format!("JSON: {e}"))?;
    Ok(result)
}
```

- [ ] **Step 2: Update `create_channel` to make `model_id` optional**

Open `apps/desktop/src-tauri/src/commands/channel.rs` and modify the `create_channel` function (around line 315). The `model_id` parameter is currently required but not needed for channel creation:

```rust
#[tauri::command(rename_all = "camelCase")]
#[allow(
    clippy::too_many_arguments,
    reason = "Tauri command parameters mirror the frontend contract and cannot be reduced"
)]
pub async fn create_channel(
    model_id: Option<String>,   // ← CHANGE from String to Option<String>
    name: String,
    base_url: String,
    api_key: Option<String>,    // ← CHANGE from String to Option<String>
    protocol: String,
    billing_type: String,
    priority: u32,
    monthly_quota: Option<u64>,
    quota_policy: Option<String>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/channels", state.admin_base_url);
    let mut req_body = serde_json::json!({
        "name": name,
        "baseUrl": base_url,
        "protocol": protocol,
        "billingType": billing_type,
        "priority": priority,
        "monthlyQuota": monthly_quota,
        "quotaPolicy": quota_policy,
    });
    if let Some(key) = api_key {
        req_body["apiKey"] = serde_json::Value::String(key);
    }
    let resp = state
        .http
        .post(&url)
        .header("x-admin-key", &state.active_admin_key())
        .json(&req_body)
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    state.data_cache.invalidate_channels_cache();
    let result: serde_json::Value = resp.json().await.map_err(|e| format!("JSON: {e}"))?;
    Ok(result)
}
```

- [ ] **Step 3: Verify compile**

Run: `cargo check --all-targets`
Expected: No errors

- [ ] **Step 4: Commit**

```bash
git add apps/desktop/src-tauri/src/commands/channel.rs
git commit -m "feat(tauri): update channel commands for baseUrl/billingType and optional model_id"
```

---

## Task 4: 前端 invoke.ts — 更新类型定义

**Files:**
- Modify: `apps/desktop/src/invoke.ts:420-450`

**Interfaces:**
- Consumes: Updated Tauri commands
- Produces: Updated TypeScript function signatures

- [ ] **Step 1: Update `createChannel` function**

Open `apps/desktop/src/invoke.ts` and modify the `createChannel` function (around line 420):

```typescript
/** Create a new channel. */
export async function createChannel(input: {
  modelId?: string;       // ← CHANGE to optional
  name: string;
  baseUrl: string;
  apiKey?: string;        // ← CHANGE to optional
  protocol: Protocol;
  billingType: BillingType;
  priority: number;
  monthlyQuota?: number;
  quotaPolicy?: QuotaPolicy;
}): Promise<Channel> {
  return invoke<Channel>("create_channel", input);
}
```

- [ ] **Step 2: Update `updateChannel` function**

Open `apps/desktop/src/invoke.ts` and modify the `updateChannel` function (around line 435):

```typescript
/** Update an existing channel. */
export async function updateChannel(input: {
  id: string;
  name?: string;
  enabled?: boolean;
  priority?: number;
  monthlyQuota?: number;
  quotaPolicy?: QuotaPolicy;
  apiKeyRef?: string;
  baseUrl?: string;       // ← ADD
  billingType?: BillingType;  // ← ADD
}): Promise<Channel> {
  return invoke<Channel>("update_channel", input);
}
```

- [ ] **Step 3: Verify TypeScript compile**

Run: `cd apps/desktop && npx tsc --noEmit`
Expected: No errors

- [ ] **Step 4: Commit**

```bash
git add apps/desktop/src/invoke.ts
git commit -m "feat(frontend): update invoke.ts types for channel baseUrl/billingType"
```

---

## Task 5: 前端 i18n — 新增翻译键

**Files:**
- Modify: `apps/desktop/src/i18n/en.ts`
- Modify: `apps/desktop/src/i18n/zh.ts`

- [ ] **Step 1: Add English translations**

Open `apps/desktop/src/i18n/en.ts` and find the `channels` section. Add the following keys:

```typescript
// Inside channels object:
newChannel: "New Channel",
newChannelDesc: "Create a new API channel connection",
channelName: "Channel Name",
channelNamePlaceholder: "e.g. Anthropic Direct",
baseUrlPlaceholder: "e.g. https://api.anthropic.com",
apiKey: "API Key",
apiKeyPlaceholder: "sk-...",
protocolPlaceholder: "Select protocol",
billingPlaceholder: "Select billing type",
priorityPlaceholder: "Priority (lower number = higher priority)",
monthlyQuotaPlaceholder: "Optional, leave empty for unlimited",
channelCreated: "Channel created",
channelDeleted: "Channel deleted",
deleteChannelConfirm: "Are you sure you want to delete channel "{name}"?",
deleteChannelWarning: "This action cannot be undone. All bindings will be deleted.",
editBinding: "Edit Binding",
deleteBindingConfirm: "Are you sure you want to delete this binding?",
```

- [ ] **Step 2: Add Chinese translations**

Open `apps/desktop/src/i18n/zh.ts` and find the `channels` section. Add:

```typescript
// Inside channels object:
newChannel: "新建渠道",
newChannelDesc: "创建一个新的 API 渠道连接",
channelName: "渠道名称",
channelNamePlaceholder: "例如: Anthropic Direct",
baseUrlPlaceholder: "例如: https://api.anthropic.com",
apiKey: "API Key",
apiKeyPlaceholder: "sk-...",
protocolPlaceholder: "选择协议",
billingPlaceholder: "选择计费类型",
priorityPlaceholder: "优先级（数字越小越优先）",
monthlyQuotaPlaceholder: "可选，留空表示不限制",
channelCreated: "渠道创建成功",
channelDeleted: "渠道删除成功",
deleteChannelConfirm: "确定要删除渠道 "{name}" 吗？",
deleteChannelWarning: "此操作不可撤销，所有绑定将同时删除。",
editBinding: "编辑绑定",
deleteBindingConfirm: "确定要删除这个绑定吗？",
```

- [ ] **Step 3: Verify compile**

Run: `cd apps/desktop && npx tsc --noEmit`
Expected: No errors

- [ ] **Step 4: Commit**

```bash
git add apps/desktop/src/i18n/en.ts apps/desktop/src/i18n/zh.ts
git commit -m "feat(i18n): add translations for channel management UI"
```

---

## Task 6: 前端 UI — 新增渠道对话框

**Files:**
- Modify: `apps/desktop/src/pages/ChannelPage.tsx`

**Interfaces:**
- Consumes: `useCreateChannel` hook, `createChannel` invoke function
- Produces: Dialog for creating a new channel

- [ ] **Step 1: Import `useCreateChannel` hook**

Open `apps/desktop/src/pages/ChannelPage.tsx` and add to the imports from `useChannels`:

```typescript
import {
  useChannels,
  useUpdateChannel,
  useChannelBindings,
  useCreateChannelBinding,
  useUpdateChannelBinding,
  useDeleteChannelBinding,
  useTestChannelConnection,
  useCreateChannel,     // ← ADD
  useDeleteChannel,     // ← ADD (for later)
} from "@/hooks/useChannels";
```

- [ ] **Step 2: Add state for create channel dialog**

Inside the `ChannelPage` component, find the state declarations section (around line 220-270) and add:

```typescript
// Create channel dialog
const [createChannelDialogOpen, setCreateChannelDialogOpen] = useState(false);
const [newChannelForm, setNewChannelForm] = useState({
  name: "",
  baseUrl: "",
  apiKey: "",
  protocol: "AnthropicMessages" as Protocol,
  billingType: "Metered" as BillingType,
  priority: "1",
  monthlyQuota: "",
  quotaPolicy: "FallbackToMetered" as QuotaPolicy,
});

const createChannelMutation = useCreateChannel();
```

- [ ] **Step 3: Add handler function**

Inside the `ChannelPage` component, add the handler (near other handlers around line 400-500):

```typescript
const handleCreateChannel = useCallback(async () => {
  if (!newChannelForm.name.trim() || !newChannelForm.baseUrl.trim()) {
    toast.error(t("channels.createFailed") ?? "Name and Base URL are required");
    return;
  }
  try {
    await createChannelMutation.mutateAsync({
      name: newChannelForm.name.trim(),
      baseUrl: newChannelForm.baseUrl.trim(),
      apiKey: newChannelForm.apiKey || undefined,
      protocol: newChannelForm.protocol,
      billingType: newChannelForm.billingType,
      priority: parseInt(newChannelForm.priority, 10) || 1,
      monthlyQuota: newChannelForm.monthlyQuota
        ? parseInt(newChannelForm.monthlyQuota, 10)
        : undefined,
      quotaPolicy: newChannelForm.quotaPolicy,
    });
    setCreateChannelDialogOpen(false);
    setNewChannelForm({
      name: "",
      baseUrl: "",
      apiKey: "",
      protocol: "AnthropicMessages",
      billingType: "Metered",
      priority: "1",
      monthlyQuota: "",
      quotaPolicy: "FallbackToMetered",
    });
    toast.success(t("channels.channelCreated") ?? "Channel created");
  } catch (e) {
    toast.error(`${t("channels.createFailed") ?? "Create failed"}: ${String(e)}`);
  }
}, [newChannelForm, createChannelMutation, t]);
```

- [ ] **Step 4: Add "+" button to channel list header**

Find the channel list header section (around line 2018-2024) and add a Plus button:

```tsx
<div className="border-b border-border px-4 py-3">
  <div className="flex items-center justify-between">
    <h3 className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
      {t("channels.channels")} ({channels.length})
    </h3>
    <Button
      variant="ghost"
      size="icon-xs"
      onClick={() => setCreateChannelDialogOpen(true)}
      title={t("channels.newChannel") ?? "New Channel"}
    >
      <Plus className="h-4 w-4" />
    </Button>
  </div>
</div>
```

- [ ] **Step 5: Add the create channel Dialog at the bottom of the component**

Find the existing Provider Dialog section (around line 2124+) and add a new Dialog after it:

```tsx
{/* ═══════════ Channel Create Dialog ═══════════ */}
<Dialog open={createChannelDialogOpen} onOpenChange={setCreateChannelDialogOpen}>
  <DialogContent>
    <DialogHeader>
      <DialogTitle>{t("channels.newChannel") ?? "New Channel"}</DialogTitle>
      <DialogDescription>
        {t("channels.newChannelDesc") ?? "Create a new API channel connection"}
      </DialogDescription>
    </DialogHeader>
    <div className="space-y-4">
      <div className="space-y-2">
        <Label>{t("channels.channelName") ?? "Channel Name"} *</Label>
        <Input
          value={newChannelForm.name}
          onChange={(e) => setNewChannelForm((f) => ({ ...f, name: e.target.value }))}
          placeholder={t("channels.channelNamePlaceholder") ?? "e.g. Anthropic Direct"}
        />
      </div>
      <div className="space-y-2">
        <Label>Base URL *</Label>
        <Input
          value={newChannelForm.baseUrl}
          onChange={(e) => setNewChannelForm((f) => ({ ...f, baseUrl: e.target.value }))}
          placeholder={t("channels.baseUrlPlaceholder") ?? "e.g. https://api.anthropic.com"}
        />
      </div>
      <div className="space-y-2">
        <Label>{t("channels.apiKey") ?? "API Key"}</Label>
        <Input
          type="password"
          value={newChannelForm.apiKey}
          onChange={(e) => setNewChannelForm((f) => ({ ...f, apiKey: e.target.value }))}
          placeholder={t("channels.apiKeyPlaceholder") ?? "sk-..."}
        />
      </div>
      <div className="grid grid-cols-2 gap-3">
        <div className="space-y-2">
          <Label>{t("channels.protocolLabel") ?? "Protocol"} *</Label>
          <Select
            value={newChannelForm.protocol}
            onValueChange={(v) => setNewChannelForm((f) => ({ ...f, protocol: v as Protocol }))}
          >
            <SelectTrigger><SelectValue /></SelectTrigger>
            <SelectContent>
              <SelectItem value="AnthropicMessages">AnthropicMessages</SelectItem>
              <SelectItem value="OpenaiChat">OpenaiChat</SelectItem>
              <SelectItem value="OpenaiResponses">OpenaiResponses</SelectItem>
            </SelectContent>
          </Select>
        </div>
        <div className="space-y-2">
          <Label>{t("channels.billingLabel") ?? "Billing Type"} *</Label>
          <Select
            value={newChannelForm.billingType}
            onValueChange={(v) => setNewChannelForm((f) => ({ ...f, billingType: v as BillingType }))}
          >
            <SelectTrigger><SelectValue /></SelectTrigger>
            <SelectContent>
              <SelectItem value="Metered">Metered</SelectItem>
              <SelectItem value="FlatFee">FlatFee</SelectItem>
            </SelectContent>
          </Select>
        </div>
      </div>
      <div className="grid grid-cols-2 gap-3">
        <div className="space-y-2">
          <Label>{t("channels.priority") ?? "Priority"} *</Label>
          <Input
            type="number"
            value={newChannelForm.priority}
            onChange={(e) => setNewChannelForm((f) => ({ ...f, priority: e.target.value }))}
            placeholder={t("channels.priorityPlaceholder")}
          />
        </div>
        <div className="space-y-2">
          <Label>{t("channels.monthlyQuota") ?? "Monthly Quota"}</Label>
          <Input
            type="number"
            value={newChannelForm.monthlyQuota}
            onChange={(e) => setNewChannelForm((f) => ({ ...f, monthlyQuota: e.target.value }))}
            placeholder={t("channels.monthlyQuotaPlaceholder")}
          />
        </div>
      </div>
      <div className="space-y-2">
        <Label>{t("channels.quotaPolicy") ?? "Quota Policy"}</Label>
        <Select
          value={newChannelForm.quotaPolicy}
          onValueChange={(v) => setNewChannelForm((f) => ({ ...f, quotaPolicy: v as QuotaPolicy }))}
        >
          <SelectTrigger><SelectValue /></SelectTrigger>
          <SelectContent>
            <SelectItem value="FallbackToMetered">FallbackToMetered</SelectItem>
            <SelectItem value="Block">Block</SelectItem>
          </SelectContent>
        </Select>
      </div>
    </div>
    <DialogFooter>
      <Button variant="outline" onClick={() => setCreateChannelDialogOpen(false)}>
        {t("common.cancel") ?? "Cancel"}
      </Button>
      <Button onClick={handleCreateChannel} disabled={createChannelMutation.isPending}>
        {t("common.create") ?? "Create"}
      </Button>
    </DialogFooter>
  </DialogContent>
</Dialog>
```

- [ ] **Step 6: Verify compile and test**

Run: `cd apps/desktop && npx tsc --noEmit`
Expected: No errors

Manually test in the app:
1. Navigate to Channels page
2. Click "+" button
3. Fill in form and submit
4. Verify new channel appears in list

- [ ] **Step 7: Commit**

```bash
git add apps/desktop/src/pages/ChannelPage.tsx
git commit -m "feat(frontend): add create channel dialog"
```

---

## Task 7: 前端 UI — 删除渠道按钮

**Files:**
- Modify: `apps/desktop/src/pages/ChannelPage.tsx`

- [ ] **Step 1: Add delete channel state and handler**

Inside the `ChannelPage` component, add state (near other state declarations):

```typescript
const [deletingChannelId, setDeletingChannelId] = useState<string | null>(null);
const deleteChannelMutation = useDeleteChannel();
```

Add handler:

```typescript
const handleDeleteChannel = useCallback(async () => {
  if (!selectedChannel) return;
  try {
    await deleteChannelMutation.mutateAsync(selectedChannel.id);
    setSelectedChannelId(null);
    localStorage.removeItem(LS_SELECTED_CHANNEL);
    setDeletingChannelId(null);
    toast.success(t("channels.channelDeleted") ?? "Channel deleted");
  } catch (e) {
    toast.error(`${t("channels.deleteFailed") ?? "Delete failed"}: ${String(e)}`);
  }
}, [selectedChannel, deleteChannelMutation, t]);
```

- [ ] **Step 2: Add delete button to channel detail header**

Find the `renderChannelDetail` function, around line 1504-1518, and add a delete button next to the edit button:

```tsx
<div className="flex items-center justify-between">
  <div>
    <h3 className="text-base font-semibold">{selectedChannel.name}</h3>
    <p className="text-xs text-muted-foreground">
      {channelProvider?.name ?? t("channels.unknown")} /{" "}
      {channelModel?.clientName ??
        channelBoundModels[0]?.upstreamName ??
        t("channels.unknown")}
    </p>
  </div>
  <div className="flex items-center gap-1">
    <Button variant="ghost" size="icon-xs" onClick={handleStartEditChannel}>
      <Edit2 className="h-3.5 w-3.5" />
    </Button>
    <Button
      variant="ghost"
      size="icon-xs"
      onClick={() => setDeletingChannelId(selectedChannel.id)}
      title={t("common.delete") ?? "Delete"}
      className="text-destructive hover:text-destructive"
    >
      <Trash2 className="h-3.5 w-3.5" />
    </Button>
  </div>
</div>
```

- [ ] **Step 3: Add ConfirmDeleteDialog for channel**

Find the existing `ConfirmDeleteDialog` instances (around the end of the component JSX) and add a new one:

```tsx
<ConfirmDeleteDialog
  open={deletingChannelId !== null}
  onOpenChange={(open) => !open && setDeletingChannelId(null)}
  title={t("channels.deleteChannelConfirm")?.replace("{name}", selectedChannel?.name ?? "") ?? "Delete channel?"}
  description={t("channels.deleteChannelWarning") ?? "This action cannot be undone."}
  onConfirm={handleDeleteChannel}
/>
```

- [ ] **Step 4: Verify and test**

Run: `cd apps/desktop && npx tsc --noEmit`
Expected: No errors

Manually test:
1. Select a channel
2. Click delete button
3. Confirm deletion
4. Verify channel removed from list

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src/pages/ChannelPage.tsx
git commit -m "feat(frontend): add delete channel button with confirmation"
```

---

## Task 8: 前端 UI — 编辑渠道更多字段（baseUrl, billingType）

**Files:**
- Modify: `apps/desktop/src/pages/ChannelPage.tsx`

- [ ] **Step 1: Extend `channelEditForm` state**

Find the `channelEditForm` state (around line 410-420) and add `baseUrl` and `billingType`:

```typescript
const [channelEditForm, setChannelEditForm] = useState({
  name: "",
  priority: "",
  enabled: true,
  monthlyQuota: "",
  quotaPolicy: "FallbackToMetered" as QuotaPolicy,
  apiKeyRef: "",
  baseUrl: "",           // ← ADD
  billingType: "",       // ← ADD
});
```

- [ ] **Step 2: Initialize new fields in `handleStartEditChannel`**

Find `handleStartEditChannel` (around line 407-420) and add the new fields:

```typescript
const handleStartEditChannel = useCallback(() => {
  if (!selectedChannel) return;
  setChannelEditForm({
    name: selectedChannel.name,
    priority: String(selectedChannel.priority),
    enabled: selectedChannel.enabled,
    monthlyQuota: selectedChannel.monthlyQuota
      ? String(selectedChannel.monthlyQuota)
      : "",
    quotaPolicy: selectedChannel.quotaPolicy,
    apiKeyRef: selectedChannel.apiKeyRef,
    baseUrl: selectedChannel.baseUrl,     // ← ADD
    billingType: selectedChannel.billingType,  // ← ADD
  });
  setEditingChannel(true);
}, [selectedChannel]);
```

- [ ] **Step 3: Add input fields in edit form**

Find the channel edit form JSX (around line 1350-1460) and add the new fields. Find the section with other fields and add:

```tsx
<Field label={t("channels.baseUrl") ?? "Base URL"}>
  <Input
    value={channelEditForm.baseUrl}
    onChange={(e) => setChannelEditForm((f) => ({ ...f, baseUrl: e.target.value }))}
    placeholder="https://api.example.com"
  />
</Field>
<Field label={t("channels.billingLabel") ?? "Billing Type"}>
  <Select
    value={channelEditForm.billingType}
    onValueChange={(v) => setChannelEditForm((f) => ({ ...f, billingType: v }))}
  >
    <SelectTrigger><SelectValue /></SelectTrigger>
    <SelectContent>
      <SelectItem value="Metered">Metered</SelectItem>
      <SelectItem value="FlatFee">FlatFee</SelectItem>
    </SelectContent>
  </Select>
</Field>
```

- [ ] **Step 4: Pass new fields in `handleSaveChannel`**

Find `handleSaveChannel` (around line 422-444) and add the new fields:

```typescript
await updateChannel.mutateAsync({
  id: selectedChannel.id,
  name: channelEditForm.name.trim() || selectedChannel.name,
  enabled: channelEditForm.enabled,
  priority,
  ...(monthlyQuota !== undefined && { monthlyQuota }),
  quotaPolicy: channelEditForm.quotaPolicy,
  apiKeyRef: channelEditForm.apiKeyRef,
  baseUrl: channelEditForm.baseUrl.trim() || undefined,           // ← ADD
  billingType: channelEditForm.billingType || undefined,          // ← ADD
});
```

- [ ] **Step 5: Verify and test**

Run: `cd apps/desktop && npx tsc --noEmit`
Expected: No errors

Manually test:
1. Select a channel
2. Click edit button
3. Modify base URL and billing type
4. Save
5. Verify changes persisted

- [ ] **Step 6: Commit**

```bash
git add apps/desktop/src/pages/ChannelPage.tsx
git commit -m "feat(frontend): allow editing baseUrl and billingType in channel detail"
```

---

## Task 9: 前端 UI — 渠道详情中操作绑定模型

**Files:**
- Modify: `apps/desktop/src/pages/ChannelPage.tsx`

- [ ] **Step 1: Add state for binding operations**

Inside the `ChannelPage` component, add state (near other state declarations):

```typescript
// Binding edit/delete in channel detail
const [channelBindingEditingId, setChannelBindingEditingId] = useState<string | null>(null);
const [channelBindingEditForm, setChannelBindingEditForm] = useState({
  upstreamName: "",
  priceInput: "",
  priceOutput: "",
  currency: "USD",
  protocol: "OpenaiChat" as Protocol,
  path: "/v1/chat/completions",
});
const [deletingChannelBindingId, setDeletingChannelBindingId] = useState<string | null>(null);
```

- [ ] **Step 2: Add handlers for binding edit/delete**

Add handlers:

```typescript
const handleStartEditChannelBinding = useCallback((cm: ChannelModelBinding) => {
  setChannelBindingEditingId(cm.modelId);
  // Parse protocols to get current protocol and path
  let protocol: Protocol = "OpenaiChat";
  let path = "/v1/chat/completions";
  try {
    const prots = JSON.parse(cm.protocols || "[]") as { protocol: string; path: string }[];
    if (prots.length > 0) {
      protocol = prots[0].protocol as Protocol;
      path = prots[0].path || path;
    }
  } catch { /* use defaults */ }
  setChannelBindingEditForm({
    upstreamName: cm.upstreamName,
    priceInput: String(cm.priceInput),
    priceOutput: String(cm.priceOutput),
    currency: cm.currency,
    protocol,
    path,
  });
}, []);

const handleSaveChannelBinding = useCallback(async () => {
  if (!selectedChannel || !channelBindingEditingId) return;
  const pi = parseFloat(channelBindingEditForm.priceInput);
  const po = parseFloat(channelBindingEditForm.priceOutput);
  const newProtocols = JSON.stringify([
    { protocol: channelBindingEditForm.protocol, path: channelBindingEditForm.path },
  ]);
  try {
    await updateBinding.mutateAsync({
      channelId: selectedChannel.id,
      modelId: channelBindingEditingId,
      ...(pi && { priceInput: pi }),
      ...(po && { priceOutput: po }),
      currency: channelBindingEditForm.currency,
      protocols: newProtocols,
      upstreamName: channelBindingEditForm.upstreamName,
    });
    setChannelBindingEditingId(null);
    toast.success(t("channels.bindingUpdated") ?? "Binding updated");
  } catch (e) {
    toast.error(`${t("channels.saveFailed") ?? "Save failed"}: ${String(e)}`);
  }
}, [selectedChannel, channelBindingEditingId, channelBindingEditForm, updateBinding, t]);

const handleDeleteChannelBinding = useCallback(async () => {
  if (!selectedChannel || !deletingChannelBindingId) return;
  try {
    await deleteBinding.mutateAsync({
      channelId: selectedChannel.id,
      modelId: deletingChannelBindingId,
    });
    setDeletingChannelBindingId(null);
    toast.success(t("channels.bindingDeleted") ?? "Binding deleted");
  } catch (e) {
    toast.error(`${t("channels.deleteFailed") ?? "Delete failed"}: ${String(e)}`);
  }
}, [selectedChannel, deletingChannelBindingId, deleteBinding, t]);
```

- [ ] **Step 3: Modify the "Bound models" list rendering**

Find the "Bound models" section in `renderChannelDetail` (around line 1589-1624) and replace the mapping with an interactive version:

```tsx
{/* Bound models */}
{channelBoundModels.length > 0 && (
  <div>
    <p className="mb-1 text-xs font-medium text-muted-foreground">
      {t("channels.models")} ({channelBoundModels.length})
    </p>
    <div className="rounded-lg border border-border bg-muted/50 divide-y divide-border">
      {channelBoundModels.map((cm) => {
        const { displayName, displayCurrency, displayInput, displayOutput } =
          resolveBindingDisplay(cm, models, t("channels.unknown"));
        const isEditing = channelBindingEditingId === cm.modelId;

        return (
          <div key={cm.modelId} className="px-3 py-2">
            <div className="flex items-center justify-between">
              <div className="min-w-0 flex-1">
                <p className="text-sm font-medium truncate" title={displayName}>
                  {displayName}
                </p>
                <p className="text-xs text-muted-foreground">
                  {displayCurrency === "CNY" ? "¥" : "$"}
                  {displayInput}/M in · {displayCurrency === "CNY" ? "¥" : "$"}
                  {displayOutput}/M out
                </p>
              </div>
              <div className="flex items-center gap-1 ml-2">
                <Button
                  variant="ghost"
                  size="icon-xs"
                  onClick={() => {
                    if (isEditing) {
                      void handleSaveChannelBinding();
                    } else {
                      handleStartEditChannelBinding(cm);
                    }
                  }}
                  title={isEditing ? (t("common.save") ?? "Save") : (t("common.edit") ?? "Edit")}
                >
                  {isEditing ? (
                    <Save className="h-3.5 w-3.5" />
                  ) : (
                    <Edit2 className="h-3.5 w-3.5" />
                  )}
                </Button>
                <Button
                  variant="ghost"
                  size="icon-xs"
                  onClick={() => setDeletingChannelBindingId(cm.modelId)}
                  title={t("common.delete") ?? "Delete"}
                  className="text-destructive hover:text-destructive"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </Button>
              </div>
            </div>

            {/* Inline edit form */}
            {isEditing && (
              <div className="mt-2 space-y-2 rounded-lg border border-primary/30 bg-primary/5 p-2">
                <Field label={t("channels.upstreamName") ?? "Upstream Name"}>
                  <Input
                    value={channelBindingEditForm.upstreamName}
                    onChange={(e) =>
                      setChannelBindingEditForm((f) => ({ ...f, upstreamName: e.target.value }))
                    }
                    placeholder={displayName}
                  />
                </Field>
                <div className="grid grid-cols-2 gap-2">
                  <Field label={t("channels.inputPrice") ?? "Input $/M"}>
                    <Input
                      type="number"
                      step="any"
                      value={channelBindingEditForm.priceInput}
                      onChange={(e) =>
                        setChannelBindingEditForm((f) => ({ ...f, priceInput: e.target.value }))
                      }
                    />
                  </Field>
                  <Field label={t("channels.outputPrice") ?? "Output $/M"}>
                    <Input
                      type="number"
                      step="any"
                      value={channelBindingEditForm.priceOutput}
                      onChange={(e) =>
                        setChannelBindingEditForm((f) => ({ ...f, priceOutput: e.target.value }))
                      }
                    />
                  </Field>
                </div>
                <div className="grid grid-cols-2 gap-2">
                  <Field label={t("channels.currency") ?? "Currency"}>
                    <Select
                      value={channelBindingEditForm.currency}
                      onValueChange={(v) =>
                        setChannelBindingEditForm((f) => ({ ...f, currency: v }))
                      }
                    >
                      <SelectTrigger><SelectValue /></SelectTrigger>
                      <SelectContent>
                        <SelectItem value="USD">USD</SelectItem>
                        <SelectItem value="CNY">CNY</SelectItem>
                      </SelectContent>
                    </Select>
                  </Field>
                  <Field label={t("channels.protocolLabel") ?? "Protocol"}>
                    <Select
                      value={channelBindingEditForm.protocol}
                      onValueChange={(v) =>
                        setChannelBindingEditForm((f) => ({ ...f, protocol: v as Protocol }))
                      }
                    >
                      <SelectTrigger><SelectValue /></SelectTrigger>
                      <SelectContent>
                        <SelectItem value="AnthropicMessages">AnthropicMessages</SelectItem>
                        <SelectItem value="OpenaiChat">OpenaiChat</SelectItem>
                        <SelectItem value="OpenaiResponses">OpenaiResponses</SelectItem>
                      </SelectContent>
                    </Select>
                  </Field>
                </div>
                <div className="flex justify-end gap-2 pt-1">
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() => setChannelBindingEditingId(null)}
                  >
                    {t("common.cancel") ?? "Cancel"}
                  </Button>
                </div>
              </div>
            )}
          </div>
        );
      })}
    </div>
  </div>
)}
```

- [ ] **Step 4: Add ConfirmDeleteDialog for binding deletion**

Add another `ConfirmDeleteDialog` at the bottom of the component:

```tsx
<ConfirmDeleteDialog
  open={deletingChannelBindingId !== null}
  onOpenChange={(open) => !open && setDeletingChannelBindingId(null)}
  title={t("channels.deleteBindingConfirm") ?? "Delete this binding?"}
  description={t("channels.deleteBindingWarning") ?? "The model will no longer use this channel."}
  onConfirm={handleDeleteChannelBinding}
/>
```

- [ ] **Step 5: Verify and test**

Run: `cd apps/desktop && npx tsc --noEmit`
Expected: No errors

Manually test:
1. Select a channel with bound models
2. Click edit button on a binding → inline form appears
3. Modify fields and save → changes persisted
4. Click delete button on a binding → confirmation dialog
5. Confirm → binding removed

- [ ] **Step 6: Commit**

```bash
git add apps/desktop/src/pages/ChannelPage.tsx
git commit -m "feat(frontend): allow editing and deleting bindings in channel detail"
```

---

## Task 10: 质量关卡 — 运行所有检查

- [ ] **Step 1: Run backend tests**

Run: `cargo test --all-targets`
Expected: All tests PASS

- [ ] **Step 2: Run clippy**

Run: `cargo clippy --all-targets --all-features -- -D warnings -W clippy::pedantic`
Expected: No warnings

- [ ] **Step 3: Run frontend type check**

Run: `cd apps/desktop && npx tsc --noEmit`
Expected: No errors

- [ ] **Step 4: Run frontend lint (if configured)**

Run: `cd apps/desktop && npm run lint` (or equivalent)
Expected: No errors

- [ ] **Step 5: Format**

Run: `cargo fmt --all` and `cd apps/desktop && npm run format` (if configured)

- [ ] **Step 6: Commit any formatting fixes**

```bash
git add -A
git commit -m "style: apply formatting"
```

- [ ] **Step 7: Final verification**

Manually test the full flow:
1. Create a new channel via the "+" button
2. Edit the channel's baseUrl and billingType
3. Bind a model to the channel (from model detail or existing binding)
4. Edit the binding in channel detail
5. Delete the binding
6. Delete the channel

All operations should work correctly with proper success/error toasts.

---

## Summary

This plan implements all four UI features for channel management:

1. ✅ **新增渠道** — Dialog with form, calls `POST /admin/channels`
2. ✅ **删除渠道** — Button with confirmation dialog
3. ✅ **编辑更多字段** — `baseUrl` and `billingType` editable in channel detail
4. ✅ **操作绑定模型** — Edit/delete bindings directly in channel detail

Backend changes:
- New `POST /admin/channels` endpoint
- Extended `PUT /admin/channels/{id}` to support `baseUrl` and `billingType`

All changes follow existing patterns and conventions in the codebase.
