# TokenFleet Website Design

**Date**: 2026-08-05  
**Status**: Approved  
**Mode**: Full Workflow

## Executive Summary

Build a unified ecosystem website for TokenFleet using Docusaurus 3.x, showcasing three core projects: TokenFleet Switch, Tokenless, and llm-bridge. The website will feature a product-first design with bilingual support (English + Chinese), deployed to GitHub Pages.

## Design Decisions

### 1. Website Structure

**Decision**: Unified ecosystem website

- Single domain: `tokenfleet-ai.github.io` (initially), later `tokenfleet.dev`
- Sub-paths for each project: `/docs/switch`, `/docs/tokenless`, `/docs/llm-bridge`
- Unified homepage showcasing the ecosystem vision

**Rationale**: 
- Unified brand presence
- Cross-promotion between projects
- Easier maintenance than separate sites
- Similar to HashiCorp, Vercel patterns

### 2. Technology Stack

**Decision**: Docusaurus 3.8.x

| Layer | Technology |
|-------|-----------|
| Framework | Docusaurus 3.8.x with @docusaurus/preset-classic |
| UI Library | React 18.3.x |
| Language | TypeScript (strict mode) |
| Styling | Custom CSS (no Tailwind) |
| Syntax Highlighting | Prism (GitHub + Dracula themes) |
| Testing | Vitest + React Testing Library |
| Fonts | Chakra Petch / IBM Plex Sans / JetBrains Mono |
| Node Version | 20+ |
| Deployment | GitHub Pages |

**Rationale**:
- Consistent with ncgo project website
- Reusable custom components (Terminal, FileTree, etc.)
- Built-in documentation system with versioning
- Mature ecosystem and community support
- Native i18n support

### 3. Brand Design

**Decision**: Tech-professional style

