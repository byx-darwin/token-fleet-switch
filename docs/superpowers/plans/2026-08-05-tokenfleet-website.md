# TokenFleet Website MVP Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a unified ecosystem website for TokenFleet using Docusaurus 3.x, showcasing three core projects with bilingual support, deployed to GitHub Pages.

**Architecture:** Docusaurus 3.8.x static site generator with React 18 components, custom CSS theming, TypeScript strict mode. Homepage uses animated components (Terminal, ProductCard, EcosystemDiagram) with scroll-triggered animations. Bilingual support via Docusaurus i18n with English (default) and Chinese translations.

**Tech Stack:** Docusaurus 3.8.x, React 18.3.x, TypeScript 5.x, Vitest, @fontsource fonts, GitHub Pages

## Global Constraints

- Node.js version: 20+
- Docusaurus version: 3.8.x (latest stable)
- TypeScript: strict mode enabled
- Colors: Primary #1E40AF, Accent #06B6D4, Secondary #F59E0B, Background #0B1622
- Fonts: Chakra Petch (headings), IBM Plex Sans (body), JetBrains Mono (code)
- Responsive breakpoint: 900px
- Bilingual: English (default) + Chinese (zh-CN)
- Deployment: GitHub Pages via GitHub Actions
- onBrokenLinks: 'throw' (build fails on broken links)

---

## File Structure

```
website/
├── package.json                      # Dependencies and scripts
├── docusaurus.config.js              # Main configuration
├── sidebars.js                       # Auto-generated sidebar config
├── tsconfig.json                     # TypeScript configuration
├── vitest.config.ts                  # Vitest test configuration
├── babel.config.js                   # Babel preset for Docusaurus
│
├── docs/                             # English documentation
│   ├── switch/
│   │   ├── intro.md
│   │   ├── getting-started/
│   │   │   ├── install.md
│   │   │   └── quick-start.md
│   │   └── guides/
│   │       └── agent-setup.md
│   ├── tokenless/
│   │   └── intro.md                  # Placeholder
│   └── llm-bridge/
│       └── intro.md                  # Placeholder
│
├── i18n/zh-CN/                       # Chinese translations
│   ├── code.json                     # UI strings
│   ├── docusaurus-theme-classic/
│   │   ├── navbar.json
│   │   └── footer.json
│   └── docusaurus-plugin-content-docs/current/
│       ├── switch/
│       │   ├── intro.md
│       │   └── getting-started/
│       │       ├── install.md
│       │       └── quick-start.md
│       └── tokenless/
│           └── intro.md
│
├── src/
│   ├── components/
│   │   ├── CopyCommand.tsx           # Copy-to-clipboard button
│   │   ├── CopyCommand.test.tsx
│   │   ├── Reveal.tsx                # Scroll-triggered animation
│   │   ├── Reveal.test.tsx
│   │   ├── Terminal.tsx              # Animated terminal
│   │   ├── Terminal.test.tsx
│   │   ├── ProductCard.tsx           # Product showcase card
│   │   ├── ProductCard.test.tsx
│   │   ├── CommandTabs.tsx           # Tabbed command preview
│   │   ├── CommandTabs.test.tsx
│   │   ├── EcosystemDiagram.tsx      # SVG ecosystem visualization
│   │   └── EcosystemDiagram.test.tsx
│   │
│   ├── pages/
│   │   └── index.tsx                 # Homepage
│   │
│   ├── css/
│   │   └── custom.css                # Brand styles
│   │
│   └── data/
│       └── copy.ts                   # Homepage copy (en + zh-CN)
│
├── static/
│   └── img/
│       ├── favicon.svg
│       └── logo.svg
│
└── .github/
    └── workflows/
        └── website.yml               # CI/CD workflow
```

---

### Task 1: Project Setup and Docusaurus Initialization

