# 渠道管理 UI 补齐设计

> 日期：2026-07-09
> 状态：设计中

## 概述

补齐 ChannelPage 中渠道管理的 UI 功能：新增渠道、删除渠道、编辑更多字段（baseUrl、billingType）、以及在渠道详情中直接操作绑定模型。同时扩展后端 Admin API 以支持这些功能。

## 目标与非目标

**目标：**
- 在渠道列表添加"新增渠道"按钮和创建表单
- 在渠道详情添加删除渠道按钮
- 允许编辑渠道的 `baseUrl` 和 `billingType` 字段
- 在渠道详情的绑定模型列表中，每个绑定可点击编辑/删除
- 一次性补齐后端 Admin API 缺失的能力

**非目标：**
- 不修改代理（agent-proxy-rust）的代码
- 不新增缓存价格字段（已取消）
- 不做批量操作
- 不做渠道的拖拽排序或复杂交互

## 现状分析

### 后端现状

| 端点 | 状态 | 说明 |
|------|------|------|
| `POST /admin/channels` | ❌ 缺失 | 创建渠道（Tauri 命令存在但调用会 404） |
| `GET /admin/channels` | ✅ 已有 | 列表查询 |
| `GET /admin/channels/{id}` | ✅ 已有 | 详情查询 |
| `PUT /admin/channels/{id}` | ✅ 已有 | 更新（仅支持 name/enabled/priority/monthly_quota/quota_policy/protocols） |
| `DELETE /admin/channels/{id}` | ✅ 已有 | 删除渠道 |

**`UpdateChannelBody` 现有字段**：
- `name`, `enabled`, `priority`, `monthly_quota`, `quota_policy`, `protocols`, `force_protocol`

**缺失字段**：
- `base_url`, `billing_type`

### 前端现状

**Hooks（已有但部分未使用）**：
- ✅ `useCreateChannel` — 未导入到 ChannelPage
- ✅ `useDeleteChannel` — 未导入到 ChannelPage
- ✅ `useUpdateChannel` — 已使用
- ✅ `useCreateChannelBinding` / `useUpdateChannelBinding` / `useDeleteChannelBinding` — 已使用

**UI 缺失**：
- ❌ 渠道列表头部没有"新增渠道"按钮
- ❌ 渠道详情面板没有删除按钮
- ❌ 编辑表单不能编辑 `baseUrl`、`billingType`
- ❌ 渠道详情的绑定模型列表只读，无法操作

## 设计方案

### 1. 后端 Admin API 扩展

#### 1.1 新增 `POST /admin/channels` 路由

**处理程序**：`create_channel_handler`

**请求体字段**：

| 字段 | 类型 | 必填 | 说明 |
|------|------|------|------|
| `name` | String | ✅ | 渠道名称 |
| `baseUrl` | String | ✅ | API 基础 URL |
| `apiKey` | String | 可选 | API Key（也可后续通过 `/api-key` endpoint 设置） |
| `protocol` | String | ✅ | 默认协议（AnthropicMessages / OpenaiChat / OpenaiResponses） |
| `protocols` | String | 可选 | JSON 格式的协议列表 `[{"protocol":"...","path":"..."}]` |
| `billingType` | String | ✅ | 计费类型（Metered / FlatFee） |
| `priority` | u32 | ✅ | 优先级（越小越优先） |
| `monthlyQuota` | u64 | 可选 | 月度配额 |
| `quotaPolicy` | String | 可选 | 配额策略（FallbackToMetered / Block），默认 FallbackToMetered |

**创建流程**：
1. 验证必填字段（name, baseUrl, protocol, billingType, priority）
2. 使用 `local_pool` 直接写入 `channels` 表（因为代理的 `Storage` trait 没有 create channel 方法）
3. 如果有 `apiKey`，调用代理的 `PUT /admin/channels/{id}/api-key` 存储 API Key
4. 热重载渠道列表（`reload_channels()`）
5. 返回创建的 Channel 对象

**SQL 插入**（参考现有 migration 的 channels 表结构）：
```sql
INSERT INTO channels
(id, name, api_key_ref, base_url, protocol, protocols, billing_type, priority, enabled,
 health_status, consecutive_failures, monthly_quota, quota_policy, created_at)
VALUES
(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, 'Healthy', 0, ?9, ?10, ?11)
```

**错误处理**：
- 400：缺少必填字段或无效 UUID/枚举值
- 500：数据库错误

#### 1.2 扩展 `UpdateChannelBody` 结构

新增字段：
```rust
struct UpdateChannelBody {
    // ... 现有字段
    base_url: Option<String>,
    billing_type: Option<String>,
}
```

