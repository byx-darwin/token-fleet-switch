# Remaining Components shadcn/ui Migration Design

## Overview

Migrate all remaining frontend components that still use raw HTML elements and hardcoded `slate-*` colors to shadcn/ui primitives and design tokens. This completes the shadcn/ui migration initiated in Issue #6.

## Scope

### In Scope

1. **Topology sub-module** (6 components) — full migration
2. **ChannelPage.tsx** — tab bar, list items, clear filter button
3. **SettingsPage.tsx** — checkbox replacement
4. **New shadcn component installations** — Sheet, Checkbox

### Out of Scope

- Sidebar, EmptyState, Spinner (layout/visual components with minimal raw HTML)
- Backend changes
- New features

## New shadcn Components to Install

| Component | Purpose |
|-----------|---------|
| `Sheet` | Replace custom `ChannelDetailDrawer` |
| `Checkbox` | Replace raw `<input type="checkbox">` in SettingsPage |

## Color Token Mapping

All hardcoded `slate-*` colors in topology components map to shadcn design tokens:

| Original (dark) | Target Token | Context |
|-----------------|-------------|---------|
| `border-slate-800` | `border-border` | Container borders |
| `border-slate-700` | `border-border` | Inner borders |
| `bg-slate-900/60` | `bg-card` | Card backgrounds |
| `bg-slate-900/40` | `bg-card/80` | Lighter card backgrounds |
| `bg-slate-800` | `bg-muted` | Secondary backgrounds |
| `bg-slate-800/80` | `bg-muted/80` | Node backgrounds |
| `text-slate-100/200` | `text-foreground` | Primary text |
| `text-slate-300` | `text-foreground/80` | Secondary text |
| `text-slate-400` | `text-muted-foreground` | Label text |
| `text-slate-500` | `text-muted-foreground` | Helper text |
| `text-slate-600` | `text-muted-foreground/60` | Weakest text |

**Semantic colors preserved as-is:**
- Health indicators: `bg-emerald-500`, `bg-yellow-500`, `bg-red-500`
- Brand colors: `bg-brand-*`, `border-brand-*`
- Failover states: `bg-emerald-600/20`, `bg-amber-600/20` (could migrate to `bg-success/20` etc. but kept for now)

## Component Migration Details

### 1. Topology Sub-module

#### RouteTopologySection.tsx

**Raw HTML replacements:**
- 2× `<select>` + `<option>` → shadcn `Select` + `SelectTrigger` + `SelectValue` + `SelectContent` + `SelectItem`
- 1× `<button>` (failover) → `Button` with conditional variant (`default` for simulate, `secondary` for restore)

**Color tokenization:**
- Section container: `border-slate-800 bg-slate-900/60` → `border-border bg-card`
- Header icon: `text-slate-400` → `text-muted-foreground`
- Title text: `text-slate-500` → `text-muted-foreground`
- Loading text: `text-slate-500` → `text-muted-foreground`
- Error state container and text: same mapping

#### ChannelDetailDrawer.tsx

**Full replacement with `Sheet`:**
- Remove manual `<div>` overlay (Sheet provides built-in overlay)
- Remove manual `Esc` key listener (Sheet handles this)
- Remove manual focus trap (Sheet handles this)
- Structure:
  ```
  <Sheet open={!!channel} onOpenChange={handleClose}>
    <SheetContent side="right" className="w-80">
      <SheetHeader>
        <SheetTitle>{channel.name}</SheetTitle>
      </SheetHeader>
      {/* content */}
    </SheetContent>
  </Sheet>
  ```

**Field component color tokenization:**
- Label: `text-slate-500` → `text-muted-foreground`
- Value: `text-slate-300` → `text-foreground/80`

**Health badge:** preserve semantic colors (`emerald`, `yellow`, `red`)

#### ChannelNode.tsx

**Decision:** Keep `<button>` element (not Card) because:
- Needs `onClick` handler
- Has `isPrimary` state with distinct visual treatment
- Card doesn't natively support interactive/selected states well

**Color tokenization:**
- Non-primary: `border-slate-700 bg-slate-900/60` → `border-border bg-card`
- Primary: `border-brand-500/50 bg-brand-500/5` → keep (brand colors)
- Channel name (primary): `text-slate-100` → `text-foreground`
- Channel name (non-primary): `text-slate-400` → `text-muted-foreground`
- Priority badge: `text-slate-500` → `text-muted-foreground`
- Protocol badges: `border-slate-700 bg-slate-800 text-slate-500` → `border-border bg-muted text-muted-foreground`
- Upstream name: `text-slate-400` → `text-muted-foreground`

#### ModelFlowRow.tsx

