<!-- Issue: #3 -->
# 模型路由拓扑 UI 实现计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 在 Dashboard 页面新增"模型路由拓扑"区块，以水平流程图 + SVG 动画展示 Model → Channel → Provider 路由结构及主备故障转移效果。

**Architecture:** 纯前端实现，组件拆分为 `topology/` 目录下的 6 个 React 组件 + 1 个工具模块。数据复用现有 `invoke` API（`listModels`、`listProviders`、`listChannels`、`listChannelModels`），无需后端改动。动画用 SVG `<circle>` + CSS `@keyframes` + `offset-path` 实现。

**Tech Stack:** React 19, TypeScript, Tailwind CSS, SVG, CSS animations, Vitest, react-i18next

## Global Constraints

- 不引入新 npm 依赖
- 不修改后端代码（`crates/` 和 `apps/server/`）
- 不改变 Sidebar 导航结构
- 所有数据来自现有 `invoke` API
- 所有新增文本通过 `react-i18next` 国际化
- 代码风格遵循 `CLAUDE.md` 中的 Rust/Cargo 和 TypeScript 规范

## GitHub Issue 规划

**Issue 标题:** feat: 模型路由拓扑可视化 UI

**Issue 标签:** enhancement,frontend,priority:medium

**Issue 描述:**
在 Dashboard 新增"模型路由拓扑"区块，以水平流程图展示 Model → Channel → Provider 路由结构。
通过 SVG 动画演示请求在主备 Channel 之间的流转与故障转移过程。
支持点击 Channel 查看详情抽屉， baseUrl 脱敏显示。

**验收标准:**
- [ ] 所有任务完成
- [ ] 测试通过（单元测试 + 组件测试）
- [ ] 代码审查通过
- [ ] 文档更新
- [ ] 覆盖率 > 80%

**关联:**
- 计划文件: `docs/superpowers/plans/2026-07-02-model-flow-topology.md`
- 设计文档: `docs/superpowers/specs/2026-07-02-model-flow-topology-design.md`

## File Structure

```
apps/desktop/src/
├── components/
│   └── topology/
│       ├── topologyUtils.ts          # 工具函数：baseUrl 脱敏、健康状态判定、主通道选择
│       ├── topologyUtils.test.ts     # 工具函数单元测试
│       ├── FlowArrow.tsx             # SVG 箭头连线 + 动画光点
│       ├── ChannelNode.tsx           # Channel 节点卡片（状态灯 + 名称 + 点击详情）
│       ├── ProviderNode.tsx          # Provider 节点卡片
│       ├── ModelFlowRow.tsx          # 单个 Model 的一行流程
│       ├── ChannelDetailDrawer.tsx   # 右侧详情抽屉面板
│       └── RouteTopologySection.tsx  # Dashboard 顶层 section（数据获取 + 布局 + 故障转移模拟）
├── pages/
│   └── Dashboard.tsx                 # [修改] 在趋势图表后插入 RouteTopologySection
└── i18n/
    ├── zh.ts                         # [修改] 添加 dashboard.topology.* 键
    └── en.ts                         # [修改] 添加 dashboard.topology.* 键
```

---

## Tasks

### Task 1: 创建 Issue

**Description:** 从 "Issue 规划" 部分提取信息，创建 Issue 并保存编号到 `.claude/gh-issue/current-issue.txt`。

- [ ] **Step 1: 运行 scripts/create-issue.sh**

```bash
bash /Users/byx/.claude/skills/writing-plans-with-issue/scripts/create-issue.sh docs/superpowers/plans/2026-07-02-model-flow-topology.md
```

- [ ] **Step 2: 验证 Issue 已创建**

```bash
cat .claude/gh-issue/current-issue.txt
gh issue view "$(cat .claude/gh-issue/current-issue.txt)"
```

### Task 2: 同步 Issue 状态为 in-progress

**Description:** 将 Issue 状态更新为 `status: in-progress`，表示开发已开始。

- [ ] **Step 1: 运行 scripts/sync-status.sh**

```bash
bash /Users/byx/.claude/skills/writing-plans-with-issue/scripts/sync-status.sh in-progress
```

- [ ] **Step 2: 确认**

```bash
echo "✅ Issue #$(cat .claude/gh-issue/current-issue.txt) 已标记为 in-progress"
```

### Task 3: 工具函数 — topologyUtils（TDD）

**Files:**
- Create: `apps/desktop/src/components/topology/topologyUtils.ts`
- Test: `apps/desktop/src/components/topology/topologyUtils.test.ts`

