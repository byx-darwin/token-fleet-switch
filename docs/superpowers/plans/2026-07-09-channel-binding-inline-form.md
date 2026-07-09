# 渠道详情页模型绑定内联表单 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 在渠道详情面板添加内联表单创建模型绑定，支持 PerToken/Tiered 价格类型和缓存价格

**Architecture:** 扩展现有 `create_channel_model` 命令支持 `pricing_json` 参数，前端在 ChannelPage 的 renderChannelDetail 中添加内联表单组件

**Tech Stack:** React 18, TypeScript, shadcn/ui, TanStack Query, Tauri IPC, Rust

## Global Constraints

- Rust 2024 edition, pinned toolchain in `rust-toolchain.toml`
- No `unwrap()`/`expect()` in production code
- All public items require documentation
- Use `thiserror` for domain errors
- Follow existing code patterns in `apps/desktop/src/pages/ChannelPage.tsx`
- i18n texts in `apps/desktop/src/i18n/en.ts` and `zh.ts`

---

## Task 1: Extend create_channel_model Tauri Command

**Files:**
- Modify: `apps/desktop/src-tauri/src/commands/channel.rs:681-709`
- Modify: `apps/desktop/src-tauri/src/dtos.rs` (if needed)

**Interfaces:**
- Consumes: Existing `create_channel_model` command
- Produces: Extended command with `pricing_json: Option<String>` parameter

- [ ] **Step 1: Read current command implementation**

Run: `cat apps/desktop/src-tauri/src/commands/channel.rs | grep -A 30 "pub async fn create_channel_model"`

Expected: See current signature with channel_id, model_id, upstream_name, price_input, price_output, currency, protocols parameters.

- [ ] **Step 2: Add pricing_json parameter**

Edit `apps/desktop/src-tauri/src/commands/channel.rs`:

```rust
/// Creates a new channel-model binding via Admin API.
///
/// # Errors
///
/// Returns an error string if the Admin API operation fails or returns invalid JSON.
#[tauri::command(rename_all = "camelCase")]
pub async fn create_channel_model(
    channel_id: String,
    model_id: String,
    upstream_name: String,
    price_input: f64,
    price_output: f64,
    currency: String,
    protocols: String,
    pricing_json: Option<String>,  // <-- ADD THIS
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let url = format!("{}/admin/model-mappings", state.admin_base_url);
    let mut req_body = serde_json::json!({
        "channelId": channel_id,
        "modelId": model_id,
        "upstreamName": upstream_name,
        "priceInput": price_input,
        "priceOutput": price_output,
        "currency": currency,
        "protocols": protocols,
    });

    // Add pricing_json if provided
    if let Some(ref pricing) = pricing_json {
        if let serde_json::Value::Object(ref mut map) = req_body {
            map.insert("pricingJson".to_string(), serde_json::Value::String(pricing.clone()));
        }
    }

    let resp = state
        .http
        .post(&url)
        .header("x-admin-key", &state.active_admin_key())
        .json(&req_body)
        .send()
        .await
        .map_err(|e| format!("Admin API: {e}"))?;
    resp.json().await.map_err(|e| format!("JSON: {e}"))
}
```

- [ ] **Step 3: Verify compilation**

Run: `cd apps/desktop/src-tauri && cargo check`

Expected: Compilation succeeds with no errors.

- [ ] **Step 4: Commit**

```bash
git add apps/desktop/src-tauri/src/commands/channel.rs
git commit -m "feat(backend): extend create_channel_model with pricing_json parameter"
```

---

## Task 2: Extend Frontend createChannelModel Type

**Files:**
- Modify: `apps/desktop/src/invoke.ts:480-490`

**Interfaces:**
- Consumes: Backend command with pricing_json
- Produces: Extended TypeScript function signature

- [ ] **Step 1: Update invoke.ts**

Edit `apps/desktop/src/invoke.ts`:

```typescript
/** Create a new channel-model binding. */
export async function createChannelModel(input: {
  channelId: string;
  modelId: string;
  upstreamName: string;
  priceInput: number;
  priceOutput: number;
  currency: string;
  protocols: string;
  pricingJson?: string;  // <-- ADD THIS
}): Promise<ChannelModelBinding> {
  return invoke<ChannelModelBinding>("create_channel_model", input as Record<string, unknown>);
}
```

- [ ] **Step 2: Verify TypeScript compilation**

Run: `cd apps/desktop && pnpm tsc --noEmit`

Expected: No TypeScript errors.

- [ ] **Step 3: Commit**

```bash
git add apps/desktop/src/invoke.ts
git commit -m "feat(frontend): extend createChannelModel with pricingJson parameter"
```

---

## Task 3: Add i18n Texts

**Files:**
- Modify: `apps/desktop/src/i18n/en.ts`
- Modify: `apps/desktop/src/i18n/zh.ts`

**Interfaces:**
- Consumes: Existing i18n structure
- Produces: New translation keys for inline form

- [ ] **Step 1: Read existing channels section in en.ts**

Run: `grep -n "channels:" apps/desktop/src/i18n/en.ts | head -1`

Expected: Find the channels section line number.

- [ ] **Step 2: Add English translations**

Edit `apps/desktop/src/i18n/en.ts`, find the `channels` section and add:

```typescript
channels: {
  // ... existing keys ...

  // Inline binding form (NEW)
  selectModel: "Select Model",
  selectModelPlaceholder: "Choose a model...",
  pricingType: "Pricing Type",
  pricingPerToken: "Per Token",
  pricingTiered: "Tiered",
  cacheWritePrice: "Cache Write Price (per 1M tokens)",
  cacheReadPrice: "Cache Read Price (per 1M tokens)",
  tier: "Tier",
  tierUpTo: "Up to (tokens)",
  addTier: "Add Tier",
  unlimited: "Unlimited",
  noAvailableModels: "All models are already bound",
  bindModel: "Bind Model",
},
```

- [ ] **Step 3: Add Chinese translations**

Edit `apps/desktop/src/i18n/zh.ts`, find the `channels` section and add:

```typescript
channels: {
  // ... existing keys ...

  // Inline binding form (NEW)
  selectModel: "选择模型",
  selectModelPlaceholder: "请选择模型...",
  pricingType: "价格类型",
  pricingPerToken: "按量计费",
  pricingTiered: "梯度计费",
  cacheWritePrice: "缓存写入价格（每百万 token）",
  cacheReadPrice: "缓存读取价格（每百万 token）",
  tier: "梯度",
  tierUpTo: "上限（tokens）",
  addTier: "添加梯度",
  unlimited: "无限制",
  noAvailableModels: "所有模型都已绑定",
  bindModel: "绑定模型",
},
```

- [ ] **Step 4: Verify TypeScript compilation**

Run: `cd apps/desktop && pnpm tsc --noEmit`

Expected: No errors.

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src/i18n/en.ts apps/desktop/src/i18n/zh.ts
git commit -m "feat(i18n): add translations for inline binding form"
```

---

## Task 4: Add Inline Form State Management

**Files:**
- Modify: `apps/desktop/src/pages/ChannelPage.tsx` (add state declarations)

**Interfaces:**
- Consumes: Existing channel/model state
- Produces: New state variables for inline form

- [ ] **Step 1: Read current state declarations in ChannelPage**

Run: `grep -n "useState<" apps/desktop/src/pages/ChannelPage.tsx | head -20`

Expected: See existing useState declarations.

- [ ] **Step 2: Add new state variables**

Edit `apps/desktop/src/pages/ChannelPage.tsx`, add after existing state declarations (around line 300):

```typescript
// ── Inline Binding Form State ──
const [showInlineBindForm, setShowInlineBindForm] = useState(false);
const [inlineBindForm, setInlineBindForm] = useState({
  modelId: "",
  upstreamName: "",
  pricingType: "per_token" as "per_token" | "tiered",
  // PerToken fields
  priceInput: "",
  priceOutput: "",
  cacheWritePrice: "",
  cacheReadPrice: "",
  // Tiered fields
  tiers: [] as Array<{
    upTo: string;
    priceInput: string;
    priceOutput: string;
    cacheWritePrice: string;
    cacheReadPrice: string;
  }>,
  // Common fields
  currency: "USD" as "USD" | "CNY",
  protocol: "OpenaiChat" as Protocol,
  path: "/v1/chat/completions",
});
```

- [ ] **Step 3: Add computed values**

Add after the state declarations:

```typescript
// ── Computed: Available models for binding ──
const availableModels = useMemo(() => {
  const boundModelIds = new Set(channelBoundModels.map((cm) => cm.modelId));
  return models.filter((m) => !boundModelIds.has(m.id));
}, [models, channelBoundModels]);

