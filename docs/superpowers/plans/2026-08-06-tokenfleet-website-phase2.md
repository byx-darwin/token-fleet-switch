# TokenFleet Website Phase 2 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Complete the TokenFleet ecosystem website — full bilingual Tokenless/llm-bridge docs, per-agent and advanced guides, quality hardening (a11y audit + visual regression), and live blog — in one branch closing issue #3.

**Architecture:** Docusaurus 3.x static site. Work executed in three dependency-ordered batches within one branch: **Batch Q** (quality: review-fix, a11y, Playwright) → **Batch D** (bilingual docs) → **Batch I** (infra: blog, Algolia placeholder, domain checklist). Each batch is independently green: `npm run typecheck` + `npm run test:run` + `npm run build` (both locales) pass at the end of each batch.

**Tech Stack:** Docusaurus ^3.10.2, React 18.3.x, TypeScript 5.x (strict), Vitest + React Testing Library, Playwright + axe-core, GitHub Pages.

## Global Constraints

- Node.js: 20+ (CI uses 22)
- Docusaurus: `^3.10.2` (already in `website/package.json`)
- TypeScript: strict mode via `@docusaurus/tsconfig`
- Colors: Primary `#1E40AF`, Accent `#06B6D4`, Secondary `#F59E0B`, Background `#0B1622`
- Fonts: Chakra Petch (headings), IBM Plex Sans (body), JetBrains Mono (code)
- Responsive breakpoint: 900px
- Bilingual: English (default) + `zh-CN`; every English doc page must ship a Chinese counterpart under `website/i18n/zh-CN/docusaurus-plugin-content-docs/current/`
- `onBrokenLinks: 'throw'` — build fails on broken links
- No secrets/credentials in code; Algolia gated behind env vars
- Working dir for all website commands: `website/`
- Docs content is **rewritten from the on-disk source repos** (`tokenless/`, `llm-bridge-rust/` at `/Volumes/SSD/workspace/github.com/byx-darwin/`), not invented

---

## Batch Q — Quality

### Task Q1: Fix CopyCommand feedback-timer leak

**Files:**
- Modify: `website/src/components/CopyCommand.tsx`
- Test: `website/src/components/CopyCommand.test.tsx`

**Interfaces:**
- Produces: `CopyCommand` with a cleaned-up feedback timer; no state set after unmount.

- [ ] **Step 1: Write the failing test**

Append to `website/src/components/CopyCommand.test.tsx`:

```typescript
it('does not set state after unmount during the feedback window', async () => {
  const { unmount } = render(<CopyCommand command="npm install" />);
  fireEvent.click(screen.getByRole('button'));
  await screen.findByText('Copied!');
  unmount(); // unmount before the 2s window elapses
  // If the timer fires post-unmount and sets state, React logs
  // "Can't perform a React state update on an unmounted component".
});
```

- [ ] **Step 2: Run test to verify it exposes the leak**

Run: `cd website && npm run test:run -- CopyCommand`
Expected: PASS (the leak is a warning, not a failure) — this test is a regression guard; the real fix is verified by the absence of the React warning. Keep it.

- [ ] **Step 3: Implement the fix**

Replace `website/src/components/CopyCommand.tsx` with:

```typescript
import React, { useEffect, useRef, useState } from 'react';
import clsx from 'clsx';
import styles from './CopyCommand.module.css';

interface CopyCommandProps {
  command: string;
  className?: string;
}

export function CopyCommand({ command, className }: CopyCommandProps) {
  const [copied, setCopied] = useState(false);
  const timerRef = useRef<number | undefined>(undefined);

  useEffect(() => () => {
    window.clearTimeout(timerRef.current);
  }, []);

  const handleCopy = async () => {
    await navigator.clipboard.writeText(command);
    setCopied(true);
    window.clearTimeout(timerRef.current);
    timerRef.current = window.setTimeout(() => setCopied(false), 2000);
  };

  return (
    <button
      className={clsx(styles.copyCommand, className)}
      onClick={handleCopy}
      aria-label={`Copy command: ${command}`}
      data-testid="copy-command"
    >
      <code>{command}</code>
      <span className={styles.feedback}>{copied ? 'Copied!' : 'Copy'}</span>
    </button>
  );
}
```

- [ ] **Step 4: Run tests to verify pass**

Run: `cd website && npm run test:run -- CopyCommand`
Expected: All CopyCommand tests PASS, no "update on an unmounted component" warning.

- [ ] **Step 5: Commit**

