# Channel Protocol Rewrite Path Editing — Design Spec

**Date:** 2026-07-20
**Status:** Draft
**Workflow:** `wf-2026-07-20-001`

## Summary

Add per-protocol `rewritePath` editing to the channel edit form. The backend already supports `rewritePath` in `ProtocolEntry` — the frontend channel page currently does not expose this field for editing.

## Problem

The proxy backend's `ProtocolEntry` struct stores `rewrite_path: Option<String>` per protocol, and the proxy router uses it to override request paths. However, the channel edit form in `ChannelPage.tsx` only supports editing protocol selection (checkboxes) and a shared `baseUrl`. Users cannot set or modify the `rewritePath` for individual protocols through the UI.

## Design Decisions

| Decision | Choice | Rationale |
|----------|--------|-----------|
| URL configuration scope | Shared `baseUrl` + per-protocol `rewritePath` | Matches user preference; backend already supports this |
| UI layout | Inline expand under each protocol checkbox | Natural grouping; checked protocols reveal their fields |
| Create form | No change | Rewrite path editing only in edit form |
| Implementation | Extract `ProtocolConfigEditor` component | Reusable for future use; cleaner separation |

## Architecture

### New Component: `ProtocolConfigEditor`

**Location:** `apps/desktop/src/components/ProtocolConfigEditor.tsx`

```typescript
interface ProtocolConfig {
  protocol: string;
  rewritePath: string;
}

interface ProtocolConfigEditorProps {
  /** Current protocol configurations */
  value: ProtocolConfig[];
  /** Called when protocols change (toggle or rewritePath edit) */
  onChange: (configs: ProtocolConfig[]) => void;
  /** Available protocol options to show as checkboxes */
  protocols: Array<{ value: string; label: string }>;
  /** When true, show rewritePath inputs below checked protocols */
  showRewritePath?: boolean;
}
```

**Behavior:**
- Renders a checkbox for each entry in `protocols`
- Checked state is derived from `value` (presence of protocol in the array)
- When `showRewritePath` is `true` and a protocol is checked, renders an inline `rewritePath` text input below the checkbox
- Toggling a checkbox on adds `{ protocol, rewritePath: "" }` to the array
- Toggling a checkbox off removes the entry from the array
- Editing the rewritePath input updates the matching entry's `rewritePath`

### UX Layout

```
Protocols
┌────────────────────────────────────────────────┐
│ ☑ Anthropic Messages                           │
│     Rewrite Path: [/v1/messages            ]   │
│                                                │
│ ☑ OpenAI Chat                                  │
│     Rewrite Path: [/v1/chat/completions    ]   │
│                                                │
│ ☐ OpenAI Responses                             │
└────────────────────────────────────────────────┘
```

- The `rewritePath` input uses monospace font (`font-mono`) for path clarity
- Placeholder per protocol: `anthropic_messages` → `/v1/messages`, `openai_chat` → `/v1/chat/completions`, `openai_responses` → `/openai/v1/responses`
- Empty `rewritePath` means no path override (backend passes through original request path)
- Input has a subtle hint text below: "Override the request path. Leave empty for default."
- `ProtocolConfig` type is defined in the component file (not a shared types file) since it's only used by this component and `ChannelPage`

### Data Flow

```
Channel Edit Form
  ├─ channelEditForm.protocolConfigs: ProtocolConfig[]
  │   (replaces selectedProtocols: string[])
  ├─ channelEditForm.baseUrl: string (shared, unchanged)
  │
  └─ <ProtocolConfigEditor
       value={protocolConfigs}
       onChange={...}
       protocols={[
         { value: "anthropic_messages", label: "Anthropic Messages" },
         { value: "openai_chat", label: "OpenAI Chat" },
         { value: "openai_responses", label: "OpenAI Responses" },
       ]}
       showRewritePath={true}
     />

handleSaveChannel serializes:
  protocolConfigs.map(c => ({
    protocol: c.protocol,
    baseUrl: channelEditForm.baseUrl,
    ...(c.rewritePath && { rewritePath: c.rewritePath }),
  }))
```

## Changes

### `apps/desktop/src/components/ProtocolConfigEditor.tsx` (NEW)

- New component as described above
- Uses shadcn `Checkbox`, `Input`, `Label` components
- Accepts i18n labels via props or uses translation keys

### `apps/desktop/src/pages/ChannelPage.tsx` (MODIFY)

1. **State change:** Replace `selectedProtocols: string[]` with `protocolConfigs: ProtocolConfig[]` in `channelEditForm`

2. **`handleStartEditChannel`:** Parse existing `protocols` JSON to extract both protocol names and `rewritePath` values into `protocolConfigs`

3. **`handleSaveChannel`:** Build `protocolsJson` from `protocolConfigs`, including `rewritePath` when non-empty:
   ```typescript
   const protocolsJson = JSON.stringify(
     channelEditForm.protocolConfigs.map((c) => ({
       protocol: c.protocol,
       baseUrl: channelEditForm.baseUrl || extractBaseUrl(...),
       ...(c.rewritePath && { rewritePath: c.rewritePath }),
     })),
   );
   ```

4. **Protocol section in edit form:** Replace inline checkbox list with `<ProtocolConfigEditor>`

### i18n Keys to Add

Both `en` and `zh` translation files:

```
channels.rewritePath        → "Rewrite Path" / "重写路径"
channels.rewritePathPlaceholder → "e.g. /v1/messages" / "例如 /v1/messages"
channels.rewritePathHint    → "Override the request path. Leave empty for default." / "覆盖该协议的请求路径。留空使用默认路径。"
```

## What's NOT Changing

| Area | Reason |
|------|--------|
| Backend (Rust) | Already supports `rewritePath` in `ProtocolEntry` — no changes needed |
| `Channel` interface in `invoke.ts` | `protocols` field is already a JSON string — no type change |
| Channel create form | User chose not to add rewritePath editing there |
| Binding forms | Binding-level `path` is separate from channel protocol `rewritePath` |
| `ProtocolConfig` type | Only needed in frontend; no Rust type export needed |

## Error Handling

- Empty `rewritePath` is valid (means no override) — no validation needed
- `protocolsJson` serialization omits `rewritePath` key when empty (matches backend's `skip_serializing_if = "Option::is_none"`)
- If parsing existing `protocols` JSON fails during edit, fall back to empty `protocolConfigs` (same pattern as existing code)

## Testing

- **Unit test for `ProtocolConfigEditor`:** Toggle checkboxes, verify `onChange` output; edit rewritePath, verify update
- **Existing `ChannelPage.test.tsx`:** Update to cover the new state shape (`protocolConfigs` instead of `selectedProtocols`)
- **Manual test:** Create channel with multiple protocols, edit each protocol's rewritePath, save, reload page — verify values persist