修改 `update_channel` 处理程序：
- 从 `body.base_url` 和 `body.billing_type` 读取新字段
- 调用 `state.storage.update_channel()` 时传入新字段（需要代理的 `Storage` trait 支持，或者使用 `local_pool` 直接更新）

**注意**：代理的 `Storage::update_channel` 方法可能不支持 `base_url` 和 `billing_type` 的更新。需要检查代理的 `Storage` trait 定义，如果缺少，可能需要：
- 方案 A：使用 `local_pool` 直接执行 UPDATE SQL
- 方案 B：扩展代理的 `Storage` trait（不推荐，因为需要修改代理代码）

**推荐方案 A**：使用 `local_pool` 直接更新 `base_url` 和 `billing_type`，保持与代理代码解耦。

### 2. Tauri 命令更新

#### 2.1 更新 `update_channel` 命令

新增参数：
```rust
pub async fn update_channel(
    id: String,
    name: Option<String>,
    enabled: Option<bool>,
    priority: Option<u32>,
    monthly_quota: Option<u64>,
    quota_policy: Option<String>,
    api_key_ref: Option<String>,
    base_url: Option<String>,       // 新增
    billing_type: Option<String>,   // 新增
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String>
```

更新 JSON body 包含新字段。

### 3. 前端 UI 补齐

#### 3.1 新增渠道对话框

**触发位置**：渠道列表头部（`Channels (N)` 旁）添加 `<Plus>` 按钮

**对话框结构**（参考现有的 Provider Dialog）：
```
┌─────────────────────────────────────┐
│ 新建渠道                             │
│ 创建一个新的 API 渠道连接             │
├─────────────────────────────────────┤
│ 名称 *                               │
│ [                            ]      │
│                                      │
│ Base URL *                           │
│ [                            ]      │
│                                      │
│ API Key（可选）                       │
│ [                            ] 🔒   │
│                                      │
│ 协议 *                               │
│ [AnthropicMessages        ▼]        │
│                                      │
│ 计费类型 *                            │
│ [Metered                  ▼]        │
│                                      │
│ 优先级 *                              │
│ [1                           ]      │
│                                      │
│ 月度配额（可选）                      │
│ [                            ]      │
│                                      │
│ 配额策略                              │
│ [FallbackToMetered        ▼]        │
├─────────────────────────────────────┤
│              [取消] [创建]           │
└─────────────────────────────────────┘
```

**表单状态**：
```typescript
const [createChannelDialogOpen, setCreateChannelDialogOpen] = useState(false);
const [newChannelForm, setNewChannelForm] = useState({
  name: "",
  baseUrl: "",
  apiKey: "",
  protocol: "AnthropicMessages",
  billingType: "Metered",
  priority: "1",
  monthlyQuota: "",
  quotaPolicy: "FallbackToMetered",
});
```

**提交逻辑**：
```typescript
const handleCreateChannel = async () => {
  try {
    await createChannel.mutateAsync({
      modelId: "",  // 创建时不绑定模型
      name: newChannelForm.name.trim(),
      baseUrl: newChannelForm.baseUrl.trim(),
      apiKey: newChannelForm.apiKey,
      protocol: newChannelForm.protocol,
      billingType: newChannelForm.billingType,
      priority: parseInt(newChannelForm.priority, 10) || 1,
      monthlyQuota: newChannelForm.monthlyQuota
        ? parseInt(newChannelForm.monthlyQuota, 10)
        : undefined,
      quotaPolicy: newChannelForm.quotaPolicy,
    });
    setCreateChannelDialogOpen(false);
    toast.success(t("channels.channelCreated") ?? "Channel created");
  } catch (e) {
    toast.error(`${t("channels.createFailed") ?? "Create failed"}: ${String(e)}`);
  }
};
```

**注意**：`create_channel` Tauri 命令需要 `model_id` 参数，但创建渠道时不一定需要绑定模型。需要修改 Tauri 命令，将 `model_id` 改为可选，或在后端忽略这个参数。

#### 3.2 删除渠道按钮

**触发位置**：渠道详情面板头部（渠道名称右侧）

**UI**：
```tsx
<div className="flex items-center justify-between">
  <div>
    <h3 className="text-base font-semibold">{selectedChannel.name}</h3>
    {/* ... */}
  </div>
  <div className="flex items-center gap-1">
    <Button variant="ghost" size="icon-xs" onClick={handleStartEditChannel}>
      <Edit2 className="h-3.5 w-3.5" />
    </Button>
    <Button
      variant="ghost"
      size="icon-xs"
      onClick={() => setDeletingChannelId(selectedChannel.id)}
      className="text-destructive hover:text-destructive"
    >
      <Trash2 className="h-3.5 w-3.5" />
    </Button>
  </div>
</div>
```