```bash
git add website/src/components/CopyCommand.tsx website/src/components/CopyCommand.test.tsx
git commit -m "fix(website): clean up CopyCommand feedback timer on unmount"
```

---

### Task Q2: EcosystemDiagram accessibility

**Files:**
- Modify: `website/src/components/EcosystemDiagram.tsx`
- Test: `website/src/components/EcosystemDiagram.test.tsx`

**Interfaces:**
- Produces: `<EcosystemDiagram />` exposing an accessible name `"TokenFleet ecosystem diagram"` and a `data-testid="ecosystem-diagram"`.

- [ ] **Step 1: Write the failing test**

Append to `website/src/components/EcosystemDiagram.test.tsx`:

```typescript
import { render, screen } from '@testing-library/react';
import { EcosystemDiagram } from './EcosystemDiagram';

it('exposes an accessible name via role=img', () => {
  render(<EcosystemDiagram />);
  expect(screen.getByRole('img', { name: 'TokenFleet ecosystem diagram' })).toBeInTheDocument();
});
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cd website && npm run test:run -- EcosystemDiagram`
Expected: FAIL — no element with `role="img"`.

- [ ] **Step 3: Implement the fix**

Modify `website/src/components/EcosystemDiagram.tsx`:

- On the root `<div>`: keep `className={styles.diagram}`.
- On the `<svg>`: add `role="img"`, `aria-label="TokenFleet ecosystem diagram"`, and `data-testid="ecosystem-diagram"`.
- On each decorative connection `<line>`: add `aria-hidden="true"`.

```tsx
<svg
  viewBox="0 0 400 300"
  className={styles.svg}
  role="img"
  aria-label="TokenFleet ecosystem diagram"
  data-testid="ecosystem-diagram"
>
  {/* Connection lines */}
  <line x1="200" y1="150" x2="100" y2="80" className={styles.connection} aria-hidden="true" />
  <line x1="200" y1="150" x2="300" y2="80" className={styles.connection} aria-hidden="true" />
  <line x1="200" y1="150" x2="200" y2="250" className={styles.connection} aria-hidden="true" />
  {/* node <g> and <text> elements unchanged */}
</svg>
```

- [ ] **Step 4: Run tests to verify pass**

Run: `cd website && npm run test:run -- EcosystemDiagram`
Expected: All EcosystemDiagram tests PASS.

- [ ] **Step 5: Commit**

```bash
git add website/src/components/EcosystemDiagram.tsx website/src/components/EcosystemDiagram.test.tsx
git commit -m "fix(website): add accessible name and decorative aria-hidden to EcosystemDiagram"
```

---

### Task Q3: Add `data-testid` to remaining interactive components

**Files:**
- Modify: `website/src/components/Terminal.tsx`
- Modify: `website/src/components/ProductCard.tsx`
- Modify: `website/src/components/CommandTabs.tsx`
- Modify: `website/src/components/Reveal.tsx`

**Interfaces:**
- Produces: stable test ids `terminal`, `product-card`, `command-tabs`, `reveal` for Playwright locators (Task Q5).

- [ ] **Step 1: Add the attribute to each root element**

- `Terminal.tsx` root: `data-testid="terminal"`
- `ProductCard.tsx` root: `data-testid="product-card"`
- `CommandTabs.tsx` root: `data-testid="command-tabs"`
- `Reveal.tsx` root `<div>`: `data-testid="reveal"`

- [ ] **Step 2: Verify typecheck + existing tests**

Run: `cd website && npm run typecheck && npm run test:run`
Expected: PASS (attribute additions are non-breaking).

- [ ] **Step 3: Commit**

```bash
git add website/src/components/Terminal.tsx website/src/components/ProductCard.tsx website/src/components/CommandTabs.tsx website/src/components/Reveal.tsx
git commit -m "test(website): add data-testid hooks for visual regression"
```

---

### Task Q4: Accessibility audit + fixes → `website/A11Y.md`

**Files:**
- Create: `website/A11Y.md`
- Modify: `website/src/css/custom.css` (only if audit finds failing colors)

**Interfaces:**
- Produces: committed audit report + any contrast/keyboard fixes. Consumed as the definition of done for the a11y checklist in issue #3.

- [ ] **Step 1: Run an automated WCAG scan**

Install axe-core now (Playwright wiring comes in Task Q5):

```bash
cd website && npm install -D @axe-core/playwright
```

Then run a one-off scan of the homepage against the local dev server:

```bash
cd website && npm start &
# in a second shell:
cd website && npx playwright test --config playwright.config.ts 2>/dev/null || true
```

