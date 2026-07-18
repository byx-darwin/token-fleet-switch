# 渠道模型选择器厂商筛选 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Extract a shared two-column `ModelPicker` component with vendor filtering, use it in both ChannelPage (mode="id") and AgentConfigPage (mode="name").

**Architecture:** A new `ModelPicker` component at `components/model-picker.tsx` accepts `mode` prop to switch between UUID-based and name-based value handling. Internal `useMemo` caches provider→model mapping. Both pages import this shared component, replacing the flat `<Select>` in ChannelPage and the inline function in AgentConfigPage.

**Tech Stack:** React 18, TypeScript, Tailwind CSS, Vitest, @testing-library/react, lucide-react icons (ChevronDown, Check)

## Global Constraints

- `mode="id"` — value/onChange uses model UUID; `mode="name"` — uses model `clientName`
- `availableModels` content depends on mode: UUIDs for `"id"`, names for `"name"`
- Panel: width `420px`, height `280px`, z-index `50`
- Only show providers that have available models (with count badge)
- Empty state: "无可用模型" when no models for selected provider
- All public items require JSDoc comments
- No `unwrap()`/`expect()`; no `TODO`/`todo!()` stubs

---

### Task 1: Create Shared ModelPicker Component

**Files:**
- Create: `apps/desktop/src/components/model-picker.tsx`
- Create: `apps/desktop/src/components/model-picker.test.tsx`

**Interfaces:**
- Consumes: `Model` type from `@/invoke` (id, providerId, clientName); provider list `{ id: string; name: string }[]`
- Produces: `ModelPicker` component (default export); `ModelPickerProps` interface (named export)

- [ ] **Step 1: Write the failing test**

Create `apps/desktop/src/components/model-picker.test.tsx`:

