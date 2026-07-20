# Channel Protocol Rewrite Path Editing — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add per-protocol `rewritePath` editing to the channel edit form via a reusable `ProtocolConfigEditor` component.

**Architecture:** Extract a new `ProtocolConfigEditor` component that manages protocol selection (checkboxes) and per-protocol `rewritePath` inputs. The channel edit form's state changes from `selectedProtocols: string[]` to `protocolConfigs: ProtocolConfig[]`. On save, `rewritePath` is serialized into the protocols JSON when non-empty.

**Tech Stack:** React, TypeScript, shadcn/ui (Checkbox, Input), vitest, @testing-library/react, react-i18next

**Spec:** `docs/superpowers/specs/2026-07-20-channel-protocol-rewrite-path-design.md`
**Issue:** [#22](https://github.com/TokenFleet-AI/token-fleet-switch/issues/22)

## Global Constraints

- Rust 2024 toolchain; no backend changes required
- Frontend uses TypeScript strict mode
- All public React component props require JSDoc comments
- Use `trailing commas` in multi-line calls
- Run `npx vitest run` for frontend tests
- Existing i18n pattern: flat keys under namespace objects in `src/i18n/en.ts` and `src/i18n/zh.ts`
- Existing component test pattern: vitest + @testing-library/react (see `model-picker.test.tsx`)

---

## File Structure

| Action | Path | Responsibility |
|--------|------|----------------|
| Create | `apps/desktop/src/components/ProtocolConfigEditor.tsx` | Reusable protocol checkbox + rewritePath editor component |
| Create | `apps/desktop/src/components/ProtocolConfigEditor.test.tsx` | Unit tests for ProtocolConfigEditor |
| Modify | `apps/desktop/src/pages/ChannelPage.tsx` | Replace inline protocol checkboxes with ProtocolConfigEditor; update state shape |
| Modify | `apps/desktop/src/pages/ChannelPage.test.tsx` | Update for new `protocolConfigs` state shape |
| Modify | `apps/desktop/src/i18n/en.ts` | Add `rewritePath`, `rewritePathPlaceholder`, `rewritePathHint` keys |
| Modify | `apps/desktop/src/i18n/zh.ts` | Add Chinese translations |

---

### Task 1: Add i18n Keys

**Files:**
- Modify: `apps/desktop/src/i18n/en.ts` (add keys to `channels` section)
- Modify: `apps/desktop/src/i18n/zh.ts` (add keys to `channels` section)

**Interfaces:**
- Consumes: Nothing
- Produces: i18n keys `channels.rewritePath`, `channels.rewritePathPlaceholder`, `channels.rewritePathHint`

- [ ] **Step 1: Add English i18n keys**

Open `apps/desktop/src/i18n/en.ts` and add the following keys inside the `channels: { ... }` block (after `protocolLabel`):

```typescript
    rewritePath: "Rewrite Path",
    rewritePathPlaceholder: "e.g. /v1/messages",
    rewritePathHint: "Override the request path for this protocol. Leave empty for default.",
```

- [ ] **Step 2: Add Chinese i18n keys**

Open `apps/desktop/src/i18n/zh.ts` and add the following keys inside the `channels: { ... }` block (after `protocolLabel`):

```typescript
    rewritePath: "重写路径",
    rewritePathPlaceholder: "例如 /v1/messages",
    rewritePathHint: "覆盖该协议的请求路径。留空使用默认路径。",
```

- [ ] **Step 3: Commit**

```bash
git add apps/desktop/src/i18n/en.ts apps/desktop/src/i18n/zh.ts
git commit -m "feat(i18n): add rewritePath translation keys for channel protocols"
```

---

### Task 2: Create ProtocolConfigEditor Component (TDD)

**Files:**
- Create: `apps/desktop/src/components/ProtocolConfigEditor.test.tsx`
- Create: `apps/desktop/src/components/ProtocolConfigEditor.tsx`

**Interfaces:**
- Consumes: `ProtocolConfig` type (defined locally), shadcn `Checkbox`, `Input`, i18n `t` function
- Produces: `ProtocolConfigEditor` component (default export), `ProtocolConfig` type (named export)

```typescript
export interface ProtocolConfig {
  protocol: string;
  rewritePath: string;
}

export interface ProtocolConfigEditorProps {
  value: ProtocolConfig[];
  onChange: (configs: ProtocolConfig[]) => void;
  protocols: Array<{ value: string; label: string }>;
  showRewritePath?: boolean;
}
```

- [ ] **Step 1: Write failing tests**

Create `apps/desktop/src/components/ProtocolConfigEditor.test.tsx`:

```typescript
import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import ProtocolConfigEditor from "./ProtocolConfigEditor";
import type { ProtocolConfig } from "./ProtocolConfigEditor";

const PROTOCOLS = [
  { value: "anthropic_messages", label: "Anthropic Messages" },
  { value: "openai_chat", label: "OpenAI Chat" },
  { value: "openai_responses", label: "OpenAI Responses" },
];

// Minimal i18n mock
vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string) => {
      const map: Record<string, string> = {
        "channels.rewritePath": "Rewrite Path",
        "channels.rewritePathPlaceholder": "e.g. /v1/messages",
        "channels.rewritePathHint": "Override the request path.",
      };
      return map[key] ?? key;
    },
  }),
}));

describe("ProtocolConfigEditor", () => {
  it("renders all protocol checkboxes", () => {
    render(
      <ProtocolConfigEditor
        value={[]}
        onChange={vi.fn()}
        protocols={PROTOCOLS}
        showRewritePath
      />,
    );
    expect(screen.getByText("Anthropic Messages")).toBeTruthy();
    expect(screen.getByText("OpenAI Chat")).toBeTruthy();
    expect(screen.getByText("OpenAI Responses")).toBeTruthy();
  });

  it("shows rewritePath input for checked protocols when showRewritePath is true", () => {
    const value: ProtocolConfig[] = [
      { protocol: "anthropic_messages", rewritePath: "/v1/messages" },
    ];
    render(
      <ProtocolConfigEditor
        value={value}
        onChange={vi.fn()}
        protocols={PROTOCOLS}
        showRewritePath
      />,
    );
    const input = screen.getByPlaceholderText("e.g. /v1/messages");
    expect(input).toBeTruthy();
    expect((input as HTMLInputElement).value).toBe("/v1/messages");
  });

  it("does not show rewritePath inputs when showRewritePath is false", () => {
    const value: ProtocolConfig[] = [
      { protocol: "anthropic_messages", rewritePath: "/v1/messages" },
    ];
    render(
      <ProtocolConfigEditor
        value={value}
        onChange={vi.fn()}
        protocols={PROTOCOLS}
        showRewritePath={false}
      />,
    );
    expect(screen.queryByPlaceholderText("e.g. /v1/messages")).toBeNull();
  });

  it("calls onChange with new entry when checkbox is checked", () => {
    const onChange = vi.fn();
    render(
      <ProtocolConfigEditor
        value={[]}
        onChange={onChange}
        protocols={PROTOCOLS}
        showRewritePath
      />,
    );
    // Click the "OpenAI Chat" checkbox
    const checkboxes = screen.getAllByRole("checkbox");
    const openaiCheckbox = checkboxes[1]; // second checkbox
    fireEvent.click(openaiCheckbox);
    expect(onChange).toHaveBeenCalledWith([
      { protocol: "openai_chat", rewritePath: "" },
    ]);
  });

  it("calls onChange without entry when checkbox is unchecked", () => {
    const onChange = vi.fn();
    const value: ProtocolConfig[] = [
      { protocol: "anthropic_messages", rewritePath: "/v1/messages" },
    ];
    render(
      <ProtocolConfigEditor
        value={value}
        onChange={onChange}
        protocols={PROTOCOLS}
        showRewritePath
      />,
    );
    const checkboxes = screen.getAllByRole("checkbox");
    fireEvent.click(checkboxes[0]); // uncheck anthropic
    expect(onChange).toHaveBeenCalledWith([]);
  });

  it("calls onChange with updated rewritePath when input changes", () => {
    const onChange = vi.fn();
    const value: ProtocolConfig[] = [
      { protocol: "anthropic_messages", rewritePath: "" },
    ];
    render(
      <ProtocolConfigEditor
        value={value}
        onChange={onChange}
        protocols={PROTOCOLS}
        showRewritePath
      />,
    );
    const input = screen.getByPlaceholderText("e.g. /v1/messages");
    fireEvent.change(input, { target: { value: "/v1/messages" } });
    expect(onChange).toHaveBeenCalledWith([
      { protocol: "anthropic_messages", rewritePath: "/v1/messages" },
    ]);
  });
});
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cd apps/desktop && npx vitest run src/components/ProtocolConfigEditor.test.tsx`
Expected: FAIL — module `./ProtocolConfigEditor` not found

- [ ] **Step 3: Implement ProtocolConfigEditor component**

Create `apps/desktop/src/components/ProtocolConfigEditor.tsx`:

```typescript
import { useTranslation } from "react-i18next";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

/** A single protocol's configuration. */
export interface ProtocolConfig {
  protocol: string;
  rewritePath: string;
}

/** Props for the ProtocolConfigEditor component. */
export interface ProtocolConfigEditorProps {
  /** Current protocol configurations. */
  value: ProtocolConfig[];
  /** Called when protocols change (toggle or rewritePath edit). */
  onChange: (configs: ProtocolConfig[]) => void;
  /** Available protocol options to show as checkboxes. */
  protocols: Array<{ value: string; label: string }>;
  /** When true, show rewritePath inputs below checked protocols. */
  showRewritePath?: boolean;
}

/** Default placeholder paths per protocol. */
const PLACEHOLDER_PATHS: Record<string, string> = {
  anthropic_messages: "/v1/messages",
  openai_chat: "/v1/chat/completions",
  openai_responses: "/openai/v1/responses",
};

/**
 * Protocol configuration editor — renders checkboxes for protocol selection
 * with optional per-protocol rewritePath inputs.
 */
export default function ProtocolConfigEditor({
  value,
  onChange,
  protocols,
  showRewritePath = false,
}: ProtocolConfigEditorProps) {
  const { t } = useTranslation();

  const handleToggle = (protocolValue: string, checked: boolean) => {
    if (checked) {
      onChange([...value, { protocol: protocolValue, rewritePath: "" }]);
    } else {
      onChange(value.filter((c) => c.protocol !== protocolValue));
    }
  };

  const handleRewritePathChange = (protocolValue: string, newPath: string) => {
    onChange(
      value.map((c) =>
        c.protocol === protocolValue ? { ...c, rewritePath: newPath } : c,
      ),
    );
  };

  const isChecked = (protocolValue: string) =>
    value.some((c) => c.protocol === protocolValue);

  const getRewritePath = (protocolValue: string) =>
    value.find((c) => c.protocol === protocolValue)?.rewritePath ?? "";

  return (
    <div className="space-y-1.5">
      {protocols.map((p) => (
        <div key={p.value} className="space-y-1">
          <label className="flex items-center gap-2 cursor-pointer text-sm">
            <Checkbox
              checked={isChecked(p.value)}
              onCheckedChange={(checked) =>
                handleToggle(p.value, checked === true)
              }
            />
            <span>{p.label}</span>
          </label>
          {showRewritePath && isChecked(p.value) && (
            <div className="ml-6 space-y-0.5">
              <Label className="text-xs text-muted-foreground">
                {t("channels.rewritePath")}
              </Label>
              <Input
                value={getRewritePath(p.value)}
                onChange={(e) => handleRewritePathChange(p.value, e.target.value)}
                placeholder={PLACEHOLDER_PATHS[p.value] ?? t("channels.rewritePathPlaceholder")}
                className="font-mono h-7 text-xs"
              />
              <p className="text-[11px] text-muted-foreground">
                {t("channels.rewritePathHint")}
              </p>
            </div>
          )}
        </div>
      ))}
    </div>
  );
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cd apps/desktop && npx vitest run src/components/ProtocolConfigEditor.test.tsx`
Expected: All 6 tests PASS

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src/components/ProtocolConfigEditor.tsx apps/desktop/src/components/ProtocolConfigEditor.test.tsx
git commit -m "feat(components): add ProtocolConfigEditor with per-protocol rewritePath"
```

---

### Task 3: Integrate ProtocolConfigEditor into Channel Edit Form

**Files:**
- Modify: `apps/desktop/src/pages/ChannelPage.tsx`

**Interfaces:**
- Consumes: `ProtocolConfigEditor` (default import), `ProtocolConfig` (type import)
- Produces: Updated channel edit form with per-protocol rewritePath editing

- [ ] **Step 1: Update imports**

In `apps/desktop/src/pages/ChannelPage.tsx`, add the import at the top of the file (after existing component imports):

```typescript
import ProtocolConfigEditor from "@/components/ProtocolConfigEditor";
import type { ProtocolConfig } from "@/components/ProtocolConfigEditor";
```

- [ ] **Step 2: Update channelEditForm state**

Replace the `selectedProtocols` field in `channelEditForm` state (around line 310):

Change from:
```typescript
  const [channelEditForm, setChannelEditForm] = useState({
    name: "",
    priority: "",
    enabled: true,
    monthlyQuota: "",
    quotaPolicy: "FallbackToMetered" as QuotaPolicy,
    apiKeyRef: "",
    baseUrl: "",
    billingType: "Metered" as BillingType,
    selectedProtocols: [] as string[],
  });
```

To:
```typescript
  const [channelEditForm, setChannelEditForm] = useState({
    name: "",
    priority: "",
    enabled: true,
    monthlyQuota: "",
    quotaPolicy: "FallbackToMetered" as QuotaPolicy,
    apiKeyRef: "",
    baseUrl: "",
    billingType: "Metered" as BillingType,
    protocolConfigs: [] as ProtocolConfig[],
  });
```

- [ ] **Step 3: Update handleStartEditChannel**

Replace `handleStartEditChannel` (around line 553). Change from parsing into `selectedProtocols: string[]` to parsing into `protocolConfigs: ProtocolConfig[]`:

Change from:
```typescript
  const handleStartEditChannel = useCallback(() => {
    if (!selectedChannel) return;
    let parsedProtocols: string[] = [];
    try {
      const prots = JSON.parse(selectedChannel.protocols || "[]") as {
        protocol: string;
      }[];
      parsedProtocols = prots.map((p) => p.protocol);
    } catch {
      /* use empty */
    }
    setChannelEditForm({
      name: selectedChannel.name,
      priority: String(selectedChannel.priority),
      enabled: selectedChannel.enabled,
      monthlyQuota: selectedChannel.monthlyQuota
        ? String(selectedChannel.monthlyQuota)
        : "",
      quotaPolicy: selectedChannel.quotaPolicy,
      apiKeyRef: selectedChannel.apiKeyRef,
      baseUrl: extractBaseUrl(selectedChannel.protocols, selectedChannel.baseUrl),
      billingType: selectedChannel.billingType,
      selectedProtocols: parsedProtocols,
    });
    setEditingChannel(true);
  }, [selectedChannel]);
```

To:
```typescript
  const handleStartEditChannel = useCallback(() => {
    if (!selectedChannel) return;
    let parsedConfigs: ProtocolConfig[] = [];
    try {
      const prots = JSON.parse(selectedChannel.protocols || "[]") as {
        protocol: string;
        rewritePath?: string;
      }[];
      parsedConfigs = prots.map((p) => ({
        protocol: p.protocol,
        rewritePath: p.rewritePath ?? "",
      }));
    } catch {
      /* use empty */
    }
    setChannelEditForm({
      name: selectedChannel.name,
      priority: String(selectedChannel.priority),
      enabled: selectedChannel.enabled,
      monthlyQuota: selectedChannel.monthlyQuota
        ? String(selectedChannel.monthlyQuota)
        : "",
      quotaPolicy: selectedChannel.quotaPolicy,
      apiKeyRef: selectedChannel.apiKeyRef,
      baseUrl: extractBaseUrl(selectedChannel.protocols, selectedChannel.baseUrl),
      billingType: selectedChannel.billingType,
      protocolConfigs: parsedConfigs,
    });
    setEditingChannel(true);
  }, [selectedChannel]);
```

- [ ] **Step 4: Update handleSaveChannel**

Replace `handleSaveChannel` (around line 581). Update the validation and serialization to use `protocolConfigs`:

Change from:
```typescript
  const handleSaveChannel = useCallback(async () => {
    if (!selectedChannel) return;
    if (channelEditForm.selectedProtocols.length === 0) {
      toast.error(t("channels.saveFailed") ?? "At least one protocol is required");
      return;
    }
    const priority =
      parseInt(channelEditForm.priority, 10) || selectedChannel.priority;
    const monthlyQuota = channelEditForm.monthlyQuota
      ? parseInt(channelEditForm.monthlyQuota, 10)
      : undefined;
    try {
      const protocolsJson = JSON.stringify(
        channelEditForm.selectedProtocols.map((p) => ({
          protocol: p,
          baseUrl: channelEditForm.baseUrl || extractBaseUrl(selectedChannel?.protocols || "", selectedChannel?.baseUrl),
        })),
      );
      await updateChannel.mutateAsync({
        id: selectedChannel.id,
        name: channelEditForm.name.trim() || selectedChannel.name,
        enabled: channelEditForm.enabled,
        priority,
        ...(monthlyQuota !== undefined && { monthlyQuota }),
        quotaPolicy: channelEditForm.quotaPolicy,
        apiKeyRef: channelEditForm.apiKeyRef,
        baseUrl: channelEditForm.baseUrl?.trim() || undefined,
        billingType: channelEditForm.billingType,
        protocols: protocolsJson,
      });
      setEditingChannel(false);
      toast.success(t("channels.channelUpdated") ?? "Channel updated");
    } catch (e) {
      toast.error(`${t("channels.saveFailed") ?? "Save failed"}: ${String(e)}`);
    }
  }, [selectedChannel, channelEditForm, updateChannel, t]);
```

To:
```typescript
  const handleSaveChannel = useCallback(async () => {
    if (!selectedChannel) return;
    if (channelEditForm.protocolConfigs.length === 0) {
      toast.error(t("channels.saveFailed") ?? "At least one protocol is required");
      return;
    }
    const priority =
      parseInt(channelEditForm.priority, 10) || selectedChannel.priority;
    const monthlyQuota = channelEditForm.monthlyQuota
      ? parseInt(channelEditForm.monthlyQuota, 10)
      : undefined;
    try {
      const resolvedBaseUrl = channelEditForm.baseUrl || extractBaseUrl(selectedChannel?.protocols || "", selectedChannel?.baseUrl);
      const protocolsJson = JSON.stringify(
        channelEditForm.protocolConfigs.map((c) => ({
          protocol: c.protocol,
          baseUrl: resolvedBaseUrl,
          ...(c.rewritePath && { rewritePath: c.rewritePath }),
        })),
      );
      await updateChannel.mutateAsync({
        id: selectedChannel.id,
        name: channelEditForm.name.trim() || selectedChannel.name,
        enabled: channelEditForm.enabled,
        priority,
        ...(monthlyQuota !== undefined && { monthlyQuota }),
        quotaPolicy: channelEditForm.quotaPolicy,
        apiKeyRef: channelEditForm.apiKeyRef,
        baseUrl: channelEditForm.baseUrl?.trim() || undefined,
        billingType: channelEditForm.billingType,
        protocols: protocolsJson,
      });
      setEditingChannel(false);
      toast.success(t("channels.channelUpdated") ?? "Channel updated");
    } catch (e) {
      toast.error(`${t("channels.saveFailed") ?? "Save failed"}: ${String(e)}`);
    }
  }, [selectedChannel, channelEditForm, updateChannel, t]);
```

- [ ] **Step 5: Replace protocol checkbox section in edit form UI**

In the `renderChannelDetail` function, find the protocol section in the edit form (around line 1814-1839). Replace the inline checkbox list:

Change from:
```tsx
            <Field label={t("channels.protocolLabel") ?? "Protocols"}>
              <div className="space-y-1.5">
                {([
                  { value: "anthropic_messages", label: "Anthropic Messages" },
                  { value: "openai_chat", label: "OpenAI Chat" },
                  { value: "openai_responses", label: "OpenAI Responses" },
                ] as const).map((p) => (
                  <label
                    key={p.value}
                    className="flex items-center gap-2 cursor-pointer text-sm"
                  >
                    <Checkbox
                      checked={channelEditForm.selectedProtocols.includes(p.value)}
                      onCheckedChange={(checked) => {
                        setChannelEditForm((f) => ({
                          ...f,
                          selectedProtocols: checked
                            ? [...f.selectedProtocols, p.value]
                            : f.selectedProtocols.filter((v) => v !== p.value),
                        ));
                      }}
                    />
                    {p.label}
                  </label>
                ))}
              </div>
            </Field>
```

To:
```tsx
            <Field label={t("channels.protocolLabel") ?? "Protocols"}>
              <ProtocolConfigEditor
                value={channelEditForm.protocolConfigs}
                onChange={(configs) =>
                  setChannelEditForm((f) => ({ ...f, protocolConfigs: configs }))
                }
                protocols={[
                  { value: "anthropic_messages", label: "Anthropic Messages" },
                  { value: "openai_chat", label: "OpenAI Chat" },
                  { value: "openai_responses", label: "OpenAI Responses" },
                ]}
                showRewritePath
              />
            </Field>
```

- [ ] **Step 6: Run tests**

Run: `cd apps/desktop && npx vitest run src/pages/ChannelPage.test.tsx`
Expected: Some tests may fail due to state shape change — fix in Task 4.

- [ ] **Step 7: Commit**

```bash
git add apps/desktop/src/pages/ChannelPage.tsx
git commit -m "feat(channels): integrate ProtocolConfigEditor into channel edit form"
```

---

### Task 4: Update ChannelPage Tests

**Files:**
- Modify: `apps/desktop/src/pages/ChannelPage.test.tsx`

**Interfaces:**
- Consumes: `ProtocolConfigEditor` component (mocked or real)
- Produces: Tests pass with new `protocolConfigs` state shape

- [ ] **Step 1: Check existing tests**

Run: `cd apps/desktop && npx vitest run src/pages/ChannelPage.test.tsx`

Identify which tests reference `selectedProtocols` and update them.

- [ ] **Step 2: Update test references**

Search for `selectedProtocols` in `ChannelPage.test.tsx` and update to `protocolConfigs`. The state shape changes from `string[]` to `ProtocolConfig[]`.

For any test that checks protocol selection, update assertions:

Change from:
```typescript
expect(channelEditForm.selectedProtocols).toContain("anthropic_messages");
```

To:
```typescript
expect(channelEditForm.protocolConfigs).toEqual(
  expect.arrayContaining([
    expect.objectContaining({ protocol: "anthropic_messages" }),
  ]),
);
```

- [ ] **Step 3: Run tests to verify they pass**

Run: `cd apps/desktop && npx vitest run src/pages/ChannelPage.test.tsx`
Expected: All tests PASS

- [ ] **Step 4: Commit**

```bash
git add apps/desktop/src/pages/ChannelPage.test.tsx
git commit -m "test(channels): update ChannelPage tests for protocolConfigs state shape"
```

---

### Task 5: Full Validation & Final Commit

**Files:**
- All previously modified files

**Interfaces:**
- Consumes: All tasks above
- Produces: Verified implementation

- [ ] **Step 1: Run all frontend tests**

Run: `cd apps/desktop && npx vitest run`
Expected: All tests PASS

- [ ] **Step 2: Run TypeScript type check**

Run: `cd apps/desktop && npx tsc --noEmit`
Expected: No type errors

- [ ] **Step 3: Run linting**

Run: `cd apps/desktop && npx eslint src/components/ProtocolConfigEditor.tsx src/pages/ChannelPage.tsx`
Expected: No lint errors

- [ ] **Step 4: Verify backend tests still pass**

Run: `cargo test -p proxy-router -p proxy-storage -p proxy-core`
Expected: All tests PASS (no backend changes were made)

- [ ] **Step 5: Final commit (if any fixups needed)**

```bash
git add -A
git commit -m "fix: address review feedback on protocol rewrite path editing"
```

(Only if changes were needed in steps 1-4; otherwise skip.)
