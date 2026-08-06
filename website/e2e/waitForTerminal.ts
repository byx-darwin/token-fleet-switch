import type { Page } from '@playwright/test';

/**
 * Wait for the homepage `Terminal` typewriter to finish typing.
 *
 * The typewriter is driven by JS `setTimeout` (40ms/char, 500ms pause between
 * lines, ~3.2s total for the three hero commands). Playwright's
 * `animations: 'disabled'` only stops CSS animations, NOT this JS-driven
 * animation, so screenshots taken mid-typing would be flaky.
 *
 * We poll the terminal's textContent every 100ms and require 10 consecutive
 * identical samples (~1s of stability). That is safely longer than the 500ms
 * inter-line pause (so we do not false-trigger while a line is still pending)
 * and longer than the trailing-cursor removal window, guaranteeing we are in
 * the final, fully-rendered state before any screenshot is taken.
 */
export async function waitForTerminalToFinishTyping(page: Page): Promise<void> {
  const terminal = page.locator('[data-testid="terminal"]');
  let previous = '';
  let stableSamples = 0;
  for (let i = 0; i < 150; i++) {
    const current = (await terminal.textContent()) ?? '';
    if (current === previous) {
      stableSamples += 1;
      if (stableSamples >= 10) return;
    } else {
      stableSamples = 0;
      previous = current;
    }
    await page.waitForTimeout(100);
  }
  throw new Error('Terminal did not finish typing within timeout');
}