const hasAvailableModels = availableModels.length > 0;
```

Note: Add `useMemo` to imports if not already imported.

- [ ] **Step 4: Add handler functions**

Add after existing handlers (around line 600):

```typescript
// ── Inline Form Handlers ──
const handleModelSelect = (modelId: string) => {
  const model = models.find((m) => m.id === modelId);
  if (!model) return;

  setInlineBindForm((f) => ({
    ...f,
    modelId,
    upstreamName: model.clientName,
    priceInput: String(model.priceInput),
    priceOutput: String(model.priceOutput),
    cacheWritePrice: "",
    cacheReadPrice: "",
    currency: model.currency as "USD" | "CNY",
    tiers: [{
      upTo: "",
      priceInput: String(model.priceInput),
      priceOutput: String(model.priceOutput),
      cacheWritePrice: "",
      cacheReadPrice: "",
    }],
  }));
};

const addTier = () => {
  setInlineBindForm((f) => ({
    ...f,
    tiers: [
      ...f.tiers,
      {
        upTo: "",
        priceInput: f.tiers[f.tiers.length - 1]?.priceInput || "",
        priceOutput: f.tiers[f.tiers.length - 1]?.priceOutput || "",
        cacheWritePrice: "",
        cacheReadPrice: "",
      },
    ],
  }));
};

const removeTier = (index: number) => {
  setInlineBindForm((f) => ({
    ...f,
    tiers: f.tiers.filter((_, i) => i !== index),
  }));
};

const resetInlineBindForm = () => {
  setInlineBindForm({
    modelId: "",
    upstreamName: "",
    pricingType: "per_token",
    priceInput: "",
    priceOutput: "",
    cacheWritePrice: "",
    cacheReadPrice: "",
    tiers: [{ upTo: "", priceInput: "", priceOutput: "", cacheWritePrice: "", cacheReadPrice: "" }],
    currency: "USD",
    protocol: "OpenaiChat",
    path: "/v1/chat/completions",
  });
};

