<!-- Issue: #4 -->
# 渠道管理页面三项 Bug 修复 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 修复渠道管理页面三个 Bug：测试连接无反馈、渠道/模型无默认选中。

**Architecture:** 仅修改 `ChannelPage.tsx` 一个文件。添加 `useToast` 通知、内联测试结果卡片、localStorage 持久化选中状态、`useEffect` 自动选中逻辑。

**Tech Stack:** React, TypeScript, vitest, @testing-library/react, Tauri IPC

## Global Constraints

- 遵循项目 CLAUDE.md 中的所有规则
- TDD 模式：每个开发任务先写测试（RED）→ 实现（GREEN）→ 重构
- 仅修改 `apps/desktop/src/pages/ChannelPage.tsx`，不改动后端或其他组件
- 使用中文注释

---

## GitHub Issue 规划

**Issue 标题:** fix: 渠道管理页面测试连接无反馈及默认选中缺失

**Issue 标签:** bug,frontend,priority:high

**Issue 描述:**
渠道管理页面存在三个 Bug：(1) 点击"测试连接"按钮后无任何用户可见反馈，结果只打印到控制台；(2) 进入页面后渠道列表没有默认选中项；(3) 模型列表同样没有默认选中项。修复后：测试连接显示 loading + 内联结果卡片 + Toast 通知 + 自动刷新健康状态；渠道和模型首次进入选中第一个，后续从 localStorage 恢复。

**验收标准:**
- [ ] 测试连接按钮点击后显示 loading 状态
- [ ] 测试完成后内联结果卡片展示延迟/状态/模型/时间
- [ ] Toast 通知显示成功/失败消息
- [ ] 测试完成后渠道列表健康状态自动刷新
- [ ] 进入页面渠道列表默认选中第一个
- [ ] 进入页面模型列表默认选中第一个
- [ ] 刷新页面后恢复上次选中的渠道/模型
- [ ] 选中的渠道被删除后自动回退到第一个
- [ ] 所有测试通过

**关联:**
- 计划文件: `docs/superpowers/plans/2026-07-02-channel-page-bugfixes.md`
- 设计规格: `docs/superpowers/specs/2026-07-02-channel-page-bugfixes-design.md`

## File Structure

```
apps/desktop/src/pages/
├── ChannelPage.tsx          # 修改 — 主要改动文件
└── ChannelPage.test.tsx     # 新增 — 组件测试
```

## Tasks

### Task 1: 创建 Issue

**Description:** 从 "Issue 规划" 部分提取信息，创建 Issue 并保存编号到 `.claude/gh-issue/current-issue.txt`。

- [ ] **Step 1: 运行 scripts/create-issue.sh**

```bash
bash /Users/byx/.claude/skills/writing-plans-with-issue/scripts/create-issue.sh docs/superpowers/plans/2026-07-02-channel-page-bugfixes.md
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

### Task 3: 默认选中逻辑 — 测试 + 实现（Bug 2 & 3）

**Description:** 为渠道和模型添加默认选中逻辑：首次进入选中第一个，后续从 localStorage 恢复。遵循 TDD：先写测试，再实现。

- [ ] **Step 1: 创建测试文件，写失败测试（RED）**

创建 `apps/desktop/src/pages/ChannelPage.test.tsx`，测试以下场景：

```typescript
import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi, beforeEach } from "vitest";
import ChannelPage from "./ChannelPage";

// Mock invoke 模块
vi.mock("../invoke", () => ({
  listProviders: vi.fn().mockResolvedValue([]),
  listModels: vi.fn().mockResolvedValue([]),
  listChannels: vi.fn().mockResolvedValue([]),
  listChannelModels: vi.fn().mockResolvedValue([]),
  updateChannel: vi.fn().mockResolvedValue(true),
  testChannelConnection: vi.fn().mockResolvedValue({ success: true, latencyMs: 100, message: "OK" }),
}));

// Mock useToast
vi.mock("../components/Toast", () => ({
  useToast: () => ({ addToast: vi.fn(), toasts: [], removeToast: vi.fn() }),
}));

// Mock i18n
vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key }),
}));

