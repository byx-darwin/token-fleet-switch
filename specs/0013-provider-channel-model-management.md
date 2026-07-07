# 0013 — 供应商 / 渠道 / 模型管理全栈设计

## 概述

为 token-fleet-switch 桌面应用新增供应商管理、模型管理的完整 CRUD 功能，同时将整个前端迁移至 shadcn/ui + TanStack Query，统一技术栈。

## 决策摘要

| 决策项 | 结论 |
|--------|------|
| 页面结构 | 保持 `/channels` 一个页面，两个 Tab（模型/渠道） |
| 供应商管理 | 完整 CRUD（创建+编辑+删除） |
| 模型管理 | 完整 CRUD（创建+编辑+删除） |
| 模型-渠道绑定 | 在渠道详情面板里管理（保持现状） |
| UI 组件库 | 引入 shadcn/ui |
| 状态管理 | 引入 TanStack Query |
| 后端 API | Tauri 命令 + Admin HTTP API 都补全 PUT/DELETE |
| 实现路径 | 方案 A：一次性全量重构所有页面 |

---

## § 1 基础设施 & 依赖

### 1.1 新增前端依赖

```json
{
  "dependencies": {
    "@tanstack/react-query": "^5",
    "@radix-ui/react-dialog": "^1",
    "@radix-ui/react-dropdown-menu": "^2",
    "@radix-ui/react-select": "^2",
    "@radix-ui/react-tabs": "^1",
    "@radix-ui/react-toast": "^1",
    "@radix-ui/react-tooltip": "^1",
    "@radix-ui/react-slot": "^1",
    "@radix-ui/react-alert-dialog": "^1",
    "@radix-ui/react-label": "^2",
    "@radix-ui/react-switch": "^1",
    "class-variance-authority": "^0.7",
    "clsx": "^2",
    "tailwind-merge": "^2"
  }
}
```

### 1.2 shadcn/ui 配置

- `components.json` 放在 `apps/desktop/`
- `src/lib/utils.ts` — `cn()` 工具函数
- `src/components/ui/` — shadcn 组件目录

安装的 shadcn 组件：

```bash
npx shadcn@latest add button input select dialog dropdown-menu tabs toast \
  tooltip card badge label table form textarea alert-dialog label switch
```

### 1.3 `cn()` 工具函数

```ts
// apps/desktop/src/lib/utils.ts
import { type ClassValue, clsx } from 'clsx'
import { twMerge } from 'tailwind-merge'

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs))
}
```

### 1.4 TanStack Query 配置

```tsx
// App.tsx
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: 30_000,
      retry: 1,
    },
  },
})

<QueryClientProvider client={queryClient}>
  <App />
</QueryClientProvider>
```

---

## § 2 后端变更（Rust）

### 2.1 Tauri 命令补全

新增命令：

| 命令 | 用途 | 对应仓储方法 |
|------|------|-------------|
| `update_provider` | 更新供应商名称 | `ProviderRepo::update` |
| `update_model` | 更新模型价格、上下文窗口等 | `ModelRepo::update` |

已有命令（无需改动）：

- `list_providers` / `create_provider` / `delete_provider`
- `list_models` / `create_model` / `delete_model`
- `list_channels` / `create_channel` / `update_channel` / `delete_channel`
- `list_channel_models` / `create_channel_model` / `update_channel_model` / `delete_channel_model`
- `reorder_channels` / `test_channel_connection`

### 2.2 仓储层补全

**`crates/core`** — 新增 trait 方法：

```rust
// ProviderRepo 新增
fn update(&self, id: Uuid, name: &str) -> Result<()>;

// ModelRepo 新增
fn update(&self, id: Uuid, input: &ModelUpdate) -> Result<()>;
```

**`ModelUpdate` 新类型**：

```rust
pub struct ModelUpdate {
    pub price_input: Option<Decimal>,
    pub price_output: Option<Decimal>,
    pub currency: Option<String>,
    pub context_window: Option<u64>,
    pub client_name: Option<String>,
}
```