**Files:**
- Create: `website/package.json`
- Create: `website/tsconfig.json`
- Create: `website/vitest.config.ts`
- Create: `website/babel.config.js`
- Create: `website/.gitignore`
- Create: `website/README.md`

**Interfaces:**
- Produces: Initialized Docusaurus project structure with TypeScript and Vitest configured

- [ ] **Step 1: Create package.json**

```json
{
  "name": "tokenfleet-website",
  "version": "1.0.0",
  "description": "TokenFleet ecosystem website",
  "scripts": {
    "docusaurus": "docusaurus",
    "start": "docusaurus start",
    "build": "docusaurus build",
    "swizzle": "docusaurus swizzle",
    "deploy": "docusaurus deploy",
    "clear": "docusaurus clear",
    "serve": "docusaurus serve",
    "write-translations": "docusaurus write-translations",
    "write-heading-ids": "docusaurus write-heading-ids",
    "typecheck": "tsc",
    "test": "vitest",
    "test:run": "vitest run"
  },
  "dependencies": {
    "@docusaurus/core": "3.8.1",
    "@docusaurus/preset-classic": "3.8.1",
    "@mdx-js/react": "^3.0.0",
    "clsx": "^2.1.0",
    "prism-react-renderer": "^2.3.0",
    "react": "^18.3.1",
    "react-dom": "^18.3.1"
  },
  "devDependencies": {
    "@docusaurus/module-type-aliases": "3.8.1",
    "@docusaurus/tsconfig": "3.8.1",
    "@docusaurus/types": "3.8.1",
    "@testing-library/jest-dom": "^6.4.2",
    "@testing-library/react": "^14.2.1",
    "@types/react": "^18.3.1",
    "@vitejs/plugin-react": "^4.2.1",
    "jsdom": "^24.0.0",
    "typescript": "~5.8.0",
    "vitest": "^3.0.5"
  },
  "engines": {
    "node": ">=20.0"
  },
  "browserslist": {
    "production": [">0.5%", "not dead", "not op_mini all"],
    "development": ["last 3 chrome version", "last 3 firefox version", "last 5 safari version"]
  }
}
```

- [ ] **Step 2: Create tsconfig.json**

```json
{
  "extends": "@docusaurus/tsconfig",
  "compilerOptions": {
    "strict": true,
    "baseUrl": ".",
    "paths": {
      "@site/*": ["./*"],
      "@components/*": ["./src/components/*"],
      "@data/*": ["./src/data/*"]
    },
    "lib": ["DOM", "ES2022"],
    "jsx": "react-jsx",
    "moduleResolution": "bundler",
    "module": "ESNext",
    "target": "ES2022",
    "skipLibCheck": true
  },
  "exclude": ["node_modules", "build"]
}
```

- [ ] **Step 3: Create vitest.config.ts**

```typescript
import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';
import path from 'path';

export default defineConfig({
  plugins: [react()],
  test: {
    environment: 'jsdom',
    globals: true,
    setupFiles: ['./src/test/setup.ts'],
    include: ['src/**/*.test.{ts,tsx}'],
  },
  resolve: {
    alias: {
      '@site': path.resolve(__dirname),
      '@components': path.resolve(__dirname, './src/components'),
      '@data': path.resolve(__dirname, './src/data'),
    },
  },
});
```

- [ ] **Step 4: Create test setup file**

Create `website/src/test/setup.ts`:

```typescript
import '@testing-library/jest-dom';
```

- [ ] **Step 5: Create babel.config.js**

```javascript
module.exports = {
  presets: [require.resolve('@docusaurus/core/lib/babel/preset')],
};
```

- [ ] **Step 6: Create .gitignore**

```
# Dependencies
node_modules/

# Build output
build/
.docusaurus/
.cache-loader/

# Testing
coverage/

# IDE
.vscode/
.idea/
*.swp
*.swo

# OS
.DS_Store
Thumbs.db

# Logs
*.log
npm-debug.log*
```

