// docs/how-to/experience-and-gold.md: the Workshop's Experience and gold dial.
import { expect, test } from '../harness/fixtures';
import { bbs, openBbs, shot } from './shots';

test.use({ worldOptions: bbs });

test('experience and gold', async ({ page, app, api, world }) => {
  const hide = world.dir;
  await openBbs(api);
  await app.goto('#/workshop');
  const tool = page.getByRole('link', { name: /Experience and gold/ }).first();
  await shot(page, 'xp-1-workshop', { mark: tool, hide });

  await tool.click();
  await expect(page).toHaveURL(/#\/workshop\/xp/);
  const dials = page.getByRole('radiogroup', { name: 'What to scale' });
  await expect(dials).toBeVisible();
  await shot(page, 'xp-2-dials', { mark: dials, hide });

  await page.getByRole('button', { name: '×1.5', exact: true }).click();
  const go = page.getByRole('button', { name: /^Apply to \d/ });
  await expect(go).toBeEnabled();
  await shot(page, 'xp-3-preview', { mark: page.getByRole('button', { name: '×1.5', exact: true }), hide });
  await shot(page, 'xp-4-apply', { mark: go, hide });

  await go.click();
  await expect(page.getByRole('status').locator('.toast').last()).toBeVisible();
  await page.evaluate(() => window.scrollTo(0, 0));
  await page.locator('#workshop').evaluate((el) => el.scrollTo?.(0, 0));
  await shot(page, 'xp-5-done', { toasts: true, mark: page.getByRole('button', { name: /waiting to publish$/ }), hide });
  expect((await api.row('Monsters', [1])).values['Experience']).toBe(14);

  await dials.getByRole('radio', { name: /^Coins monsters carry/ }).click();
  await expect(page.getByRole('table').first()).toContainText(/Gold|Silver|Copper|Platinum|Runic/);
  await shot(page, 'xp-6-coins', { mark: dials.getByRole('radio', { name: /^Coins monsters carry/ }), hide });
});
