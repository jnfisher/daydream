// docs/how-to/quick-start.md: open a game, find a record, change it, take it back, publish.
import { expect, test } from '../harness/fixtures';
import { Worlds } from '../harness/games';
import { Palette } from '../harness/places';
import { bbs, shot } from './shots';

test.use({ worldOptions: bbs });

test('quick start', async ({ page, app, world }) => {
  const hide = world.dir;
  const worlds = new Worlds(page);
  await worlds.goto();
  const card = worlds.card('WGSERV');
  await shot(page, 'quick-start-1-worlds', { mark: card.root.getByRole('button', { name: 'Open' }), hide });

  await card.root.getByRole('button', { name: 'Open' }).click();
  await expect(page).toHaveURL(/#\/home/);
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
  await expect(page.locator('a[href="#/rooms"]')).not.toContainText('…');
  await shot(page, 'quick-start-2-home', { mark: page.getByRole('button', { name: /^Search everything/ }), hide });

  const palette = new Palette(page);
  await palette.openWithKeys();
  await palette.type('hauberk');
  await expect(palette.option('chainmail hauberk')).toBeVisible();
  await shot(page, 'quick-start-3-search', { mark: palette.option('chainmail hauberk'), hide });

  await page.keyboard.press('Shift+Enter');
  await expect(page).toHaveURL(/#\/items\/14/);
  const rec = app.card();
  await rec.set('AC', 200);
  await shot(page, 'quick-start-4-edit', { mark: [rec.field('AC'), rec.root.getByRole('button', { name: 'Save', exact: true })], hide });

  await rec.save();
  await shot(page, 'quick-start-5-saved', { toasts: true, mark: [page.getByRole('button', { name: /waiting to publish$/ }), page.getByRole('status').locator('.toast').last()], hide });

  await app.changes.open();
  await shot(page, 'quick-start-6-changes', { mark: page.locator('.tray-pop'), hide });
  await app.changes.close();

  await page.getByRole('link', { name: 'Publish' }).first().click();
  await expect(page).toHaveURL(/#\/publish/);
  const hold = page.getByRole('button', { name: /^Hold to publish/ });
  await expect(hold).toBeVisible();
  await shot(page, 'quick-start-7-publish', { mark: hold, hide });

  await hold.focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { level: 1 })).not.toContainText('Send 1 change', { timeout: 30_000 });
  const done = page.getByRole('dialog', { name: /^Published to/ });
  await expect(done).toBeVisible();
  await shot(page, 'quick-start-8-published', { mark: done.getByText('your turn'), hide });
});