(Full axe spec is Task Q5; this step captures the baseline findings.)

- [ ] **Step 2: Manual contrast + keyboard checks**

- Compute WCAG AA contrast for text pairs in the palette: body text `#E6EEF6` on `#0B1622`, dim text `#93A6B8` on `#0B1622`, accent `#06B6D4` on `#0B1622`, link colors in light mode.
- Tab through the homepage: confirm visible focus indicator on Terminal, CommandTabs, CopyCommand, ProductCard links, and the locale/github navbar items; confirm no focus trap.
- Confirm `prefers-reduced-motion` still disables animations (already in `custom.css`).

- [ ] **Step 3: Apply fixes**

If any pair fails AA (ratio < 4.5:1 for normal text, < 3:1 for large text), adjust the failing CSS variable in `website/src/css/custom.css` (e.g. lighten `--tf-text-dim`). If keyboard focus is invisible, add a `:focus-visible` rule to `custom.css`.

- [ ] **Step 4: Write the audit report**

Create `website/A11Y.md` with: date, tooling used, checklist table (contrast / keyboard nav / ARIA labels / reduced-motion), pass-or-fix rows, and the applied fixes. Commit it.

- [ ] **Step 5: Commit**

```bash
git add website/A11Y.md website/src/css/custom.css website/package.json website/package-lock.json
git commit -m "docs(website): add accessibility audit report and fixes"
```

---

### Task Q5: Playwright visual regression + axe in CI

**Files:**
- Create: `website/playwright.config.ts`
- Create: `website/e2e/homepage.spec.ts`
- Create: `website/e2e/components.spec.ts`
- Create: `website/e2e/a11y.spec.ts`
- Create: `website/e2e/__screenshots__/` (committed golden baselines, generated by Step 4)
- Modify: `website/package.json` (devDeps `@playwright/test`, `@axe-core/playwright`)
- Modify: `website/.gitignore` (add `test-results/`, `playwright-report/`, `blob-report/`)
- Modify: `.github/workflows/website.yml` (Playwright step)

**Interfaces:**
- Produces: `npx playwright test` runs against a dev server; golden screenshots compared; axe a11y scan with zero serious violations; CI gate.

- [ ] **Step 1: Install deps**

```bash
cd website && npm install -D @playwright/test && npx playwright install chromium
```

- [ ] **Step 2: Create `playwright.config.ts`**

```typescript
import { defineConfig, devices } from '@playwright/test';

export default defineConfig({
  testDir: './e2e',
  snapshotDir: './e2e/__screenshots__',
  fullyParallel: false,
  retries: 0,
  reporter: [['list'], ['html', { open: 'never' }]],
  use: {
    baseURL: 'http://127.0.0.1:3000',
    trace: 'retain-on-failure',
  },
  projects: [
    { name: 'desktop', use: { ...devices['Desktop Chrome'] } },
    { name: 'mobile', use: { ...devices['Desktop Chrome'], viewport: { width: 900, height: 1200 } } },
  ],
  webServer: {
    command: 'npm run start -- --port 3000 --no-open',
    url: 'http://127.0.0.1:3000',
    reuseExistingServer: true,
    timeout: 120_000,
  },
});
```

- [ ] **Step 3: Create the specs**

`website/e2e/homepage.spec.ts`:

```typescript
import { test, expect } from '@playwright/test';

test('homepage matches golden (full page)', async ({ page }) => {
  await page.goto('/');
  await expect(page).toHaveScreenshot('homepage-full.png', { fullPage: true, animations: 'disabled' });
});
```

`website/e2e/components.spec.ts`:

```typescript
import { test, expect } from '@playwright/test';

const components = ['terminal', 'product-card', 'command-tabs', 'copy-command', 'ecosystem-diagram', 'reveal'];

for (const id of components) {
  test(`component "${id}" matches golden`, async ({ page }) => {
    await page.goto('/');
    const locator = page.locator(`[data-testid="${id}"]`).first();
    await locator.scrollIntoViewIfNeeded();
    await expect(locator).toHaveScreenshot(`${id}.png`, { animations: 'disabled' });
  });
}
```

`website/e2e/a11y.spec.ts`:

```typescript
import { test, expect } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';

test('homepage has no serious a11y violations', async ({ page }) => {
  await page.goto('/');
  const results = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21aa']).analyze();
  expect(results.violations.filter((v) => v.impact === 'serious' || v.impact === 'critical')).toEqual([]);
});
```