**Interfaces:**
- Consumes: `Channel` type from `invoke.ts`
- Produces: `maskBaseUrl(url: string): string`, `getHealthColor(channel: Channel): "green" | "yellow" | "red"`, `selectPrimaryChannel(channels: Channel[]): Channel | null`

- [ ] **Step 1: 写失败测试**

创建 `apps/desktop/src/components/topology/topologyUtils.test.ts`：

```typescript
import { describe, it, expect } from "vitest";
import { maskBaseUrl, getHealthColor, selectPrimaryChannel } from "./topologyUtils";
import type { Channel } from "../../invoke";

function makeChannel(overrides: Partial<Channel>): Channel {
  return {
    id: "ch-1",
    name: "test-channel",
    apiKeyRef: "key-1",
    baseUrl: "https://api.example.com",
    protocol: "AnthropicMessages",
    protocols: "anthropic",
    billingType: "Metered",
    priority: 1,
    enabled: true,
    healthStatus: "Ready",
    cooldownUntil: null,
    consecutiveFailures: 0,
    monthlyQuota: null,
    quotaPolicy: "FallbackToMetered",
    createdAt: "2026-01-01T00:00:00Z",
    ...overrides,
  };
}

describe("maskBaseUrl", () => {
  it("should show only scheme and host", () => {
    expect(maskBaseUrl("https://api.example.com/v1/messages")).toBe("https://api.example.com");
  });

  it("should handle URL with query string", () => {
    expect(maskBaseUrl("https://api.example.com/path?key=value")).toBe("https://api.example.com");
  });

  it("should handle URL with port", () => {
    expect(maskBaseUrl("http://localhost:8080/api/v1")).toBe("http://localhost:8080");
  });

  it("should return original string for invalid URL", () => {
    expect(maskBaseUrl("not-a-url")).toBe("not-a-url");
  });
});

describe("getHealthColor", () => {
  it("should return green for Ready + enabled", () => {
    expect(getHealthColor(makeChannel({ healthStatus: "Ready", enabled: true }))).toBe("green");
  });

  it("should return red for NotReady", () => {
    expect(getHealthColor(makeChannel({ healthStatus: "NotReady" }))).toBe("red");
  });

  it("should return red for disabled channel", () => {
    expect(getHealthColor(makeChannel({ enabled: false }))).toBe("red");
  });

  it("should return yellow for Partial status", () => {
    expect(getHealthColor(makeChannel({ healthStatus: "Partial" }))).toBe("yellow");
  });

  it("should return yellow for channel with cooldown", () => {
    expect(getHealthColor(makeChannel({ cooldownUntil: "2026-12-31T00:00:00Z" }))).toBe("yellow");
  });
});

describe("selectPrimaryChannel", () => {
  it("should return the enabled+Ready channel with lowest priority", () => {
    const channels = [
      makeChannel({ priority: 2, enabled: true, healthStatus: "Ready" }),
      makeChannel({ priority: 1, enabled: true, healthStatus: "Ready" }),
      makeChannel({ priority: 3, enabled: true, healthStatus: "Ready" }),
    ];
    const primary = selectPrimaryChannel(channels);
    expect(primary?.priority).toBe(1);
  });

  it("should skip disabled channels", () => {
    const channels = [
      makeChannel({ id: "1", priority: 1, enabled: false, healthStatus: "Ready" }),
      makeChannel({ id: "2", priority: 2, enabled: true, healthStatus: "Ready" }),
    ];
    const primary = selectPrimaryChannel(channels);
    expect(primary?.id).toBe("2");
  });

  it("should skip NotReady channels", () => {
    const channels = [
      makeChannel({ id: "1", priority: 1, healthStatus: "NotReady" }),
      makeChannel({ id: "2", priority: 2, healthStatus: "Ready" }),
    ];
    const primary = selectPrimaryChannel(channels);
    expect(primary?.id).toBe("2");
  });

  it("should return null when no channels", () => {
    expect(selectPrimaryChannel([])).toBeNull();
  });

  it("should return null when all channels are unhealthy", () => {
    const channels = [
      makeChannel({ enabled: false }),
      makeChannel({ healthStatus: "NotReady" }),
    ];
    expect(selectPrimaryChannel(channels)).toBeNull();
  });
});
```

- [ ] **Step 2: 运行测试验证失败**

```bash
cd apps/desktop && npx vitest run src/components/topology/topologyUtils.test.ts
```