**Color Palette**:
- Primary: Deep blue/indigo (#1E40AF, #1E3A8A, #172554)
- Accent: Cyan/teal (#06B6D4, #14B8A6)
- Secondary: Amber/orange (#F59E0B, #F97316) for CTAs
- Background: Deep ink blue (#0B1622, #060D14)
- Text: Bright (#E6EEF6), Dim (#93A6B8)

**Typography**:
- Headings: Chakra Petch (bold, tracked)
- Body: IBM Plex Sans
- Code: JetBrains Mono

**Visual Style**:
- Dark background with grid texture (44px)
- Radial gradient glows (cyan + amber)
- Hover micro-interactions (translateY, border highlight)
- Scroll-triggered fade-in animations
- Respect `prefers-reduced-motion`

### 4. Homepage Structure

**Decision**: Ecosystem overview first

Sections (top to bottom):

1. **Hero (split layout)**
   - Left: Kicker, title, subtitle, install command, CTAs
   - Right: Animated terminal + ecosystem diagram

2. **Product Matrix (3-column cards)**
   - TokenFleet Switch: AI Agent Operations Console
   - Tokenless: LLM Token Optimization Toolkit
   - llm-bridge: Protocol Translation Layer

3. **Core Features Grid (asymmetric bento)**
   - Large card (2x2): Seamless failover
   - Three small cards (1x1): Cost tracking, Agent config, Protocol translation

4. **Data Showcase Marquee**
   - Scrolling metrics: "57-95% Token Savings", "13+ AI Agents", "553+ Tests"

5. **Quick Start Tabs**
   - Interactive command preview: `tokenfleet switch start`, `tokenless compress`, `tokenfleet doctor`

6. **Install CTA Banner**
   - Large install command with copy button

7. **Footer**
   - Product links, docs, community, language switcher

### 5. Custom Components

#### Terminal.tsx
- Animated typewriter effect
- Blinking cursor
- ANSI color support (simplified)
- Respects `prefers-reduced-motion`

#### ProductCard.tsx
- Hover lift effect (translateY)
- Border highlight on hover
- Icon animation

#### EcosystemDiagram.tsx
- SVG animation showing three projects
- Switch at center, Tokenless and llm-bridge orbiting
- Connection lines with data flow animation

#### CommandTabs.tsx
- Tab switching
- Command copy functionality
- Syntax-highlighted output

#### CopyCommand.tsx
- One-click copy to clipboard
- Visual feedback

#### Reveal.tsx
- IntersectionObserver-based fade-in
- Configurable delay
- No-JS fallback

### 6. Directory Structure

```
website/
├── docusaurus.config.js
├── sidebars.js
├── package.json
├── tsconfig.json
├── vitest.config.ts
│
├── docs/
│   ├── switch/
│   │   ├── intro.md
│   │   ├── getting-started/
│   │   │   ├── install.md
│   │   │   └── quick-start.md
│   │   └── guides/
│   │       └── agent-setup.md
│   ├── tokenless/
│   │   └── intro.md (placeholder)
│   └── llm-bridge/
│       └── intro.md (placeholder)
│
├── i18n/zh-CN/
│   ├── code.json
│   └── docusaurus-plugin-content-docs/current/
│       ├── switch/
│       └── ...
│
├── src/
│   ├── components/
│   │   ├── Terminal.tsx
│   │   ├── ProductCard.tsx
│   │   ├── CommandTabs.tsx
│   │   ├── CopyCommand.tsx
│   │   ├── Reveal.tsx
│   │   └── EcosystemDiagram.tsx
│   ├── pages/
│   │   └── index.tsx
│   ├── css/
│   │   └── custom.css
│   └── data/
│       └── copy.ts
│
└── static/
    └── img/
        ├── favicon.svg
        ├── logo.svg
        └── ecosystem.svg
```

### 7. Bilingual Support

**Decision**: Full bilingual support (English + Chinese)

**Implementation**:
- Docusaurus i18n configuration
- Translation files in `i18n/zh-CN/`
- Language switcher in navbar

**Translation Scope (MVP)**:
- All `intro.md` files
- `getting-started/` directories
- Homepage copy (`src/data/copy.ts`)
- Navbar and footer labels

**Delayed Translation**:
- API reference docs
- Advanced guides

### 8. Deployment and CI/CD

**Decision**: GitHub Pages with GitHub Actions

**Workflow**:
- Trigger: Push to `main` or PR with `website/**` changes
- Steps: Install → Type check → Test → Build (en) → Build (zh-CN) → Deploy
- Broken links: `onBrokenLinks: 'throw'`
- Concurrency control: Cancel in-progress runs

**Domain**: 
- Initial: `tokenfleet-ai.github.io`
- Future: Custom domain `tokenfleet.dev`

### 9. Responsive Design

**Breakpoint**: 900px

**Mobile Adaptations**:
- Hero: Vertical stack
- Product matrix: Single column
- Feature grid: Single column
- Terminal: Full width

## Implementation Approach

**Decision**: Progressive build (Method A)

**Phase 1 (MVP)**:
- Basic framework setup
- Homepage with all sections
- TokenFleet Switch minimal documentation
- Core custom components
- Bilingual support (homepage + intro docs)
- GitHub Actions workflow

**Phase 2** (Future):
- Tokenless complete documentation
- llm-bridge complete documentation
- Additional custom components
- Blog system

**Phase 3** (Future):
- Advanced guides and API references
- Search functionality (Algolia)
- Case studies

**Rationale**:
- Fast initial delivery
- Collect feedback early
- Low risk, easy to adjust
- Aligns with agile principles

## MVP Scope

### Deliverables

1. **Basic Framework**
   - Docusaurus initialization
   - Custom theme configuration (colors, fonts)
   - Bilingual configuration
   - GitHub Actions workflow

2. **Homepage**
   - Hero section (animated terminal + ecosystem diagram)
   - Product matrix (three product cards)
   - Core features grid
   - Quick start tabs
   - Install CTA

3. **TokenFleet Switch Documentation (Minimal)**
   - `switch/intro.md` - Introduction
   - `switch/getting-started/install.md` - Installation
   - `switch/getting-started/quick-start.md` - Quick start
   - `switch/guides/agent-setup.md` - Agent configuration

4. **Custom Components**
   - Terminal.tsx
   - ProductCard.tsx
   - CopyCommand.tsx
   - Reveal.tsx

5. **Bilingual Support**
   - Homepage copy (English + Chinese)
   - Switch intro docs (English + Chinese)
   - Navbar and footer translations

### Not in MVP

- Tokenless complete documentation (placeholder only)
- llm-bridge complete documentation (placeholder only)
- Advanced guides and API references
- Blog system
- Search functionality

### Estimated Effort

| Task | Estimated Time |
|------|---------------|
| Basic framework setup | 2-3 hours |
| Homepage design and implementation | 4-5 hours |
| Switch documentation writing | 3-4 hours |
| Custom component development | 3-4 hours |
| Bilingual translation | 2-3 hours |
| Testing and optimization | 2-3 hours |
| **Total** | **16-22 hours** |

## Success Criteria

After MVP completion, the website should:

1. ✅ Accessible via GitHub Pages
2. ✅ Showcase TokenFleet ecosystem overview
3. ✅ Provide basic Switch documentation
4. ✅ Support English/Chinese language switching
5. ✅ Display correctly on mobile devices
6. ✅ Pass basic accessibility checks

## TokenFleet Ecosystem Context

### TokenFleet Switch
- **Purpose**: AI Coding Agent Operations Console
- **Type**: Tauri desktop application with embedded proxy server
- **Core Features**:
  - Seamless channel failover (auto-switch on 429/5xx)
  - Multi-dimensional cost tracking (project/agent/team)
  - One-click agent configuration (12+ agents)
  - Session manager (browse, search, resume)
  - System tray integration
- **Tech Stack**: Tauri 2, React 18, TypeScript, TailwindCSS, Rust 2024, Axum, SQLite
- **License**: MIT

### Tokenless
- **Purpose**: LLM Token Optimization Toolkit
- **Type**: Rust CLI tool and library
- **Core Features**:
  - 8 compression strategies (schema ~57%, response 26-78%, TOON 15-40%, differential up to 95%)
  - Supports 13 AI agents
  - Predictive cache (LRU + blake3)
  - MCP server (7 tools)
- **License**: Apache 2.0

### llm-bridge
- **Purpose**: LLM API Protocol Translation Layer
- **Type**: Rust library (crates.io)
- **Core Features**:
  - Bidirectional protocol conversion (Anthropic ↔ OpenAI)
  - SSE streaming translation
  - Explicit lossy downgrade
  - Usage token field support
- **Tech Stack**: Rust 2024, Tokio, Axum 0.8
- **License**: MIT

## References

- **ncgo website**: https://byx-darwin.github.io/ncgo/
  - Source: `/Volumes/SSD/workspace/github.com/byx-darwin/ncgo/website/`
  - Key components: Terminal.tsx, FileTree.tsx, CommandTabs.tsx
  - Design patterns: Product-first landing page, animated terminal, bento grid

- **Docusaurus documentation**: https://docusaurus.io/
- **TokenFleet Switch specs**: `/Volumes/SSD/workspace/github.com/byx-darwin/token-fleet-switch/specs/`
- **Tokenless docs**: `/Volumes/SSD/workspace/github.com/byx-darwin/tokenless/docs/`
- **llm-bridge specs**: `/Volumes/SSD/workspace/github.com/byx-darwin/llm-bridge-rust/specs/`