const handleCreateInlineBinding = async () => {
  if (!selectedChannel || !inlineBindForm.modelId) return;

  // Build pricing JSON
  let pricingJson: string;
  if (inlineBindForm.pricingType === "per_token") {
    pricingJson = JSON.stringify({
      type: "per_token",
      input_per_mtok: parseFloat(inlineBindForm.priceInput) || 0,
      output_per_mtok: parseFloat(inlineBindForm.priceOutput) || 0,
      cache_write_per_mtok: inlineBindForm.cacheWritePrice
        ? parseFloat(inlineBindForm.cacheWritePrice)
        : undefined,
      cache_read_per_mtok: inlineBindForm.cacheReadPrice
        ? parseFloat(inlineBindForm.cacheReadPrice)
        : undefined,
      currency: inlineBindForm.currency,
    });
  } else {
    pricingJson = JSON.stringify({
      type: "tiered",
      dimension: { type: "tokens" },
      currency: inlineBindForm.currency,
      tiers: inlineBindForm.tiers.map((tier) => ({
        up_to: tier.upTo ? parseInt(tier.upTo, 10) : null,
        price: {
          type: "token",
          input_per_mtok: parseFloat(tier.priceInput) || 0,
          output_per_mtok: parseFloat(tier.priceOutput) || 0,
          cache_write_per_mtok: tier.cacheWritePrice
            ? parseFloat(tier.cacheWritePrice)
            : undefined,
          cache_read_per_mtok: tier.cacheReadPrice
            ? parseFloat(tier.cacheReadPrice)
            : undefined,
        },
      })),
    });
  }

  const protocols = JSON.stringify([
    { protocol: inlineBindForm.protocol, path: inlineBindForm.path },
  ]);

  try {
    await createBinding.mutateAsync({
      channelId: selectedChannel.id,
      modelId: inlineBindForm.modelId,
      upstreamName: inlineBindForm.upstreamName,
      priceInput: parseFloat(inlineBindForm.priceInput) || 0,
      priceOutput: parseFloat(inlineBindForm.priceOutput) || 0,
      currency: inlineBindForm.currency,
      protocols,
      pricingJson,
    });

    toast.success(t("channels.bindingCreated"));
    setShowInlineBindForm(false);
    resetInlineBindForm();
  } catch (e) {
    toast.error(`${t("channels.createFailed")}: ${String(e)}`);
  }
};
```

- [ ] **Step 5: Verify TypeScript compilation**

Run: `cd apps/desktop && pnpm tsc --noEmit`

Expected: No errors (warning: unused variables is OK for now).

- [ ] **Step 6: Commit**

```bash
git add apps/desktop/src/pages/ChannelPage.tsx
git commit -m "feat(frontend): add inline form state management and handlers"
```

---

## Task 5: Implement Inline Form UI

**Files:**
- Modify: `apps/desktop/src/pages/ChannelPage.tsx` (renderChannelDetail function)

**Interfaces:**
- Consumes: State from Task 4
- Produces: Complete inline form UI

- [ ] **Step 1: Locate renderChannelDetail function**

Run: `grep -n "function renderChannelDetail" apps/desktop/src/pages/ChannelPage.tsx`

Expected: Find the function definition line number.

- [ ] **Step 2: Find the Bound Models section**

Run: `grep -n "channelBoundModels.length" apps/desktop/src/pages/ChannelPage.tsx`

Expected: Find where bound models are displayed.

- [ ] **Step 3: Add inline form trigger button**

Edit `apps/desktop/src/pages/ChannelPage.tsx`, find the Bound Models section header and modify:

```typescript
{/* Bound models */}
<div>
  <div className="flex items-center justify-between mb-2">
    <p className="text-xs font-medium text-muted-foreground">
      {t("channels.models")} ({channelBoundModels.length})
    </p>
    <Button
      variant="ghost"
      size="icon-xs"
      onClick={() => setShowInlineBindForm(!showInlineBindForm)}
      disabled={!hasAvailableModels}
      title={!hasAvailableModels ? t("channels.noAvailableModels") : undefined}
    >
      <Plus className="h-4 w-4" />
    </Button>
  </div>

  {/* Inline form will be inserted here */}
  {showInlineBindForm && (
    <div className="mb-4 rounded-lg border border-primary/30 bg-primary/5 p-4 space-y-4">
      {/* Model selector */}
      <Field label={t("channels.selectModel")}>
        <Select
          value={inlineBindForm.modelId}
          onValueChange={handleModelSelect}
        >
          <SelectTrigger>
            <SelectValue placeholder={t("channels.selectModelPlaceholder")} />
          </SelectTrigger>
          <SelectContent>
            {availableModels.map((m) => (
              <SelectItem key={m.id} value={m.id}>
                {m.clientName}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </Field>

      {/* Upstream name */}
      <Field label={t("channels.upstreamName")}>
        <Input
          value={inlineBindForm.upstreamName}
          onChange={(e) =>
            setInlineBindForm((f) => ({ ...f, upstreamName: e.target.value }))
          }
        />
      </Field>

      {/* Pricing type */}
      <Field label={t("channels.pricingType")}>
        <Select
          value={inlineBindForm.pricingType}
          onValueChange={(v) =>
            setInlineBindForm((f) => ({
              ...f,
              pricingType: v as "per_token" | "tiered",
            }))
          }
        >
          <SelectTrigger>
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="per_token">
              {t("channels.pricingPerToken")}
            </SelectItem>
            <SelectItem value="tiered">
              {t("channels.pricingTiered")}
            </SelectItem>
          </SelectContent>
        </Select>
      </Field>

      {/* PerToken form */}
      {inlineBindForm.pricingType === "per_token" && (
        <div className="space-y-3 pl-3 border-l-2 border-primary/20">
          <div className="grid grid-cols-2 gap-3">
            <Field label={t("channels.inputPrice")}>
              <Input
                type="number"
                step="any"
                value={inlineBindForm.priceInput}
                onChange={(e) =>
                  setInlineBindForm((f) => ({ ...f, priceInput: e.target.value }))
                }
              />
            </Field>
            <Field label={t("channels.outputPrice")}>
              <Input
                type="number"
                step="any"
                value={inlineBindForm.priceOutput}
                onChange={(e) =>
                  setInlineBindForm((f) => ({ ...f, priceOutput: e.target.value }))
                }
              />
            </Field>
          </div>
          <div className="grid grid-cols-2 gap-3">
            <Field label={t("channels.cacheWritePrice")}>
              <Input
                type="number"
                step="any"
                value={inlineBindForm.cacheWritePrice}
                onChange={(e) =>
                  setInlineBindForm((f) => ({
                    ...f,
                    cacheWritePrice: e.target.value,
                  }))
                }
              />
            </Field>
            <Field label={t("channels.cacheReadPrice")}>
              <Input
                type="number"
                step="any"
                value={inlineBindForm.cacheReadPrice}
                onChange={(e) =>
                  setInlineBindForm((f) => ({
                    ...f,
                    cacheReadPrice: e.target.value,
                  }))
                }
              />
            </Field>
          </div>
          <Field label={t("channels.currency")}>
            <Select
              value={inlineBindForm.currency}
              onValueChange={(v) =>
                setInlineBindForm((f) => ({
                  ...f,
                  currency: v as "USD" | "CNY",
                }))
              }
            >
              <SelectTrigger>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="USD">USD</SelectItem>
                <SelectItem value="CNY">CNY</SelectItem>
              </SelectContent>
            </Select>
          </Field>
        </div>
      )}

      {/* Tiered form */}
      {inlineBindForm.pricingType === "tiered" && (
        <div className="space-y-3 pl-3 border-l-2 border-primary/20">
          {inlineBindForm.tiers.map((tier, index) => (
            <div
              key={index}
              className="rounded border border-border p-3 space-y-2"
            >
              <div className="flex items-center justify-between">
                <span className="text-xs font-medium">
                  {t("channels.tier")} #{index + 1}
                </span>
                {inlineBindForm.tiers.length > 1 && (
                  <Button
                    variant="ghost"
                    size="icon-xs"
                    onClick={() => removeTier(index)}
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </Button>
                )}
              </div>
              <Field label={t("channels.tierUpTo")}>
                <Input
                  type="number"
                  value={tier.upTo}
                  placeholder={
                    index === inlineBindForm.tiers.length - 1
                      ? t("channels.unlimited")
                      : ""
                  }
                  onChange={(e) => {
                    const newTiers = [...inlineBindForm.tiers];
                    newTiers[index] = { ...newTiers[index], upTo: e.target.value };
                    setInlineBindForm((f) => ({ ...f, tiers: newTiers }));
                  }}
                />
              </Field>
              <div className="grid grid-cols-2 gap-2">
                <Field label={t("channels.inputPrice")}>
                  <Input
                    type="number"
                    step="any"
                    value={tier.priceInput}
                    onChange={(e) => {
                      const newTiers = [...inlineBindForm.tiers];
                      newTiers[index] = {
                        ...newTiers[index],
                        priceInput: e.target.value,
                      };
                      setInlineBindForm((f) => ({ ...f, tiers: newTiers }));
                    }}
                  />
                </Field>
                <Field label={t("channels.outputPrice")}>
                  <Input
                    type="number"
                    step="any"
                    value={tier.priceOutput}
                    onChange={(e) => {
                      const newTiers = [...inlineBindForm.tiers];
                      newTiers[index] = {
                        ...newTiers[index],
                        priceOutput: e.target.value,
                      };
                      setInlineBindForm((f) => ({ ...f, tiers: newTiers }));
                    }}
                  />
                </Field>
              </div>
              <div className="grid grid-cols-2 gap-2">
                <Field label={t("channels.cacheWritePrice")}>
                  <Input
                    type="number"
                    step="any"
                    value={tier.cacheWritePrice}
                    onChange={(e) => {
                      const newTiers = [...inlineBindForm.tiers];
                      newTiers[index] = {
                        ...newTiers[index],
                        cacheWritePrice: e.target.value,
                      };
                      setInlineBindForm((f) => ({ ...f, tiers: newTiers }));
                    }}
                  />
                </Field>
                <Field label={t("channels.cacheReadPrice")}>
                  <Input
                    type="number"
                    step="any"
                    value={tier.cacheReadPrice}
                    onChange={(e) => {
                      const newTiers = [...inlineBindForm.tiers];
                      newTiers[index] = {
                        ...newTiers[index],
                        cacheReadPrice: e.target.value,
                      };
                      setInlineBindForm((f) => ({ ...f, tiers: newTiers }));
                    }}
                  />
                </Field>
              </div>
            </div>
          ))}
          <Button
            variant="outline"
            size="sm"
            onClick={addTier}
            className="w-full"
          >
            <Plus className="h-3.5 w-3.5 mr-1" />
            {t("channels.addTier")}
          </Button>
        </div>
      )}

      {/* Protocol */}
      <Field label={t("channels.protocol")}>
        <Select
          value={inlineBindForm.protocol}
          onValueChange={(v) => {
            const prot = v as Protocol;
            const channelProts: { protocol: string; path: string }[] = (() => {
              try {
                return JSON.parse(selectedChannel?.protocols || "[]");
              } catch {
                return [];
              }
            })();
            const match = channelProts.find((p) => p.protocol === prot);
            setInlineBindForm((f) => ({
              ...f,
              protocol: prot,
              path: match?.path || "/v1/chat/completions",
            }));
          }}
        >
          <SelectTrigger>
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {(() => {
              try {
                const prots: { protocol: string }[] = JSON.parse(
                  selectedChannel?.protocols || "[]"
                );
                return prots.map((p, i) => (
                  <SelectItem key={i} value={p.protocol}>
                    {tProtocol(p.protocol, t)}
                  </SelectItem>
                ));
              } catch {
                return (
                  <>
                    <SelectItem value="OpenaiChat">OpenAI Chat</SelectItem>
                    <SelectItem value="AnthropicMessages">Anthropic Messages</SelectItem>
                  </>
                );
              }
            })()}
          </SelectContent>
        </Select>
      </Field>

      {/* Action buttons */}
      <div className="flex justify-end gap-2 pt-2 border-t border-border">
        <Button
          variant="outline"
          onClick={() => {
            setShowInlineBindForm(false);
            resetInlineBindForm();
          }}
        >
          {t("common.cancel")}
        </Button>
        <Button
          onClick={handleCreateInlineBinding}
          disabled={!inlineBindForm.modelId || createBinding.isPending}
        >
          {createBinding.isPending ? (
            <Spinner className="h-4 w-4" />
          ) : (
            <Plus className="h-4 w-4" />
          )}
          {t("common.create")}
        </Button>
      </div>
    </div>
  )}

  {/* Existing bound models list */}
  {channelBoundModels.length === 0 ? (
    <div className="rounded-lg border border-border bg-muted/30 px-4 py-6 text-center text-sm text-muted-foreground">
      {t("channels.noModels") ?? "No models configured"}
    </div>
  ) : (
    // ... existing list rendering
  )}
</div>
```

- [ ] **Step 4: Verify TypeScript compilation**

Run: `cd apps/desktop && pnpm tsc --noEmit`

Expected: No errors.

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src/pages/ChannelPage.tsx
git commit -m "feat(frontend): implement inline binding form UI"
```

---

## Task 6: Manual Testing and Polish

**Files:**
- Modify: `apps/desktop/src/pages/ChannelPage.tsx` (if adjustments needed)

**Interfaces:**
- Consumes: All previous tasks
- Produces: Working feature

- [ ] **Step 1: Build and run the application**

Run: `cd apps/desktop && pnpm tauri dev`

Expected: Application starts successfully.

- [ ] **Step 2: Test PerToken binding creation**

1. Navigate to Channels page
2. Select a channel with no bindings
3. Click "+" button to open inline form
4. Select a model
5. Verify auto-fill: upstream name, prices, currency
6. Select "Per Token" pricing type
7. Fill in cache prices (optional)
8. Click "Create"
9. Verify: Binding appears in list, form closes

Expected: Binding created successfully.

- [ ] **Step 3: Test Tiered binding creation**

1. Open inline form
2. Select a model
3. Select "Tiered" pricing type
4. Add 2 tiers with different prices
5. Click "Create"
6. Verify: Binding created, check backend data

Expected: Tiered pricing saved correctly.

- [ ] **Step 4: Test error handling**

1. Open inline form
2. Do not select a model
3. Verify: Create button is disabled
4. Select a model but enter invalid data
5. Submit and verify: Error toast shown, form stays open

Expected: Error handling works correctly.

- [ ] **Step 5: Test boundary case**

1. Bind all available models to a channel
2. Verify: "+" button is disabled
3. Hover over button, verify: Tooltip shows "All models are already bound"

Expected: Boundary case handled.

- [ ] **Step 6: Final commit**

```bash
git add -A
git commit -m "feat: complete inline binding form with polish and testing"
```

---

## Task 7: Update Contract and Archive

**Files:**
- Modify: `.cache/workflows/active/wf-2026-07-09-001.json`

**Interfaces:**
- Consumes: Completed implementation
- Produces: Updated workflow contract

- [ ] **Step 1: Update contract Phase 2 to complete**

```bash
COMPLETED_AT="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
jq --arg completed_at "$COMPLETED_AT" \
  '.phases["2"].status = "complete" | .phases["2"].completed_at = $completed_at | .current_phase = 3 | .phases["3"].status = "in_progress" | .phases["3"].started_at = $completed_at | .updated_at = $completed_at' \
  ".cache/workflows/active/wf-2026-07-09-001.json" > /tmp/wf.tmp && mv /tmp/wf.tmp ".cache/workflows/active/wf-2026-07-09-001.json"
```

- [ ] **Step 2: Verify contract state**

Run: `cat .cache/workflows/active/wf-2026-07-09-001.json | jq '.current_phase, .phases["2"].status, .phases["3"].status'`

Expected: Output shows Phase 2 complete, Phase 3 in progress.

---

## Summary

This plan implements the inline binding form feature across 7 tasks:

1. **Backend**: Extend Tauri command
2. **Frontend types**: Extend TypeScript interface
3. **i18n**: Add translations
4. **State management**: Add form state and handlers
5. **UI**: Implement inline form component
6. **Testing**: Manual testing and polish
7. **Workflow**: Update contract state

Each task includes specific code, commands, and verification steps. The plan follows TDD principles where applicable and maintains existing code patterns.