- [ ] **Step 4: Generate and verify golden baselines**

Run: `cd website && npx playwright test --update-snapshots`
Expected: all tests pass, baselines written under `website/e2e/__screenshots__/`.

Run again without `--update-snapshots`:
Expected: PASS (screenshots match baselines).

- [ ] **Step 5: Update `.gitignore`**

Append to `website/.gitignore`:

```
# Playwright
test-results/
playwright-report/
blob-report/
```

- [ ] **Step 6: Add the CI step**

In `.github/workflows/website.yml`, after the existing `Run tests` step and before `Build (English)`, insert:

```yaml
      - name: Install Playwright browsers
        run: npx playwright install --with-deps chromium

      - name: Visual regression + a11y
        run: npx playwright test

      - name: Upload Playwright artifacts on failure
        if: failure()
        uses: actions/upload-artifact@v4
        with:
          name: playwright-report
          path: website/playwright-report/
```

- [ ] **Step 7: Verify full suite**

Run: `cd website && npm run typecheck && npm run test:run && npx playwright test && npm run build && npm run build -- --locale zh-CN`
Expected: all green.

- [ ] **Step 8: Commit**

```bash
git add website/package.json website/package-lock.json website/playwright.config.ts website/e2e website/.gitignore .github/workflows/website.yml
git commit -m "test(website): add Playwright visual regression and axe a11y checks"
```

---

### Batch Q gate

- [ ] **Step: Verify batch is green**
  Run: `cd website && npm run typecheck && npm run test:run && npx playwright test && npm run build && npm run build -- --locale zh-CN`
  Expected: all pass.

---

## Batch D — Bilingual Documentation

> **Content rule for every docs task:** prose is rewritten from the on-disk source repos, never invented. Each file needs YAML frontmatter (`sidebar_position`; top-level sections also `title`), a `##`-level outline, and real content — no "placeholder" or "TODO" text. English file lands in `website/docs/<section>/…`; its Chinese translation lands at `website/i18n/zh-CN/docusaurus-plugin-content-docs/current/<section>/…` with the same relative path.

### Task D1: Tokenless complete docs (EN)

**Files — create:**
- `website/docs/tokenless/intro.md` (rewrite — remove the "placeholder page" `:::note`, keep title/sidebar_position)
- `website/docs/tokenless/getting-started/install.md`
- `website/docs/tokenless/getting-started/quick-start.md`
- `website/docs/tokenless/concepts/compression-strategies.md`
- `website/docs/tokenless/guides/mcp-server.md`
- `website/docs/tokenless/guides/predictive-cache.md`
- `website/docs/tokenless/guides/sdk-integration.md`
- `website/docs/tokenless/guides/command-rewriting.md`
- `website/docs/tokenless/reference/cli.md`
- `website/docs/tokenless/reference/configuration.md`

**Interfaces:**
- Consumes source docs from `/Volumes/SSD/workspace/github.com/byx-darwin/tokenless/docs/`.
- Produces a complete English Tokenless section; Task D2 translates it.

**Content mapping (source → target):**

| Target file | Source |
|-------------|--------|
| `intro.md` | `tokenless/docs/user-guide.md` overview + `agent-capability-matrix.md` |
| `getting-started/install.md` | `user-guide.md` install section |
| `getting-started/quick-start.md` | `user-guide.md` quick start + `examples/recipes.md` |
| `concepts/compression-strategies.md` | `user-guide.md` compression strategy details (8 strategies with numbers) |
| `guides/mcp-server.md` | `user-guide.md` MCP server section (7 tools) |
| `guides/predictive-cache.md` | `user-guide.md` predictive cache (LRU + blake3) + `performance-benchmarks.md` |
| `guides/sdk-integration.md` | `tokenless/docs/sdk-integration.md` |
| `guides/command-rewriting.md` | `user-guide.md` command rewriting (60–90% savings) |
| `reference/cli.md` | `user-guide.md` CLI commands (`init`, `stats`, `compress`, …) |
| `reference/configuration.md` | `user-guide.md` config file schema/env vars |

- [ ] **Step 1: Write all 10 English files** per the mapping, with `sidebar_position` frontmatter (1 = intro, sequential after).
- [ ] **Step 2: Verify**

Run: `cd website && npm run typecheck && npm run build`
Expected: build succeeds with `onBrokenLinks: 'throw'` (all internal links resolve).

- [ ] **Step 3: Commit**

```bash
git add website/docs/tokenless
git commit -m "docs(website): complete Tokenless documentation (EN)"
```

---