**Color tokenization only (layout preserved):**
- Model node: `border-slate-700 bg-slate-800/80` → `border-border bg-muted/80`
- Model name: `text-slate-300` → `text-foreground/80`
- Provider name: `text-slate-500` → `text-muted-foreground`
- "No channels" text: `text-slate-600` → `text-muted-foreground/60`

#### FlowArrow.tsx

**SVG color migration:**
- Arrow line `stroke="#475569"` → `stroke="currentColor"` + parent `className="text-muted-foreground"`
- Arrowhead `fill="#475569"` → same approach
- Animated dot `fill="#38bdf8"` → `fill="currentColor"` + parent `className="text-brand-400"`
- Keep `<style>` tag for `@keyframes flow-dot` (SVG offset-path animation not supported by Tailwind)

#### ProviderNode.tsx

**Color tokenization:**
- Container: `border-slate-800 bg-slate-900/40` → `border-border bg-card/80`
- Icon: `text-slate-500` → `text-muted-foreground`
- Name: `text-slate-400` → `text-muted-foreground`

### 2. ChannelPage.tsx

#### Tab Bar

**Replace:**
- 2× `<button>` tab triggers → shadcn `Tabs` + `TabsList` + `TabsTrigger`
- Wrap tab content in `TabsContent`
- Tab count badge preserved inside `TabsTrigger`

**Structure:**
```tsx
<Tabs value={activeTab} onValueChange={setActiveTab}>
  <TabsList>
    <TabsTrigger value="channels">
      {t("channels.channels")} ({channels.length})
    </TabsTrigger>
    <TabsTrigger value="models">
      {t("channels.models")} ({models.length})
    </TabsTrigger>
  </TabsList>
  <TabsContent value="channels">{/* channels content */}</TabsContent>
  <TabsContent value="models">{/* models content */}</TabsContent>
</Tabs>
```

#### Model List Items (Provider Sidebar)

**Replace:**
- `<button>` → keep `<button>` but wrap content in card-style layout with design tokens
- Alternative: extract a `SelectableCard` component
- Selected state: `bg-accent/60` preserved
- Hover: `hover:bg-accent/40` preserved

**Decision:** Keep `<button>` with card-like styling using design tokens. The content is too complex for a standard shadcn component. Create a local `SelectableListItem` helper if the pattern repeats 3+ times.

#### Channel List Items (Model Sidebar)

Same pattern as model list items — `<button>` with card-style design-token styling.

#### Channel List Items (Main Channel List)

Same pattern — `<button>` with card-style design-token styling.

#### Clear Filter Button

**Replace:**
- `<button>` → `Button variant="ghost" size="xs"`

### 3. SettingsPage.tsx

#### Auto-summary Checkbox

**Replace:**
- `<input type="checkbox">` + `<label>` → shadcn `Checkbox` + `Label`

**Structure:**
```tsx
<div className="flex items-center gap-2">
  <Checkbox
    id="auto-summary"
    checked={autoSummary}
    onCheckedChange={setAutoSummary}
  />
  <Label htmlFor="auto-summary" className="text-xs text-muted-foreground cursor-pointer">
    {t("settings.autoSummary")}
  </Label>
</div>
```

## Migration Order

1. Install `Sheet` and `Checkbox` shadcn components
2. Topology: `FlowArrow.tsx` (SVG colors)
3. Topology: `ProviderNode.tsx` (simplest component)
4. Topology: `ChannelNode.tsx` (button with states)
5. Topology: `ModelFlowRow.tsx` (layout + colors)
6. Topology: `ChannelDetailDrawer.tsx` → `Sheet` replacement
7. Topology: `RouteTopologySection.tsx` (container + selects + button)
8. `ChannelPage.tsx` — tab bar, clear button, list items
9. `SettingsPage.tsx` — checkbox
10. Verify build, lint, and visual correctness

## Post-migration CSS Cleanup

After migrating topology components to design tokens, review `App.css` light theme overrides. Rules like `.light .border-slate-800`, `.light .bg-slate-900\/60`, `.light .text-slate-*` that exist solely for topology components may become dead CSS. Remove overrides that no longer match any component class. Keep overrides that still apply to non-topology components (Sidebar, Header, etc.).

## Acceptance Criteria

- [ ] All raw `<select>` elements replaced with shadcn `Select`
- [ ] All raw `<button>` elements replaced or tokenized with design tokens
- [ ] Raw `<input type="checkbox">` replaced with shadcn `Checkbox`
- [ ] Custom drawer replaced with shadcn `Sheet`
- [ ] ChannelPage tab bar uses shadcn `Tabs`
- [ ] All topology components use shadcn design tokens instead of hardcoded `slate-*` colors
- [ ] FlowArrow SVG uses `currentColor` instead of hardcoded hex colors
- [ ] Frontend build succeeds with no errors
- [ ] Visual appearance is consistent with the shadcn design system
- [ ] Dark and light theme both render correctly