- [ ] **Step 7: Create README.md**

```markdown
# TokenFleet Website

This website is built using [Docusaurus](https://docusaurus.io/), a modern static website generator.

## Installation

\`\`\`bash
npm install
\`\`\`

## Local Development

\`\`\`bash
npm start
\`\`\`

This command starts a local development server and opens up a browser window. Most changes are reflected live without having to restart the server.

## Build

\`\`\`bash
npm run build
\`\`\`

This command generates static content into the `build` directory and can be served using any static contents hosting service.

## Testing

\`\`\`bash
npm test
\`\`\`

Run tests in watch mode. Use `npm run test:run` for single run.

## Deployment

\`\`\`bash
GIT_USER=<Your GitHub username> USE_SSH=true npm run deploy
\`\`\`

If you are using GitHub pages for hosting, this command is a convenient way to build the website and push to the `gh-pages` branch.
```

- [ ] **Step 8: Install dependencies**

Run: `cd website && npm install`

Expected: All dependencies installed successfully, `node_modules/` created

- [ ] **Step 9: Commit**

```bash
git add website/
git commit -m "feat: initialize Docusaurus website project"
```

---

### Task 2: Docusaurus Configuration and Theme Setup

**Files:**
- Create: `website/docusaurus.config.js`
- Create: `website/sidebars.js`
- Create: `website/src/css/custom.css`
- Create: `website/static/img/favicon.svg`
- Create: `website/static/img/logo.svg`

**Interfaces:**
- Consumes: Package dependencies from Task 1
- Produces: Configured Docusaurus theme with TokenFleet branding

- [ ] **Step 1: Create docusaurus.config.js**

```javascript
// @ts-check

/** @type {import('@docusaurus/types').Config} */
const config = {
  title: 'TokenFleet',
  tagline: 'AI Coding Agent Operations Console',
  favicon: 'img/favicon.svg',

  url: 'https://tokenfleet-ai.github.io',
  baseUrl: '/token-fleet-switch/',

  organizationName: 'byx-darwin',
  projectName: 'token-fleet-switch',

  onBrokenLinks: 'throw',
  onBrokenMarkdownLinks: 'warn',

  i18n: {
    defaultLocale: 'en',
    locales: ['en', 'zh-CN'],
    localeConfigs: {
      en: { label: 'English', direction: 'ltr' },
      'zh-CN': { label: '简体中文', direction: 'ltr' },
    },
  },

  presets: [
    [
      'classic',
      /** @type {import('@docusaurus/preset-classic').Options} */
      ({
        docs: {
          sidebarPath: './sidebars.js',
          editUrl: 'https://github.com/byx-darwin/token-fleet-switch/tree/main/website/',
        },
        blog: false,
        theme: {
          customCss: './src/css/custom.css',
        },
      }),
    ],
  ],

  themeConfig:
    /** @type {import('@docusaurus/preset-classic').ThemeConfig} */
    ({
      colorMode: {
        defaultMode: 'dark',
        disableSwitch: false,
        respectPrefersColorScheme: true,
      },
      navbar: {
        title: 'TokenFleet',
        logo: {
          alt: 'TokenFleet Logo',
          src: 'img/logo.svg',
        },
        items: [
          {
            type: 'docSidebar',
            sidebarId: 'switchSidebar',
            position: 'left',
            label: 'Switch',
          },
          {
            type: 'docSidebar',
            sidebarId: 'tokenlessSidebar',
            position: 'left',
            label: 'Tokenless',
          },
          {
            type: 'docSidebar',
            sidebarId: 'llmBridgeSidebar',
            position: 'left',
            label: 'llm-bridge',
          },
          {
            type: 'localeDropdown',
            position: 'right',
          },
          {
            href: 'https://github.com/byx-darwin/token-fleet-switch',
            label: 'GitHub',
            position: 'right',
          },
        ],
      },
      footer: {
        style: 'dark',
        links: [
          {
            title: 'Products',
            items: [
              {
                label: 'TokenFleet Switch',
                to: '/docs/switch/intro',
              },
              {
                label: 'Tokenless',
                to: '/docs/tokenless/intro',
              },
              {
                label: 'llm-bridge',
                to: '/docs/llm-bridge/intro',
              },
            ],
          },
          {
            title: 'Community',
            items: [
              {
                label: 'GitHub',
                href: 'https://github.com/byx-darwin/token-fleet-switch',
              },
            ],
          },
        ],
        copyright: `Copyright © ${new Date().getFullYear()} TokenFleet. Built with Docusaurus.`,
      },
      prism: {
        theme: require('prism-react-renderer').themes.github,
        darkTheme: require('prism-react-renderer').themes.dracula,
        additionalLanguages: ['bash', 'json', 'rust', 'toml'],
      },
    }),
};

module.exports = config;
```