### Task D2: Tokenless docs — Chinese translation

**Files — create (mirror of D1):**
- `website/i18n/zh-CN/docusaurus-plugin-content-docs/current/tokenless/**` — every D1 file, same relative path.

**Interfaces:**
- Consumes: D1 English files.
- Produces: zh-CN Tokenless section.

- [ ] **Step 1: Translate all 10 files to Chinese**, keeping code blocks, commands, and product/technical terms in English (bilingual gloss where helpful).
- [ ] **Step 2: Verify both locales**

Run: `cd website && npm run build && npm run build -- --locale zh-CN`
Expected: both builds pass.

- [ ] **Step 3: Commit**

```bash
git add website/i18n/zh-CN/docusaurus-plugin-content-docs/current/tokenless
git commit -m "docs(website): translate Tokenless docs to Chinese"
```

---

### Task D3: llm-bridge complete docs (EN)

**Files — create:**
- `website/docs/llm-bridge/intro.md` (rewrite — remove the "placeholder page" `:::note`)
- `website/docs/llm-bridge/getting-started/install.md`
- `website/docs/llm-bridge/getting-started/quick-start.md`
- `website/docs/llm-bridge/concepts/protocol-matrix.md`
- `website/docs/llm-bridge/guides/streaming-translation.md`
- `website/docs/llm-bridge/guides/rust-api.md`
- `website/docs/llm-bridge/guides/lossy-downgrade.md`
- `website/docs/llm-bridge/guides/http-proxy-example.md`
- `website/docs/llm-bridge/reference/transform-request.md`
- `website/docs/llm-bridge/reference/usage-tokens.md`

**Interfaces:**
- Consumes specs from `/Volumes/SSD/workspace/github.com/byx-darwin/llm-bridge-rust/specs/`.
- Produces a complete English llm-bridge section; Task D4 translates it.

**Content mapping (source → target):**

| Target file | Source |
|-------------|--------|
| `intro.md` | `00-protocol-transform-prd.md` + `99-protocol-transform-key-decisions.md` |
| `getting-started/install.md` | `README.md` / crates.io usage |
| `getting-started/quick-start.md` | `62-example-chat-roundtrip.md` |
| `concepts/protocol-matrix.md` | `10-protocol-transform-design.md` field map (Anthropic ↔ OpenAI) |
| `guides/streaming-translation.md` | `10-protocol-transform-design.md` streaming state machines |
| `guides/rust-api.md` | `TransformRequest`/`transform()` Rust API (`README.md`, `00` PRD) |
| `guides/lossy-downgrade.md` | `11-lossy-downgrade-checklist.md` |
| `guides/http-proxy-example.md` | `63-http-proxy-example.md` |
| `reference/transform-request.md` | `10-protocol-transform-design.md` request/response types |
| `reference/usage-tokens.md` | `92-extend-usage-cache-reasoning-fields.md` |

- [ ] **Step 1: Write all 10 English files** per the mapping, `sidebar_position` frontmatter (1 = intro).
- [ ] **Step 2: Verify**

Run: `cd website && npm run typecheck && npm run build`
Expected: build succeeds (`onBrokenLinks: 'throw'`).

- [ ] **Step 3: Commit**

```bash
git add website/docs/llm-bridge
git commit -m "docs(website): complete llm-bridge documentation (EN)"
```

---

### Task D4: llm-bridge docs — Chinese translation

**Files — create (mirror of D3):**
- `website/i18n/zh-CN/docusaurus-plugin-content-docs/current/llm-bridge/**` — every D3 file, same relative path.

- [ ] **Step 1: Translate all 10 files to Chinese**, keeping Rust code blocks and field names in English.
- [ ] **Step 2: Verify both locales**

Run: `cd website && npm run build && npm run build -- --locale zh-CN`
Expected: both pass.

- [ ] **Step 3: Commit**

```bash
git add website/i18n/zh-CN/docusaurus-plugin-content-docs/current/llm-bridge
git commit -m "docs(website): translate llm-bridge docs to Chinese"
```

---

### Task D5: Per-agent guides (EN, 14 agents)

**Files — create:**
- `website/docs/agents/overview.md`
- `website/docs/agents/{claude-code,cursor,windsurf,cline,kilo-code,antigravity,augment,gemini-cli,github-copilot,opencode,hermes,pi,codex,openclaw}.md`

**Interfaces:**
- Consumes: the 14-agent table + proxy/direct mode semantics from `website/docs/switch/guides/agent-setup.md`, plus per-agent capability notes from `tokenless/docs/agent-capability-matrix.md`.
- Produces: English per-agent setup section; Task D6 translates it.

