import { defineConfig, devices } from '@playwright/test';

export default defineConfig({
  testDir: './e2e',
  snapshotDir: './e2e/__screenshots__',
  fullyParallel: false,
  retries: 0,
  // Generous per-test budget: the dev server may compile on first request.
  timeout: 90_000,
  reporter: [['list'], ['html', { open: 'never' }]],
  use: {
    // `page.goto('/')` resolves against the baseURL *origin*, so keeping the
    // baseURL at the origin and navigating to `homepagePath` (see e2e/fixtures.ts,
    // which carries the Docusaurus `/token-fleet-switch/` baseUrl) is required to
    // reach the real homepage instead of a client-side 404.
    baseURL: 'http://127.0.0.1:3000',
    trace: 'retain-on-failure',
  },
  projects: [
    { name: 'desktop', use: { ...devices['Desktop Chrome'] } },
    { name: 'mobile', use: { ...devices['Desktop Chrome'], viewport: { width: 900, height: 1200 } } },
  ],
  webServer: {
    // `--host 127.0.0.1` forces IPv4 binding: on macOS Node resolves `localhost`
    // to `::1` (IPv6-only), which would make the IPv4 `url` readiness check fail.
    command: 'npm run start -- --port 3000 --no-open --host 127.0.0.1',
    url: 'http://127.0.0.1:3000/token-fleet-switch/',
    reuseExistingServer: true,
    timeout: 120_000,
  },
});