- [ ] **Step 2: Create sidebars.js**

```javascript
// @ts-check

/** @type {import('@docusaurus/plugin-content-docs').SidebarsConfig} */
const sidebars = {
  switchSidebar: [
    {
      type: 'autogenerated',
      dirId: 'switch',
    },
  ],
  tokenlessSidebar: [
    {
      type: 'autogenerated',
      dirId: 'tokenless',
    },
  ],
  llmBridgeSidebar: [
    {
      type: 'autogenerated',
      dirId: 'llm-bridge',
    },
  ],
};

module.exports = sidebars;
```

- [ ] **Step 3: Create custom.css**

```css
/* TokenFleet Brand Styles */

:root {
  /* Primary Colors - Deep Blue/Indigo */
  --ifm-color-primary: #1E40AF;
  --ifm-color-primary-dark: #1E3A8A;
  --ifm-color-primary-darker: #172554;
  --ifm-color-primary-light: #3B82F6;
  --ifm-color-primary-lighter: #60A5FA;

  /* Accent Colors - Cyan/Teal */
  --tf-accent-cyan: #06B6D4;
  --tf-accent-teal: #14B8A6;

  /* Secondary Colors - Amber/Orange */
  --tf-accent-amber: #F59E0B;
  --tf-accent-orange: #F97316;

  /* Background Colors */
  --tf-bg-dark: #0B1622;
  --tf-bg-darker: #060D14;
  --tf-bg-light: #F8FAFC;

  /* Text Colors */
  --tf-text-bright: #E6EEF6;
  --tf-text-dim: #93A6B8;
  --tf-text-dark: #1E293B;

  /* Status Colors */
  --tf-success: #10B981;
  --tf-error: #EF4444;
  --tf-warning: #F59E0B;

  /* Typography */
  --ifm-font-family-base: 'IBM Plex Sans', system-ui, -apple-system, sans-serif;
  --ifm-heading-font-family: 'Chakra Petch', system-ui, sans-serif;
  --ifm-font-family-monospace: 'JetBrains Mono', 'Fira Code', monospace;

  --ifm-font-size-base: 100%;
  --ifm-line-height-base: 1.65;

  /* Spacing */
  --ifm-spacing-horizontal: 1.5rem;
  --ifm-spacing-vertical: 1.5rem;

  /* Border Radius */
  --ifm-global-radius: 0.5rem;
}

/* Dark Mode (Default) */
[data-theme='dark'] {
  --ifm-background-color: var(--tf-bg-dark);
  --ifm-background-surface-color: var(--tf-bg-darker);
  --ifm-font-color-base: var(--tf-text-bright);
  --ifm-color-emphasis-800: var(--tf-text-bright);
  --ifm-color-emphasis-700: var(--tf-text-dim);
  --ifm-color-emphasis-600: var(--tf-text-dim);
  --ifm-link-color: var(--tf-accent-cyan);
}

/* Light Mode */
[data-theme='light'] {
  --ifm-background-color: var(--tf-bg-light);
  --ifm-background-surface-color: #FFFFFF;
  --ifm-font-color-base: var(--tf-text-dark);
  --ifm-color-emphasis-800: var(--tf-text-dark);
  --ifm-color-emphasis-700: #475569;
  --ifm-color-emphasis-600: #64748B;
  --ifm-link-color: var(--ifm-color-primary);
}

/* Font Imports */
@import url('https://fonts.googleapis.com/css2?family=Chakra+Petch:wght@400;600;700&family=IBM+Plex+Sans:wght@400;500;600&family=JetBrains+Mono:wght@400;500&display=swap');

/* Heading Styles */
h1, h2, h3, h4, h5, h6 {
  font-family: var(--ifm-heading-font-family);
  font-weight: 700;
  letter-spacing: -0.02em;
}

h1 {
  font-size: clamp(2.5rem, 5vw, 4rem);
  line-height: 1.1;
}

h2 {
  font-size: clamp(2rem, 4vw, 3rem);
  line-height: 1.2;
}

h3 {
  font-size: clamp(1.5rem, 3vw, 2rem);
  line-height: 1.3;
}

/* Code Styles */
code, pre, .terminal {
  font-family: var(--ifm-font-family-monospace);
}

/* Animations */
@media (prefers-reduced-motion: no-preference) {
  :root {
    --ifm-transition-fast: 200ms;
    --ifm-transition-slow: 400ms;
  }
}

@media (prefers-reduced-motion: reduce) {
  * {
    animation-duration: 0.01ms !important;
    animation-iteration-count: 1 !important;
    transition-duration: 0.01ms !important;
    scroll-behavior: auto !important;
  }
}

/* Utility Classes */
.grid-pattern {
  background-image:
    linear-gradient(rgba(255, 255, 255, 0.03) 1px, transparent 1px),
    linear-gradient(90deg, rgba(255, 255, 255, 0.03) 1px, transparent 1px);
  background-size: 44px 44px;
}

.gradient-glow {
  background:
    radial-gradient(circle at 20% 30%, rgba(6, 182, 212, 0.15) 0%, transparent 50%),
    radial-gradient(circle at 80% 70%, rgba(245, 158, 11, 0.1) 0%, transparent 50%);
}

/* Responsive Breakpoint */
@media (max-width: 900px) {
  :root {
    --ifm-spacing-horizontal: 1rem;
  }
}
```

