# 渠道管理模型选择器 — 厂商筛选功能设计

**日期：** 2026-07-18
**状态：** 设计中
**关联 Issue：** 待创建

## 背景

渠道管理页面（ChannelPage）在渠道新增模型绑定时的模型选择下拉列表是一个扁平的 `<Select>` 组件，所有模型以单列表形式展示。当模型数量较多时，用户难以快速定位目标模型。

Agent 配置页面（AgentConfigPage）已有一个双列布局的 `ModelPicker` 组件：左侧为厂商/供应商列表（点击筛选），右侧为选中厂商下的模型列表。用户体验良好。

**目标：** 将 ChannelPage 的模型选择下拉列表改造为与 AgentConfigPage 一致的厂商筛选交互，同时抽取共享组件，避免代码重复。

## 设计决策

### 组件复用策略

**选择：方案 A — 双模式共享 ModelPicker**

抽取一个通用 `ModelPicker` 组件到 `components/` 目录，通过 `mode` 属性区分两种使用场景：

- `mode="id"` — value/onChange 使用模型 UUID（Channel 页面）
- `mode="name"` — value/onChange 使用模型名称字符串（AgentConfig 页面，保持现有行为）

排除方案 B（纯 ID 模式需要改动 AgentConfig 较多逻辑）和方案 C（布局外壳方式代码重复度高）。

## 组件设计

### 文件位置

```
apps/desktop/src/components/model-picker.tsx  (新建)
```

### Props 接口

```tsx
interface ModelPickerProps {
  /** 当前选中的值 */
  value: string;
  /** 值变更回调 */
  onChange: (value: string) => void;
  /** 供应商列表 */
  providers: { id: string; name: string }[];
  /** 模型列表 */
  models: { id: string; providerId: string; clientName: string }[];
  /**
   * 可选值过滤集合 — 只有在此集合中的模型才显示。
   * 内容取决于 mode: mode="id" 时为模型 UUID, mode="name" 时为模型名称。
   * 未提供时所有模型均可选。
   */
  availableModels?: string[];
  /** 值模式: "id" 用模型 UUID, "name" 用模型名称。默认 "id" */
  mode?: "id" | "name";
  /** 占位文本 */
  placeholder?: string;
}
```

### 内部逻辑

- `availableModels` 过滤哪些模型可选，内容取决于 `mode`：`mode="id"` 时为模型 UUID，`mode="name"` 时为模型名称
- 未提供 `availableModels` 时所有模型均可选
- 内部将 `availableModels` 转为 `Set<string>` 做 O(1) 匹配
- `mode="id"` 时 value/onChange 使用 `model.id`
- `mode="name"` 时 value/onChange 使用 `model.clientName`
- 两列布局：左侧厂商列表（hover/click 切换），右侧当前厂商的模型列表
- 只展示有可用模型的厂商，并显示数量角标
- `providerModels` Map 和 `filteredProviders` 使用 `useMemo` 缓存

## 页面集成

### ChannelPage 改动

**位置：** `ChannelPage.tsx` 第 2076-2090 行（inline bind form 的模型选择区域）

- 移除现有的 `<Select>` 组件
- 替换为 `<ModelPicker>` 组件，传入 `mode="id"`
- 传入 `availableModels`（排除当前渠道已绑定的模型 ID）
- 传入 `providers` 和 `models` 数据

```tsx
// 改动前
<Select value={inlineBindForm.modelId} onValueChange={handleModelSelect}>
  <SelectTrigger><SelectValue placeholder={...} /></SelectTrigger>
  <SelectContent>
    {availableModels.map((m) => (
      <SelectItem key={m.id} value={m.id}>{m.clientName}</SelectItem>
    ))}
  </SelectContent>
</Select>

// 改动后
<ModelPicker
  value={inlineBindForm.modelId}
  onChange={handleModelSelect}
  providers={providersWithModels}
  models={allModels}
  availableModels={availableModelIds}
  mode="id"
  placeholder={t("channels.selectModelPlaceholder")}
/>
```

### AgentConfigPage 改动

**位置：** 文件内局部 `ModelPicker` 函数定义（第 73-192 行）

- 删除文件内的局部 `ModelPicker` 函数
- 改为从 `components/model-picker.tsx` 导入共享组件
- 传入 `mode="name"`（保持现有行为不变）
- 适配 props 格式

## 边界情况与交互

### 空状态

| 场景 | 行为 |
|------|------|
| 无可用模型 | 右侧面板显示 "无可用模型" 提示 |
| 某厂商下无可用模型 | 该厂商不在左侧列表中显示 |
| 所有厂商都无可用模型 | 下拉面板仍可打开，显示空状态 |

### 交互行为

- 点击触发按钮打开下拉面板，点击面板外部自动关闭
- 左侧厂商列表：hover 切换高亮，click 锁定选中
- 右侧模型列表：点击选中后自动关闭面板
- 面板固定宽度 `420px`，高度 `280px`
- 面板 z-index `50`

### 性能

- `providerModels` Map 使用 `useMemo` 缓存
- `filteredProviders` 使用 `useMemo` 缓存
- `availableModels` 转换为 `Set<string>` 做 O(1) 查找

## 测试策略

- 单元测试：验证 `mode="id"` 和 `mode="name"` 的 value/onChange 行为
- 单元测试：验证 `availableModels` 过滤逻辑
- 单元测试：验证厂商筛选（只显示有可用模型的厂商）
- 手动验证：ChannelPage 绑定模型流程
- 手动验证：AgentConfigPage 模型选择流程（回归测试）