```tsx
import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import ModelPicker from "./model-picker";

const providers = [
  { id: "p1", name: "Anthropic" },
  { id: "p2", name: "OpenAI" },
];

const models = [
  { id: "m1", providerId: "p1", clientName: "claude-sonnet" },
  { id: "m2", providerId: "p1", clientName: "claude-opus" },
  { id: "m3", providerId: "p2", clientName: "gpt-4o" },
  { id: "m4", providerId: "p2", clientName: "gpt-4o-mini" },
];

describe("ModelPicker", () => {
  it("renders trigger button with placeholder when no value", () => {
    const onChange = vi.fn();
    render(
      <ModelPicker
        value=""
        onChange={onChange}
        providers={providers}
        models={models}
        placeholder="选择模型"
      />,
    );
    expect(screen.getByText("选择模型")).toBeTruthy();
  });

  it("shows selected value on trigger in mode='id'", () => {
    const onChange = vi.fn();
    render(
      <ModelPicker
        value="m1"
        onChange={onChange}
        providers={providers}
        models={models}
        mode="id"
      />,
    );
    expect(screen.getByText("claude-sonnet")).toBeTruthy();
  });

  it("shows selected value on trigger in mode='name'", () => {
    const onChange = vi.fn();
    render(
      <ModelPicker
        value="gpt-4o"
        onChange={onChange}
        providers={providers}
        models={models}
        mode="name"
      />,
    );
    expect(screen.getByText("gpt-4o")).toBeTruthy();
  });

  it("opens panel on click and shows providers", () => {
    const onChange = vi.fn();
    render(
      <ModelPicker
        value=""
        onChange={onChange}
        providers={providers}
        models={models}
      />,
    );
    fireEvent.click(screen.getByRole("button"));
    expect(screen.getByText("Anthropic")).toBeTruthy();
    expect(screen.getByText("OpenAI")).toBeTruthy();
  });

  it("shows models for selected provider", () => {
    const onChange = vi.fn();
    render(
      <ModelPicker
        value=""
        onChange={onChange}
        providers={providers}
        models={models}
      />,
    );
    fireEvent.click(screen.getByRole("button"));
    // Click Anthropic provider
    fireEvent.click(screen.getByText("Anthropic"));
    expect(screen.getByText("claude-sonnet")).toBeTruthy();
    expect(screen.getByText("claude-opus")).toBeTruthy();
  });

  it("mode='id' fires onChange with model id", () => {
    const onChange = vi.fn();
    render(
      <ModelPicker
        value=""
        onChange={onChange}
        providers={providers}
        models={models}
        mode="id"
      />,
    );
    fireEvent.click(screen.getByRole("button"));
    fireEvent.click(screen.getByText("Anthropic"));
    // Click the model button — need to find the specific one in the right panel
    const modelButtons = screen.getAllByText("claude-sonnet");
    fireEvent.click(modelButtons[modelButtons.length - 1]);
    expect(onChange).toHaveBeenCalledWith("m1");
  });

  it("mode='name' fires onChange with model clientName", () => {
    const onChange = vi.fn();
    render(
      <ModelPicker
        value=""
        onChange={onChange}
        providers={providers}
        models={models}
        mode="name"
      />,
    );
    fireEvent.click(screen.getByRole("button"));
    fireEvent.click(screen.getByText("OpenAI"));
    const modelButtons = screen.getAllByText("gpt-4o");
    // gpt-4o button (not gpt-4o-mini)
    const gpt4oBtn = modelButtons.find(
      (el) => el.textContent === "gpt-4o" || el.closest("button")?.textContent?.trim() === "gpt-4o",
    );
    if (gpt4oBtn) fireEvent.click(gpt4oBtn);
    expect(onChange).toHaveBeenCalledWith("gpt-4o");
  });

  it("filters by availableModels in mode='id'", () => {
    const onChange = vi.fn();
    render(
      <ModelPicker
        value=""
        onChange={onChange}
        providers={providers}
        models={models}
        availableModels={["m3"]}
        mode="id"
      />,
    );
    fireEvent.click(screen.getByRole("button"));
    // Only OpenAI should appear (has m3)
    expect(screen.getByText("OpenAI")).toBeTruthy();
    // Anthropic should NOT appear (no available models)
    expect(screen.queryByText("Anthropic")).toBeNull();
  });

  it("filters by availableModels in mode='name'", () => {
    const onChange = vi.fn();
    render(
      <ModelPicker
        value=""
        onChange={onChange}
        providers={providers}
        models={models}
        availableModels={["claude-sonnet"]}
        mode="name"
      />,
    );
    fireEvent.click(screen.getByRole("button"));
    expect(screen.getByText("Anthropic")).toBeTruthy();
    expect(screen.queryByText("OpenAI")).toBeNull();
  });

  it("shows empty state when no models available for provider", () => {
    const onChange = vi.fn();
    render(
      <ModelPicker
        value=""
        onChange={onChange}
        providers={providers}
        models={[]}
      />,
    );
    fireEvent.click(screen.getByRole("button"));
    expect(screen.getByText("无可用模型")).toBeTruthy();
  });

  it("closes panel on outside click", () => {
    const onChange = vi.fn();
    const { container } = render(
      <div>
        <ModelPicker
          value=""
          onChange={onChange}
          providers={providers}
          models={models}
        />
        <div data-testid="outside">Outside</div>
      </div>,
    );
    fireEvent.click(screen.getByRole("button"));
    expect(screen.getByText("Anthropic")).toBeTruthy();
    fireEvent.mouseDown(screen.getByTestId("outside"));
    expect(screen.queryByText("Anthropic")).toBeNull();
  });
});
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cd apps/desktop && npx vitest run src/components/model-picker.test.tsx`
Expected: FAIL — module `./model-picker` not found

- [ ] **Step 3: Write minimal implementation**

Create `apps/desktop/src/components/model-picker.tsx`:

```tsx
import { useState, useRef, useEffect, useMemo } from "react";
import { ChevronDown, Check } from "lucide-react";

/**
 * Props for the shared ModelPicker component.
 */
export interface ModelPickerProps {
  /** Currently selected value. */
  value: string;
  /** Callback when selection changes. */
  onChange: (value: string) => void;
  /** Provider/vendor list. */
  providers: { id: string; name: string }[];
  /** Model list with id, providerId, and clientName. */
  models: { id: string; providerId: string; clientName: string }[];
  /**
   * Available values filter. Content depends on mode:
   * - mode="id": array of model UUIDs
   * - mode="name": array of model clientName strings
   * When omitted, all models are available.
   */
  availableModels?: string[];
  /** Value mode: "id" uses model UUID, "name" uses clientName. Default "id". */
  mode?: "id" | "name";
  /** Placeholder text for the trigger button. */
  placeholder?: string;
}

/**
 * Two-column model picker with vendor/provider filtering.
 *
 * Left column: provider list (hover/click to filter).
 * Right column: models for the selected provider.
 *
 * Supports two value modes:
 * - "id": value/onChange uses model UUID
 * - "name": value/onChange uses model clientName string
 */
export default function ModelPicker({
  value,
  onChange,
  providers,
  models,
  availableModels,
  mode = "id",
  placeholder = "选择模型",
}: ModelPickerProps): React.JSX.Element {
  const [open, setOpen] = useState(false);
  const [activeProvider, setActiveProvider] = useState<string | null>(null);
  const containerRef = useRef<HTMLDivElement>(null);

  // Build the available set for filtering
  const availableSet = useMemo(() => {
    if (!availableModels) return null;
    return new Set(availableModels);
  }, [availableModels]);

  // Get the match key for a model based on mode
  const getModelKey = (m: { id: string; clientName: string }): string =>
    mode === "id" ? m.id : m.clientName;

  // Get the display name for a model
  const getDisplayName = (m: { id: string; clientName: string }): string =>
    m.clientName;

  // Find the display name for the current value
  const displayValue = useMemo(() => {
    if (!value) return "";
    const model = models.find((m) => getModelKey(m) === value);
    return model ? model.clientName : value;
  }, [value, models, mode]);

  // Build provider -> model list map (filtered by availableModels)
  const providerModels = useMemo(() => {
    const map = new Map<string, { id: string; clientName: string }[]>();
    for (const m of models) {
      if (availableSet && !availableSet.has(getModelKey(m))) continue;
      if (!map.has(m.providerId)) map.set(m.providerId, []);
      map.get(m.providerId)!.push({ id: m.id, clientName: m.clientName });
    }
    for (const arr of map.values()) {
      arr.sort((a, b) => a.clientName.localeCompare(b.clientName));
    }
    return map;
  }, [models, availableSet, mode]);

  // Only show providers that have available models
  const filteredProviders = useMemo(
    () => providers.filter((p) => (providerModels.get(p.id)?.length ?? 0) > 0),
    [providers, providerModels],
  );

  // Set first provider as active when opening
  useEffect(() => {
    if (open && !activeProvider && filteredProviders.length > 0) {
      setActiveProvider(filteredProviders[0].id);
    }
  }, [open, activeProvider, filteredProviders]);

  // Close on outside click
  useEffect(() => {
    if (!open) return;
    const handler = (e: MouseEvent) => {
      if (containerRef.current && !containerRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    document.addEventListener("mousedown", handler);
    return () => document.removeEventListener("mousedown", handler);
  }, [open]);

  const currentModels = activeProvider
    ? providerModels.get(activeProvider) ?? []
    : [];

  return (
    <div ref={containerRef} className="relative">
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        className="w-full h-7 px-2 text-xs font-mono bg-background border rounded-md
                   flex items-center justify-between hover:border-foreground/30
                   transition-colors text-left"
      >
        <span className={displayValue ? "" : "text-muted-foreground"}>
          {displayValue || placeholder}
        </span>
        <ChevronDown className="size-3 shrink-0 opacity-50" />
      </button>

      {open && (
        <div
          className="absolute z-50 mt-1 w-[420px] h-[280px] bg-popover border rounded-md
                     shadow-lg flex overflow-hidden"
        >
          {/* Left: provider list */}
          <div className="w-[140px] border-r overflow-y-auto shrink-0 bg-muted/30">
            {filteredProviders.length === 0 ? (
              <div className="flex items-center justify-center h-full text-xs text-muted-foreground">
                无可用模型
              </div>
            ) : (
              filteredProviders.map((p) => (
                <button
                  key={p.id}
                  type="button"
                  className={`w-full text-left px-2.5 py-1.5 text-xs truncate transition-colors
                    ${activeProvider === p.id
                      ? "bg-accent text-accent-foreground font-medium"
                      : "hover:bg-accent/50 text-muted-foreground"
                    }`}
                  onMouseEnter={() => setActiveProvider(p.id)}
                  onClick={() => setActiveProvider(p.id)}
                >
                  {p.name}
                  <span className="ml-1 text-[10px] opacity-50">
                    {providerModels.get(p.id)?.length ?? 0}
                  </span>
                </button>
              ))
            )}
          </div>

          {/* Right: model list */}
          <div className="flex-1 overflow-y-auto">
            {currentModels.length === 0 ? (
              <div className="flex items-center justify-center h-full text-xs text-muted-foreground">
                无可用模型
              </div>
            ) : (
              currentModels.map((m) => {
                const key = getModelKey(m);
                const isSelected = value === key;
                return (
                  <button
                    key={key}
                    type="button"
                    className={`w-full text-left px-2.5 py-1.5 text-xs font-mono truncate transition-colors
                      ${isSelected
                        ? "bg-primary/10 text-primary font-medium"
                        : "hover:bg-accent/50"
                      }`}
                    onClick={() => {
                      onChange(key);
                      setOpen(false);
                    }}
                  >
                    {m.clientName}
                    {isSelected && (
                      <Check className="size-3 inline-block ml-1" />
                    )}
                  </button>
                );
              })
            )}
          </div>
        </div>
      )}
    </div>
  );
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cd apps/desktop && npx vitest run src/components/model-picker.test.tsx`
Expected: All tests PASS

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src/components/model-picker.tsx apps/desktop/src/components/model-picker.test.tsx
git commit -m "feat(components): add shared ModelPicker with vendor filtering