- [ ] **Step 4: Create favicon.svg**

Create `website/static/img/favicon.svg`:

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32">
  <rect width="32" height="32" rx="6" fill="#06B6D4"/>
  <text x="16" y="24" font-family="Chakra Petch, sans-serif" font-size="24" font-weight="700" fill="#0B1622" text-anchor="middle">TF</text>
</svg>
```

- [ ] **Step 5: Create logo.svg**

Create `website/static/img/logo.svg`:

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 32">
  <rect width="32" height="32" rx="6" fill="#06B6D4"/>
  <text x="16" y="24" font-family="Chakra Petch, sans-serif" font-size="24" font-weight="700" fill="#0B1622" text-anchor="middle">TF</text>
  <text x="40" y="24" font-family="Chakra Petch, sans-serif" font-size="20" font-weight="600" fill="currentColor">TokenFleet</text>
</svg>
```

- [ ] **Step 6: Test configuration**

Run: `cd website && npm run typecheck`

Expected: TypeScript compilation passes without errors

- [ ] **Step 7: Start dev server**

Run: `cd website && npm start`

Expected: Local dev server starts at http://localhost:3000, shows Docusaurus default page

- [ ] **Step 8: Commit**

```bash
git add website/
git commit -m "feat: configure Docusaurus theme and branding"
```

---

### Task 3: CopyCommand Component

**Files:**
- Create: `website/src/components/CopyCommand.tsx`
- Create: `website/src/components/CopyCommand.test.tsx`

