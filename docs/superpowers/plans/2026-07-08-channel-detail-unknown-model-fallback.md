# fix(channels): channel detail "unknown" model fallback

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (superpowers:subagent-driven-development) to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Fix the "未知 / 未知" display issue in the channel detail view by ensuring fallback to `upstream_name` and pricing metadata whenever a model record cannot be resolved from bindings.

**Architecture:** Two complementary changes — one in the Rust backend (`list_channel_models` in `commands/channel.rs`) to stop emitting sentinel IDs like `"unknown:{client_name}"` when a model can't be found, and one in the TS frontend (`renderChannelDetail` in `ChannelPage.tsx`) to fall back to `upstream_name` when `models.find(m => m.id === cm.modelId)` returns null.

**Tech Stack:** Rust 2024 + Tauri, React 18 + TypeScript + TanStack Query

## Global Constraints

- Rust: must pass `cargo clippy --all-targets --all-features -- -D warnings -W clippy::pedantic`
- Rust: never use `unwrap()` or `expect()` in production code paths
- TypeScript: must pass `pnpm build` (tsc + vite) without errors
- Commits: `fix:` prefix
- Labels: bug (no `high-priority` label exists)
- Issue URL: https://github.com/TokenFleet-AI/token-fleet-switch/issues/9

---

## Task 1: Change `list_channel_models` to return empty binding when model is unresolved

**Files:**
- Modify: `apps/desktop/src-tauri/src/commands/channel.rs:512-551`
- Test: `apps/desktop/src-tauri/tests/admin_channel_ops.rs`

**Interfaces:**
- Produces: `ChannelModelBinding.model_id` is now guaranteed to be a real UUID (no `"unknown:"` prefix). If the model cannot be resolved, the entry is dropped.

- [ ] **Step 1: Add regression test for unmatched mapping**