describe("ChannelPage — 默认选中", () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it("test_should_select_first_channel_when_no_saved_selection", async () => {
    // 设置：有渠道数据，localStorage 无保存
    const { listChannels } = await import("../invoke");
    vi.mocked(listChannels).mockResolvedValue([
      { id: "ch-1", name: "Channel A", healthStatus: "Healthy", priority: 1 } as never,
      { id: "ch-2", name: "Channel B", healthStatus: "Healthy", priority: 2 } as never,
    ]);

    render(<ChannelPage />);
    // 等待数据加载后，第一个渠道应被选中（详情面板显示其名称）
    // 具体断言根据实际 DOM 结构调整
  });

  it("test_should_restore_saved_channel_selection", async () => {
    localStorage.setItem("tf_selectedChannelId", "ch-2");
    // 渲染后应选中 ch-2 而非 ch-1
  });

  it("test_should_fallback_to_first_when_saved_id_deleted", async () => {
    localStorage.setItem("tf_selectedChannelId", "ch-deleted");
    // 渲染后应回退到第一个渠道
  });

  it("test_should_save_selection_to_localStorage_on_click", async () => {
    // 点击渠道后 localStorage 应包含该渠道 ID
  });
});
```

运行测试确认失败：

```bash
cd apps/desktop && npx vitest run src/pages/ChannelPage.test.tsx
```

- [ ] **Step 2: 实现默认选中逻辑（GREEN）**

在 `ChannelPage.tsx` 中添加：

```typescript
// 在文件顶部（组件外部）添加常量
const LS_SELECTED_CHANNEL = "tf_selectedChannelId";
const LS_SELECTED_MODEL = "tf_selectedModelId";

// 在 ChannelPage 组件内，fetchData 之后添加 useEffect
useEffect(() => {
  if (channels.length === 0) return;
  const currentValid = selectedChannelId && channels.some(c => c.id === selectedChannelId);
  if (currentValid) return;
  const saved = localStorage.getItem(LS_SELECTED_CHANNEL);
  const savedValid = saved && channels.some(c => c.id === saved);
  setSelectedChannelId(savedValid ? saved : channels[0].id);
}, [channels, selectedChannelId]);