**`crates/storage`** — SQLite 实现：动态构建 UPDATE SQL，只更新非 None 字段。

### 2.3 Admin HTTP API 补全

新增路由（在 `apps/desktop/src-tauri/admin.rs` 中实现）：

```
PUT    /admin/providers/{id}      → 更新供应商
DELETE /admin/providers/{id}      → 删除供应商（级联删除模型）

PUT    /admin/models/{id}         → 更新模型
DELETE /admin/models/{id}         → 删除模型（级联删除绑定）
```

### 2.4 删除级联

**删除供应商时**，在同一事务中：

1. 删除该供应商下所有模型
2. 删除供应商

**删除模型时**，在同一事务中：

1. 删除 `channel_models` 中所有相关绑定记录
2. 删除模型

---

## § 3 前端数据层（TanStack Query Hooks）

### 3.1 Query Keys 规范

```ts
// apps/desktop/src/queryKeys.ts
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

### 3.2 Query Hooks

```ts
// providers
useProviders()
useCreateProvider()
useUpdateProvider()
useDeleteProvider()

// models
useModels(providerId?)
useCreateModel()
useUpdateModel()
useDeleteModel()

// channels
useChannels()
useCreateChannel()
useUpdateChannel()
useDeleteChannel()
useChannelBindings(channelId)
useCreateChannelBinding()
useUpdateChannelBinding()
useDeleteChannelBinding()
useTestChannelConnection(channelId)
useReorderChannels()
```

### 3.3 Mutation 缓存失效策略

| Mutation | Invalidate |
|----------|-----------|
| `createProvider` | `['providers']` |
| `updateProvider` | `['providers']` |
| `deleteProvider` | `['providers']` + `['models']` |
| `createModel` | `['models']` |
| `updateModel` | `['models']` |
| `deleteModel` | `['models']` + `['channels', 'bindings']` |
| `createChannel` | `['channels']` |
| `updateChannel` | `['channels']` |
| `deleteChannel` | `['channels']` |
| `createBinding` | `['channels', 'bindings', channelId]` |
| `deleteBinding` | `['channels', 'bindings', channelId]` |

### 3.4 替换模式

```tsx
// 之前
const [providers, setProviders] = useState<Provider[]>([])
const [loading, setLoading] = useState(true)
useEffect(() => {
  listProviders().then(data => { setProviders(data); setLoading(false) })
}, [])