Expected: FAIL — `topologyUtils` 模块不存在

- [ ] **Step 3: 写实现**

创建 `apps/desktop/src/components/topology/topologyUtils.ts`：

```typescript
import type { Channel } from "../../invoke";

/**
 * Mask a base URL to show only scheme and host, hiding path and query.
 * Returns the original string if parsing fails.
 */
export function maskBaseUrl(url: string): string {
  try {
    const parsed = new URL(url);
    return `${parsed.protocol}//${parsed.host}`;
  } catch {
    return url;
  }
}

/**
 * Determine the health indicator color for a channel.
 * - green: enabled + Ready
 * - yellow: Partial status, or has cooldown active
 * - red: NotReady, or disabled
 */
export function getHealthColor(channel: Channel): "green" | "yellow" | "red" {
  if (!channel.enabled || channel.healthStatus === "NotReady") {
    return "red";
  }
  if (channel.healthStatus === "Partial" || channel.cooldownUntil) {
    return "yellow";
  }
  return "green";
}

/**
 * Select the primary channel: the enabled + Ready channel with the lowest priority number.
 * Returns null if no channel qualifies.
 */
export function selectPrimaryChannel(channels: Channel[]): Channel | null {
  const eligible = channels.filter(
    (ch) => ch.enabled && ch.healthStatus === "Ready",
  );
  if (eligible.length === 0) return null;
  return eligible.reduce((best, ch) => (ch.priority < best.priority ? ch : best));
}
```

- [ ] **Step 4: 运行测试验证通过**

```bash
cd apps/desktop && npx vitest run src/components/topology/topologyUtils.test.ts
```

Expected: ALL PASS

- [ ] **Step 5: 提交**

```bash
git add apps/desktop/src/components/topology/topologyUtils.ts apps/desktop/src/components/topology/topologyUtils.test.ts
git commit -m "feat(topology): add topologyUtils with maskBaseUrl, getHealthColor, selectPrimaryChannel (#N)"
```

> **注意：** 将 `#N` 替换为 Task 1 获取的 Issue 编号。

### Task 4: FlowArrow 组件 — SVG 箭头 + 动画光点

**Files:**
- Create: `apps/desktop/src/components/topology/FlowArrow.tsx`

**Interfaces:**
- Consumes: `animated: boolean` prop
- Produces: SVG 箭头连线组件，支持流动光点动画

- [ ] **Step 1: 写组件实现**

创建 `apps/desktop/src/components/topology/FlowArrow.tsx`：

```tsx
interface FlowArrowProps {
  /** Whether the flowing dot animation is active */
  animated: boolean;
}

const dotStyle = `
@keyframes flow-dot {
  0% { offset-distance: 0%; }
  100% { offset-distance: 100%; }
}
`;

export function FlowArrow({ animated }: FlowArrowProps): React.JSX.Element {
  const pathId = `flow-path-${Math.random().toString(36).slice(2, 8)}`;

  return (
    <div className="flex items-center px-1">
      <style>{dotStyle}</style>
      <svg width="60" height="24" viewBox="0 0 60 24" className="overflow-visible">
        <defs>
          <marker
            id={`arrowhead-${pathId}`}
            markerWidth="6"
            markerHeight="4"
            refX="5"
            refY="2"
            orient="auto"
          >
            <polygon points="0 0, 6 2, 0 4" fill="#475569" />
          </marker>
        </defs>
        <path
          id={pathId}
          d="M 0 12 L 50 12"
          stroke="#475569"
          strokeWidth="1.5"
          fill="none"
          markerEnd={`url(#arrowhead-${pathId})`}
        />
        {animated && (
          <circle
            r="3"
            fill="#38bdf8"
            style={{
              offsetPath: `path('M 0 12 L 50 12')`,
              animation: "flow-dot 2s linear infinite",
            }}
          />
        )}
      </svg>
    </div>
  );
}
```

- [ ] **Step 2: 验证构建通过**

```bash
cd apps/desktop && npx tsc --noEmit
```

Expected: 无错误

- [ ] **Step 3: 提交**

```bash
git add apps/desktop/src/components/topology/FlowArrow.tsx
git commit -m "feat(topology): add FlowArrow SVG component with flow animation (#N)"
```

### Task 5: ChannelNode + ProviderNode 组件

**Files:**
- Create: `apps/desktop/src/components/topology/ChannelNode.tsx`
- Create: `apps/desktop/src/components/topology/ProviderNode.tsx`

**Interfaces:**
- ChannelNode consumes: `channel: Channel`, `isPrimary: boolean`, `animationActive: boolean`, `onClick: () => void`
- ProviderNode consumes: `providerName: string`

- [ ] **Step 1: 创建 ChannelNode**

创建 `apps/desktop/src/components/topology/ChannelNode.tsx`：

```tsx
import type { Channel } from "../../invoke";
import { getHealthColor } from "./topologyUtils";