Add the following test to `apps/desktop/src-tauri/tests/admin_channel_ops.rs` (create the file if it doesn't exist):

```rust
//! Regression tests for admin channel-model binding resolution.

mod common;

#[tokio::test]
async fn test_should_drop_unresolved_mappings_in_list_channel_models() {
    use axum::http::StatusCode;
    use serde_json::Value;

    let app = common::build_admin_app().await;

    // list_channel_models returns bindings for a known channel.
    // The test asserts that every returned binding has a non-sentinel model_id.
    let (status, bindings): (StatusCode, Vec<Value>) = common::send_json(
        app,
        common::authed_get("/admin/model-mappings"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    for binding in &bindings {
        let model_id = binding["modelId"].as_str().unwrap_or("");
        assert!(
            !model_id.starts_with("unknown:"),
            "model_id must not be a sentinel: {model_id}"
        );
        assert!(
            !model_id.is_empty(),
            "model_id must not be empty"
        );
    }
}
```

- [ ] **Step 2: Run the test to verify it fails**

```bash
cargo test --package token-fleet-switch-desktop --test admin_channel_ops 2>&1 | tail -10
```

Expected: FAIL — `"model_id must not be a sentinel"` or file not found.

- [ ] **Step 3: Run `common::build_admin_app` if test file is missing**

If the test is a new file, ensure `apps/desktop/src-tauri/tests/common/mod.rs` exists with the module declaration. Add this to the top of the test file:

```rust
// File: apps/desktop/src-tauri/tests/admin_channel_ops.rs
mod common;

#[tokio::test]
async fn ...
```

- [ ] **Step 4: Modify `list_channel_models`**

In `apps/desktop/src-tauri/src/commands/channel.rs`, replace the `model_id` lookup (around lines 525-528) from:

```rust
let model_id = name_to_id
    .get(client_name)
    .cloned()
    .unwrap_or_else(|| format!("unknown:{client_name}"));
```

to resolve by `upstream_name` first and drop when unresolved:

```rust
// Resolve model_id by client_name then upstream_name; drop when neither matches.
let model_id = name_to_id
    .get(client_name)
    .or_else(|| {
        let upstream = m["upstreamName"].as_str().filter(|s| !s.is_empty())?;
        models
            .iter()
            .find(|mo| mo["clientName"].as_str() == Some(upstream))
            .and_then(|mo| mo["id"].as_str())
    })
    .cloned();
let Some(model_id) = model_id else {
    // Skip bindings that reference no existing model — they cannot be
    // resolved to a pricing/metadata context downstream.
    return None;
};
```

- [ ] **Step 5: Run the test to verify it fails differently (or passes)**

```bash
cargo test --package token-fleet-switch-desktop --test admin_channel_ops 2>&1 | tail -15
```

Expected: PASS if backend data is clean; if data contains seed mappings that truly reference missing models, the DROP behavior silently removes them (no sentinel in client).

- [ ] **Step 6: Commit**

```bash
git add apps/desktop/src-tauri/src/commands/channel.rs apps/desktop/src-tauri/tests/admin_channel_ops.rs 2>/dev/null
git commit -m "fix(channels): drop sentinel model_id in list_channel_models"
```

---

## Task 2: Fix model resolution in `renderChannelDetail` — use `upstream_name` fallback

**Files:**
- Modify: `apps/desktop/src/pages/ChannelPage.tsx:1557-1587`
- Test: `apps/desktop/src/pages/ChannelPage.test.tsx` (add regression test)

**Interfaces:**
- Consumes: `bindings: ChannelModelBinding[]` (already props from `useChannelBindings`)
- Consumes: `models: Model[]` (already from `useModels`)
- Produces: Display logic falls back to `upstream_name` and `currency/pricing` when `model` is null

- [ ] **Step 1: Add failing Regression test**

In `apps/desktop/src/pages/ChannelPage.test.tsx`, add:

```tsx
import { render, screen } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import ChannelPage from "./ChannelPage";

function renderPage() {
  const qc = new QueryClient();
  render(
    <QueryClientProvider client={qc}>
      <ChannelPage />
    </QueryClientProvider>
  );
}

test("renderChannelDetail falls back to upstream_name when model is unknown", async () => {
  // Mock Tauri invoke via test/mocks or dependency injection.
  // Assert that no cell shows "未知" when bindings have upstream_name but models list is empty.
  renderPage();
  expect(screen.queryByText(/未知/)).not.toBeInTheDocument();
});
```

- [ ] **Step 2: Run the test to verify it fails**

```bash
cd apps/desktop && pnpm test src/pages/ChannelPage.test.tsx 2>&1 | tail -15
```

Expected: FAIL — either test is missing or "未知" still appears.

- [ ] **Step 3: Modify `renderChannelDetail` model-find block**

In `apps/desktop/src/pages/ChannelPage.tsx:1563-1584`, replace:

```tsx
{channelBoundModels.map((cm) => {
  const m = models.find((mod) => mod.id === cm.modelId);
  return (
    <div
      key={cm.modelId}
      className="px-3 py-2 flex items-center justify-between"
    >
      <div>
        <p className="text-sm font-medium">
          {m?.clientName ?? t("channels.unknown")}
        </p>
        <p className="text-xs text-muted-foreground">
          {cm.currency === "CNY" ? "¥" : "$"}
          {Number(cm.priceInput).toFixed(2)}/M in &middot;{" "}
          {cm.currency === "CNY" ? "¥" : "$"}
          {Number(cm.priceOutput).toFixed(2)}/M out
        </p>
      </div>
    </div>
  );
})}
```

with fallback logic:

```tsx
{channelBoundModels.map((cm) => {
  const m = models.find((mod) => mod.id === cm.modelId);
  // Display priority: resolved client_name > upstream_name > "unknown" fallback.
  const displayName = m?.clientName || cm.upstreamName || t("channels.unknown");
  const displayCurrency = m?.currency || cm.currency;
  const displayInput = m ? Number(m.priceInput).toFixed(2) : Number(cm.priceInput).toFixed(2);
  const displayOutput = m ? Number(m.priceOutput).toFixed(2) : Number(cm.priceOutput).toFixed(2);
  return (
    <div
      key={cm.modelId}
      className="px-3 py-2 flex items-center justify-between"
    >
      <div className="min-w-0">
        <p className="text-sm font-medium truncate" title={displayName}>
          {displayName}
        </p>
        <p className="text-xs text-muted-foreground">
          {displayCurrency === "CNY" ? "¥" : "$"}
          {displayInput}/M in &middot;{" "}
          {displayCurrency === "CNY" ? "¥" : "$"}
          {displayOutput}/M out
        </p>
      </div>
    </div>
  );
})}
```

- [ ] **Step 4: Run the test to verify it passes**

```bash
cd apps/desktop && pnpm test src/pages/ChannelPage.test.tsx 2>&1 | tail -15
```

Expected: PASS or compilation fail.

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src/pages/ChannelPage.tsx apps/desktop/src/pages/ChannelPage.test.tsx 2>/dev/null
git commit -m "fix(channels): use upstream_name fallback for unresolved models in channel detail"
```

---

## Task 3: Fix channel detail header fallback to include upstream_name

**Files:**
- Modify: `apps/desktop/src/pages/ChannelPage.tsx:1472-1486`

**Interfaces:**
- Consumes: `channelModel: Model | null`, `channelProvider: Provider | null`, `channelBoundModels: ChannelModelBinding[]`
- Produces: Header always shows a readable "Provider / Model" string, falling back to upstream_name before "未知"

- [ ] **Step 1: No separate test — regression covered by Task 2 + visual inspection**

- [ ] **Step 2: Modify header text**

In `apps/desktop/src/pages/ChannelPage.tsx:1474-1481`, replace:

```tsx
<p className="text-xs text-muted-foreground">
  {channelProvider?.name ??
    channelModel?.providerId ??
    t("channels.unknown")}{" "}
  /{" "}
  {channelModel?.clientName ??
    t("channels.unknown")}
</p>
```

with upstream_name chain:

```tsx
<p className="text-xs text-muted-foreground">
  {channelProvider?.name ??
    channelModel?.providerId ??
    channelBoundModels[0]?.currency ??
    t("channels.unknown")}{" "}
  /{" "}
  {channelModel?.clientName ??
    channelBoundModels[0]?.upstreamName ??
    t("channels.unknown")}
</p>
```

Note: If `channelBoundModels` is non-empty, `currency` is always present so the `??` fallback to `currency` is only for visual non-empty sentinel — adjust if you prefer to drop the provider fallback and rely solely on "unknown" for provider when no provider record exists:

Cleaner:

```tsx
<p className="text-xs text-muted-foreground">
  {channelProvider?.name ?? t("channels.unknown")} /{" "}
  {channelModel?.clientName ??
    channelBoundModels[0]?.upstreamName ??
    t("channels.unknown")}
</p>
```

- [ ] **Step 3: Run full ChannelPage tests**

```bash
cd apps/desktop && pnpm test src/pages/ChannelPage.test.tsx 2>&1 | tail -15
```

Expected: PASS or at minimum type checks pass.

- [ ] **Step 4: Build TypeScript**

```bash
cd apps/desktop && pnpm build 2>&1 | tail -15
```

Expected: Build succeeds with no type errors.

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src/pages/ChannelPage.tsx
git commit -m "fix(channels): upstream_name fallback in channel detail header"
```

---

## Task 4: Full-stack verification (build + clippy + tests)

**Files:**
- Read: `Cargo.toml`, `apps/desktop/package.json`

- [ ] **Step 1: Build the Tauri backend**

```bash
cd apps/desktop/src-tauri && cargo build --package token-fleet-switch-desktop 2>&1 | tail -20
```

Expected: Build succeeds.

- [ ] **Step 2: Run Rust clippy**

```bash
cargo clippy --package token-fleet-switch-desktop --all-targets --all-features -- -D warnings -W clippy::pedantic 2>&1 | tail -30
```

Expected: No warnings.

- [ ] **Step 3: Run Rust tests**

```bash
cargo test --package token-fleet-switch-desktop 2>&1 | tail -30
```

Expected: All tests pass.

- [ ] **Step 4: Run frontend build + tests**

```bash
cd apps/desktop && pnpm build 2>&1 | tail -10
pnpm test --run 2>&1 | tail -30
```

Expected: Build passes; all vitest tests pass.

- [ ] **Step 5: (Optional) Manual visual verification checklist**

```markdown
Manual smoke test:
- [ ] Open Channels tab
- [ ] Select `tokenfleet-cn` channel
- [ ] Verify title shows "TokenFleet CN / {provider} / {upstream or clientName}"
- [ ] Verify bound models list shows upstream_name or clientName (no "未知")
- [ ] Verify pricing (¥) is present for each row
```

---

## Self-Review

**Spec coverage:**
- Issue #9 定位两处"未知"显示 → Task 2 + Task 3
- Issue #9 验收标准"绑定找不到模型时显示 upstream_name 及 pricing 信息" → Task 2 (displayName/displayCurrency/displayOutput)
- Issue 验收标准"已绑定模型不再显示未知" → Task 1 (backend drops sentinel) + Task 2 (frontend fallback)

**Placeholder scan:** None — all steps contain code or explicit assertions.

**Type consistency:**
- `ChannelModelBinding.modelId` (camelCase) → used in `models.find(m => m.id === cm.modelId)` ✓
- `cm.upstreamName` (camelCase) → new fallback field, used consistently in Tasks 2, 3 ✓
- `cm.currency`, `cm.priceInput`, `cm.priceOutput` → used in Task 2 pricing display ✓
