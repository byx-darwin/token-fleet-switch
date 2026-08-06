import { test as base, expect } from '@playwright/test';

/**
 * Absolute path of the homepage relative to the baseURL origin. Docusaurus
 * serves the site under its baseUrl `/token-fleet-switch/`, and `page.goto('/')`
 * resolves against the origin (dropping any baseURL path), so the specs navigate
 * here explicitly to reach the real homepage rather than a client-side 404.
 */
export const homepagePath = '/token-fleet-switch/';

/**
 * Playwright fixture that neutralizes third-party Google Fonts requests.
 *
 * `src/css/custom.css` `@import`s a Google Fonts stylesheet. In network-restricted
 * environments (and for deterministic screenshots everywhere) that request can
 * hang, which blocks the document's `load` event and freezes `page.goto` on
 * `waitUntil: 'load'`. Aborting it lets the page render immediately with the
 * system fallback font stack, which is deterministic across runs and machines.
 */
export const test = base.extend({
  page: async ({ page }, use) => {
    await page.route(/^https?:\/\/(fonts\.googleapis\.com|fonts\.gstatic\.com)\//, (route) => route.abort());
    await use(page);
  },
});

export { expect };