interface ChannelNodeProps {
  channel: Channel;
  isPrimary: boolean;
  animationActive: boolean;
  onClick: () => void;
}

const colorMap = {
  green: "bg-emerald-500",
  yellow: "bg-yellow-500",
  red: "bg-red-500",
} as const;

export function ChannelNode({ channel, isPrimary, animationActive, onClick }: ChannelNodeProps): React.JSX.Element {
  const healthColor = getHealthColor(channel);

  return (
    <button
      type="button"
      onClick={onClick}
      className={`relative flex flex-col items-center rounded-lg border px-4 py-3 text-left transition-all ${
        isPrimary
          ? "border-brand-500/50 bg-brand-500/5 shadow-sm shadow-brand-500/10"
          : "border-slate-700 bg-slate-900/60"
      } ${!isPrimary ? "opacity-70 hover:opacity-100" : ""}`}
    >
      {/* Health indicator */}
      <span className={`absolute left-2 top-2 h-2 w-2 rounded-full ${colorMap[healthColor]}`} />

      {/* Channel name */}
      <span className={`text-sm font-medium ${isPrimary ? "text-slate-100" : "text-slate-400"}`}>
        {channel.name}
      </span>

      {/* Priority badge */}
      <span className="mt-1 text-[10px] text-slate-500">
        P{channel.priority}
      </span>

      {/* Flow dot indicator */}
      {animationActive && (
        <span className="mt-1 inline-block h-1.5 w-1.5 animate-pulse rounded-full bg-brand-400" />
      )}
    </button>
  );
}
```

- [ ] **Step 2: 创建 ProviderNode**

创建 `apps/desktop/src/components/topology/ProviderNode.tsx`：

```tsx
import { Server } from "lucide-react";

interface ProviderNodeProps {
  providerName: string;
}

export function ProviderNode({ providerName }: ProviderNodeProps): React.JSX.Element {
  return (
    <div className="flex flex-col items-center rounded-lg border border-slate-800 bg-slate-900/40 px-3 py-2">
      <Server className="mb-1 h-3.5 w-3.5 text-slate-500" />
      <span className="text-xs text-slate-400">{providerName}</span>
    </div>
  );
}
```

- [ ] **Step 3: 验证构建通过**

```bash
cd apps/desktop && npx tsc --noEmit
```

Expected: 无错误

- [ ] **Step 4: 提交**

```bash
git add apps/desktop/src/components/topology/ChannelNode.tsx apps/desktop/src/components/topology/ProviderNode.tsx
git commit -m "feat(topology): add ChannelNode and ProviderNode components (#N)"
```

### Task 6: ModelFlowRow 组件

**Files:**
- Create: `apps/desktop/src/components/topology/ModelFlowRow.tsx`

**Interfaces:**
- Consumes: `model: Model`, `channels: Channel[]`, `providerName: string`, `onChannelClick: (channel: Channel) => void`, `simulatedFailedId?: string | null`
- Produces: 单行水平流程：Model 节点 → Channel 链（含箭头动画）→ Provider 节点

- [ ] **Step 1: 创建 ModelFlowRow**

创建 `apps/desktop/src/components/topology/ModelFlowRow.tsx`：

```tsx
import type { Channel, Model } from "../../invoke";
import { selectPrimaryChannel } from "./topologyUtils";
import { FlowArrow } from "./FlowArrow";
import { ChannelNode } from "./ChannelNode";
import { ProviderNode } from "./ProviderNode";

interface ModelFlowRowProps {
  model: Model;
  channels: Channel[];
  providerName: string;
  onChannelClick: (channel: Channel) => void;
  /** When set, the channel with this ID is visually marked as failed (simulated failover) */
  simulatedFailedId?: string | null;
}