useEffect(() => {
  if (models.length === 0) return;
  const currentValid = selectedModelId && models.some(m => m.id === selectedModelId);
  if (currentValid) return;
  const saved = localStorage.getItem(LS_SELECTED_MODEL);
  const savedValid = saved && models.some(m => m.id === saved);
  setSelectedModelId(savedValid ? saved : models[0].id);
}, [models, selectedModelId]);
```

- [ ] **Step 3: 在渠道/模型的 onClick 中写入 localStorage**

渠道列表的 onClick（约第 1078 行）：

```typescript
onClick={() => {
  setSelectedChannelId(selectedChannelId === c.id ? null : c.id);
  localStorage.setItem(LS_SELECTED_CHANNEL, c.id);
  setFocusModelId(null);
  setEditingChannel(false);
}}
```

模型列表的 onClick（约第 1000 行）：

```typescript
onClick={() => {
  setSelectedModelId(selectedModelId === m.id ? null : m.id);
  localStorage.setItem(LS_SELECTED_MODEL, m.id);
  setSelectedChannelId(null);
}}
```

- [ ] **Step 4: 运行测试确认通过**

```bash
cd apps/desktop && npx vitest run src/pages/ChannelPage.test.tsx
```

- [ ] **Step 5: 提交**

```bash
git add apps/desktop/src/pages/ChannelPage.tsx apps/desktop/src/pages/ChannelPage.test.tsx
git commit -m "fix(channel): add default selection with localStorage persistence (#$(cat .claude/gh-issue/current-issue.txt))"
```

### Task 4: 测试连接 — handler 重写 + Toast（Bug 1 后端交互）

**Description:** 重写 `handleTestChannel`，添加 loading 状态、Toast 通知、错误处理、自动刷新。TDD：先写 handler 逻辑测试。

- [ ] **Step 1: 补充测试（RED）**

在 `ChannelPage.test.tsx` 中追加：

```typescript
describe("ChannelPage — 测试连接", () => {
  it("test_should_show_toast_on_successful_connection", async () => {
    const { addToast } = vi.fn();
    vi.mocked(await import("../components/Toast")).useToast.mockReturnValue({
      addToast,
      toasts: [],
      removeToast: vi.fn(),
    });
    // 渲染 → 选中渠道 → 点击测试连接 → 验证 addToast 被调用
  });

  it("test_should_show_toast_on_connection_error", async () => {
    const { testChannelConnection } = await import("../invoke");
    vi.mocked(testChannelConnection).mockRejectedValue("Connection timeout");
    // 渲染 → 点击测试 → 验证 error toast
  });

  it("test_should_refresh_channels_after_test", async () => {
    // 测试完成后 fetchData 应被调用
  });
});
```

运行确认失败：

```bash
cd apps/desktop && npx vitest run src/pages/ChannelPage.test.tsx
```

- [ ] **Step 2: 实现 handler 重写（GREEN）**

在 `ChannelPage.tsx` 中：

1. 添加 `useToast` import：

```typescript
import { useToast } from "../components/Toast";
```

2. 在组件内解构：

```typescript
const { addToast } = useToast();
```

3. 添加新状态（在现有状态区域后）：

```typescript
const [testingChannel, setTestingChannel] = useState<string | null>(null);
const [testResults, setTestResults] = useState<Record<string, {
  success: boolean;
  latencyMs: number;
  message: string;
  timestamp: Date;
}>>({});
```

4. 重写 `handleTestChannel`（替换第 204-211 行）：

```typescript
const handleTestChannel = async (id: string): Promise<void> => {
  setTestingChannel(id);
  try {
    const result = await testChannelConnection(id);
    const entry = {
      success: result.success,
      latencyMs: result.latencyMs,
      message: result.message,
      timestamp: new Date(),
    };
    setTestResults(prev => ({ ...prev, [id]: entry }));

    if (result.success) {
      addToast("success", `连接成功 — ${result.message}`);
    } else {
      addToast("error", `测试失败 — ${result.message}`);
    }

    await fetchData(false);
  } catch (e) {
    const msg = typeof e === "string" ? e : "Unknown error";
    setTestResults(prev => ({
      ...prev,
      [id]: { success: false, latencyMs: 0, message: msg, timestamp: new Date() },
    }));
    addToast("error", `测试失败 — ${msg}`);
  } finally {
    setTestingChannel(null);
  }
};
```

- [ ] **Step 3: 运行测试确认通过**

```bash
cd apps/desktop && npx vitest run src/pages/ChannelPage.test.tsx
```

- [ ] **Step 4: 提交**

```bash
git add apps/desktop/src/pages/ChannelPage.tsx apps/desktop/src/pages/ChannelPage.test.tsx
git commit -m "fix(channel): rewrite test connection handler with Toast and error handling (#$(cat .claude/gh-issue/current-issue.txt))"
```

### Task 5: 测试连接 — 按钮 Loading + 内联结果卡片 UI（Bug 1 前端展示）

**Description:** 添加按钮 loading 状态和内联结果卡片的 UI 渲染。

- [ ] **Step 1: 补充 UI 测试（RED）**

```typescript
describe("ChannelPage — 测试连接 UI", () => {
  it("test_should_show_loading_on_button_while_testing", async () => {
    // 测试连接进行中，按钮应显示 loading 状态且 disabled
  });

  it("test_should_show_inline_result_card_after_test", async () => {
    // 测试完成后，按钮下方应出现结果卡片
  });

  it("test_should_show_success_card_with_green_border", async () => {
    // 成功时卡片应有绿色样式和 ✅ 图标
  });

  it("test_should_show_error_card_with_red_border", async () => {
    // 失败时卡片应有红色样式和 ❌ 图标
  });
});
```

- [ ] **Step 2: 实现按钮 Loading 状态（GREEN）**

修改 Actions 区域的测试连接按钮（约第 840-847 行）：

```typescript
<button
  onClick={() => handleTestChannel(selectedChannel.id)}
  disabled={testingChannel === selectedChannel.id}
  className="inline-flex items-center gap-1 rounded-lg px-3 py-1.5 text-xs text-slate-400 transition-colors hover:bg-slate-800 hover:text-emerald-400 disabled:opacity-50 disabled:cursor-not-allowed"
>
  {testingChannel === selectedChannel.id ? (
    <><RefreshCw className="h-3.5 w-3.5 animate-spin" /> 测试中...</>
  ) : (
    <><FlaskConical className="h-3.5 w-3.5" /> {t("channels.testConnection")}</>
  )}
