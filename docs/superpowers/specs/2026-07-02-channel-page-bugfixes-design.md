# 渠道管理页面三项 Bug 修复设计

**日期**: 2026-07-02
**范围**: `apps/desktop/src/pages/ChannelPage.tsx`（仅前端）

---

## 1. 问题概述

渠道管理页面存在三个 Bug：

| # | Bug | 现象 |
|---|-----|------|
| 1 | 测试链接点击无反应 | 点击"测试连接"按钮后无任何用户可见反馈 |
| 2 | 渠道没有默认选中 | 进入页面后渠道列表为空选状态，右侧详情面板显示空占位 |
| 3 | 模型没有默认选中 | 同上，模型列表也无默认选中 |

---

## 2. 根因分析

### Bug 1：测试链接无反馈

后端 `test_channel_connection` 命令已完整实现（向 Proxy Admin API 发送 probe 请求，解析结果），前端 `invoke.ts` 也已正确封装。但 `ChannelPage.tsx` 中的 `handleTestChannel` 处理器：

```typescript
const handleTestChannel = async (id: string): Promise<void> => {
  try {
    const result = await testChannelConnection(id);
    console.warn("Test result:", result); // 只打印到控制台
  } catch {
    // ignore — 错误被静默吞掉
  }
};
```

缺失：loading 状态、Toast 通知、内联结果展示、错误处理。

### Bug 2 & 3：无默认选中

`selectedChannelId` 和 `selectedModelId` 初始值均为 `null`，没有任何自动选中逻辑。用户必须手动点击才能查看详情。

---

## 3. 设计方案

### 3.1 测试连接：内联结果卡片 + Toast

#### 状态管理

```typescript
// 正在测试的渠道 ID（null 表示空闲）
const [testingChannel, setTestingChannel] = useState<string | null>(null);

// 测试结果，按渠道 ID 存储（结果跟随渠道）
const [testResults, setTestResults] = useState<Record<string, {
  success: boolean;
  latencyMs: number;
  message: string;
  timestamp: Date;
}>>({});
```

#### 数据流

```
用户点击 [测试连接]
  ├─ 1. setTestingChannel(id)          → 按钮显示 loading
  ├─ 2. 清除该渠道旧结果
  ├─ 3. await testChannelConnection(id)
  │     ├─ 成功 → setTestResults({ [id]: {...result, timestamp} })
  │     │         addToast(success/error, message)  ← 根据 result.success
  │     │         await fetchData(false)            ← 静默刷新列表
  │     └─ 异常 → setTestResults({ [id]: { success: false, message: error } })
  │               addToast("error", message)
  └─ 4. setTestingChannel(null)        → 恢复按钮
```

#### UI 变化

**按钮 Loading 状态**：

```
正常:   [🧪 测试连接]
测试中: [⟳ 测试中...]  (disabled)
```

**内联结果卡片**（Actions 按钮行下方展开）：

```
┌──────────────────────────────────────────────┐
│ [🧪 测试连接]  [📋 复制 URL]                  │
├──────────────────────────────────────────────┤
│ ✅ 连接成功                      245ms       │
│                                              │
│ 状态:    Healthy — HTTP 200                   │
│ 延迟:    245ms                               │
│ 探测模型: claude-3-haiku                      │
│ 测试时间: 2026-07-02 14:30:15                │
└──────────────────────────────────────────────┘
```

- 成功：绿色边框 + ✅ 图标
- 失败：红色边框 + ❌ 图标
- 卡片样式与现有 detail panel 一致（`border-slate-800 bg-slate-900/80`）

#### 结果跟随渠道

- 测试结果按渠道 ID 存储在 `Record<string, ...>` 中
- 切换到有缓存结果的渠道时自动展示
- 再次测试同一渠道会覆盖旧结果
- 切换渠道不会中断正在进行的测试请求

#### Toast 通知

使用已有的 `useToast` hook：