export function ModelFlowRow({
  model,
  channels,
  providerName,
  onChannelClick,
  simulatedFailedId,
}: ModelFlowRowProps): React.JSX.Element {
  // Determine primary channel (considering simulated failure)
  const effectiveChannels = simulatedFailedId
    ? channels.map((ch) =>
        ch.id === simulatedFailedId ? { ...ch, healthStatus: "NotReady" as const } : ch,
      )
    : channels;

  const primary = selectPrimaryChannel(effectiveChannels);

  return (
    <div className="flex items-center gap-2">
      {/* Model node */}
      <div className="flex flex-col items-center rounded-lg border border-slate-700 bg-slate-800/80 px-4 py-3">
        <span className="text-xs font-medium text-slate-300">{model.clientName}</span>
        <span className="mt-0.5 text-[10px] text-slate-500">Model</span>
      </div>

      {/* Arrow from Model to first Channel */}
      <FlowArrow animated={primary !== null} />

      {/* Channel chain */}
      {channels.map((channel, idx) => {
        const isPrimary = primary?.id === channel.id;
        const isFailed = channel.id === simulatedFailedId;

        return (
          <div key={channel.id} className="flex items-center">
            <ChannelNode
              channel={channel}
              isPrimary={isPrimary}
              animationActive={isPrimary && !isFailed}
              onClick={() => onChannelClick(channel)}
            />
            {idx < channels.length - 1 && (
              <FlowArrow animated={false} />
            )}
          </div>
        );
      })}

      {/* Arrow to Provider */}
      <FlowArrow animated={primary !== null} />

      {/* Provider node */}
      <ProviderNode providerName={providerName} />
    </div>
  );
}
```

- [ ] **Step 2: 验证构建通过**

```bash
cd apps/desktop && npx tsc --noEmit
```

Expected: 无错误

- [ ] **Step 3: 提交**

```bash
git add apps/desktop/src/components/topology/ModelFlowRow.tsx
git commit -m "feat(topology): add ModelFlowRow component (#N)"
```

### Task 7: ChannelDetailDrawer 组件

**Files:**
- Create: `apps/desktop/src/components/topology/ChannelDetailDrawer.tsx`

**Interfaces:**
- Consumes: `channel: Channel | null`, `upstreamName: string`, `providerName: string`, `onClose: () => void`
- Produces: 右侧滑出抽屉面板，显示 Channel 全部详情

- [ ] **Step 1: 创建 ChannelDetailDrawer**

创建 `apps/desktop/src/components/topology/ChannelDetailDrawer.tsx`：

```tsx
import { useEffect } from "react";
import { X } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { Channel } from "../../invoke";
import { maskBaseUrl, getHealthColor } from "./topologyUtils";

interface ChannelDetailDrawerProps {
  channel: Channel | null;
  upstreamName: string;
  providerName: string;
  onClose: () => void;
}

const healthBadgeClass = {
  green: "bg-emerald-500/10 text-emerald-400 border-emerald-500/20",
  yellow: "bg-yellow-500/10 text-yellow-400 border-yellow-500/20",
  red: "bg-red-500/10 text-red-400 border-red-500/20",
} as const;

const healthLabel = {
  green: "dashboard.topology.detail.healthy",
  yellow: "dashboard.topology.detail.degraded",
  red: "dashboard.topology.detail.unhealthy",
} as const;

function Field({ label, value }: { label: string; value: string }): React.JSX.Element {
  return (
    <div className="flex flex-col gap-0.5">
      <span className="text-[11px] font-medium text-slate-500">{label}</span>
      <span className="text-sm text-slate-300">{value}</span>
    </div>
  );
}