</button>
```

- [ ] **Step 3: 实现内联结果卡片（GREEN）**

在 Actions 按钮行 `</div>` 闭合标签后（约第 857 行后）添加：

```typescript
{/* 测试结果内联卡片 */}
{testResults[selectedChannel.id] && (() => {
  const r = testResults[selectedChannel.id];
  return (
    <div className={`mt-3 rounded-lg border p-3 space-y-1.5 ${
      r.success
        ? "border-emerald-500/30 bg-emerald-950/20"
        : "border-red-500/30 bg-red-950/20"
    }`}>
      <div className="flex items-center justify-between">
        <span className="flex items-center gap-1.5 text-sm font-medium">
          {r.success
            ? <span className="text-emerald-400">✅ 连接成功</span>
            : <span className="text-red-400">❌ 连接失败</span>}
        </span>
        {r.latencyMs > 0 && (
          <span className="text-xs text-slate-400">{r.latencyMs}ms</span>
        )}
      </div>
      <div className="grid grid-cols-2 gap-x-4 gap-y-1 text-xs">
        <div className="flex justify-between">
          <span className="text-slate-500">状态</span>
          <span className="text-slate-300">{r.message}</span>
        </div>
        <div className="flex justify-between">
          <span className="text-slate-500">延迟</span>
          <span className="text-slate-300">{r.latencyMs}ms</span>
        </div>
        <div className="flex justify-between col-span-2">
          <span className="text-slate-500">测试时间</span>
          <span className="text-slate-300">{r.timestamp.toLocaleString()}</span>
        </div>
      </div>
    </div>
  );
})()}
```

- [ ] **Step 4: 运行测试确认通过**

```bash
cd apps/desktop && npx vitest run src/pages/ChannelPage.test.tsx
```

- [ ] **Step 5: 提交**

```bash
git add apps/desktop/src/pages/ChannelPage.tsx apps/desktop/src/pages/ChannelPage.test.tsx
git commit -m "fix(channel): add loading state and inline result card for test connection (#$(cat .claude/gh-issue/current-issue.txt))"
```

### Task 6: 构建验证 + Lint 检查

**Description:** 确保代码能通过构建和 lint 检查。

- [ ] **Step 1: 格式化**

```bash
cd apps/desktop && npx prettier --write src/pages/ChannelPage.tsx src/pages/ChannelPage.test.tsx
```

- [ ] **Step 2: TypeScript 类型检查**

```bash
cd apps/desktop && npx tsc --noEmit
```

- [ ] **Step 3: 运行全部前端测试**

```bash
cd apps/desktop && npx vitest run
```

- [ ] **Step 4: 构建验证**

```bash
cd apps/desktop && npm run build
```

- [ ] **Step 5: 如有错误，修复后重新提交**

```bash
git add -A
git commit -m "fix(channel): address lint/type issues from bugfix (#$(cat .claude/gh-issue/current-issue.txt))"
```

### Task 7: 手动验证

**Description:** 按照设计规格中的手动验证清单逐项确认。

- [ ] **Step 1: 启动开发环境**

```bash
cd apps/desktop && npm run tauri dev
```

- [ ] **Step 2: 逐项验证**

- [ ] 进入渠道管理页面，确认渠道列表默认选中第一个
- [ ] 切换到模型 tab，确认模型列表默认选中第一个
- [ ] 选中一个渠道，点击"测试连接"，确认按钮变为 loading 状态
- [ ] 测试完成后，确认内联结果卡片显示（成功/失败）
- [ ] 确认 Toast 通知弹出
- [ ] 确认渠道列表健康状态图标更新
- [ ] 切换渠道后再切回，确认测试结果卡片仍然显示
- [ ] 刷新页面（F5），确认上次选中的渠道/模型被恢复

### Task 8: 收尾 — 本地合并后关闭 Issue

**Description:** 开发完成并本地合并到 base 分支后，push 并关闭 Issue。

- [ ] **Step 1: 确保已合并到 base 分支**

```bash
git branch --show-current
```

- [ ] **Step 2: 运行 scripts/finish-issue.sh**

```bash
bash /Users/byx/.claude/skills/writing-plans-with-issue/scripts/finish-issue.sh
```

- [ ] **Step 3: 确认 Issue 已关闭**

```bash
gh issue view "$(cat .claude/gh-issue/current-issue.txt 2>/dev/null || echo 'already cleaned')"
```