Two-column dropdown: left = providers, right = models for selected provider.
Supports mode='id' (UUID) and mode='name' (clientName) for different consumers.

Closes #18"
```

---

### Task 2: Migrate ChannelPage to Use Shared ModelPicker

**Files:**
- Modify: `apps/desktop/src/pages/ChannelPage.tsx` (lines ~2076-2090)
- Modify: `apps/desktop/src/pages/ChannelPage.test.tsx` (if existing tests need updating)

**Interfaces:**
- Consumes: `ModelPicker` from `@/components/model-picker`
- Produces: ChannelPage inline bind form uses `<ModelPicker>` instead of `<Select>`

- [ ] **Step 1: Add import for ModelPicker**

At the top of `ChannelPage.tsx`, add:

```tsx
import ModelPicker from "@/components/model-picker";
```

- [ ] **Step 2: Prepare data for ModelPicker**

The existing `availableModels` (line ~418) is already an array of model objects filtered to exclude bound models. We need to pass:
- `providers` — existing `providers` from `useProviders()` (filter to only those with available models — the component handles this internally)
- `models` — the full `models` array from `useModels()`
- `availableModels` — array of model IDs from the filtered `availableModels`

Add a derived value near the existing `availableModels` computation (around line 421):

```tsx
// Available model IDs for the ModelPicker filter
const availableModelIds = useMemo(
  () => availableModels.map((m) => m.id),
  [availableModels],
);
```

- [ ] **Step 3: Replace the Select with ModelPicker**

Replace lines ~2076-2090 (the `<Select>` block inside the inline bind form):

**Before:**
```tsx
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
```

**After:**
```tsx
<ModelPicker
  value={inlineBindForm.modelId}
  onChange={handleModelSelect}
  providers={providers}
  models={models}
  availableModels={availableModelIds}
  mode="id"
  placeholder={t("channels.selectModelPlaceholder")}
/>
```

- [ ] **Step 4: Run ChannelPage tests**

Run: `cd apps/desktop && npx vitest run src/pages/ChannelPage.test.tsx`
Expected: All existing tests PASS (no behavioral change to non-UI logic)

- [ ] **Step 5: Run full build check**

Run: `cd apps/desktop && npx tsc --noEmit`
Expected: No type errors

- [ ] **Step 6: Commit**

```bash
git add apps/desktop/src/pages/ChannelPage.tsx
git commit -m "feat(channels): replace flat Select with ModelPicker vendor filter