export function ChannelDetailDrawer({
  channel,
  upstreamName,
  providerName,
  onClose,
}: ChannelDetailDrawerProps): React.JSX.Element | null {
  const { t } = useTranslation();

  // Close on Esc
  useEffect(() => {
    if (!channel) return;
    const handleKey = (e: KeyboardEvent): void => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", handleKey);
    return () => window.removeEventListener("keydown", handleKey);
  }, [channel, onClose]);

  if (!channel) return null;

  const color = getHealthColor(channel);
  const maskedUrl = maskBaseUrl(channel.baseUrl);
  const cooldownDisplay = channel.cooldownUntil
    ? new Date(channel.cooldownUntil).toLocaleString()
    : "—";
  const quotaDisplay = channel.monthlyQuota != null
    ? `$${channel.monthlyQuota.toFixed(2)}`
    : t("dashboard.topology.detail.unlimited");

  return (
    <>
      {/* Overlay */}
      <div
        className="fixed inset-0 z-40 bg-black/40"
        onClick={onClose}
      />

      {/* Drawer */}
      <div className="fixed right-0 top-0 z-50 flex h-full w-80 flex-col border-l border-slate-800 bg-slate-900 shadow-xl transition-transform duration-200 ease-out">
        {/* Header */}
        <div className="flex items-center justify-between border-b border-slate-800 px-4 py-3">
          <h3 className="text-sm font-semibold text-slate-200">{channel.name}</h3>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 text-slate-500 hover:bg-slate-800 hover:text-slate-300"
          >
            <X size={16} />
          </button>
        </div>

        {/* Content */}
        <div className="flex-1 space-y-4 overflow-auto p-4">
          {/* Health badge */}
          <span className={`inline-flex rounded border px-2 py-0.5 text-xs ${healthBadgeClass[color]}`}>
            {t(healthLabel[color])}
          </span>

          <Field label={t("dashboard.topology.detail.provider")} value={providerName} />
          <Field label={t("dashboard.topology.detail.upstreamName")} value={upstreamName} />
          <Field label={t("dashboard.topology.detail.protocol")} value={channel.protocol} />
          <Field label={t("dashboard.topology.detail.billingType")} value={channel.billingType} />
          <Field label={t("dashboard.topology.detail.baseUrl")} value={maskedUrl} />
          <Field label={t("dashboard.topology.detail.priority")} value={String(channel.priority)} />
          <Field label={t("dashboard.topology.detail.consecutiveFailures")} value={String(channel.consecutiveFailures)} />
          <Field label={t("dashboard.topology.detail.cooldownUntil")} value={cooldownDisplay} />
          <Field label={t("dashboard.topology.detail.monthlyQuota")} value={quotaDisplay} />
          <Field label={t("dashboard.topology.detail.quotaPolicy")} value={channel.quotaPolicy} />
        </div>
      </div>
    </>
  );
}
```

- [ ] **Step 2: 验证构建通过**

```bash
cd apps/desktop && npx tsc --noEmit
```

Expected: 无错误

- [ ] **Step 3: 提交**

```bash
git add apps/desktop/src/components/topology/ChannelDetailDrawer.tsx
git commit -m "feat(topology): add ChannelDetailDrawer component (#N)"
```

### Task 8: RouteTopologySection — 数据获取 + 故障转移模拟

**Files:**
- Create: `apps/desktop/src/components/topology/RouteTopologySection.tsx`

**Interfaces:**
- Consumes: `listModels`, `listProviders`, `listChannels`, `listChannelModels` from `invoke`
- Produces: 完整的拓扑 section，含故障转移模拟按钮

- [ ] **Step 1: 创建 RouteTopologySection**

创建 `apps/desktop/src/components/topology/RouteTopologySection.tsx`：

```tsx
import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { GitBranch, Play, RotateCcw, Shield } from "lucide-react";
import { listModels, listProviders, listChannels, listChannelModels } from "../../invoke";
import type { Channel, Model, Provider, ChannelModelBinding } from "../../invoke";
import { ModelFlowRow } from "./ModelFlowRow";
import { ChannelDetailDrawer } from "./ChannelDetailDrawer";

interface ModelWithChannels {
  model: Model;
  channels: Channel[];
  providerName: string;
  bindings: Map<string, ChannelModelBinding>;
}

