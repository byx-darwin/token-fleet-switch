import { test, expect, homepagePath } from './fixtures';
import { waitForTerminalToFinishTyping } from './waitForTerminal';

test('homepage matches golden (full page)', async ({ page }) => {
  await page.goto(homepagePath);

  // The Terminal typewriter is a JS animation Playwright's `animations: 'disabled'`
  // cannot stop, so wait until it has finished typing before capturing.
  await waitForTerminalToFinishTyping(page);

  // The below-the-fold content is hidden behind IntersectionObserver-driven
  // `Reveal` transitions (opacity 0 until scrolled into view). Trigger every
  // observer so the full-page capture is deterministic on every run, then
  // return to the top before shooting (fullPage captures the whole document
  // regardless of scroll position).
  await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
  await page.waitForTimeout(200);
  await page.evaluate(() => window.scrollTo(0, 0));

  await expect(page).toHaveScreenshot('homepage-full.png', { fullPage: true, animations: 'disabled' });
});
