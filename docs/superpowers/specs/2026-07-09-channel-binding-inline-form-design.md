# 渠道详情页模型绑定内联表单设计

> **Issue:** [#14](https://github.com/TokenFleet-AI/token-fleet-switch/issues/14)
> **日期:** 2026-07-09
> **状态:** 待实现

## 概述

在渠道管理页面的渠道详情面板中，添加内联表单用于直接创建模型绑定，并支持完整的价格类型（PerToken/Tiered）和缓存价格字段。

## 背景

### 当前问题

1. 渠道详情面板（Channels Tab）只能查看和编辑已有的模型绑定，无法直接添加
2. 用户需要切换到 Models Tab 才能创建绑定，操作路径长
3. 现有表单只支持 `price_input` 和 `price_output`，缺少：
   - 缓存价格（`cache_write_per_mtok`, `cache_read_per_mtok`）
   - 梯度价格（Tiered pricing）

### 技术上下文

agent-proxy-rust 已支持完整的定价模型：

```rust
// Pricing 类型定义（model-router/src/types.rs）
pub enum Pricing {
    PerToken {
        input_per_mtok: f64,
        output_per_mtok: f64,
        cache_write_per_mtok: Option<f64>,
        cache_read_per_mtok: Option<f64>,
        thinking_per_mtok: Option<f64>,
        currency: String,
    },
    Tiered {
        dimension: BillingDimension,
        tiers: Vec<PricingTier>,
        currency: String,
    },
}

pub struct PricingTier {
    pub up_to: Option<u64>,
    pub price: TierPrice,
}

pub enum TierPrice {
    Token {
        input_per_mtok: f64,
        output_per_mtok: f64,
        cache_write_per_mtok: Option<f64>,
        cache_read_per_mtok: Option<f64>,
        thinking_per_mtok: Option<f64>,
    },
    // ...
}
```

数据库 `model_mappings` 表使用 `pricing_json` 字段存储完整的定价 JSON。

## 目标

1. 在渠道详情面板的"绑定模型列表"下方添加内联表单
2. 表单支持 PerToken 和 Tiered 两种价格类型
3. 表单字段自动从模型默认值填充
4. 模型下拉框排除已绑定的模型

## 非目标

- 不修改 agent-proxy-rust 的数据库 schema
- 不改变现有的 API 接口（`create_channel_model` 命令已支持 `pricing_json`）
- 不修改 Models Tab 的功能

## 架构设计

### 组件层次

```
ChannelPage.tsx
├── renderChannelDetail()
│   ├── Channel Header (name, provider, health)
│   ├── Connection Details
│   ├── Bound Models List
│   │   └── Binding Item (with edit/delete)
│   ├── Inline Binding Form (NEW)
│   │   ├── Model Selector
│   │   ├── Upstream Name Input
│   │   ├── Price Type Selector (PerToken/Tiered)
│   │   ├── PerToken Form (conditional)
│   │   │   ├── Input Price
│   │   │   ├── Output Price
│   │   │   ├── Cache Write Price
│   │   │   ├── Cache Read Price
│   │   │   └── Currency Selector
│   │   ├── Tiered Form (conditional)
│   │   │   ├── Tier List (add/remove)
│   │   │   │   └── Tier Item
│   │   │   │       ├── Up To Input
│   │   │   │       ├── Input/Output/Cache Prices
│   │   │   │       └── Currency Selector
│   │   ├── Protocol Selector
│   │   └── Action Buttons (Cancel/Create)
│   ├── Quota Info
│   ├── Status & Metadata
│   └── Action Buttons (Test Connection, Copy URL)
```

### 数据流

```
┌─────────────────────────────────────────────────────────────────┐
│                        用户操作                                  │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│  选择模型 → 自动填充 upstreamName, prices, currency              │
│  选择价格类型 → 切换 PerToken/Tiered 表单                        │
│  填写价格字段                                                    │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│  构建 pricingJson (JSON.stringify)                               │
│  调用 useCreateChannelBinding(channelId, modelId, ...)          │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│  Tauri Command: create_channel_model                             │
│  → Admin API: POST /admin/model-mappings                         │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│  成功后：刷新 binding 列表，关闭表单，显示 toast                  │
│  失败后：显示错误 toast，保持表单打开                             │
└─────────────────────────────────────────────────────────────────┘
```

## 详细设计

### 1. 状态管理

在 `ChannelPage` 组件中添加新的状态：

```typescript
// 内联表单显示状态
const [showInlineBindForm, setShowInlineBindForm] = useState(false);

// 内联表单数据
const [inlineBindForm, setInlineBindForm] = useState({
  modelId: "",
  upstreamName: "",
  pricingType: "per_token" as "per_token" | "tiered",
  // PerToken 字段
  priceInput: "",
  priceOutput: "",
  cacheWritePrice: "",
  cacheReadPrice: "",
  // Tiered 字段
  tiers: [] as Array<{
    upTo: string; // 空字符串表示无限
    priceInput: string;
    priceOutput: string;
    cacheWritePrice: string;
    cacheReadPrice: string;
  }>,
  // 公共字段
  currency: "USD" as "USD" | "CNY",
  protocol: "OpenaiChat" as Protocol,
  path: "/v1/chat/completions",
});
```

### 2. 表单 UI 设计

#### 2.1 触发按钮

在"Bound Models"区域底部添加按钮：

```typescript
<div className="flex items-center justify-between mt-3">
  <p className="text-xs font-medium text-muted-foreground">
    {t("channels.models")} ({channelBoundModels.length})
  </p>
  <Button
    variant="ghost"
    size="icon-xs"
    onClick={() => setShowInlineBindForm(!showInlineBindForm)}
    disabled={!hasAvailableModels} // 所有模型都已绑定时禁用
  >
    <Plus className="h-4 w-4" />
  </Button>
</div>
```

#### 2.2 内联表单

```typescript
{showInlineBindForm && (
  <div className="mt-3 rounded-lg border border-primary/30 bg-primary/5 p-4 space-y-4">
    {/* 模型选择 */}
    <Field label={t("channels.selectModel")}>
      <Select
        value={inlineBindForm.modelId}
        onValueChange={(v) => handleModelSelect(v)}
      >
        <SelectTrigger><SelectValue placeholder={t("channels.selectModelPlaceholder")} /></SelectTrigger>
        <SelectContent>
          {availableModels.map((m) => (
            <SelectItem key={m.id} value={m.id}>
              {m.clientName}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </Field>

    {/* 上游名称 */}
    <Field label={t("channels.upstreamName")}>
      <Input
        value={inlineBindForm.upstreamName}
        onChange={(e) => setInlineBindForm((f) => ({ ...f, upstreamName: e.target.value }))}
        placeholder={t("channels.upstreamNamePlaceholder")}
      />
    </Field>

    {/* 价格类型选择 */}
    <Field label={t("channels.pricingType")}>
      <Select
        value={inlineBindForm.pricingType}
        onValueChange={(v) => setInlineBindForm((f) => ({ ...f, pricingType: v as "per_token" | "tiered" }))}
      >
        <SelectTrigger><SelectValue /></SelectTrigger>
        <SelectContent>
          <SelectItem value="per_token">{t("channels.pricingPerToken")}</SelectItem>
          <SelectItem value="tiered">{t("channels.pricingTiered")}</SelectItem>
        </SelectContent>
      </Select>
    </Field>

    {/* PerToken 表单 */}
    {inlineBindForm.pricingType === "per_token" && (
      <div className="space-y-3 pl-3 border-l-2 border-primary/20">
        <div className="grid grid-cols-2 gap-3">
          <Field label={t("channels.priceInput")}>
            <Input type="number" step="any" value={inlineBindForm.priceInput} ... />
          </Field>
          <Field label={t("channels.priceOutput")}>
            <Input type="number" step="any" value={inlineBindForm.priceOutput} ... />
          </Field>
        </div>
        <div className="grid grid-cols-2 gap-3">
          <Field label={t("channels.cacheWritePrice")}>
            <Input type="number" step="any" value={inlineBindForm.cacheWritePrice} ... />
          </Field>
          <Field label={t("channels.cacheReadPrice")}>
            <Input type="number" step="any" value={inlineBindForm.cacheReadPrice} ... />
          </Field>
        </div>
        <Field label={t("channels.currency")}>
          <Select value={inlineBindForm.currency} onValueChange={...}>
            <SelectContent>
              <SelectItem value="USD">USD</SelectItem>
              <SelectItem value="CNY">CNY</SelectItem>
            </SelectContent>
          </Select>
        </Field>
      </div>
    )}

    {/* Tiered 表单 */}
    {inlineBindForm.pricingType === "tiered" && (
      <div className="space-y-3 pl-3 border-l-2 border-primary/20">
        {inlineBindForm.tiers.map((tier, index) => (
          <div key={index} className="rounded border border-border p-3 space-y-2">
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
                placeholder={index === inlineBindForm.tiers.length - 1 ? t("channels.unlimited") : ""}
                ...
              />
            </Field>
            <div className="grid grid-cols-2 gap-2">
              <Field label={t("channels.priceInput")}>
                <Input type="number" step="any" value={tier.priceInput} ... />
              </Field>
              <Field label={t("channels.priceOutput")}>
                <Input type="number" step="any" value={tier.priceOutput} ... />
              </Field>
            </div>
            <div className="grid grid-cols-2 gap-2">
              <Field label={t("channels.cacheWritePrice")}>
                <Input type="number" step="any" value={tier.cacheWritePrice} ... />
              </Field>
              <Field label={t("channels.cacheReadPrice")}>
                <Input type="number" step="any" value={tier.cacheReadPrice} ... />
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

    {/* 协议选择 */}
    <Field label={t("channels.protocol")}>
      <Select value={inlineBindForm.protocol} onValueChange={...}>
        <SelectContent>
          {channelProtocols.map((p) => (
            <SelectItem key={p.protocol} value={p.protocol}>
              {tProtocol(p.protocol, t)}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </Field>

    {/* 操作按钮 */}
    <div className="flex justify-end gap-2 pt-2 border-t border-border">
      <Button variant="outline" onClick={() => setShowInlineBindForm(false)}>
        {t("common.cancel")}
      </Button>
      <Button
        onClick={handleCreateBinding}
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
```

### 3. 业务逻辑

#### 3.1 可用模型计算

```typescript
const availableModels = useMemo(() => {
  const boundModelIds = new Set(channelBoundModels.map((cm) => cm.modelId));
  return models.filter((m) => !boundModelIds.has(m.id));
}, [models, channelBoundModels]);

const hasAvailableModels = availableModels.length > 0;
```

#### 3.2 模型选择处理

```typescript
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
    // 初始化一个默认梯度
    tiers: [{
      upTo: "",
      priceInput: String(model.priceInput),
      priceOutput: String(model.priceOutput),
      cacheWritePrice: "",
      cacheReadPrice: "",
    }],
  }));
};
```

#### 3.3 梯度管理

```typescript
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
```

#### 3.4 创建绑定处理

```typescript
const handleCreateBinding = async () => {
  if (!selectedChannel || !inlineBindForm.modelId) return;

  // 构建 pricing JSON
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
    // Tiered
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
      upstreamName: inlineBindForm.upstreamName || "",
      priceInput: parseFloat(inlineBindForm.priceInput) || 0,
      priceOutput: parseFloat(inlineBindForm.priceOutput) || 0,
      currency: inlineBindForm.currency,
      protocols,
      pricingJson, // 需要添加此字段到 createChannelModel 接口
    });

    toast.success(t("channels.bindingCreated"));
    setShowInlineBindForm(false);
    resetInlineBindForm();
  } catch (e) {
    toast.error(`${t("channels.createFailed")}: ${String(e)}`);
    // 保持表单打开，让用户可以修改
  }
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
```

### 4. 后端变更

#### 4.1 `create_channel_model` 命令扩展

当前命令签名（`apps/desktop/src-tauri/src/commands/channel.rs`）：

```rust
pub async fn create_channel_model(
    channel_id: String,
    model_id: String,
    upstream_name: String,
    price_input: f64,
    price_output: f64,
    currency: String,
    protocols: String,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String>
```

需要添加 `pricing_json` 参数：

```rust
pub async fn create_channel_model(
    channel_id: String,
    model_id: String,
    upstream_name: String,
    price_input: f64,
    price_output: f64,
    currency: String,
    protocols: String,
    pricing_json: Option<String>, // 新增
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String>
```

#### 4.2 前端类型扩展

`apps/desktop/src/invoke.ts`:

```typescript
export async function createChannelModel(input: {
  channelId: string;
  modelId: string;
  upstreamName: string;
  priceInput: number;
  priceOutput: number;
  currency: string;
  protocols: string;
  pricingJson?: string; // 新增
}): Promise<ChannelModelBinding>
```

### 5. 国际化

在 `apps/desktop/src/i18n/locales/en.json` 和 `zh.json` 中添加：

```json
{
  "channels": {
    "selectModel": "Select Model",
    "selectModelPlaceholder": "Choose a model...",
    "pricingType": "Pricing Type",
    "pricingPerToken": "Per Token",
    "pricingTiered": "Tiered",
    "cacheWritePrice": "Cache Write Price (per 1M tokens)",
    "cacheReadPrice": "Cache Read Price (per 1M tokens)",
    "tier": "Tier",
    "tierUpTo": "Up to (tokens)",
    "addTier": "Add Tier",
    "unlimited": "Unlimited",
    "noAvailableModels": "All models are already bound"
  }
}
```

```json
{
  "channels": {
    "selectModel": "选择模型",
    "selectModelPlaceholder": "请选择模型...",
    "pricingType": "价格类型",
    "pricingPerToken": "按量计费",
    "pricingTiered": "梯度计费",
    "cacheWritePrice": "缓存写入价格（每百万 token）",
    "cacheReadPrice": "缓存读取价格（每百万 token）",
    "tier": "梯度",
    "tierUpTo": "上限（tokens）",
    "addTier": "添加梯度",
    "unlimited": "无限制",
    "noAvailableModels": "所有模型都已绑定"
  }
}
```

## 错误处理

| 场景 | 处理方式 |
|------|---------|
| 所有模型都已绑定 | "+ 绑定模型"按钮禁用，tooltip 显示"所有模型都已绑定" |
| 创建失败（API 错误） | toast 显示错误信息，表单保持打开 |
| 网络超时 | toast 显示"网络错误，请重试" |
| 价格字段为负数 | 前端校验，Input 设置 `min="0"` |
| 梯度上限小于上一级 | 提交时校验，toast 提示"梯度上限必须递增" |

## 测试策略

### 单元测试

1. **组件测试**（`ChannelPage.test.tsx`）：
   - 测试内联表单显示/隐藏
   - 测试模型选择后的自动填充
   - 测试价格类型切换
   - 测试梯度的添加/删除

2. **工具函数测试**：
   - `buildPricingJson()` - 验证生成的 JSON 格式正确
   - `validateTiers()` - 验证梯度上限递增

### 集成测试

1. 创建 PerToken 类型的绑定
2. 创建 Tiered 类型的绑定
3. 验证绑定后列表刷新
4. 验证错误场景处理

### E2E 测试（可选）

1. 完整流程：选择模型 → 填写价格 → 创建绑定
2. 验证后端数据正确性

## 验收标准

- [ ] 渠道详情面板底部显示"+ 绑定模型"按钮
- [ ] 点击按钮展开内联表单（不遮挡现有内容）
- [ ] 表单包含：模型选择、上游名称、价格类型、价格字段、货币、协议
- [ ] 选择 PerToken 时显示：输入价格、输出价格、缓存写入价格、缓存读取价格
- [ ] 选择 Tiered 时显示可添加多个梯度的列表
- [ ] 模型下拉框只显示未绑定的模型
- [ ] 选择模型后自动填充上游名称、价格、货币
- [ ] 创建成功后刷新绑定列表并关闭表单
- [ ] 创建失败时 toast 显示错误信息，表单保持打开
- [ ] 所有模型都已绑定时，"+ 绑定模型"按钮禁用
- [ ] 国际化文本（en.json / zh.json）更新

## 依赖关系

- 前端：React 18, shadcn/ui, TanStack Query, lucide-react
- 后端：Tauri, agent-proxy-rust (已有完整定价支持)
- 无需数据库迁移

## 风险与缓解

| 风险 | 缓解措施 |
|------|---------|
| `create_channel_model` 命令不支持 `pricing_json` | 先检查后端实现，必要时扩展 |
| 梯度价格 UI 过于复杂 | 先实现基础功能（最多 5 个梯度），后续迭代 |
| 表单状态管理复杂 | 使用 `useReducer` 替代多个 `useState`（如需要） |

## 后续优化

1. **批量操作**：支持批量创建多个绑定
2. **价格模板**：保存常用的价格配置
3. **价格预览**：在表单中实时显示计算后的费用
4. **梯度可视化**：用图表展示梯度价格曲线
