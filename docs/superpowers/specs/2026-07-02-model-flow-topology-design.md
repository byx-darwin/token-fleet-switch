# 模型路由拓扑 UI 设计

> 日期：2026-07-02
> 状态：设计中

## 概述

在 Dashboard 页面新增"模型路由拓扑"区块，以水平流程图形式可视化展示 **Model → Channel → Provider** 的路由结构，并通过 SVG 动画演示请求在主备 Channel 之间的流转与故障转移过程。

## 目标与非目标

**目标：**
- 基于现有配置数据（Model、Channel、Provider）静态展示路由拓扑
- 通过动画直观展示请求在主通道与备用通道之间的流转
- 支持点击 Channel 查看详细信息
- 零新依赖，复用现有 Tailwind + SVG + CSS 技术栈

**非目标：**
- 不接入实时请求数据（非 trace view）
- 不做 Channel 编辑操作（仅查看）
- 不新增路由/页面，仅作为 Dashboard 的一个 section

## 数据来源

复用现有前端 API，无需后端改动：

- `listModels()` — 获取所有逻辑模型
- `listProviders()` — 获取所有 Provider，构建 `Map<providerId, providerName>` 用于解析 Provider 名称
- `listChannels(modelId?)` — 获取某 Model 的 Channel 链（已按 `priority` 升序排列）
- `listChannelModels(channelId)` — 获取 Channel 绑定的 Model 信息（`upstreamName`）

Provider 名称解析路径：`Channel → (通过 Model 关联) → Model.providerId → Provider.name`。对于同一 Model 的所有 Channel，其 Provider 节点相同。

每条 Channel 包含以下关键字段：

| 字段 | 用途 |
|---|---|
| `priority` | 优先级编号，越小越优先 |
| `healthStatus` | 健康状态（`Ready` / `Partial` / `NotReady`） |
| `enabled` | 是否启用 |
| `consecutiveFailures` | 连续失败次数 |
| `cooldownUntil` | 冷却截止时间 |
| `baseUrl` | Provider 端点地址（需脱敏展示） |
| `protocol` | 协议类型 |
| `billingType` | 计费类型 |
| `monthlyQuota` | 月度配额 |
| `quotaPolicy` | 配额策略 |

## 视觉布局

### 位置

Dashboard 趋势图表 section 下方，`InviteEntry` 上方。

### 三层水平流程

```
┌──────────┐      ┌──────────┐  ──→  ┌──────────┐  ──→  ┌──────────┐
│  Model   │  →   │ Channel 1│      │ Channel 2│      │ Channel 3│
│ (client  │      │ (主通道)  │      │ (备用 1) │      │ (备用 2) │
│  name)   │      │  🟢      │      │  🟡      │      │  🔴      │
└──────────┘      └────┬─────┘      └────┬─────┘      └────┬─────┘
                       │                  │                  │
                  ┌────▼─────┐      ┌────▼─────┐      ┌────▼─────┐
                  │Provider A│      │Provider B│      │Provider A│
                  └──────────┘      └──────────┘      └──────────┘
```

- **Model 节点**：左侧垂直排列（当有多个 Model 时），每个 Model 独立一行
- **Channel 节点**：同一 Model 的多条 Channel 横向排列，箭头连接表示优先级顺序
- **Provider 节点**：每个 Channel 下方显示其 Provider 信息
- 主通道（priority 最小且 enabled + healthStatus = Ready）高亮显示，边框和文字更亮
- 备用通道逐级变暗（opacity 递减）
- 每个 Channel 左上角显示健康状态指示灯：
  - 🟢 `Ready`：绿色
  - 🟡 `Partial` 或有 cooldown：黄色
  - 🔴 `NotReady` 或 `!enabled`：红色

### 动画效果

**常态动画：**
- 健康的最高优先级 Channel（主通道）上，有 SVG 光点沿路径从 Model → Channel → Provider 流动
- 光点为品牌色（`#38bdf8`），大小适中，流动速度约 2 秒一个周期
- 备用通道静态，无动画

**模拟故障转移：**
- section 标题栏右侧提供"模拟故障转移"按钮
- 点击后：主通道的健康状态被本地模拟为 `NotReady`（仅视觉，不改真实数据），边框变红，动画停止
- 下一健康的 Channel 自动升级为主通道，开始播放流动动画
- 再次点击按钮（此时变为"恢复"），还原所有状态

**实现方式：**
- 使用 SVG `<path>` 绘制箭头连线
- 光点用 SVG `<circle>` + CSS `@keyframes` + `offset-path` 沿路径运动
- 动画切换通过 React state 控制 CSS class 实现

## 详情抽屉

点击任意 Channel 节点，从页面右侧滑出抽屉面板（overlay，不改变布局）。

### 抽屉内容

| 字段 | 展示方式 |
|---|---|
| Channel 名称 | 标题 |
| healthStatus | 带颜色徽章 |
| protocol | 文本 |
| billingType | 文本 |
| baseUrl | 脱敏：仅显示 `scheme://host`，隐藏 path 和 query |
| upstreamName | 该 Model 在此 Channel 对应的上游模型名 |
| priority | 数字 |
| consecutiveFailures | 数字 |
| cooldownUntil | 格式化时间，无则显示"—" |
| monthlyQuota | 数字，无则显示"无限" |
| quotaPolicy | 文本 |

### 交互

- 点击遮罩层或按 `Esc` 关闭抽屉
- 抽屉进入动画：从右侧滑入，200ms ease-out
- 同一时间只能打开一个 Channel 的详情

## 空状态

当没有任何 Model 或 Channel 时，显示空状态提示：
- 图标 + 文字："暂无路由配置，请先到通道页面添加模型和通道"
- 提供跳转到 ChannelPage 的链接按钮

## 组件拆分

| 组件 | 职责 |
|---|---|
| `RouteTopologySection` | Dashboard 内的顶层 section，负责数据获取和布局 |
| `ModelFlowRow` | 单个 Model 的一行流程，包含 Model 节点 + Channel 链 + Provider |
| `ChannelNode` | 单个 Channel 节点，展示状态灯 + 名称 + 动画锚点 |
| `ProviderNode` | 单个 Provider 节点，显示 Provider 名称 |
| `FlowArrow` | SVG 箭头连线，支持动画光点 |
| `ChannelDetailDrawer` | 右侧详情抽屉面板 |

## 国际化

所有新增文本通过 `react-i18next` 国际化，key 前缀为 `dashboard.topology.*`：

- `dashboard.topology.title` — "模型路由拓扑"
- `dashboard.topology.simulateFailover` — "模拟故障转移"
- `dashboard.topology.restore` — "恢复"
- `dashboard.topology.empty` — "暂无路由配置..."
- `dashboard.topology.primary` — "主通道"
- `dashboard.topology.backup` — "备用"
- `dashboard.topology.detail.*` — 抽屉内各字段标签

## 验证策略

- 单元测试：`ModelFlowRow` 的渲染逻辑（Channel 排序、主备判定、状态灯颜色）
- 单元测试：`baseUrl` 脱敏函数
- 单元测试：故障转移模拟状态切换逻辑
- 手动验证：动画效果、抽屉交互、空状态

## 约束

- 不引入新依赖
- 不修改后端代码
- 不改变 Sidebar 导航结构
- 所有数据来自现有 `invoke` API