**确认对话框**：复用现有的 `ConfirmDeleteDialog` 组件

**删除逻辑**：
```typescript
const handleDeleteChannel = async () => {
  if (!selectedChannel) return;
  try {
    await deleteChannel.mutateAsync(selectedChannel.id);
    setSelectedChannelId(null);
    localStorage.removeItem(LS_SELECTED_CHANNEL);
    toast.success(t("channels.channelDeleted") ?? "Channel deleted");
  } catch (e) {
    toast.error(`${t("channels.deleteFailed") ?? "Delete failed"}: ${String(e)}`);
  }
};
```

#### 3.3 渠道详情编辑更多字段

在现有的 `channelEditForm` 中新增：
```typescript
const [channelEditForm, setChannelEditForm] = useState({
  name: "",
  priority: "",
  enabled: true,
  monthlyQuota: "",
  quotaPolicy: "FallbackToMetered",
  apiKeyRef: "",
  baseUrl: "",       // 新增
  billingType: "",   // 新增
});
```

在 `handleStartEditChannel` 中初始化新字段：
```typescript
setChannelEditForm({
  // ... 现有字段
  baseUrl: selectedChannel.baseUrl,
  billingType: selectedChannel.billingType,
});
```

在编辑表单 UI 中添加输入框：
```tsx
<Field label={t("channels.baseUrl")}>
  <Input
    value={channelEditForm.baseUrl}
    onChange={(e) => setChannelEditForm((f) => ({ ...f, baseUrl: e.target.value }))}
    placeholder="https://api.example.com"
  />
</Field>
<Field label={t("channels.billingLabel")}>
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

在 `handleSaveChannel` 中传递新字段：
```typescript
await updateChannel.mutateAsync({
  // ... 现有字段
  baseUrl: channelEditForm.baseUrl.trim() || undefined,
  billingType: channelEditForm.billingType || undefined,
});
```

#### 3.4 渠道详情中操作绑定模型

在渠道详情的"Bound models"列表中，每个绑定项右侧添加操作按钮：

```tsx
{channelBoundModels.map((cm) => {
  const { displayName, displayCurrency, displayInput, displayOutput } =
    resolveBindingDisplay(cm, models, t("channels.unknown"));
  const isEditingThisBinding = editingBindingId === cm.modelId;

  return (
    <div key={cm.modelId} className="px-3 py-2">
      <div className="flex items-center justify-between">
        <div className="min-w-0 flex-1">
          <p className="text-sm font-medium truncate">{displayName}</p>
          <p className="text-xs text-muted-foreground">
            {displayCurrency === "CNY" ? "¥" : "$"}{displayInput}/M in · {displayCurrency === "CNY" ? "¥" : "$"}{displayOutput}/M out
          </p>
        </div>
        <div className="flex items-center gap-1 ml-2">
          <Button
            variant="ghost"
            size="icon-xs"
            onClick={() => {
              if (isEditingThisBinding) {
                // 保存逻辑
              } else {
                setEditingBindingId(cm.modelId);
                // 初始化编辑表单
              }
            }}
          >
            {isEditingThisBinding ? <Save className="h-3.5 w-3.5" /> : <Edit2 className="h-3.5 w-3.5" />}
          </Button>
          <Button
            variant="ghost"
            size="icon-xs"
            onClick={() => setDeletingBindingId(cm.modelId)}
            className="text-destructive hover:text-destructive"
          >
            <Trash2 className="h-3.5 w-3.5" />
          </Button>
        </div>
      </div>

      {/* 内联编辑表单 */}
      {isEditingThisBinding && (
        <div className="mt-2 space-y-2 rounded-lg border border-primary/30 bg-primary/5 p-2">
          {/* upstreamName, priceInput, priceOutput, currency, protocol 输入框 */}
          <div className="flex justify-end gap-2">
            <Button variant="outline" size="sm" onClick={() => setEditingBindingId(null)}>
              {t("common.cancel")}
            </Button>
            <Button size="sm" onClick={handleSaveChannelBinding}>
              {t("common.save")}
            </Button>
          </div>
        </div>
      )}
    </div>
  );
})}
```

**状态管理**：
```typescript
const [editingBindingId, setEditingBindingId] = useState<string | null>(null);
const [channelBindingEditForm, setChannelBindingEditForm] = useState({
  upstreamName: "",
  priceInput: "",
  priceOutput: "",
  currency: "USD",
  protocol: "OpenaiChat" as Protocol,
  path: "/v1/chat/completions",
});
```

**删除绑定**：复用现有的 `ConfirmDeleteDialog`，调用 `deleteBinding.mutateAsync({ channelId, modelId })`。

### 4. i18n 新增翻译键

**中文**：
```typescript
channels.newChannel: "新建渠道",
channels.newChannelDesc: "创建一个新的 API 渠道连接",
channels.channelName: "渠道名称",
channels.channelNamePlaceholder: "例如: Anthropic Direct",
channels.baseUrlPlaceholder: "例如: https://api.anthropic.com",
channels.apiKey: "API Key",
channels.apiKeyPlaceholder: "sk-...",
channels.protocolPlaceholder: "选择协议",
channels.billingPlaceholder: "选择计费类型",
channels.priorityPlaceholder: "优先级（数字越小越优先）",
channels.monthlyQuotaPlaceholder: "可选，留空表示不限制",
channels.channelCreated: "渠道创建成功",
channels.channelDeleted: "渠道删除成功",
channels.deleteChannelConfirm: "确定要删除渠道 "{name}" 吗？",
channels.deleteChannelWarning: "此操作不可撤销，所有绑定将同时删除。",
channels.editBinding: "编辑绑定",
channels.deleteBindingConfirm: "确定要删除这个绑定吗？",
```

**英文**：
```typescript
channels.newChannel: "New Channel",
channels.newChannelDesc: "Create a new API channel connection",
channels.channelName: "Channel Name",
channels.channelNamePlaceholder: "e.g. Anthropic Direct",
channels.baseUrlPlaceholder: "e.g. https://api.anthropic.com",
channels.apiKey: "API Key",
channels.apiKeyPlaceholder: "sk-...",
channels.protocolPlaceholder: "Select protocol",
channels.billingPlaceholder: "Select billing type",
channels.priorityPlaceholder: "Priority (lower number = higher priority)",
channels.monthlyQuotaPlaceholder: "Optional, leave empty for unlimited",
channels.channelCreated: "Channel created",
channels.channelDeleted: "Channel deleted",
channels.deleteChannelConfirm: "Are you sure you want to delete channel "{name}"?",
channels.deleteChannelWarning: "This action cannot be undone. All bindings will be deleted.",
channels.editBinding: "Edit Binding",
channels.deleteBindingConfirm: "Are you sure you want to delete this binding?",
```

## 实现顺序

1. **后端 Admin API**：
   - 新增 `POST /admin/channels` 路由和处理程序
   - 扩展 `UpdateChannelBody` 和 `update_channel` 处理程序
   - 更新路由注册

2. **Tauri 命令**：
   - 更新 `update_channel` 命令参数
   - 确认 `create_channel` 命令的 `model_id` 参数处理（改为可选或后端忽略）

3. **前端 hooks 更新**：
   - 确认 `useCreateChannel` 和 `useDeleteChannel` 的参数类型正确

4. **前端 UI**：
   - 新增渠道对话框
   - 删除渠道按钮和确认对话框
   - 渠道详情编辑更多字段
   - 渠道详情中操作绑定模型

5. **i18n 翻译**

6. **测试**：
   - 后端 API 单元测试
   - 前端组件测试（如需要）

## 风险与注意事项

1. **`create_channel` 命令的 `model_id` 参数**：当前命令需要 `model_id`，但创建渠道时不一定绑定模型。需要修改命令签名或在后端忽略这个参数。

2. **代理的 `Storage` trait 限制**：代理的 `Storage::update_channel` 可能不支持 `base_url` 和 `billing_type` 的更新。推荐方案是使用 `local_pool` 直接执行 UPDATE SQL。

3. **API Key 存储**：创建渠道时传入的 `apiKey` 需要通过代理的 `PUT /admin/channels/{id}/api-key` endpoint 存储，不能直接写入数据库（因为 API Key 是加密存储的）。

4. **热重载**：创建/更新/删除渠道后都需要调用 `reload_channels()` 使变更立即生效。

5. **事务一致性**：创建渠道时，如果 API Key 设置失败，应该回滚渠道创建。需要在处理程序中实现事务控制。

## 验收标准

- [ ] 渠道列表头部有"新增渠道"按钮，点击弹出创建表单
- [ ] 创建表单包含所有必填字段（name, baseUrl, protocol, billingType, priority）
- [ ] 创建成功后，新渠道出现在列表中
- [ ] 渠道详情面板有删除按钮，点击弹出确认对话框
- [ ] 删除确认后，渠道从列表中移除
- [ ] 渠道详情编辑模式下，可以修改 baseUrl 和 billingType
- [ ] 渠道详情的绑定模型列表中，每个绑定有编辑和删除按钮
- [ ] 点击编辑按钮，展开内联表单，可以修改 upstreamName、priceInput、priceOutput、currency、protocol
- [ ] 点击删除按钮，弹出确认对话框，确认后删除绑定
- [ ] 所有新增文本支持中英文切换
- [ ] 所有操作有成功/失败提示