Channel model binding now uses two-column picker with provider filtering,
matching AgentConfigPage UX. Uses shared ModelPicker in mode='id'.

Closes #18"
```

---

### Task 3: Migrate AgentConfigPage to Use Shared ModelPicker

**Files:**
- Modify: `apps/desktop/src/pages/AgentConfigPage.tsx` (lines 73-211, 950-960, 1158-1170)

**Interfaces:**
- Consumes: `ModelPicker` from `@/components/model-picker`
- Produces: AgentConfigPage uses shared ModelPicker with `mode="name"` (no behavior change)

- [ ] **Step 1: Add import for shared ModelPicker**

At the top of `AgentConfigPage.tsx`, add:

```tsx
import ModelPicker from "@/components/model-picker";
```

- [ ] **Step 2: Remove the local ModelPicker function**

Delete lines 73-211 (the local `function ModelPicker` definition).

- [ ] **Step 3: Update ModelPicker call sites to pass mode="name"**

There are two call sites (around lines 950 and 1158). Update each to pass `mode="name"`:

**Call site 1 (around line 950):**
```tsx
<ModelPicker
  value={mapping.value}
  onChange={(v) => {
    const next = [...modelMappings];
    next[i] = { ...next[i], value: v };
    setModelMappings(next);
  }}
  providers={providers}
  models={models}
  availableModels={availableModels}
  mode="name"
/>
```

**Call site 2 (around line 1158):**
```tsx
<ModelPicker
  value={mapping.value}
  onChange={(v) => {
    const next = [...modelMappings];
    next[i] = { ...next[i], value: v };
    setModelMappings(next);
  }}
  providers={providers}
  models={models}
  availableModels={availableModels}
  mode="name"
/>
```

- [ ] **Step 4: Run full build check**

Run: `cd apps/desktop && npx tsc --noEmit`
Expected: No type errors

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src/pages/AgentConfigPage.tsx
git commit -m "refactor(agents): use shared ModelPicker instead of local function

Replace inline ModelPicker with shared component from components/model-picker.
Pass mode='name' to preserve existing name-based selection behavior.

Closes #18"
```

---

### Task 4: Lint, Format, and Final Verification

**Files:** No new files — validation only.

- [ ] **Step 1: Run clippy (Rust side — no changes expected but verify)**

Run: `cargo clippy --all-targets --all-features -- -D warnings -W clippy::pedantic`
Expected: No warnings (no Rust code changed)

- [ ] **Step 2: Run frontend lint**

Run: `cd apps/desktop && npx eslint src/components/model-picker.tsx src/pages/ChannelPage.tsx src/pages/AgentConfigPage.tsx`
Expected: No lint errors

- [ ] **Step 3: Run all frontend tests**

Run: `cd apps/desktop && npx vitest run`
Expected: All tests PASS

- [ ] **Step 4: Run format check**

Run: `cd apps/desktop && npx prettier --check src/components/model-picker.tsx src/components/model-picker.test.tsx src/pages/ChannelPage.tsx src/pages/AgentConfigPage.tsx`
Expected: All files formatted correctly (or fix with `--write`)

- [ ] **Step 5: Manual verification checklist**

- [ ] ChannelPage: Open channel detail → click "+" to bind model → verify two-column picker appears
- [ ] ChannelPage: Click a provider → verify only that provider's models show on right
- [ ] ChannelPage: Select a model → verify it binds correctly with correct upstream name and pricing
- [ ] ChannelPage: Verify already-bound models do NOT appear in the picker
- [ ] AgentConfigPage: Open agent config → verify model picker still works as before (name-based)
- [ ] AgentConfigPage: Change a model mapping → verify the new value persists correctly

- [ ] **Step 6: Final commit (if any fixes needed)**

```bash
git add -A
git commit -m "fix: address lint/format issues from model picker migration"
```