export default function RouteTopologySection(): React.JSX.Element {
  const { t } = useTranslation();
  const [data, setData] = useState<ModelWithChannels[]>([]);
  const [loading, setLoading] = useState(true);
  const [simulatedFailModelId, setSimulatedFailModelId] = useState<string | null>(null);
  const [selectedChannel, setSelectedChannel] = useState<{
    channel: Channel;
    upstreamName: string;
    providerName: string;
  } | null>(null);

  const fetchData = useCallback(async () => {
    setLoading(true);
    try {
      const [models, providers] = await Promise.all([
        listModels(),
        listProviders(),
      ]);

      const providerMap = new Map<string, Provider>(
        providers.map((p) => [p.id, p]),
      );

      const rows: ModelWithChannels[] = [];
      for (const model of models) {
        const channels = await listChannels(model.id);
        if (channels.length === 0) continue;

        const provider = providerMap.get(model.providerId);
        const providerName = provider?.name ?? "Unknown";

        // Fetch bindings for upstream names
        const bindingEntries = await Promise.all(
          channels.map(async (ch) => {
            const bindings = await listChannelModels(ch.id);
            const binding = bindings.find((b) => b.modelId === model.id);
            return [ch.id, binding] as const;
          }),
        );
        const bindings = new Map(
          bindingEntries.filter(([, b]) => b != null).map(([id, b]) => [id, b as ChannelModelBinding]),
        );

        rows.push({ model, channels, providerName, bindings });
      }

      setData(rows);
    } catch {
      // Backend not available
    }
    setLoading(false);
  }, []);

  useEffect(() => {
    void fetchData();
  }, [fetchData]);

  const handleSimulateFailover = useCallback((): void => {
    if (simulatedFailModelId) {
      // Restore
      setSimulatedFailModelId(null);
    } else {
      // Fail the first model's primary channel
      const firstRow = data[0];
      if (firstRow) {
        const primary = firstRow.channels.find(
          (ch) => ch.enabled && ch.healthStatus === "Ready",
        );
        if (primary) {
          setSimulatedFailModelId(primary.id);
        }
      }
    }
  }, [data, simulatedFailModelId]);

  const handleChannelClick = useCallback(
    (channel: Channel, row: ModelWithChannels): void => {
      const binding = row.bindings.get(channel.id);
      setSelectedChannel({
        channel,
        upstreamName: binding?.upstreamName ?? "—",
        providerName: row.providerName,
      });
    },
    [],
  );

  const closeDrawer = useCallback((): void => {
    setSelectedChannel(null);
  }, []);

  // Empty state
  if (!loading && data.length === 0) {
    return (
      <section className="rounded-xl border border-slate-800 bg-slate-900/60 p-6">
        <div className="flex flex-col items-center py-8 text-slate-500">
          <Shield className="mb-3 h-8 w-8" />
          <p className="text-sm">{t("dashboard.topology.empty")}</p>
        </div>
      </section>
    );
  }

  return (
    <section className="rounded-xl border border-slate-800 bg-slate-900/60 p-5">
      {/* Header */}
      <div className="mb-4 flex items-center justify-between">
        <div className="flex items-center gap-2">
          <GitBranch className="h-4 w-4 text-slate-400" />
          <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-500">
            {t("dashboard.topology.title")}
          </h3>
        </div>
        <button
          type="button"
          onClick={handleSimulateFailover}
          className={`flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-colors ${
            simulatedFailModelId
              ? "bg-emerald-600/20 text-emerald-400 hover:bg-emerald-600/30"
              : "bg-amber-600/20 text-amber-400 hover:bg-amber-600/30"
          }`}
        >
          {simulatedFailModelId ? (
            <>
              <RotateCcw size={12} />
              {t("dashboard.topology.restore")}
            </>
          ) : (
            <>
              <Play size={12} />
              {t("dashboard.topology.simulateFailover")}
            </>
          )}
        </button>
      </div>

      {/* Flow rows */}
      {loading ? (
        <p className="py-4 text-center text-sm text-slate-500">{t("common.loading")}</p>
      ) : (
        <div className="space-y-4 overflow-x-auto">
          {data.map((row) => (
            <ModelFlowRow
              key={row.model.id}
              model={row.model}
              channels={row.channels}
              providerName={row.providerName}
              onChannelClick={(ch) => handleChannelClick(ch, row)}
              simulatedFailedId={simulatedFailModelId}
            />
          ))}
        </div>
      )}

      {/* Detail drawer */}
      <ChannelDetailDrawer
        channel={selectedChannel?.channel ?? null}
        upstreamName={selectedChannel?.upstreamName ?? "—"}
        providerName={selectedChannel?.providerName ?? "—"}
        onClose={closeDrawer}
      />
    </section>
  );
}
```

- [ ] **Step 2: 验证构建通过**

```bash
cd apps/desktop && npx tsc --noEmit
```

Expected: 无错误

- [ ] **Step 3: 提交**

```bash
git add apps/desktop/src/components/topology/RouteTopologySection.tsx
git commit -m "feat(topology): add RouteTopologySection with data fetching and failover simulation (#N)"
```

### Task 9: 集成到 Dashboard + i18n

**Files:**
- Modify: `apps/desktop/src/pages/Dashboard.tsx`
- Modify: `apps/desktop/src/i18n/zh.ts`
- Modify: `apps/desktop/src/i18n/en.ts`

**Interfaces:**
- Consumes: `RouteTopologySection` default export

- [ ] **Step 1: 添加 i18n 键到 zh.ts**

在 `apps/desktop/src/i18n/zh.ts` 的 `dashboard` 对象中添加 `topology` 子对象：

```typescript
    topology: {
      title: "模型路由拓扑",
      simulateFailover: "模拟故障转移",
      restore: "恢复",
      empty: "暂无路由配置，请先到通道页面添加模型和通道。",
      primary: "主通道",
      backup: "备用",
      detail: {
        healthy: "正常",
        degraded: "降级",
        unhealthy: "不可用",
        provider: "厂商",
        upstreamName: "上游模型名",
        protocol: "协议",
        billingType: "计费类型",
        baseUrl: "端点地址",
        priority: "优先级",
        consecutiveFailures: "连续失败次数",
        cooldownUntil: "冷却截止时间",
        monthlyQuota: "月度配额",
        quotaPolicy: "配额策略",
        unlimited: "无限",
      },
    },