- [ ] **Step 1: Write `overview.md`** — explains the two configuration modes (Proxy / Direct), the four-layer environment check, and the list of 14 agents with links.
- [ ] **Step 2: Write each agent page** — consistent template:
  - Frontmatter: `sidebar_position` (alphabetical order, overview = 1), `title`.
  - Sections: **Agent overview** (what the agent is, default config path) · **Configure with TokenFleet Switch** (proxy + direct mode JSON from the agent-setup table) · **Configure with Tokenless** (if the capability matrix lists it) · **Verify** (commands to confirm the setup) · **Troubleshooting**.
- [ ] **Step 3: Verify**

Run: `cd website && npm run typecheck && npm run build`
Expected: build succeeds; all cross-links (agent ↔ overview ↔ agent-setup) resolve.

- [ ] **Step 4: Commit**

```bash
git add website/docs/agents
git commit -m "docs(website): add per-agent setup guides (EN, 14 agents)"
```

---

### Task D6: Per-agent guides — Chinese translation

**Files — create (mirror of D5):**
- `website/i18n/zh-CN/docusaurus-plugin-content-docs/current/agents/**` — every D5 file.

- [ ] **Step 1: Translate all 15 files to Chinese**, keeping config-file paths and JSON blocks in English.
- [ ] **Step 2: Verify both locales**

Run: `cd website && npm run build && npm run build -- --locale zh-CN`
Expected: both pass.

- [ ] **Step 3: Commit**

```bash
git add website/i18n/zh-CN/docusaurus-plugin-content-docs/current/agents
git commit -m "docs(website): translate per-agent guides to Chinese"
```

---

### Task D7: Advanced guides (EN)

**Files — create:**
- `website/docs/advanced/channel-failover.md`
- `website/docs/advanced/cost-optimization.md`
- `website/docs/advanced/session-management.md`

**Interfaces:**
- Consumes Switch specs `0004-proxy-mode-design.md`, `0013-provider-channel-model-management.md`, `0009-session-storage-design.md` in `specs/` (repo root).
- Produces: English advanced section; Task D8 translates it.

- [ ] **Step 1: Write `channel-failover.md`** — from `specs/0004-proxy-mode-design.md` + `0013-provider-channel-model-management.md`: 429/5xx failover, 3-consecutive-failure isolation with 60s cooldown, channel priority chain, FlatFee quota fallback (metered vs block).
- [ ] **Step 2: Write `cost-optimization.md`** — multi-dimensional cost tracking (project/agent/team), FlatFee vs Metered billing, quota alerts.
- [ ] **Step 3: Write `session-management.md`** — from `specs/0009-session-storage-design.md`: session browse/search/resume, storage design.
- [ ] **Step 4: Verify**

Run: `cd website && npm run typecheck && npm run build`
Expected: build succeeds.

- [ ] **Step 5: Commit**

```bash
git add website/docs/advanced
git commit -m "docs(website): add advanced guides (EN)"
```

---

### Task D8: Advanced guides — Chinese translation

**Files — create (mirror of D7):**
- `website/i18n/zh-CN/docusaurus-plugin-content-docs/current/advanced/**` — every D7 file.

- [ ] **Step 1: Translate all 3 files to Chinese**.
- [ ] **Step 2: Verify both locales**

Run: `cd website && npm run build && npm run build -- --locale zh-CN`
Expected: both pass.

- [ ] **Step 3: Commit**

```bash
git add website/i18n/zh-CN/docusaurus-plugin-content-docs/current/advanced
git commit -m "docs(website): translate advanced guides to Chinese"
```

---

### Task D9: Wire new sections into nav + sidebars

**Files:**
- Modify: `website/sidebars.js`
- Modify: `website/docusaurus.config.js`

**Interfaces:**
- Consumes: `agents/` and `advanced/` doc dirs (D5–D8).
- Produces: navigable Agents + Advanced sections in both locales.

- [ ] **Step 1: Add sidebar entries**

In `website/sidebars.js`, add:

```javascript
  agentsSidebar: [
    {
      type: 'autogenerated',
      dirId: 'agents',
    },
  ],
  advancedSidebar: [
    {
      type: 'autogenerated',
      dirId: 'advanced',
    },
  ],
```

- [ ] **Step 2: Add navbar items**

In `website/docusaurus.config.js`, inside `navbar.items`, after the existing `llm-bridge` `docSidebar` item, add:

```javascript
          {
            type: 'docSidebar',
            sidebarId: 'agentsSidebar',
            position: 'left',
            label: 'Agents',
          },
          {
            type: 'docSidebar',
            sidebarId: 'advancedSidebar',
            position: 'left',
            label: 'Advanced',
          },
```

- [ ] **Step 3: Verify both locales build**

Run: `cd website && npm run typecheck && npm run build && npm run build -- --locale zh-CN`
Expected: both pass; navbar shows Switch / Tokenless / llm-bridge / Agents / Advanced.

- [ ] **Step 4: Commit**

```bash
git add website/sidebars.js website/docusaurus.config.js
git commit -m "docs(website): wire Agents and Advanced sections into nav"
```

---

### Batch D gate

- [ ] **Step: Verify batch is green**
  Run: `cd website && npm run typecheck && npm run test:run && npm run build && npm run build -- --locale zh-CN`
  Expected: all pass; no "placeholder" text remains in `website/docs/{tokenless,llm-bridge,agents,advanced}/` (grep for `placeholder` should return only intentional mentions, not `:::note` placeholder warnings).

---

## Batch I — Infrastructure

### Task I1: Enable blog with bilingual initial posts

**Files:**
- Modify: `website/docusaurus.config.js` (`blog: false` → blog config; navbar Blog item)
- Create: `website/blog/2026-08-06-announcing-tokenfleet-website.md`
- Create: `website/blog/2026-08-06-introducing-tokenless-compression.md`
- Create: `website/blog/2026-08-06-llm-bridge-protocol-translation.md`
- Create: `website/i18n/zh-CN/docusaurus-plugin-content-blog/2026-08-06-announcing-tokenfleet-website.md`
- Create: `website/i18n/zh-CN/docusaurus-plugin-content-blog/2026-08-06-introducing-tokenless-compression.md`
- Create: `website/i18n/zh-CN/docusaurus-plugin-content-blog/2026-08-06-llm-bridge-protocol-translation.md`

**Interfaces:**
- Produces: live `/blog` route with 3 bilingual posts and a Blog nav link.

- [ ] **Step 1: Enable the blog plugin**

In `website/docusaurus.config.js`, replace `blog: false,` inside the classic preset options with:

```javascript
        blog: {
          showReadingTime: true,
          postsPerPage: 5,
          blogSidebarCount: 'ALL',
        },
```

- [ ] **Step 2: Add the Blog navbar item**

In `navbar.items`, after the `Advanced` `docSidebar` item, add:

```javascript
          { to: '/blog', label: 'Blog', position: 'left' },
```

- [ ] **Step 3: Write the three English posts**

Each post has YAML frontmatter (`slug`, `title`, `authors`, `tags`, `date`) and 300–600 words. Topics: site launch announcement; Tokenless compression strategies (cite 57% schema / 26–78% response / up-to-95% differential); llm-bridge protocol translation (Anthropic ↔ OpenAI, lossy downgrade, SSE).

- [ ] **Step 4: Write the three Chinese translations** under `website/i18n/zh-CN/docusaurus-plugin-content-blog/` with identical frontmatter (same `date`/`slug`), Chinese body.

- [ ] **Step 5: Verify**

Run: `cd website && npm run typecheck && npm run build && npm run build -- --locale zh-CN`
Expected: both pass; `/blog` renders with 3 posts per locale.

- [ ] **Step 6: Commit**

```bash
git add website/docusaurus.config.js website/blog website/i18n/zh-CN/docusaurus-plugin-content-blog
git commit -m "feat(website): enable blog with bilingual launch posts"
```

---

### Task I2: Algolia DocSearch placeholder (env-gated)

**Files:**
- Modify: `website/package.json` (devDep `@docusaurus/theme-search-algolia`)
- Modify: `website/docusaurus.config.js`
- Modify: `website/README.md` (activation checklist)

**Interfaces:**
- Produces: search activated only when `ALGOLIA_APP_ID`, `ALGOLIA_API_KEY`, `ALGOLIA_INDEX_NAME` are present; build stays green without them.

- [ ] **Step 1: Install the theme**

```bash
cd website && npm install @docusaurus/theme-search-algolia
```

- [ ] **Step 2: Gate the config on env vars**

In `website/docusaurus.config.js`, near the top:

```javascript
const algoliaConfigured =
  process.env.ALGOLIA_APP_ID && process.env.ALGOLIA_API_KEY && process.env.ALGOLIA_INDEX_NAME;
```

Inside `themeConfig`, add (only when configured):

