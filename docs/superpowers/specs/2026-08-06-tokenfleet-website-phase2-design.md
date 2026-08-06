# TokenFleet Website — Phase 2 Enhancements (Design)

**Date**: 2026-08-06
**Status**: Approved
**Mode**: Full Workflow (`wf-2026-08-06-001`)
**Issue**: [#3](https://github.com/byx-darwin/token-fleet-switch/issues/3) — `feat(website): Phase 2 website enhancements`

## Executive Summary

Phase 2 completes the TokenFleet ecosystem website (Phase 1 shipped via PR #2) across three
workstreams: **complete bilingual documentation** (Tokenless, llm-bridge, per-agent guides,
advanced guides), **quality hardening** (Phase-1 review fixes, full accessibility audit, visual
regression tests), and **infrastructure** (blog system live; Algolia search and the
`tokenfleet.dev` custom domain delivered as code-in-place with external configuration deferred).

## Design Decisions

### D1. Scope — All Three Workstreams

The full issue #3 scope is executed in this workflow, single PR, single branch.

| Workstream | Contents | External deps |
|------------|----------|---------------|
| Docs | Tokenless complete docs, llm-bridge complete docs, 14 per-agent guides, advanced guides — all EN + ZH | none |
| Quality | CopyCommand fix, EcosystemDiagram a11y, website.yml verify, a11y audit, Playwright visual regression | none |
| Infra | Blog live; Algolia placeholder; custom-domain migration checklist | Algolia creds, DNS (deferred) |

### D2. Branch Strategy — Workstream-Batched Single PR (Approach B)

One branch, one PR closing #3. Phase 3 executes in three dependency-ordered batches, each with
its own commits and independently green (`typecheck` / `test:run` / `build`):

1. **Batch Q (Quality)** — smallest and lowest-risk; front-loads the a11y/visual-regression
   infra so later content ships against it.
2. **Batch D (Docs)** — the content-heavy work, ordered Tokenless → llm-bridge → agents →
   advanced.
3. **Batch I (Infra)** — blog → Algolia placeholder → domain checklist.

**Rationale:** honors the single-workflow choice while keeping the review surface reviewable and
each batch verifiable in isolation.

### D3. Documentation Architecture

Target tree (bilingual EN + ZH for every page):

```
website/docs/
├── switch/                        # existing — unchanged
├── tokenless/                     # placeholder → complete
│   ├── intro.md                   # rewrite (remove "placeholder" note)
│   ├── getting-started/{install,quick-start}.md
│   ├── concepts/compression-strategies.md      # 8 strategies deep-dive
│   ├── guides/{mcp-server,predictive-cache,sdk-integration,command-rewriting}.md
│   └── reference/{cli,configuration}.md
├── llm-bridge/                    # placeholder → complete
│   ├── intro.md                   # rewrite (remove "placeholder" note)
│   ├── getting-started/{install,quick-start}.md
│   ├── concepts/protocol-matrix.md             # Anthropic ↔ OpenAI field map
│   ├── guides/{streaming-translation,rust-api,lossy-downgrade,http-proxy-example}.md
│   └── reference/{transform-request,usage-tokens}.md
├── agents/                        # NEW top-level — 14 per-agent pages
│   ├── overview.md
│   └── {claude-code,cursor,windsurf,cline,kilo-code,antigravity,augment,
│        gemini-cli,github-copilot,opencode,hermes,pi,codex,openclaw}.md
└── advanced/                      # NEW — cross-product deep-dives
    ├── channel-failover.md
    ├── cost-optimization.md
    └── session-management.md
```

**Content sourcing** (rewrite from authoritative source, not invented):

| Docs | Source |
|------|--------|
| Tokenless | `tokenless/docs/user-guide.md`, `agent-capability-matrix.md`, `performance-benchmarks.md`, `sdk-integration.md` (sibling repo, on disk) |
| llm-bridge | `llm-bridge-rust/specs/00-protocol-transform-prd.md`, `10-protocol-transform-design.md`, `11-lossy-downgrade-checklist.md`, `62-example-chat-roundtrip.md`, `63-http-proxy-example.md`, `92-extend-usage-cache-reasoning-fields.md` |
| Agent pages | `website/docs/switch/guides/agent-setup.md` 14-agent table + Tokenless capability matrix |
| Advanced | Switch specs `0004-proxy-mode-design.md`, `0009-session-storage-design.md`, `0013-provider-channel-model-management.md` |

**Config impact:** add `agents` and `advanced` sidebar entries in `sidebars.js`. Keep
`onBrokenLinks: 'throw'` so every cross-doc link must resolve at build time.

**Bilingual:** every English page ships a Chinese counterpart under
`website/i18n/zh-CN/docusaurus-plugin-content-docs/current/`.

### D4. Quality Work

**Review-finding fixes:**

1. **`CopyCommand.tsx`** — hoist the 2s feedback `setTimeout` into a `useRef`; clear it in a
   `useEffect` cleanup so unmount during the feedback window never sets state after unmount.
   Add a test: render → click → unmount before 2s → no post-unmount state update.
2. **`EcosystemDiagram.tsx`** — add `role="img"` + `aria-label="TokenFleet ecosystem diagram"`
   on the `<svg>`; decorative connection lines marked `aria-hidden`. Test asserts the accessible
   name.
3. **`website.yml`** — the temp `feat/1-tokenfleet-website` artifact condition is **already
   absent on `master`** (verified; condition is `refs/heads/master`). Action: verified-no-change,
   noted in the PR body.

**Full accessibility audit:**
- WCAG AA contrast verification for the brand palette (`#1E40AF`, `#06B6D4`, `#F59E0B` on dark
  `#0B1622` and light backgrounds); fix any failing combination in `custom.css`.
- Keyboard navigation pass over the homepage: visible focus indicators, logical tab order, no
  focus traps (Terminal, CommandTabs, CopyCommand, ProductCard, EcosystemDiagram).
- Correct ARIA roles/labels on all interactive components.
- Deliverable: audit report committed to `website/A11Y.md` + fixes applied in Batch Q.

**Visual regression tests:**
- Add **Playwright** (`@playwright/test`); screenshot golden files for the homepage (desktop +
  900px mobile) and each custom component.
- `website/playwright.config.ts` + committed baselines; CI step in `website.yml` running
  `npx playwright test`, uploading diff artifacts on failure.

### D5. Infrastructure

1. **Blog (live):** enable the Docusaurus blog plugin (currently `blog: false`), add
   `website/blog/` with 2–3 initial posts (website announcement, Tokenless compression
   introduction, llm-bridge protocol translation) — each EN + ZH. Add a "Blog" navbar/footer
   link.
2. **Algolia DocSearch (placeholder):** add `@docusaurus/theme-search-algolia`. Theme config is
   gated behind env vars (`ALGOLIA_APP_ID`, `ALGOLIA_API_KEY`, `ALGOLIA_INDEX_NAME`) so the build
   stays green without credentials. Document one-time activation in the website README. No
   credentials in code.
3. **Custom domain `tokenfleet.dev` (placeholder):** cannot flip `baseUrl`/CNAME while DNS is
   unready without breaking the live site. Deliver a **migration checklist** in the website
   README: DNS CNAME → `CNAME` file → drop `/token-fleet-switch/` baseUrl → update Algolia index.
   Code unchanged this phase.

## Success Criteria

After Phase 2, the website should:

1. Ship complete bilingual Tokenless and llm-bridge documentation (no placeholder pages).
2. Provide per-agent setup docs for all 14 supported agents.
3. Provide advanced guides for channel failover, cost optimization, and session management.
4. Pass the a11y audit (WCAG AA contrast, keyboard navigation, ARIA labels) — audit report committed.
5. Run Playwright visual regression tests in CI with committed golden baselines.
6. Publish a working blog with at least two bilingual posts.
7. Build green for both `en` and `zh-CN` with `onBrokenLinks: 'throw'`.
8. Keep Algolia and custom-domain activation as documented, credential-free placeholders.

## Non-Goals (this phase)

- Actually configuring `tokenfleet.dev` DNS or flipping the site `baseUrl`.
- Registering/activating the Algolia DocSearch index (external approval).
- Translating advanced/API reference content deeper than the approved bilingual scope.
- Any Rust/desktop-app changes (Phase 2 is website-only).

## References

- Phase 1 design: `docs/superpowers/specs/2026-08-05-tokenfleet-website-design.md`
- Phase 1 plan: `docs/superpowers/plans/2026-08-05-tokenfleet-website.md`
- Source repos (on disk): `tokenless/`, `llm-bridge-rust/` under
  `/Volumes/SSD/workspace/github.com/byx-darwin/`
- Issue: [#3](https://github.com/byx-darwin/token-fleet-switch/issues/3)