// 之后
const { data: providers = [], isLoading } = useProviders()
```

---

## § 4 全页面迁移计划

### 4.1 迁移顺序

| 顺序 | 页面 | 行数 | 复杂度 | 说明 |
|------|------|------|--------|------|
| 1 | SettingsPage | ~400 | 低 | 纯表单 |
| 2 | AgentConfigPage | ~800 | 中 | 表单 + 环境检查卡片 |
| 3 | SessionPage | ~600 | 中 | 搜索 + 列表 + 详情 |
| 4 | CostPage | ~700 | 中 | 图表 + 表格 |
| 5 | Dashboard | ~900 | 高 | 图表 + 拓扑图 + 实时数据 |
| 6 | ChannelPage | ~1703 | 最高 | 最后迁移，同时加入 CRUD |

### 4.2 每个页面的迁移步骤

1. 用 `npx shadcn add` 安装该页面用到的 shadcn 组件
2. 把 `useEffect` + `invoke` 替换为 TanStack Query hooks
3. 替换 UI 组件：
   - `<button className="...">` → `<Button variant="..." size="...">`
   - `<input className="...">` → `<Input />`
   - `<select className="...">` → `<Select>` / `<SelectContent>` / `<SelectItem>`
   - 自定义 dialog → `<Dialog>` / `<DialogContent>` / `<DialogHeader>`
   - 自定义 toast → `useToast()` from shadcn
4. 删除页面内 `inputClass`、`selectClass` 等重复样式常量
5. 功能验证

### 4.3 公共组件提取

| 组件 | 用途 |
|------|------|
| `<EmptyState icon title description />` | 空状态占位 |
| `<Spinner />` | 加载指示器 |
| `<StatusBadge status />` | 状态标签 |
| `<ConfirmDeleteDialog />` | 删除确认弹窗 |
| `<SearchInput />` | 搜索输入框 |
| `<DataTable columns data />` | 数据表格 |

### 4.4 不迁移的部分

- `invoke.ts` 类型定义保留（底层 API 调用层）
- `i18n/` 翻译结构不变
- `components/topology/` 拓扑图组件保持不变
- `App.tsx` 路由结构不变

---

## § 5 供应商 & 模型管理 UI

### 5.1 模型 Tab 布局

```
┌─────────────────────────────────────────────────────────┐
│  [+ 新建供应商]                                          │
├──────────────┬──────────────────────────────────────────┤
│  供应商列表    │  模型列表                    [+ 新建模型] │
│              │                                          │
│  ● 全部 (24)  │  ┌────────────────────────────────────┐  │
│  ○ Anthropic │  │ claude-sonnet-4-20250514            │  │
│  ○ OpenAI    │  │ $3/$15 per 1M tokens · 200K ctx     │  │
│  ○ DeepSeek  │  ├────────────────────────────────────┤  │
│  ○ 阿里云百炼 │  │ claude-opus-4-20250514              │  │
│  ...         │  │ $15/$75 per 1M tokens · 200K ctx    │  │
│              │  ├────────────────────────────────────┤  │
│              │  │ ...                                 │  │
│              │  └────────────────────────────────────┘  │
│              │                                          │
│  [供应商编辑] │  点击模型 → 右侧显示模型详情面板           │
└──────────────┴──────────────────────────────────────────┘
```

### 5.2 供应商 CRUD

**创建供应商**：
- 点击「+ 新建供应商」→ 弹出 `<Dialog>`
- 表单字段：名称（必填，唯一校验）
- 提交后刷新列表

**编辑供应商**：
- 供应商列表项 hover 显示编辑按钮 → 弹出 `<Dialog>`
- 表单字段：名称
- 提交后刷新列表

**删除供应商**：
- hover 显示删除按钮 → 弹出 `<ConfirmDeleteDialog>`
- 提示：「删除将同时删除该供应商下的所有模型，此操作不可恢复」
- 确认后级联删除

### 5.3 模型 CRUD

**创建模型**：
- 点击「+ 新建模型」→ 弹出 `<Dialog>`
- 表单字段：
  - 所属供应商（下拉选择，必选）
  - Client Name（必填，如 `claude-sonnet-4-20250514`）
  - 输入价格（必填，数字）
  - 输出价格（必填，数字）
  - 币种（USD / CNY 下拉）
  - 上下文窗口（必填，数字，单位 token）

**编辑模型**：
- 点击模型列表项 → 右侧详情面板切换为编辑模式
- 可编辑字段：价格、币种、上下文窗口、client name
- 「保存」按钮提交

**删除模型**：
- 模型详情面板中「删除」按钮 → `<ConfirmDeleteDialog>`
- 提示：「删除将同时解除所有渠道对该模型的绑定」

### 5.4 模型详情面板

点击模型列表项后，右侧展示：

```
┌──────────────────────────────────┐
│  claude-sonnet-4-20250514   [×]  │
│  供应商: Anthropic               │
│                                  │
│  输入价格: $3.00 / 1M tokens     │
│  输出价格: $15.00 / 1M tokens    │
│  上下文窗口: 200,000 tokens      │
│  币种: USD                       │
│                                  │
│  [编辑]  [删除]                   │
└──────────────────────────────────┘
```

不在模型详情里显示绑定渠道（绑定管理在渠道 Tab 里）。

---

## § 6 渠道 Tab 迁移

### 6.1 渠道 Tab 布局（保持现有结构）

```
┌─────────────────────────────────────────────────────────┐
│  [+ 新建渠道]                                            │
├───────────────────────────┬──────────────────────────────┤
│  渠道列表                  │  渠道详情面板                  │
│                           │                              │
│  🟢 api-key-1             │  名称: api-key-1             │
│     anthropic · P:1       │  API Key Ref: sk-ant-...     │
│                           │  Base URL: https://...       │
│  🟡 api-key-2             │  协议: AnthropicMessages     │
│     openai · P:2          │  计费: Metered               │
│                           │  优先级: 1                    │
│  🔴 api-key-3             │  状态: Healthy               │
│     deepseek · P:3        │  月度配额: 无限制             │
│                           │                              │
│                           │  [测试连接]                   │
│                           │                              │
│                           │  ── 绑定模型 ──              │
│                           │  claude-sonnet → upstream-a  │
│                           │  gpt-4o → upstream-b         │
│                           │  [+ 绑定模型]                │
│                           │                              │
│                           │  [保存]  [删除]               │
└───────────────────────────┴──────────────────────────────┘
```

### 6.2 迁移变更清单

| 现有元素 | 迁移目标 |
|----------|---------|
| 手写 `inputClass` / `selectClass` | `<Input />` / `<Select>` from shadcn |
| 手写表单控件 | `<Label>` + `<Input>` 组合 |
| 手写删除确认 | `<AlertDialog>` (shadcn) |
| 手写 toast 提示 | `useToast()` from shadcn |
| 手写 health 状态标签 | `<Badge variant="...">` |
| `useState` + `useEffect` 数据获取 | `useChannels()` / `useChannelBindings()` hooks |
| 连接测试结果手写卡片 | `<Card>` + 内嵌结果 |
| 模块级 `window.tf_*` 缓存 | 移除，由 TanStack Query 缓存管理 |

### 6.3 渠道创建/编辑表单字段

**创建渠道**（`<Dialog>` 弹窗）：

- 名称（必填）
- API Key Ref（必填，keychain 引用）
- Base URL（必填）
- 协议（下拉：AnthropicMessages / OpenaiChat / OpenaiResponses）
- 计费类型（FlatFee / Metered）
- 优先级（数字，默认 1）
- 月度配额（可选数字）
- 配额策略（FallbackToMetered / Block）

**编辑渠道**（右侧面板内编辑模式）：

- 同上字段，外加启用/禁用开关

### 6.4 模型绑定管理

在渠道详情面板底部：

- 列表展示当前渠道已绑定的模型
- 每行显示：客户端模型名 → 上游名称
- 「+ 绑定模型」→ 弹出 `<Dialog>`，选择模型 + 填写上游名称
- 每行绑定有编辑 / 删除按钮

---

## § 7 错误处理 & 边界情况

### 7.1 后端错误处理

**唯一性约束**：
- 创建供应商时名称重复 → 返回 `CoreError::InvalidInput("供应商名称已存在")`
- 前端 toast 显示错误信息

**级联删除**：
- 删除有绑定模型的供应商 → 后端在同一事务中级联删除所有模型
- 删除有渠道绑定的模型 → 后端在同一事务中级联删除所有绑定记录
- 前端在确认弹窗中明确提示级联范围

**并发安全**：
- 编辑渠道时，如果另一个操作删除了该渠道 → 返回 `CoreError::NotFound`
- 前端 catch 后刷新列表，toast 提示「该渠道已被删除」

### 7.2 前端错误处理

**Query hooks 错误**：

```tsx
const { data, error, isLoading } = useProviders()