```

- [ ] **Step 2: 添加 i18n 键到 en.ts**

在 `apps/desktop/src/i18n/en.ts` 的 `dashboard` 对象中添加 `topology` 子对象：

```typescript
    topology: {
      title: "Model Route Topology",
      simulateFailover: "Simulate Failover",
      restore: "Restore",
      empty: "No route configuration. Please add models and channels in the Channels page.",
      primary: "Primary",
      backup: "Backup",
      detail: {
        healthy: "Healthy",
        degraded: "Degraded",
        unhealthy: "Unhealthy",
        provider: "Provider",
        upstreamName: "Upstream Name",
        protocol: "Protocol",
        billingType: "Billing Type",
        baseUrl: "Endpoint URL",
        priority: "Priority",
        consecutiveFailures: "Consecutive Failures",
        cooldownUntil: "Cooldown Until",
        monthlyQuota: "Monthly Quota",
        quotaPolicy: "Quota Policy",
        unlimited: "Unlimited",
      },
    },
```

- [ ] **Step 3: 修改 Dashboard.tsx**

在 `apps/desktop/src/pages/Dashboard.tsx` 中：

1. 在文件顶部添加 import：

```typescript
import RouteTopologySection from "../components/topology/RouteTopologySection";
```

2. 在趋势图表 `</section>` 之后、`<InviteEntry variant="dashboard-card" />` 之前，插入：

```tsx
      {/* Model Route Topology */}
      <RouteTopologySection />
```

- [ ] **Step 4: 验证构建通过**

```bash
cd apps/desktop && npx tsc --noEmit
```

Expected: 无错误

- [ ] **Step 5: 运行全部测试**

```bash
cd apps/desktop && npx vitest run
```

Expected: ALL PASS

- [ ] **Step 6: 提交**

```bash
git add apps/desktop/src/pages/Dashboard.tsx apps/desktop/src/i18n/zh.ts apps/desktop/src/i18n/en.ts
git commit -m "feat(topology): integrate RouteTopologySection into Dashboard with i18n (#N)"
```

### Task 10: 手动验证

**Description:** 在开发环境中验证视觉效果和交互。

- [ ] **Step 1: 启动开发服务器**

```bash
cd apps/desktop && pnpm dev
```

- [ ] **Step 2: 在浏览器中验证以下内容**

1. Dashboard 页面下方出现"模型路由拓扑"区块
2. 每个 Model 显示为一行水平流程：Model → Channel(s) → Provider
3. 主通道高亮，备用通道较暗
4. 健康状态灯颜色正确（绿/黄/红）
5. SVG 光点沿箭头从 Model 流向 Channel 再流向 Provider
6. 点击 Channel 弹出右侧详情抽屉
7. 点击遮罩或按 Esc 关闭抽屉
8. 点击"模拟故障转移"按钮，主通道变红，动画切到下一条健康通道
9. 点击"恢复"按钮，一切还原
10. 空状态显示正确（当无数据时）

- [ ] **Step 3: 运行 lint 检查**

```bash
cd apps/desktop && pnpm lint && pnpm type-check
```

Expected: 无错误

### Task 11: 收尾 — 本地合并后关闭 Issue

**Description:** 开发完成并本地合并到 base 分支后，push 并关闭 Issue。

- [ ] **Step 1: 确保已合并到 base 分支**

```bash
git branch --show-current  # 应该在 main/master 上
```

- [ ] **Step 2: 运行 scripts/finish-issue.sh**

```bash
bash /Users/byx/.claude/skills/writing-plans-with-issue/scripts/finish-issue.sh
```

- [ ] **Step 3: 确认 Issue 已关闭**

```bash
gh issue view "$(cat .claude/gh-issue/current-issue.txt 2>/dev/null || echo 'already cleaned')"
```