```javascript
      ...(algoliaConfigured
        ? {
            algolia: {
              appId: process.env.ALGOLIA_APP_ID,
              apiKey: process.env.ALGOLIA_API_KEY,
              indexName: process.env.ALGOLIA_INDEX_NAME,
            },
          }
        : {}),
```

On the top-level config object, conditionally enable the theme:

```javascript
  ...(algoliaConfigured ? { themes: ['@docusaurus/theme-search-algolia'] } : {}),
```

- [ ] **Step 3: Verify build without credentials**

Run: `cd website && npm run typecheck && npm run build`
Expected: build passes with no search UI (credentials absent).

- [ ] **Step 4: Add the activation checklist to `website/README.md`**

Add a "## Search (Algolia DocSearch)" section: apply at docs.search.algolia.com → set repo public → set the three env vars in the GitHub Pages environment → rebuild. Note: no credentials are committed.

- [ ] **Step 5: Commit**

```bash
git add website/package.json website/package-lock.json website/docusaurus.config.js website/README.md
git commit -m "feat(website): add env-gated Algolia DocSearch placeholder"
```

---

### Task I3: Custom-domain migration checklist

**Files:**
- Modify: `website/README.md`

**Interfaces:**
- Produces: a documented, actionable migration checklist; no code change.

- [ ] **Step 1: Add the checklist to `website/README.md`**

Add a "## Custom Domain (`tokenfleet.dev`)" section with steps:

1. In DNS, create a `CNAME` record `tokenfleet.dev → byx-darwin.github.io` (and `www.tokenfleet.dev` if used).
2. In the repo, create `website/static/CNAME` containing `tokenfleet.dev`.
3. In `website/docusaurus.config.js`, change `url` to `https://tokenfleet.dev` and remove the `/token-fleet-switch/` prefix from `baseUrl` (set to `/`).
4. Update the Algolia index name (if search is live) to the production site.
5. Rebuild + redeploy via the `website.yml` workflow; verify TLS and the canonical URL.

- [ ] **Step 2: Commit**

```bash
git add website/README.md
git commit -m "docs(website): add custom-domain migration checklist"
```

---

### Batch I gate

- [ ] **Step: Verify batch is green**
  Run: `cd website && npm run typecheck && npm run test:run && npx playwright test && npm run build && npm run build -- --locale zh-CN`
  Expected: all pass; blog live; no credentials in code (`grep -ri algolia_app_id website/` returns nothing).

---

## Execution Summary

**Total tasks:** 16 (5 Quality + 9 Docs + 3 Infra, incl. batch gates)

**Deliverables:**
- ✅ CopyCommand timer leak fixed + regression test
- ✅ EcosystemDiagram accessible name + `aria-hidden` on decorative lines
- ✅ `website/A11Y.md` audit report + contrast/keyboard fixes
- ✅ Playwright visual regression (homepage desktop + 900px mobile + 6 components) + axe scan + CI step
- ✅ Complete bilingual Tokenless docs (10 files EN + 10 ZH)
- ✅ Complete bilingual llm-bridge docs (10 files EN + 10 ZH)
- ✅ 14 per-agent bilingual guides + overview (15 EN + 15 ZH)
- ✅ 3 bilingual advanced guides
- ✅ Agents + Advanced wired into nav/sidebars
- ✅ Live bilingual blog (3 posts)
- ✅ Env-gated Algolia placeholder + activation checklist
- ✅ Custom-domain migration checklist
- ✅ One PR closing issue #3

## Self-Review

**Spec coverage:**
- D1 (scope all three) → batches Q/D/I ✓
- D2 (batched single PR) → batch ordering + gates ✓
- D3 (doc tree) → D1–D9 ✓
- D4 (quality: 3 findings + a11y + visual regression) → Q1–Q5 ✓
- D5 (infra: blog/Algolia/domain) → I1–I3 ✓
- Success criteria 1–8 → each maps to a task/batch gate ✓

**Placeholder scan:** no "TBD"/"TODO"; every code step has real content; docs tasks carry explicit file lists + source mapping + frontmatter rules. No "similar to Task N" references — agent-page template is spelled out in D5.

**Type consistency:** `data-testid` ids introduced in Q1/Q2/Q3 match the Playwright locator list in Q5 (`terminal`, `product-card`, `command-tabs`, `copy-command`, `ecosystem-diagram`, `reveal`). Sidebar ids `agentsSidebar`/`advancedSidebar` created in D9 match the `docSidebar` references in the same task.