if (error) {
  return <ErrorState message="加载供应商失败" onRetry={() => refetch()} />
}
```

**Mutation hooks 错误**：

```tsx
createMutation.mutate(name, {
  onError: (error) => {
    toast({
      variant: 'destructive',
      title: '创建失败',
      description: error.message,
    })
  },
  onSuccess: () => {
    toast({ title: '创建成功' })
    queryClient.invalidateQueries({ queryKey: queryKeys.providers.lists() })
  },
})
```

### 7.3 边界情况

| 场景 | 处理方式 |
|------|---------|
| 供应商列表为空 | EmptyState + 「创建第一个供应商」引导 |
| 模型列表为空（选了供应商但没模型） | EmptyState + 「为该供应商添加模型」引导 |
| 渠道列表为空 | EmptyState + 「创建第一个渠道」引导 |
| 删除正在被绑定的模型 | 允许删除，级联清除绑定，toast 提示影响范围 |
| 名称含特殊字符 | 前端 trim + 非空校验，后端 UTF-8 长度限制 256 字节 |
| 价格为负数 | `<Input type="number" min="0" step="0.01">` |
| 上下文窗口为 0 | `min="1"` 限制 |
| 快速连续点击创建 | Mutation `isPending` 状态禁用按钮 |
| 网络/DB 异常 | TanStack Query retry 1 次，失败后 toast 提示 |

---

## § 8 测试 & 国际化

### 8.1 后端测试

**仓储测试（`crates/storage`）**：

- `test_should_update_provider_name`
- `test_should_update_model_prices`
- `test_should_cascade_delete_provider` — 删除供应商后模型也被删除
- `test_should_cascade_delete_model_bindings` — 删除模型后绑定也被删除
- `test_should_reject_duplicate_provider_name`

**Tauri 命令测试**：

- 与现有命令测试模式一致，mock 仓储层验证命令逻辑

**Admin API 测试**：

- `PUT /admin/providers/{id}` → 200 + 更新成功
- `PUT /admin/models/{id}` → 200 + 更新成功
- `DELETE /admin/providers/{id}` → 200 + 级联删除
- `DELETE /admin/models/{id}` → 200 + 级联删除绑定

### 8.2 前端测试

- 项目现有前端无测试基础设施（无 vitest/jest 配置）
- 本次不强制新增前端测试
- 后续如需补充，建议引入 vitest + @testing-library/react

### 8.3 国际化（i18n）

所有新增 UI 文本走 i18n，在 `en.json` 和 `zh.json` 中新增：

```json
{
  "provider": {
    "create": "新建供应商",
    "edit": "编辑供应商",
    "delete": "删除供应商",
    "name": "供应商名称",
    "namePlaceholder": "输入供应商名称",
    "deleteConfirm": "删除将同时删除该供应商下的所有模型，此操作不可恢复",
    "nameExists": "供应商名称已存在"
  },
  "model": {
    "create": "新建模型",
    "edit": "编辑模型",
    "delete": "删除模型",
    "clientName": "Client Name",
    "clientNamePlaceholder": "如 claude-sonnet-4-20250514",
    "priceInput": "输入价格",
    "priceOutput": "输出价格",
    "currency": "币种",
    "contextWindow": "上下文窗口",
    "provider": "所属供应商",
    "deleteConfirm": "删除将同时解除所有渠道对该模型的绑定"
  },
  "channel": {
    "create": "新建渠道",
    "edit": "编辑渠道",
    "delete": "删除渠道",
    "name": "渠道名称",
    "apiKeyRef": "API Key 引用",
    "baseUrl": "Base URL",
    "protocol": "协议",
    "billingType": "计费类型",
    "priority": "优先级",
    "monthlyQuota": "月度配额",
    "quotaPolicy": "配额策略",
    "enabled": "启用",
    "testConnection": "测试连接",
    "testSuccess": "连接成功，延迟 {latency}ms",
    "testFailed": "连接失败: {reason}",
    "deleteConfirm": "确定删除该渠道？此操作不可恢复",
    "health": {
      "healthy": "正常",
      "degraded": "降级",
      "cooldown": "冷却中",
      "unavailable": "不可用"
    },
    "binding": {
      "create": "绑定模型",
      "edit": "编辑绑定",
      "delete": "解除绑定",
      "clientModel": "客户端模型",
      "upstreamName": "上游名称",
      "deleteConfirm": "确定解除该模型的绑定？"
    }
  }
}
```