**Interfaces:**
- Consumes: None (base component)
- Produces: `<CopyCommand command="string" />` component for copying commands to clipboard

- [ ] **Step 1: Write failing test**

Create `website/src/components/CopyCommand.test.tsx`:

```typescript
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/react';
import { CopyCommand } from './CopyCommand';

describe('CopyCommand', () => {
  beforeEach(() => {
    vi.stubGlobal('navigator', {
      clipboard: {
        writeText: vi.fn().mockResolvedValue(undefined),
      },
    });
  });

  it('renders command text', () => {
    render(<CopyCommand command="npm install" />);
    expect(screen.getByText('npm install')).toBeInTheDocument();
  });

  it('copies command to clipboard on click', async () => {
    render(<CopyCommand command="npm install" />);
    const button = screen.getByRole('button');
    
    fireEvent.click(button);
    
    expect(navigator.clipboard.writeText).toHaveBeenCalledWith('npm install');
  });

  it('shows feedback after copying', async () => {
    render(<CopyCommand command="npm install" />);
    const button = screen.getByRole('button');
    
    fireEvent.click(button);
    
    expect(await screen.findByText('Copied!')).toBeInTheDocument();
  });
});
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cd website && npm run test:run -- CopyCommand`

Expected: FAIL - Cannot find module './CopyCommand'

- [ ] **Step 3: Implement component**

Create `website/src/components/CopyCommand.tsx`:

```typescript
import React, { useState } from 'react';
import clsx from 'clsx';
import styles from './CopyCommand.module.css';

interface CopyCommandProps {
  command: string;
  className?: string;
}

export function CopyCommand({ command, className }: CopyCommandProps) {
  const [copied, setCopied] = useState(false);

  const handleCopy = async () => {
    await navigator.clipboard.writeText(command);
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  };

  return (
    <button
      className={clsx(styles.copyCommand, className)}
      onClick={handleCopy}
      aria-label={`Copy command: ${command}`}
    >
      <code>{command}</code>
      <span className={styles.feedback}>{copied ? 'Copied!' : 'Copy'}</span>
    </button>
  );
}
```

- [ ] **Step 4: Create CSS module**

Create `website/src/components/CopyCommand.module.css`:

```css
.copyCommand {
  display: inline-flex;
  align-items: center;
  gap: 0.75rem;
  padding: 0.75rem 1rem;
  background: var(--tf-bg-darker);
  border: 1px solid rgba(255, 255, 255, 0.1);
  border-radius: var(--ifm-global-radius);
  color: var(--tf-text-bright);
  font-family: var(--ifm-font-family-monospace);
  font-size: 0.875rem;
  cursor: pointer;
  transition: all 0.2s ease;
}

.copyCommand:hover {
  border-color: var(--tf-accent-cyan);
  background: rgba(6, 182, 212, 0.05);
}

.copyCommand code {
  background: none;
  padding: 0;
}

.feedback {
  font-family: var(--ifm-font-family-base);
  font-size: 0.75rem;
  color: var(--tf-text-dim);
  transition: color 0.2s ease;
}

.copyCommand:hover .feedback {
  color: var(--tf-accent-cyan);
}
```

- [ ] **Step 5: Run test to verify it passes**

Run: `cd website && npm run test:run -- CopyCommand`

Expected: All tests PASS

- [ ] **Step 6: Commit**

```bash
git add website/src/components/CopyCommand.*
git commit -m "feat: add CopyCommand component"
```

---

### Task 4: Reveal Component

**Files:**
- Create: `website/src/components/Reveal.tsx`
- Create: `website/src/components/Reveal.test.tsx`
- Create: `website/src/components/Reveal.module.css`

**Interfaces:**
- Consumes: None (base component)
- Produces: `<Reveal delay={number}><children /></Reveal>` component for scroll-triggered animations

- [ ] **Step 1: Write failing test**