| 场景 | 类型 | 消息 |
|------|------|------|
| 连接成功 | `success` | `连接成功 — ${result.message}` |
| 连接失败 | `error` | `测试失败 — ${result.message}` |
| 网络/超时错误 | `error` | `测试失败 — ${errorMessage}` |

### 3.2 默认选中：首次第一 + 后续记忆

#### 策略

- **首次进入页面**：自动选中排序后列表中的第一个渠道/模型（渠道按健康状态+优先级排序，模型按当前 provider 过滤后的顺序）
- **后续进入**：从 `localStorage` 恢复上次选中的 ID
- **恢复时验证**：如果保存的 ID 已不存在（被删除），回退到排序后的第一个
- **运行中失效检测**：如果 `selectedChannelId` 指向的渠道不在当前列表中（被删除），自动回退到第一个

#### 实现

```typescript
const LS_SELECTED_CHANNEL = "tf_selectedChannelId";
const LS_SELECTED_MODEL = "tf_selectedModelId";

// 渠道默认选中（含运行中失效检测）
useEffect(() => {
  if (channels.length === 0) return;
  const currentValid = selectedChannelId && channels.some(c => c.id === selectedChannelId);
  if (currentValid) return; // 当前选中有效，无需变更
  const saved = localStorage.getItem(LS_SELECTED_CHANNEL);
  const savedValid = saved && channels.some(c => c.id === saved);
  setSelectedChannelId(savedValid ? saved : channels[0].id);
}, [channels, selectedChannelId]);

// 模型默认选中（含运行中失效检测）
useEffect(() => {
  if (models.length === 0) return;
  const currentValid = selectedModelId && models.some(m => m.id === selectedModelId);
  if (currentValid) return;
  const saved = localStorage.getItem(LS_SELECTED_MODEL);
  const savedValid = saved && models.some(m => m.id === saved);
  setSelectedModelId(savedValid ? saved : models[0].id);
}, [models, selectedModelId]);
```

#### 同步写入 localStorage

在用户点击选中渠道/模型的 `onClick` 处理器中：

```typescript
// 选中渠道时
localStorage.setItem(LS_SELECTED_CHANNEL, ch.id);

// 选中模型时
localStorage.setItem(LS_SELECTED_MODEL, m.id);
```

---

## 4. 改动清单

仅修改 `apps/desktop/src/pages/ChannelPage.tsx`：

| 改动 | 描述 |
|------|------|
| 引入 `useToast` | 从 `../components/Toast` 导入 |
| 新增 `testingChannel` 状态 | `string \| null`，标记正在测试的渠道 |
| 新增 `testResults` 状态 | `Record<string, TestResultEntry>`，按渠道存储结果 |
| 重写 `handleTestChannel` | 添加 loading、结果存储、Toast、自动刷新、错误处理 |
| 按钮 loading UI | 测试中显示 spinner + "测试中..."，禁用按钮 |
| 内联结果卡片 | Actions 下方条件渲染，展示延迟/状态/模型/时间 |
| `useEffect` 默认选中渠道 | 首次第一 + localStorage 恢复 |
| `useEffect` 默认选中模型 | 同上 |
| 选中时写入 localStorage | 渠道和模型的 onClick 处理器中 |

**不改动**：

- 后端 Rust 代码（`commands/channel.rs`）
- 前端 invoke 封装（`invoke.ts`）
- Toast 组件（`Toast.tsx`）
- 其他页面或组件

---

## 5. 测试方案

### 手动验证

- [ ] 进入渠道管理页面，确认渠道列表默认选中第一个
- [ ] 切换到模型 tab，确认模型列表默认选中第一个
- [ ] 选中一个渠道，点击"测试连接"，确认按钮变为 loading 状态
- [ ] 测试完成后，确认内联结果卡片显示（成功/失败）
- [ ] 确认 Toast 通知弹出
- [ ] 确认渠道列表健康状态图标更新
- [ ] 切换渠道后再切回，确认测试结果卡片仍然显示
- [ ] 刷新页面（F5），确认上次选中的渠道/模型被恢复
- [ ] 删除一个渠道后刷新，确认选中状态回退到第一个
