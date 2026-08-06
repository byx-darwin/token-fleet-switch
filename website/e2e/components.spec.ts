import { test, expect, homepagePath } from './fixtures';
import { waitForTerminalToFinishTyping } from './waitForTerminal';

const components = ['terminal', 'product-card', 'command-tabs', 'copy-command', 'ecosystem-diagram', 'reveal'];

for (const id of components) {
  test(`component "${id}" matches golden`, async ({ page }) => {
    await page.goto(homepagePath);
    const locator = page.locator(`[data-testid="${id}"]`).first();
    await locator.scrollIntoViewIfNeeded();
    // The terminal is animated by a JS typewriter (not stopped by `animations:
    // 'disabled'`), so stabilize it before its component screenshot too.
    if (id === 'terminal') {
      await waitForTerminalToFinishTyping(page);
    }
    await expect(locator).toHaveScreenshot(`${id}.png`, { animations: 'disabled' });
  });
}