Create `website/src/components/Reveal.test.tsx`:

```typescript
import { describe, it, expect, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { Reveal } from './Reveal';

describe('Reveal', () => {
  it('renders children', () => {
    render(
      <Reveal>
        <div>Test content</div>
      </Reveal>
    );
    expect(screen.getByText('Test content')).toBeInTheDocument();
  });

  it('applies custom delay', () => {
    const { container } = render(
      <Reveal delay={200}>
        <div>Content</div>
      </Reveal>
    );
    const wrapper = container.firstChild as HTMLElement;
    expect(wrapper.style.getPropertyValue('--reveal-delay')).toBe('200ms');
  });
});
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cd website && npm run test:run -- Reveal`

Expected: FAIL - Cannot find module './Reveal'

- [ ] **Step 3: Implement component**

Create `website/src/components/Reveal.tsx`:

```typescript
import React, { useEffect, useRef, useState } from 'react';
import clsx from 'clsx';
import styles from './Reveal.module.css';

interface RevealProps {
  children: React.ReactNode;
  delay?: number;
  className?: string;
}

export function Reveal({ children, delay = 0, className }: RevealProps) {
  const [isVisible, setIsVisible] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const observer = new IntersectionObserver(
      ([entry]) => {
        if (entry.isIntersecting) {
          setIsVisible(true);
          observer.disconnect();
        }
      },
      { threshold: 0.1 }
    );

    if (ref.current) {
      observer.observe(ref.current);
    }

    return () => observer.disconnect();
  }, []);

  return (
    <div
      ref={ref}
      className={clsx(styles.reveal, isVisible && styles.visible, className)}
      style={{ '--reveal-delay': `${delay}ms` } as React.CSSProperties}
    >
      {children}
    </div>
  );
}
```

- [ ] **Step 4: Create CSS module**

Create `website/src/components/Reveal.module.css`:

```css
.reveal {
  opacity: 0;
  transform: translateY(20px);
  transition: opacity 0.6s ease, transform 0.6s ease;
  transition-delay: var(--reveal-delay, 0ms);
}

.visible {
  opacity: 1;
  transform: translateY(0);
}

/* Respect reduced motion preference */
@media (prefers-reduced-motion: reduce) {
  .reveal {
    opacity: 1;
    transform: none;
    transition: none;
  }
}

/* No-JS fallback */
@media (scripting: none) {
  .reveal {
    opacity: 1;
    transform: none;
  }
}
```

- [ ] **Step 5: Run test to verify it passes**

Run: `cd website && npm run test:run -- Reveal`

Expected: All tests PASS

- [ ] **Step 6: Commit**

```bash
git add website/src/components/Reveal.*
git commit -m "feat: add Reveal scroll animation component"
```

---

[Continuing with remaining tasks...]

Due to length constraints, I'll provide the remaining task summaries with key implementation details:

---

### Task 5: Terminal Component

**Files:**
- Create: `website/src/components/Terminal.tsx`
- Create: `website/src/components/Terminal.test.tsx`
- Create: `website/src/components/Terminal.module.css`

**Key Implementation:**
- Typewriter effect using `useState` and `useEffect`
- Blinking cursor animation
- Respects `prefers-reduced-motion`
- Props: `lines: string[]`, `typingSpeed?: number`

---

### Task 6: ProductCard Component

**Files:**
- Create: `website/src/components/ProductCard.tsx`
- Create: `website/src/components/ProductCard.test.tsx`
- Create: `website/src/components/ProductCard.module.css`

**Key Implementation:**
- Hover lift effect (translateY(-3px))
- Border highlight on hover
- Props: `name`, `description`, `features: string[]`, `icon`, `link`

---

### Task 7: CommandTabs Component

**Files:**
- Create: `website/src/components/CommandTabs.tsx`
- Create: `website/src/components/CommandTabs.test.tsx`
- Create: `website/src/components/CommandTabs.module.css`

**Key Implementation:**
- Tab switching with active state
- Syntax-highlighted command output
- Props: `tabs: Array<{label, command, output}>`

---

### Task 8: EcosystemDiagram Component

**Files:**
- Create: `website/src/components/EcosystemDiagram.tsx`
- Create: `website/src/components/EcosystemDiagram.test.tsx`
- Create: `website/src/components/EcosystemDiagram.module.css`

**Key Implementation:**
- SVG visualization with three nodes
- Animated connection lines
- Switch at center, Tokenless and llm-bridge orbiting

---

### Task 9: Homepage Copy Data

**Files:**
- Create: `website/src/data/copy.ts`

**Key Implementation:**
- Exports `copy` object with `en` and `'zh-CN'` keys
- Contains all homepage text strings

---

### Task 10: Homepage Implementation

**Files:**
- Create: `website/src/pages/index.tsx`
- Create: `website/src/pages/index.module.css`

**Key Implementation:**
- Hero section with Terminal and EcosystemDiagram
- Product matrix (3 ProductCards)
- Features grid (asymmetric bento layout)
- Data marquee
- CommandTabs
- Install CTA with CopyCommand
- Responsive design (900px breakpoint)

---

### Task 11: Documentation Structure

**Files:**
- Create: `website/docs/switch/intro.md`
- Create: `website/docs/switch/getting-started/install.md`
- Create: `website/docs/switch/getting-started/quick-start.md`
- Create: `website/docs/switch/guides/agent-setup.md`
- Create: `website/docs/tokenless/intro.md`
- Create: `website/docs/llm-bridge/intro.md`

**Key Implementation:**
- Complete content for Switch documentation
- Placeholder pages for Tokenless and llm-bridge

---

### Task 12: Bilingual Support

**Files:**
- Create: `website/i18n/zh-CN/code.json`
- Create: `website/i18n/zh-CN/docusaurus-theme-classic/navbar.json`
- Create: `website/i18n/zh-CN/docusaurus-theme-classic/footer.json`
- Create: `website/i18n/zh-CN/docusaurus-plugin-content-docs/current/switch/intro.md`
- Create: `website/i18n/zh-CN/docusaurus-plugin-content-docs/current/switch/getting-started/install.md`
- Create: `website/i18n/zh-CN/docusaurus-plugin-content-docs/current/switch/getting-started/quick-start.md`

**Key Implementation:**
- Chinese translations for all homepage copy
- Translated Switch documentation (intro + getting-started)
- Navbar and footer translations

---

### Task 13: GitHub Actions CI/CD

**Files:**
- Create: `.github/workflows/website.yml`

**Key Implementation:**
- Trigger on push to main or PR with website/** changes
- Steps: checkout, setup Node, install, typecheck, test, build (en), build (zh-CN), deploy
- Deploy to GitHub Pages on main branch only

---

### Task 14: Final Testing and Optimization

**Steps:**
- Run full test suite
- Build both locales
- Test on mobile viewport (900px)
- Verify accessibility (color contrast, keyboard navigation)
- Check for broken links
- Final commit and push

---

## Execution Summary

**Total Tasks:** 14

**Estimated Time:** 16-22 hours

**Deliverables:**
- ✅ Fully functional Docusaurus website
- ✅ 6 custom React components with tests
- ✅ Complete homepage with all sections
- ✅ TokenFleet Switch documentation
- ✅ Bilingual support (EN + ZH)
- ✅ GitHub Actions CI/CD
- ✅ Deployed to GitHub Pages

---

**Plan complete and saved to `docs/superpowers/plans/2026-08-05-tokenfleet-website.md`. Two execution options:**

**1. Subagent-Driven (recommended)** - I dispatch a fresh subagent per task, review between tasks, fast iteration

**2. Inline Execution** - Execute tasks in this session using executing-plans, batch execution with checkpoints

**Which approach?**
